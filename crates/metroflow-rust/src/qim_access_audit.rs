//! Full-denominator access receipt audit. All counts are integral people.
use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::collections::HashSet;
use std::io::Read;

const COUNT_MAX: u64 = 1 << 53;
const TOL: f64 = 1e-12;
const FATES: usize = 6;

#[derive(Deserialize)]
struct Record {
    binding: Option<Binding>,
    full: Full,
}
#[derive(Deserialize)]
struct Binding {
    city_identity: String,
    manifest_static_identity: String,
}

#[derive(Deserialize)]
struct Full {
    schema: String,
    end_s: f64,
    tau_s: f64,
    budgets_s: [f64; 2],
    total_opportunities: Number,
    rows: Vec<Row>,
    totals: Counts,
}
#[derive(Deserialize)]
struct Counts {
    requested: Number,
    completed: Option<Number>,
    unreachable: Option<Number>,
    unfinished: Option<Number>,
    unsupported: Option<Number>,
    stranded: Option<Number>,
}
#[derive(Deserialize)]
struct Row {
    block: String,
    residents: Number,
    no_observation: bool,
    #[serde(flatten)]
    counts: Counts,
    within_budget: Option<[Number; 2]>,
    impedance_mean: Option<f64>,
    impedance_se: Option<f64>,
    median_full_s: Option<f64>,
    conditional_mean_s: Option<f64>,
    completion_probability: Option<f64>,
    budget_probability: Option<[f64; 2]>,
}

/// Exact producer-domain person count shared by native access observers.
pub fn count(number: &Number) -> Result<u64, String> {
    // Preserve exact JSON integer literals; decimal values use the producer's binary64 domain.
    if let Some(n) = number.as_u64() {
        return if n <= COUNT_MAX {
            Ok(n)
        } else {
            Err(format!("invalid person count {n}"))
        };
    }
    let x = number.as_f64().ok_or("invalid person count")?;
    if !x.is_finite() || x < 0.0 || x > COUNT_MAX as f64 || x.fract() != 0.0 {
        return Err(format!("invalid person count {x}"));
    }
    Ok(x as u64)
}

fn counts(c: &Counts, sparse: bool) -> Result<[u64; FATES], String> {
    let mut v = [0; FATES];
    v[0] = count(&c.requested)?;
    for (out, x) in v[1..].iter_mut().zip([
        c.completed.as_ref(),
        c.unreachable.as_ref(),
        c.unfinished.as_ref(),
        c.unsupported.as_ref(),
        c.stranded.as_ref(),
    ]) {
        *out = match x {
            Some(x) => count(x)?,
            None if sparse => 0,
            None => return Err("missing fate count".into()),
        };
    }
    if v[0] != v[1..5].iter().sum::<u64>() || v[5] > v[3] {
        return Err("fate conservation or stranded subset".into());
    }
    Ok(v)
}

fn add(a: &mut u64, b: u64) -> Result<(), String> {
    *a = a
        .checked_add(b)
        .filter(|&n| n <= COUNT_MAX)
        .ok_or("aggregate count out of range")?;
    Ok(())
}

fn probability(x: Option<f64>, reference: f64) -> bool {
    x.is_some_and(|v| v.is_finite() && (v - reference).abs() <= TOL)
}

fn validate_row(row: &Row, budgets: [f64; 2]) -> Result<[u64; FATES], String> {
    let c = counts(&row.counts, row.no_observation)?;
    if row.no_observation != (c[0] == 0) {
        return Err("no_observation disagrees with requested".into());
    }
    if row.no_observation {
        if row
            .within_budget
            .as_ref()
            .is_some_and(|b| b.iter().any(|n| count(n) != Ok(0)))
            || row.median_full_s.is_some()
            || row.conditional_mean_s.is_some()
            || row.impedance_mean.is_some()
            || row.impedance_se.is_some()
            || row.completion_probability.is_some()
            || row.budget_probability.is_some()
        {
            return Err("zero-request row has an observation".into());
        }
        return Ok(c);
    }
    let b = row.within_budget.as_ref().ok_or("missing budgets")?;
    let b = [count(&b[0])?, count(&b[1])?];
    if b[0] > b[1] || b[1] > c[1] {
        return Err("budget ordering".into());
    }
    let r = c[0] as f64;
    let p = c[1] as f64 / r;
    let bp = row.budget_probability.ok_or("missing budget probability")?;
    if !probability(row.completion_probability, p)
        || !probability(Some(bp[0]), b[0] as f64 / r)
        || !probability(Some(bp[1]), b[1] as f64 / r)
    {
        return Err("probability/denominator mismatch".into());
    }
    let mu = row.impedance_mean.ok_or("missing impedance")?;
    let se = row.impedance_se.ok_or("missing impedance SE")?;
    let var = se * se * r;
    let lo = if p > 0.0 {
        mu * mu * (1.0 / p - 1.0)
    } else {
        0.0
    };
    if !mu.is_finite()
        || !se.is_finite()
        || !var.is_finite()
        || (c[1] == 0 && (mu != 0.0 || se != 0.0))
        || se < 0.0
        || mu < -TOL
        || mu > p + TOL
        || var < lo - TOL
        || var > mu * (1.0 - mu) + TOL
    {
        return Err("impedance moment bounds".into());
    }
    let rank = c[0].div_ceil(2);
    match row.median_full_s {
        Some(m)
            if m.is_finite()
                && m >= 0.0
                && c[1] >= rank
                && (0..2).all(|i| (m <= budgets[i]) == (b[i] >= rank)) => {}
        None if c[1] < rank => {}
        _ => return Err("full median rank/budget mismatch".into()),
    }
    match row.conditional_mean_s {
        Some(m) if m.is_finite() && m >= 0.0 && c[1] > 0 => {}
        None if c[1] == 0 => {}
        _ => return Err("conditional mean availability".into()),
    }
    Ok(c)
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Summary {
    pub rows: usize,
    pub residents: u64,
    pub requested: u64,
    pub completed: u64,
}

fn read_full(reader: impl Read) -> Result<Full, String> {
    serde_json::from_reader::<_, Record>(reader)
        .map(|record| record.full)
        .map_err(|e| e.to_string())
}

pub fn audit(reader: impl Read) -> Result<Summary, String> {
    CalendarCheck::Weekday.check(&read_full(reader)?)
}

fn validate_full(f: &Full) -> Result<Summary, String> {
    if f.schema != "qim_access_full_v1"
        || !f.end_s.is_finite()
        || (f.end_s - 86400.0).abs() > 1e-6
        || !f.tau_s.is_finite()
        || f.tau_s <= 0.0
        || !f.budgets_s.iter().all(|b| b.is_finite() && *b >= 0.0)
        || f.budgets_s[0] > f.budgets_s[1]
    {
        return Err("invalid full-day schema/time/budgets".into());
    }
    count(&f.total_opportunities)?;
    let mut totals = [0; FATES];
    let mut p = 0;
    let mut seen = HashSet::with_capacity(f.rows.len());
    for row in &f.rows {
        if row.block.is_empty() || !seen.insert(&row.block) {
            return Err(format!("duplicate or missing block {}", row.block));
        }
        let c = validate_row(row, f.budgets_s).map_err(|e| format!("block {}: {e}", row.block))?;
        add(&mut p, count(&row.residents)?)?;
        for (a, b) in totals.iter_mut().zip(c) {
            add(a, b)?;
        }
    }
    if totals != counts(&f.totals, false)? {
        return Err("city totals mismatch".into());
    }
    Ok(Summary {
        rows: f.rows.len(),
        residents: p,
        requested: totals[0],
        completed: totals[1],
    })
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FileAudit {
    pub path: String,
    pub applied_calendar: Option<CalendarCheck>,
    pub summary: Option<Summary>,
    pub error: Option<String>,
}

/// Isolated access ledgers do not specify a weekday/weekend demand law. The
/// campaign verifies its generated manifest and its day-integerization ledger.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CalendarCheck {
    Auto,
    Intrinsic,
    Weekday,
    Weekend,
}
impl CalendarCheck {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "auto" => Ok(Self::Auto),
            "intrinsic" => Ok(Self::Intrinsic),
            "weekday" => Ok(Self::Weekday),
            "weekend" => Ok(Self::Weekend),
            _ => Err("calendar must be auto, intrinsic, weekday or weekend".into()),
        }
    }
    fn check(self, full: &Full) -> Result<Summary, String> {
        let summary = validate_full(full)?;
        let (work, service) = match self {
            Self::Auto => return Err("auto check needs a manifest path".into()),
            Self::Intrinsic => return Ok(summary),
            Self::Weekday => (0.5, 0.2),
            Self::Weekend => (0.1, 0.4),
        };
        let p = summary.residents as f64;
        let jobs = count(&full.total_opportunities)? as f64;
        let expected = (work * p).min(jobs) + (service * p).min(jobs);
        // Reproduce the explicit historical envelope only when selected.
        if (summary.requested as f64 - expected).abs() > 1.0 + 1e-9 {
            return Err("calendar request count mismatch".into());
        }
        Ok(summary)
    }
}

/// The frozen generator emits two activity models distinguished by the service
/// fraction. Bind the manifest to the actual access record before selecting one.
fn infer_calendar(
    path: &std::path::Path,
    binding: Option<&Binding>,
) -> Result<CalendarCheck, String> {
    #[derive(Deserialize)]
    struct Manifest {
        calendar: Calendar,
        #[serde(rename = "static")]
        network: Network,
    }
    #[derive(Deserialize)]
    struct Calendar {
        city_identity: String,
        config: Vec<f64>,
    }
    #[derive(Deserialize)]
    struct Network {
        identity: String,
    }

    let epoch = path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("access_"))
        .ok_or("invalid access file name")?;
    let sibling = path.with_file_name(format!("manifest_{epoch}.dt5.json"));
    let f = match std::fs::File::open(sibling) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(CalendarCheck::Intrinsic),
        Err(e) => return Err(e.to_string()),
    };
    let m: Manifest =
        serde_json::from_reader(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
    let binding = binding.ok_or("manifest present but access.binding missing")?;
    if binding.city_identity != m.calendar.city_identity
        || binding.manifest_static_identity != m.network.identity
    {
        return Err("access/manifest identity mismatch".into());
    }
    match m.calendar.config.get(1) {
        Some(&0.2) => Ok(CalendarCheck::Weekday),
        Some(&0.4) => Ok(CalendarCheck::Weekend),
        _ => Err(
            "unknown generated calendar; use explicit intrinsic to audit only the ledger".into(),
        ),
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Batch {
    pub calendar_check: CalendarCheck,
    pub records: usize,
    pub violations: usize,
    pub rows: usize,
    pub files: Vec<FileAudit>,
}

pub fn scan(root: &std::path::Path, workers: usize) -> Result<Batch, String> {
    scan_with_calendar(root, workers, CalendarCheck::Weekday)
}

pub fn scan_with_calendar(
    root: &std::path::Path,
    workers: usize,
    calendar: CalendarCheck,
) -> Result<Batch, String> {
    use rayon::prelude::*;
    use std::fs;
    if workers == 0 {
        return Err("worker count must be positive".into());
    }
    let mut files = Vec::new();
    for dir in fs::read_dir(root).map_err(|e| e.to_string())? {
        let dir = dir.map_err(|e| e.to_string())?;
        if !dir.file_type().map_err(|e| e.to_string())?.is_dir() {
            continue;
        }
        for file in fs::read_dir(dir.path()).map_err(|e| e.to_string())? {
            let file = file.map_err(|e| e.to_string())?;
            let name = file.file_name();
            let name = name.to_string_lossy();
            if name
                .strip_prefix("access_")
                .and_then(|s| s.strip_suffix(".json"))
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            {
                files.push(file.path());
            }
        }
    }
    files.sort_unstable();
    if files.is_empty() {
        return Err("no access records".into());
    }
    let run = |path: &std::path::PathBuf| {
        let result = (|| -> Result<_, String> {
            let file = fs::File::open(path).map_err(|e| e.to_string())?;
            let record: Record = serde_json::from_reader(std::io::BufReader::new(file))
                .map_err(|e| e.to_string())?;
            let applied = if calendar == CalendarCheck::Auto {
                infer_calendar(path, record.binding.as_ref())?
            } else {
                calendar
            };
            Ok((applied, applied.check(&record.full)?))
        })();
        let (applied_calendar, summary, error) = match result {
            Ok((applied, s)) => (Some(applied), Some(s), None),
            Err(e) => (None, None, Some(e)),
        };
        FileAudit {
            applied_calendar,
            path: path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned(),
            summary,
            error,
        }
    };
    // Indexed collection gives stable output order and never merges floating sums across workers.
    let results: Vec<FileAudit> = if workers == 1 {
        files.iter().map(run).collect()
    } else {
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .map_err(|e| e.to_string())?
            .install(|| files.par_iter().map(run).collect())
    };
    Ok(Batch {
        calendar_check: calendar,
        records: results.len(),
        violations: results.iter().filter(|r| r.error.is_some()).count(),
        rows: results
            .iter()
            .filter_map(|r| r.summary.as_ref())
            .map(|r| r.rows)
            .sum(),
        files: results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn fixture() -> Value {
        json!({"full":{"schema":"qim_access_full_v1","end_s":86400,"tau_s":1200,"budgets_s":[1800,2700],
          "total_opportunities":10, "rows":[
            {"block":"A","residents":4,"no_observation":false,"requested":3,"completed":1,"unreachable":1,
             "unfinished":1,"unsupported":0,"stranded":1,"within_budget":[1,1],
             "completion_probability":1.0/3.0,"budget_probability":[1.0/3.0,1.0/3.0],
             "impedance_mean":1.0/6.0,"impedance_se":(1.0_f64/54.0).sqrt(),
             "median_full_s":null,"conditional_mean_s":1200.0_f64*2.0_f64.ln()},
            {"block":"B","residents":0,"no_observation":true,"requested":0}],
          "totals":{"requested":3,"completed":1,"unreachable":1,"unfinished":1,"unsupported":0,"stranded":1}}})
    }
    fn checked(v: &Value) -> Result<Summary, String> {
        audit(serde_json::to_vec(v).unwrap().as_slice())
    }
    #[test]
    fn qim_access_exact_integer_boundary_and_empty_completion() {
        let n: Number = serde_json::from_str("9007199254740993").unwrap();
        assert!(count(&n).is_err());
        let n: Number = serde_json::from_str("9007199254740992").unwrap();
        assert_eq!(count(&n), Ok(COUNT_MAX));
        let mut v = fixture();
        let row = &mut v["full"]["rows"][0];
        row["completed"] = json!(0);
        row["unreachable"] = json!(2);
        row["within_budget"] = json!([0, 0]);
        row["completion_probability"] = json!(0);
        row["budget_probability"] = json!([0, 0]);
        row["conditional_mean_s"] = Value::Null;
        row["impedance_mean"] = json!(0);
        row["impedance_se"] = json!(0);
        v["full"]["totals"]["completed"] = json!(0);
        v["full"]["totals"]["unreachable"] = json!(2);
        assert!(checked(&v).is_ok());
        v["full"]["rows"][0]["impedance_mean"] = json!(1e-16);
        assert!(checked(&v).is_err());
    }
    #[test]
    fn optional_calendar_is_explicit() {
        let mut v = fixture();
        v["full"]["rows"][0]["residents"] = json!(100);
        let bytes = serde_json::to_vec(&v).unwrap();
        let full = read_full(&bytes[..]).unwrap();
        assert!(CalendarCheck::Intrinsic.check(&full).is_ok());
        assert!(CalendarCheck::Weekday.check(&full).is_err());
    }

    #[test]
    fn qim_access_sparse_rows_and_moments() {
        let v = fixture();
        assert_eq!(
            checked(&v).unwrap(),
            Summary {
                rows: 2,
                residents: 4,
                requested: 3,
                completed: 1
            }
        );
        for (key, invalid) in [
            ("completed", json!(2)),
            ("stranded", json!(2)),
            ("impedance_mean", json!(0.5)),
            ("impedance_se", json!(0.0)),
            ("median_full_s", json!(10)),
            ("within_budget", json!([1, 0])),
            ("completion_probability", json!(1)),
            ("requested", json!(2.5)),
        ] {
            let mut b = v.clone();
            b["full"]["rows"][0][key] = invalid;
            assert!(checked(&b).is_err(), "{key}");
        }
        let mut b = v.clone();
        b["full"]["rows"][1]["block"] = json!("A");
        assert!(checked(&b).is_err());
        let mut b = v.clone();
        b["full"]["rows"][1]["impedance_mean"] = json!(0.0);
        assert!(checked(&b).is_err());
        let mut b = v.clone();
        b["full"]["totals"]["requested"] = json!(4);
        assert!(checked(&b).is_err());
    }
}

mod growth_pair;
pub use growth_pair::{compare_access, trajectory};

mod factorial;
pub use factorial::evaluate as evaluate_factorial;
