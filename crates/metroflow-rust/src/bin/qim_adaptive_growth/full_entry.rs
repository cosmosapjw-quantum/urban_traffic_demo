//! Native read-only closure of the ORIGINAL nodewait prerequisite.
//! Arithmetic and replay projections are migrated from the frozen independent
//! city_oracle_anchors.py and restart/replay precontracts, not their PASS fields.
//! No historical output is rewritten and no physical engine process is launched.
use super::*;
use std::cmp::Ordering;
use std::collections::BTreeSet;

const HISTORY_COMMIT: &str = "0d763a37be550c6f95e925e6833cb63d63237301";
const HISTORY_REPO: &str = "/home/cosmosapjw/metroflow_q04_nodewait_20261204";
const CHECKPOINT: &str = "/home/cosmosapjw/metroflow_q04_gridrank_raw_20261204/checkpoint";
const OLD_ENGINE_SHA: &str = "603cfce15997f60c01e3d6c25c6801e397af23e29340dc5495ef769133b197c9";
const ENGINE_SHA: &str = "499ad99fcc1fd5028a5e6799ec00e66e88c0b054e46a23928ae76824e76a868d";
const FULL_CONTRACT_SHA: &str = "8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a";
const CITY_CONTRACT_SHA: &str = "6bbb7ac40a9b9ee697e4a1ce9513f73b81fc05e608c7697b993df27e68263607";
const RESTART_CONTRACT_SHA: &str =
    "01576724e932cc055579b84c3fbc5ec3521122f049ce1e1dcdb8231acfd4fc57";
const REPLAY_CONTRACT_SHA: &str =
    "c8daf0d7d23ca0272b3703f3f570487a8270f2289a8dfdb38e0079af9fc79df8";
const COUNT_MAX: u64 = 1_u64 << 53;
const WORDS: usize = 34;
const MEANS: [&str; 3] = [
    "outward_release_to_completion",
    "return_release_to_completion",
    "road_offer_to_exit",
];

/// Exact signed multiple of 2^-1074. 2176 bits cover every finite binary64,
/// sums of 24 such numbers, differences and the fixed factors 20/50.
/// Overflow is an explicit failure, never a wrapped acceptance comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Dyadic {
    negative: bool,
    words: [u64; WORDS],
}

impl Dyadic {
    pub(super) fn zero() -> Self {
        Self {
            negative: false,
            words: [0; WORDS],
        }
    }
    fn shifted(n: u64, shift: usize, negative: bool) -> Self {
        let mut out = Self::zero();
        let i = shift / 64;
        let bits = shift % 64;
        assert!(i + 1 < WORDS, "fixed dyadic domain overflow");
        out.words[i] = n << bits;
        if bits != 0 {
            out.words[i + 1] = n >> (64 - bits);
        }
        out.negative = negative && n != 0;
        out
    }
    pub(super) fn from_u64(n: u64) -> Self {
        Self::shifted(n, 1074, false)
    }
    pub(super) fn from_f64(x: f64) -> R<Self> {
        require(x.is_finite(), "exact dyadic needs finite binary64")?;
        let b = x.to_bits();
        let exponent = ((b >> 52) & 2047) as usize;
        let fraction = b & ((1_u64 << 52) - 1);
        let (mantissa, shift) = if exponent == 0 {
            (fraction, 0)
        } else {
            ((1_u64 << 52) | fraction, exponent - 1)
        };
        Ok(Self::shifted(mantissa, shift, b >> 63 != 0))
    }
    fn number(v: &Value) -> R<Self> {
        if let Some(x) = v.as_u64() {
            return Ok(Self::from_u64(x));
        }
        if let Some(x) = v.as_i64() {
            let mut out = Self::from_u64(x.unsigned_abs());
            out.negative = x < 0;
            return Ok(out);
        }
        Self::from_f64(v.as_f64().ok_or("numeric dyadic required")?)
    }
    fn magnitude_cmp(&self, rhs: &Self) -> Ordering {
        self.words.iter().rev().cmp(rhs.words.iter().rev())
    }
    fn magnitude_add(&self, rhs: &Self) -> [u64; WORDS] {
        let mut words = [0; WORDS];
        let mut carry = 0_u128;
        for (i, slot) in words.iter_mut().enumerate() {
            let n = self.words[i] as u128 + rhs.words[i] as u128 + carry;
            *slot = n as u64;
            carry = n >> 64;
        }
        assert_eq!(carry, 0, "exact dyadic addition overflow");
        words
    }
    fn magnitude_sub(&self, rhs: &Self) -> [u64; WORDS] {
        let mut words = [0; WORDS];
        let mut borrow = 0_u64;
        for (i, slot) in words.iter_mut().enumerate() {
            let (a, b1) = self.words[i].overflowing_sub(rhs.words[i]);
            let (b, b2) = a.overflowing_sub(borrow);
            *slot = b;
            borrow = u64::from(b1 || b2);
        }
        assert_eq!(borrow, 0, "exact dyadic subtraction domain");
        words
    }
    pub(super) fn add(&self, rhs: &Self) -> Self {
        let mut out = if self.negative == rhs.negative {
            Self {
                negative: self.negative,
                words: self.magnitude_add(rhs),
            }
        } else if self.magnitude_cmp(rhs) != Ordering::Less {
            Self {
                negative: self.negative,
                words: self.magnitude_sub(rhs),
            }
        } else {
            Self {
                negative: rhs.negative,
                words: rhs.magnitude_sub(self),
            }
        };
        if out.words.iter().all(|x| *x == 0) {
            out.negative = false;
        }
        out
    }
    pub(super) fn sub(&self, rhs: &Self) -> Self {
        let mut opposite = rhs.clone();
        if opposite.words.iter().any(|x| *x != 0) {
            opposite.negative = !opposite.negative;
        }
        self.add(&opposite)
    }
    pub(super) fn abs(&self) -> Self {
        let mut x = self.clone();
        x.negative = false;
        x
    }
    pub(super) fn mul_u32(&self, n: u32) -> Self {
        if n == 0 {
            return Self::zero();
        }
        let mut out = self.clone();
        let mut carry = 0_u128;
        for x in &mut out.words {
            let z = *x as u128 * n as u128 + carry;
            *x = z as u64;
            carry = z >> 64;
        }
        assert_eq!(carry, 0, "exact dyadic multiplication overflow");
        out
    }
    pub(super) fn is_positive(&self) -> bool {
        self > &Self::zero()
    }
    /// Rounded display only. Scientific decisions use exact comparison.
    pub(super) fn to_f64(&self) -> f64 {
        let mut value = 0.;
        for (i, &word) in self.words.iter().enumerate().rev() {
            if word != 0 {
                value += word as f64 * 2_f64.powi(i as i32 * 64 - 1074);
            }
        }
        if self.negative {
            -value
        } else {
            value
        }
    }
    pub(super) fn to_json(&self) -> Value {
        let hex = self
            .words
            .iter()
            .rev()
            .map(|w| format!("{w:016x}"))
            .collect::<String>();
        let digits = hex.trim_start_matches('0');
        let approx = self.to_f64();
        json!({"sign":if digits.is_empty(){0}else if self.negative{-1}else{1},
            "integer_magnitude_hex":if digits.is_empty(){"0"}else{digits},
            "power_of_two":-1074, "value":approx.is_finite().then_some(approx)})
    }
}
impl Ord for Dyadic {
    fn cmp(&self, rhs: &Self) -> Ordering {
        match (self.negative, rhs.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.magnitude_cmp(rhs),
            (true, true) => rhs.magnitude_cmp(self),
        }
    }
}
impl PartialOrd for Dyadic {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
fn array<'a>(v: &'a Value, name: &str) -> R<&'a Vec<Value>> {
    v.as_array().ok_or_else(|| name.to_owned().into())
}
fn icount(v: &Value) -> R<u64> {
    if let Some(n) = v.as_u64() {
        require(n <= COUNT_MAX, "count outside exact [0,2^53]")?;
        return Ok(n);
    }
    let n = num(v)?;
    require(
        n.fract() == 0. && n <= COUNT_MAX as f64,
        "noninteger or oversized count",
    )?;
    Ok(n as u64)
}
fn integer_json(v: &Value) -> R<u64> {
    let n = v.as_u64().ok_or("integer JSON type required")?;
    require(!v.is_f64(), "integer JSON type required")?;
    Ok(n)
}
fn hash_syntax(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub(super) fn waiting_objective(day: &Value) -> R<Dyadic> {
    let rows = array(&day["road_ledger_by_class"], "three waiting ledger classes")?;
    require(rows.len() == 3, "three waiting ledger classes")?;
    let mut sum = Dyadic::zero();
    for row in rows {
        require(
            array(row, "waiting ledger row")?.len() == 5,
            "waiting ledger row width",
        )?;
        for index in [2, 3] {
            num(&row[index])?;
            sum = sum.add(&Dyadic::number(&row[index])?);
        }
    }
    Ok(sum)
}

/// Original means and ordered cumulative sinks; exact predicates never divide.
/// Full-entry additionally demands exactly 24 hours. Other original-horizon
/// consumers may request an ordered prefix of a longer actual report.
pub(super) fn exact_refinement(a: &Value, b: &Value, demand: u64, hours: usize) -> R<Value> {
    require(
        demand > 0 && demand <= COUNT_MAX && (1..=24).contains(&hours),
        "refinement denominator/horizon domain",
    )?;
    let mut means = serde_json::Map::new();
    let mut means_pass = true;
    for (i, key) in MEANS.iter().enumerate() {
        let x = &a["car_travel_time_s"][key];
        let y = &b["car_travel_time_s"][key];
        let (nx, ny) = (icount(&x["count"])?, icount(&y["count"])?);
        let row = if nx == 0 && ny == 0 && i != 0 {
            json!({"passed":true,"status":"NA_NO_COMPLETION_IN_BOTH"})
        } else if nx == 0 || ny == 0 {
            means_pass = false;
            json!({"passed":false,"status":"UNDEFINED_REQUIRED_MEAN"})
        } else {
            let xv = num(&x["mean"])?;
            let yv = num(&y["mean"])?;
            let xd = Dyadic::number(&x["mean"])?;
            let yd = Dyadic::number(&y["mean"])?;
            let difference = xd.sub(&yd).abs();
            let lhs = difference.mul_u32(50);
            let rhs = Dyadic::from_u64(50).max(yd);
            let passed = lhs <= rhs;
            means_pass &= passed;
            json!({"passed":passed,"means_s":[xv,yv],
                "difference_exact_s":difference.to_json(),
                "scaled_margin_exact_50_seconds":rhs.sub(&lhs).to_json(),
                "predicate":"50*abs(coarse-fine)<=max(50,fine)"})
        };
        means.insert((*key).to_owned(), row);
    }
    let mut curves = Vec::new();
    for day in [a, b] {
        let rows = array(&day["hourly"], "hourly curve")?;
        require(rows.len() >= hours, "incomplete hourly curve coverage")?;
        let mut cumulative = Dyadic::zero();
        let mut curve = Vec::with_capacity(hours);
        for (i, row) in rows.iter().take(hours).enumerate() {
            require(icount(&row["hour"])? == i as u64, "hourly curve order")?;
            num(&row["sinks"])?;
            cumulative = cumulative.add(&Dyadic::number(&row["sinks"])?);
            curve.push(cumulative.clone());
        }
        curves.push(curve);
    }
    let delta = curves[0]
        .iter()
        .zip(&curves[1])
        .map(|(x, y)| x.sub(y).abs())
        .max()
        .ok_or("empty curve")?;
    let lhs = delta.mul_u32(50);
    let rhs = Dyadic::from_u64(demand);
    let curve_pass = lhs <= rhs;
    Ok(
        json!({"passed":means_pass&&curve_pass,"means":means,"hours":hours,
        "curve_pass":curve_pass,"curve_max_difference_exact_vehicles":delta.to_json(),
        "curve_scaled_margin_exact_vehicles":rhs.sub(&lhs).to_json(),
        "denominator_full_day_vehicles":demand,"curve_tolerance":"1/50",
        "curve_predicate":"50*max_abs_cumulative_difference<=full_day_vehicles"}),
    )
}

fn gain_test(g2: &Dyadic, g3: &Dyadic) -> Value {
    let delta = g3.sub(g2).abs();
    let lhs = delta.mul_u32(20);
    let rhs = Dyadic::from_u64(72000).max(g2.abs()).max(g3.abs());
    json!({"magnitude_consistent":lhs<=rhs,
        "difference_exact_vehicle_s":delta.to_json(),
        "scaled_margin_exact_20_vehicle_s":rhs.sub(&lhs).to_json(),
        "predicate":"20*abs(G3-G2)<=max(72000,abs(G2),abs(G3))"})
}
fn qualification(base: &Value, row: &Value, y0: &Dyadic, y: &Dyadic) -> R<Value> {
    let (n0, f0, n, f) = (
        icount(&base["requested"])?,
        icount(&base["failures"])?,
        icount(&row["requested"])?,
        icount(&row["failures"])?,
    );
    require(
        n0 > 0 && n > 0 && f0 <= n0 && f <= n,
        "qualification count domain",
    )?;
    let lhs = f as u128 * n0 as u128;
    let rhs = f0 as u128 * n as u128;
    let gain = y0.sub(y);
    let enough = gain >= Dyadic::from_u64(3600);
    Ok(
        json!({"passed":f<=f0&&lhs<=rhs&&enough,"failure_count_no_worse":f<=f0,
        "failure_rate_no_worse":lhs<=rhs,"failure_rate_cross_products":[lhs.to_string(),rhs.to_string()],
        "minimum_improvement_passed":enough,"improvement_exact_vehicle_s":gain.to_json(),
        "improvement_margin_exact_vehicle_s":gain.sub(&Dyadic::from_u64(3600)).to_json()}),
    )
}
fn numeric_summary(rows: &[Vec<Value>], ys: &[Vec<Dyadic>]) -> R<Value> {
    require(
        rows.len() == 3
            && ys.len() == 3
            && rows.iter().all(|r| r.len() == 6)
            && ys.iter().all(|r| r.len() == 6),
        "complete exact 18-row matrix",
    )?;
    let mut qualifications = Vec::new();
    let mut winners = Vec::new();
    let mut rankings = Vec::new();
    for (level, y) in rows.iter().zip(ys) {
        let q = (0..6)
            .map(|i| qualification(&level[0], &level[i], &y[0], &y[i]))
            .collect::<R<Vec<_>>>()?;
        let mut ranking = (0..6).collect::<Vec<_>>();
        ranking.sort_by(|&i, &j| y[i].cmp(&y[j]).then(i.cmp(&j)));
        let best = ranking
            .iter()
            .copied()
            .find(|i| *i != 0 && q[*i]["passed"] == true)
            .unwrap_or(0);
        qualifications.push(q);
        winners.push(best);
        rankings.push(ranking);
    }
    let mut gains = Vec::new();
    for i in 0..6 {
        let g = ys.iter().map(|y| y[0].sub(&y[i])).collect::<Vec<_>>();
        let mut row = gain_test(&g[1], &g[2]);
        row["policy"] = json!(gridrank::NAMES[i]);
        row["gains_exact"] = json!(g.iter().map(Dyadic::to_json).collect::<Vec<_>>());
        row["qualification_by_grid"] = json!((0..3)
            .map(|l| qualifications[l][i].clone())
            .collect::<Vec<_>>());
        gains.push(row);
    }
    let same = winners[1] == winners[2];
    Ok(
        json!({"all_5_gain_magnitudes":gains.iter().skip(1).all(|g|g["magnitude_consistent"]==true),
        "same_qualified_fine_winner":same,"grid_best_indices":winners,"rankings":rankings,
        "candidate_gains":gains,"fine_selected_index":same.then_some(winners[1]),
        "fine_selected_policy":same.then_some(gridrank::NAMES[winners[1]]),
        "selection_arithmetic":"exact six-leaf dyadic objective, integer feasibility, fixed index tie"}),
    )
}

#[derive(Default)]
struct Inventory {
    files: BTreeMap<PathBuf, String>,
}
impl Inventory {
    fn record(&mut self, path: &Path) -> R<String> {
        let h = file_sha(path)?;
        if let Some(old) = self.files.get(path) {
            require(old == &h, "consumed file changed")?;
        }
        self.files.insert(path.to_owned(), h.clone());
        Ok(h)
    }
    fn expected(&mut self, path: &Path, hash: &str) -> R<()> {
        require(
            hash_syntax(hash) && self.record(path)? == hash,
            &format!("pinned file {}", path.display()),
        )
    }
    fn load(&mut self, path: &Path) -> R<Value> {
        self.record(path)?;
        let value = read(path)?;
        self.record(path)?;
        Ok(value)
    }
    fn text(&mut self, path: &Path) -> R<String> {
        self.record(path)?;
        let s = fs::read_to_string(path)?;
        self.record(path)?;
        Ok(s)
    }
    fn verify(&self) -> R<()> {
        for (path, h) in &self.files {
            require(file_sha(path)? == *h, "input changed during native closure")?;
        }
        Ok(())
    }
    fn report(&self) -> Value {
        json!(self
            .files
            .iter()
            .map(|(p, h)| json!({"path":p,"sha256":h}))
            .collect::<Vec<_>>())
    }
}

fn strict_model(day: &Value, old: &Source, mm: &Value) -> R<()> {
    let old_id = string(&old.mm["identity"])?;
    let new_id = string(&mm["identity"])?;
    require(
        hash_syntax(old_id) && hash_syntax(new_id),
        "mm identity hash syntax",
    )?;
    let old_model = string(&old.day["model_identity"])?;
    let parts = old_model.split('+').collect::<Vec<_>>();
    require(
        parts.last() == Some(&format!("qim-mm-v3-{}", &old_id[..12]).as_str())
            && parts.iter().filter(|s| **s == "live-transfers-v1").count() == 1
            && !parts
                .iter()
                .any(|s| s.starts_with("source-causal-") || s.starts_with("clock-")),
        "frozen source model layout",
    )?;
    let mut expected = parts[..parts.len() - 1]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    let index = expected
        .iter()
        .position(|s| s == "live-transfers-v1")
        .ok_or("live-transfer token")?;
    expected.insert(index, "source-causal-v1".into());
    expected.insert(index + 2, "clock-events-v1".into());
    expected.insert(index + 3, "clock-anchors-v1".into());
    expected.push(format!("qim-mm-v3-{}", &new_id[..12]));
    require(
        day["model_identity"] == expected.join("+"),
        "exact historical candidate model identity",
    )
}
fn supplemental(day: &Value) -> R<()> {
    let p = &day["persons"];
    let product = &day["product"];
    for key in [
        "requested",
        "released",
        "completed",
        "unreachable",
        "unsupported",
    ] {
        require(
            array(&p[key], "person class array")?.len() == 4,
            "four person classes",
        )?;
    }
    for i in 0..4 {
        let n = icount(&p["requested"][i])?;
        let r = icount(&p["released"][i])?;
        let k = icount(&p["completed"][i])?;
        let u = icount(&p["unreachable"][i])?;
        let s = icount(&p["unsupported"][i])?;
        require(
            k <= r && r <= n && k as u128 + u as u128 + s as u128 == n as u128,
            "person full-day fate/release closure",
        )?;
    }
    require(
        product["person_legs"]["completed"] == p["completed"]
            && product["vehicle_trips"]["offered"] == day["vehicles"]["offered"]
            && product["vehicle_trips"]["completed"] == day["vehicles"]["completed"],
        "product person/vehicle closure",
    )?;
    for mode in ["walk", "bike", "transit"] {
        let v = &day["multimodal"]["by_mode"][mode];
        let (n, k, u, f, s) = (
            icount(&v["requested"])?,
            icount(&v["completed"])?,
            icount(&v["unreachable"])?,
            icount(&v["unfinished"])?,
            icount(&v["stranded"])?,
        );
        require(
            n as u128 == k as u128 + u as u128 + f as u128 && s <= f,
            "multimodal full-day fates",
        )?;
    }
    let rows = array(&day["hourly"], "full hourly coverage")?;
    require(rows.len() == 24, "exact full 24-hour coverage")?;
    for (i, row) in rows.iter().enumerate() {
        require(icount(&row["hour"])? == i as u64, "hourly ordering")?;
        num(&row["sinks"])?;
    }
    Ok(())
}
fn late_events(day: &Value) -> R<Value> {
    let names = [
        "offer",
        "arrive",
        "internal",
        "bus_depart",
        "freight_release",
        "bus_group_arrive",
        "mm_release",
        "mm_at_stop",
        "mm_done",
        "mm_run_start",
        "mm_bus_stop",
        "mm_bus_depart",
        "mm_check_doors",
        "mm_check_idle_doors",
    ];
    let audit = &day["causal_event_audit"];
    string(&audit["scope"])?;
    let events = array(&audit["events"], "causal audit events")?;
    require(events.len() == names.len(), "causal audit event count")?;
    let mut total = 0_u64;
    for (i, e) in events.iter().enumerate() {
        require(
            icount(&e["kind"])? == i as u64 && e["name"] == names[i],
            "causal event identity/order",
        )?;
        let n = icount(&e["count"])?;
        let s = num(&e["lag_sum_s"])?;
        let m = num(&e["lag_max_s"])?;
        require(
            (n == 0 && s == 0. && m == 0.) || (n > 0 && s > 0. && m > 0. && m <= s * (1. + 1e-12)),
            "causal event lag domain",
        )?;
        total = total.checked_add(n).ok_or("causal count overflow")?;
    }
    let bus = &audit["bus_road_exit_lag"];
    require(
        bus.is_object() && bus == &day["multimodal"]["counters"]["live_transfers"],
        "bus road-exit diagnostic binding",
    )?;
    for key in [
        "road_exits",
        "boarding_extensions",
        "boardings_ready_after_open",
        "door_checks",
    ] {
        icount(&bus[key])?;
    }
    num(&bus["lag_sum"])?;
    num(&bus["lag_max"])?;
    Ok(
        json!({"passed":true,"event_count":total,"interpretation":"diagnostic consistency, not a causal proof"}),
    )
}
fn parse_usage(path: &Path, inv: &mut Inventory, width: usize) -> R<(f64, f64, u64, Option<f64>)> {
    let text = inv.text(path)?;
    let fields = text.split_whitespace().collect::<Vec<_>>();
    require(fields.len() == width, "frozen rusage field count")?;
    let user = fields[0].parse::<f64>()?;
    let system = fields[1].parse::<f64>()?;
    require(
        user.is_finite() && user >= 0. && system.is_finite() && system >= 0.,
        "rusage CPU domain",
    )?;
    let rss = fields[2]
        .parse::<u64>()?
        .checked_mul(1024)
        .ok_or("rusage RSS overflow")?;
    let elapsed = if width == 4 {
        let x = fields[3].parse::<f64>()?;
        require(x.is_finite() && x >= 0., "rusage elapsed domain")?;
        Some(x)
    } else {
        None
    };
    Ok((user, system, rss, elapsed))
}
fn matrix_resources(
    dir: &Path,
    day: &Value,
    ex: &Value,
    spec: &str,
    inv: &mut Inventory,
) -> R<Value> {
    let args = json!([
        path(&dir.join("balanced/manifest.json"))?,
        "86400",
        path(&dir.join("day/day.json"))?,
        "0,28800,86400",
        format!("{spec};mm={}", path(&dir.join("balanced/mm.json"))?)
    ]);
    require(
        ex["args"] == args
            && ex["bin"] == ENGINE
            && ex["sha256"] == ENGINE_SHA
            && ex["exit"].as_i64() == Some(0),
        "historical matrix argv/bin/exit",
    )?;
    let (user, system, rss, _) = parse_usage(&dir.join("day/run.rusage"), inv, 3)?;
    require(
        integer_json(&ex["peak_rss_bytes"])? == rss
            && rss <= CAP
            && num(&ex["wall_s"])? <= 7200.
            && num(&day["wall_s"])? <= 7200.
            && integer_json(&day["peak_rss_bytes"])? <= CAP,
        "historical matrix resources",
    )?;
    for name in ["run.stdout", "run.stderr"] {
        inv.record(&dir.join("day").join(name))?;
    }
    Ok(
        json!({"passed":true,"user_s":user,"system_s":system,"peak_rss_bytes":rss,
        "wall_s":ex["wall_s"],"address_cap_evidence":"pinned historical execution script"}),
    )
}
fn standalone_resources(
    dir: &Path,
    prefix: &str,
    day: &Value,
    four: bool,
    inv: &mut Inventory,
) -> R<Value> {
    require(
        inv.text(&dir.join(format!("{prefix}.exit")))?.trim() == "0",
        "fresh child exit",
    )?;
    let usage = inv.text(&dir.join(format!("{prefix}.rusage")))?;
    let n = usage.split_whitespace().count();
    require(
        if four { n == 4 } else { n == 3 || n == 4 },
        "fresh child rusage width",
    )?;
    let (user, system, rss, elapsed) = parse_usage(&dir.join(format!("{prefix}.rusage")), inv, n)?;
    let wall = elapsed.unwrap_or(num(&day["wall_s"])?);
    require(
        wall <= 7200.
            && num(&day["wall_s"])? <= 7200.
            && rss <= CAP
            && integer_json(&day["peak_rss_bytes"])? <= CAP,
        "fresh child resource cap",
    )?;
    for ext in ["stdout", "stderr"] {
        inv.record(&dir.join(format!("{prefix}.{ext}")))?;
    }
    Ok(
        json!({"passed":true,"user_s":user,"system_s":system,"wall_s":wall,
        "report_wall_s":day["wall_s"],"peak_rss_bytes":rss,
        "address_cap_evidence":"pinned /usr/bin/prlimit execution script"}),
    )
}

#[derive(Default)]
struct Comparison {
    leaves: u64,
    floats: u64,
    integers: u64,
    booleans: u64,
    strings: u64,
    nulls: u64,
    objects: u64,
    arrays: u64,
    differences: u64,
    first: Vec<Value>,
}
impl Comparison {
    fn difference(&mut self, path: &str, a: &Value, b: &Value) {
        self.differences += 1;
        if self.first.len() < 24 {
            self.first.push(json!({"path":path,"left":a,"right":b}));
        }
    }
    fn walk(&mut self, a: &Value, b: &Value, path: &str) {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                self.objects += 1;
                let keys = x.keys().chain(y.keys()).collect::<BTreeSet<_>>();
                for k in keys {
                    let p = format!("{path}/{k}");
                    match (x.get(k), y.get(k)) {
                        (Some(v), Some(w)) => self.walk(v, w, &p),
                        (Some(_), None) => {
                            self.difference(&p, &json!({"present":true}), &json!({"present":false}))
                        }
                        (None, Some(_)) => {
                            self.difference(&p, &json!({"present":false}), &json!({"present":true}))
                        }
                        _ => {}
                    }
                }
            }
            (Value::Array(x), Value::Array(y)) => {
                self.arrays += 1;
                if x.len() != y.len() {
                    self.difference(&format!("{path}/length"), &json!(x.len()), &json!(y.len()));
                }
                for (i, (v, w)) in x.iter().zip(y).enumerate() {
                    self.walk(v, w, &format!("{path}/{i}"));
                }
            }
            (Value::Number(x), Value::Number(y)) => {
                self.leaves += 1;
                let same = if x.is_f64() && y.is_f64() {
                    self.floats += 1;
                    match (x.as_f64(), y.as_f64()) {
                        (Some(v), Some(w)) => {
                            v.is_finite() && w.is_finite() && v.to_bits() == w.to_bits()
                        }
                        _ => false,
                    }
                } else if !x.is_f64() && !y.is_f64() {
                    self.integers += 1;
                    x == y
                } else {
                    false
                };
                if !same {
                    self.difference(path, a, b);
                }
            }
            (Value::Bool(x), Value::Bool(y)) => {
                self.leaves += 1;
                self.booleans += 1;
                if x != y {
                    self.difference(path, a, b);
                }
            }
            (Value::String(x), Value::String(y)) => {
                self.leaves += 1;
                self.strings += 1;
                if x != y {
                    self.difference(path, a, b);
                }
            }
            (Value::Null, Value::Null) => {
                self.leaves += 1;
                self.nulls += 1;
            }
            _ => self.difference(path, &json!({"type":kind(a)}), &json!({"type":kind(b)})),
        }
    }
    fn report(&self) -> Value {
        json!({"passed":self.differences==0,
        "statistics":{"differences":self.differences,"compared_leaves":self.leaves,
        "floats":self.floats,"integers":self.integers,"booleans":self.booleans,
        "strings":self.strings,"nulls":self.nulls,"objects":self.objects,"arrays":self.arrays},
        "first_differences":self.first})
    }
}
fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(n) => {
            if n.is_f64() {
                "float"
            } else {
                "integer"
            }
        }
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
fn compare(a: &Value, b: &Value) -> Value {
    let mut c = Comparison::default();
    c.walk(a, b, "");
    c.report()
}
fn exclusion_contract() -> Value {
    json!([
        ["wall_s"],
        ["peak_rss_bytes"],
        ["timing_s", "original_registry_build"],
        ["timing_s", "qim_integerize"],
        ["timing_s", "simulation"],
        ["timing_s", "final_check_encode"],
        ["hourly", "*", "wall_s"]
    ])
}
fn remove_path(v: &mut Value, parts: &[&str]) -> R<Value> {
    let mut at = v;
    for key in &parts[..parts.len() - 1] {
        at = at
            .get_mut(*key)
            .ok_or("missing frozen exclusion ancestor")?;
    }
    at.as_object_mut()
        .ok_or("exclusion parent object")?
        .remove(parts[parts.len() - 1])
        .ok_or("missing frozen exclusion field".into())
}
fn full_science(day: &Value) -> R<(Value, Value)> {
    let mut science = day.clone();
    let mut excluded = serde_json::Map::new();
    for key in ["wall_s", "peak_rss_bytes"] {
        excluded.insert(key.into(), remove_path(&mut science, &[key])?);
    }
    for key in [
        "original_registry_build",
        "qim_integerize",
        "simulation",
        "final_check_encode",
    ] {
        excluded.insert(
            format!("timing_s/{key}"),
            remove_path(&mut science, &["timing_s", key])?,
        );
    }
    let mut hourly = Vec::new();
    for row in science["hourly"]
        .as_array_mut()
        .ok_or("hourly replay array")?
    {
        hourly.push(remove_path(row, &["wall_s"])?);
    }
    excluded.insert("hourly/*/wall_s".into(), json!(hourly));
    Ok((science, Value::Object(excluded)))
}
fn snapshot(day: &Value, time: u64) -> R<Value> {
    let rows = array(&day["state_digests"], "canonical snapshots")?;
    let candidates = rows
        .iter()
        .filter(|r| r["time_s"].as_f64() == Some(time as f64))
        .collect::<Vec<_>>();
    require(candidates.len() == 1, "unique canonical snapshot time")?;
    let row = candidates[0];
    let bytes = integer_json(&row["state_bytes"])?;
    require(
        bytes > 0 && hash_syntax(string(&row["sha256"])?),
        "canonical snapshot SHA/length",
    )?;
    Ok(json!({"time_s":row["time_s"],"state_bytes":row["state_bytes"],"sha256":row["sha256"]}))
}
fn full_snapshots(day: &Value) -> R<Value> {
    let rows = array(&day["state_digests"], "complete canonical snapshots")?;
    require(
        rows.len() == 2
            && icount(&rows[0]["time_s"])? == 28800
            && icount(&rows[1]["time_s"])? == 86400,
        "source-defined snapshot coverage/order",
    )?;
    snapshot(day, 28800)?;
    snapshot(day, 86400)?;
    Ok(day["state_digests"].clone())
}
fn report_binding(day: &Value, c: &Value, mode: &str) -> R<()> {
    let mm = string(&c["mm_identity"])?;
    require(hash_syntax(mm), "bound mm hash")?;
    let model=format!("qim-engine-v2+qim-road-v4+kinematic-wave-holes-finite-response+whole-footprint+w5+admit-offer+offer-wait-v1+source-causal-v1+live-transfers-v1+clock-events-v1+clock-anchors-v1+qim-mm-v3-{}",&mm[..12]);
    require(
        day["manifest_sha256"] == c["manifest_sha256"]
            && day["executable_sha256"] == ENGINE_SHA
            && day["run_spec"] == c["canonical_run_spec"]
            && day["model_identity"] == model
            && num(&day["time_s"])? == if mode == "save" { 28800. } else { 86400. },
        "historical replay/restart source binding",
    )?;
    if mode == "full" {
        let step = num(&c["step_s"])?;
        require(
            day["schema"] == "metroflow_qim_receipt_v1"
                && num(&day["step_s"])? == step
                && icount(&day["steps"])? == (86400. / step) as u64
                && icount(&day["threads"])? == 1
                && day["python_runtime_dependency"] == "none",
            "full replay grid/thread binding",
        )?;
    } else {
        require(
            day["schema"] == "metroflow_qim_restart_receipt_v1"
                && day["mode"] == format!("--{mode}"),
            "restart API binding",
        )?;
    }
    if mode != "save" {
        require(
            day["multimodal"]["input_identity"] == c["mm_identity"],
            "replay mm identity",
        )?;
    }
    Ok(())
}

fn u64_at(data: &[u8], offset: usize) -> R<u64> {
    let end = offset.checked_add(8).ok_or("checkpoint offset overflow")?;
    let bytes = data.get(offset..end).ok_or("checkpoint field truncated")?;
    Ok(u64::from_le_bytes(
        bytes.try_into().map_err(|_| "checkpoint u64 width")?,
    ))
}
fn f64_at(data: &[u8], offset: usize) -> R<f64> {
    Ok(f64::from_bits(u64_at(data, offset)?))
}
fn skip_bytes(position: &mut usize, n: usize, length: usize) -> R<()> {
    *position = position
        .checked_add(n)
        .filter(|x| *x <= length)
        .ok_or("checkpoint variable section truncated")?;
    Ok(())
}
fn next_u64(data: &[u8], position: &mut usize) -> R<u64> {
    let value = u64_at(data, *position)?;
    skip_bytes(position, 8, data.len())?;
    Ok(value)
}
fn variable_skip(data: &[u8], position: &mut usize, width: u64) -> R<()> {
    let n = next_u64(data, position)?
        .checked_mul(width)
        .ok_or("checkpoint count multiplication overflow")?;
    skip_bytes(position, usize::try_from(n)?, data.len())
}
fn bytes_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn same_float(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && a.to_bits() == b.to_bits()
}

fn decode_checkpoint(data: &[u8], c: &Value) -> R<Value> {
    require(data.len() >= 360, "checkpoint too short")?;
    let dt = f64_at(data, 40)?;
    let law = u64_at(data, 48)?;
    let admission = u64_at(data, 56)?;
    let modes = u64_at(data, 64)?;
    let wave = f64_at(data, 72)?;
    let scale = f64_at(data, 80)?;
    let stamp = f64_at(data, 104)?;
    let ncell = u64_at(data, 288)?;
    require(
        ncell > 0 && ncell <= (1 << 24) && ncell == icount(&c["checkpoint_road_cells"])?,
        "checkpoint road cell count",
    )?;
    let mut position: usize = 296;
    let mut caches = Vec::with_capacity(ncell as usize);
    for _ in 0..ncell {
        let road = f64_at(
            data,
            position
                .checked_add(112)
                .ok_or("checkpoint header overflow")?,
        )?;
        let source = f64_at(
            data,
            position
                .checked_add(128)
                .ok_or("checkpoint header overflow")?,
        )?;
        require(
            road.is_finite() && road >= 0. && source.is_finite() && source >= 0.,
            "cached debt domain",
        )?;
        skip_bytes(&mut position, 144, data.len())?;
        variable_skip(data, &mut position, 16)?;
        variable_skip(data, &mut position, 48)?;
        variable_skip(data, &mut position, 48)?;
        caches.push([road, source]);
    }
    let road_end = position;
    let markers = data
        .windows(8)
        .enumerate()
        .filter(|(_, b)| *b == b"QIMANC01")
        .map(|(i, _)| i)
        .take(2)
        .collect::<Vec<_>>();
    require(markers.len() == 1, "anchor tail absent or ambiguous")?;
    let anchor = markers[0];
    require(
        anchor >= road_end + 40,
        "anchor tail before complete road/clock body",
    )?;
    let tail_dt = f64_at(data, anchor - 40)?;
    let counts = [
        u64_at(data, anchor - 32)?,
        u64_at(data, anchor - 24)?,
        u64_at(data, anchor - 16)?,
        u64_at(data, anchor - 8)?,
    ];
    let version = u64_at(data, anchor + 8)?;
    let tail_cells = u64_at(data, anchor + 16)?;
    require(
        version == 1 && tail_cells == ncell,
        "anchor version/cell count",
    )?;
    position = anchor + 24;
    let (mut active, mut paused, mut rounded_zero) = ([0_u64; 2], [0_u64; 2], [0_u64; 2]);
    for cache in &caches {
        let flags = next_u64(data, &mut position)?;
        require(flags & !3 == 0, "unknown anchor flags")?;
        for which in 0..2 {
            if flags & (1 << which) == 0 {
                require(cache[which] == 0., "inactive epoch with cached debt")?;
                continue;
            }
            let start = f64_at(data, position)?;
            let debt = f64_at(data, position + 8)?;
            let rate = f64_at(data, position + 16)?;
            let deadline = f64_at(data, position + 24)?;
            skip_bytes(&mut position, 32, data.len())?;
            require(
                [start, debt, rate, deadline].iter().all(|x| x.is_finite())
                    && start >= 0.
                    && start <= stamp
                    && debt > 0.
                    && debt < 1. + 1e-9
                    && rate >= 0.,
                "anchor epoch domain",
            )?;
            let expected_deadline = if rate == 0. {
                start
            } else {
                start + debt / rate
            };
            require(
                same_float(deadline, expected_deadline) && (rate == 0. || deadline > stamp),
                "anchor represented deadline bits",
            )?;
            let remainder = if rate == 0. {
                debt
            } else {
                debt - rate * (stamp - start)
            };
            let expected_cache = if remainder > 0. { remainder } else { 0. };
            require(
                same_float(cache[which], expected_cache),
                "anchor cached debt bits",
            )?;
            active[which] += 1;
            paused[which] += u64::from(rate == 0.);
            rounded_zero[which] += u64::from(cache[which] == 0.);
        }
    }
    require(position == data.len(), "anchor checkpoint trailing bytes")?;
    require(
        &data[..8] == b"QIMSTAT5"
            && bytes_hex(&data[8..40]) == string(&c["live_checkpoint_binding_sha256"])?
            && same_float(dt, num(&c["step_s"])?)
            && same_float(tail_dt, num(&c["step_s"])?)
            && law == 3
            && admission == 0
            && modes == 495
            && same_float(wave, 5.)
            && same_float(scale, 1.)
            && same_float(stamp, num(&c["checkpoint_time_s"])?)
            && counts[2] <= counts[1]
            && counts[3] == counts[0].checked_mul(2).ok_or("clock count overflow")?,
        "checkpoint header/live binding/clock counters",
    )?;
    Ok(
        json!({"passed":true,"sha256":sha(data),"bytes":data.len(),"time_s":stamp,"step_s":dt,
        "modes":modes,"road_cells":ncell,"clock_counters":counts,
        "anchor_tail":{"offset":anchor,"version":version,"sha256":sha(&data[anchor..]),
            "active_road":active[0],"active_source":active[1],
            "paused_road":paused[0],"paused_source":paused[1],
            "active_zero_cache_road":rounded_zero[0],"active_zero_cache_source":rounded_zero[1]},
        "decoding_scope":"header, framed road caches/queues, clock counters, every anchor epoch, exact EOF; intervening engine/MM bytes remain opaque and are bound by whole-state SHA",
        "no_reanchoring":true}),
    )
}
fn list_strings(v: &Value) -> R<Vec<String>> {
    array(v, "string list")?
        .iter()
        .map(|x| Ok(string(x)?.to_owned()))
        .collect()
}
fn fields(value: &Value, keys: &[String]) -> R<Value> {
    let mut out = serde_json::Map::new();
    for key in keys {
        out.insert(
            key.clone(),
            value
                .get(key)
                .ok_or("missing exact scientific field")?
                .clone(),
        );
    }
    Ok(Value::Object(out))
}
fn keys(value: &Value) -> R<BTreeSet<String>> {
    Ok(value
        .as_object()
        .ok_or("report object")?
        .keys()
        .cloned()
        .collect())
}
fn schema_check(full: &Value, save: &Value, resume: &Value, c: &Value) -> R<Value> {
    let mut common = BTreeSet::new();
    for field in [
        "common_q_report_keys_exact",
        "common_wrapper_keys",
        "special_compare_keys",
    ] {
        common.extend(list_strings(&c[field])?);
    }
    let mut full_required = common.clone();
    full_required.extend(list_strings(&c["full_only_required_keys"])?);
    let mut full_allowed = full_required.clone();
    full_allowed.extend(list_strings(&c["full_only_optional_keys"])?);
    let mut resume_required = common;
    resume_required.extend(list_strings(&c["restart_only_keys"])?);
    let save_required = [
        "time_s",
        "state_bytes",
        "sha256",
        "simulation_s",
        "run_spec",
        "model_identity",
        "state_census",
        "schema",
        "mode",
        "manifest_sha256",
        "executable_sha256",
        "peak_rss_bytes",
        "wall_s",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<BTreeSet<_>>();
    let fk = keys(full)?;
    let sk = keys(save)?;
    let rk = keys(resume)?;
    let result = json!({"full_missing":full_required.difference(&fk).collect::<Vec<_>>(),
        "full_unexpected":fk.difference(&full_allowed).collect::<Vec<_>>(),
        "resume_missing":resume_required.difference(&rk).collect::<Vec<_>>(),
        "resume_unexpected":rk.difference(&resume_required).collect::<Vec<_>>(),
        "save_missing":save_required.difference(&sk).collect::<Vec<_>>(),
        "save_unexpected":sk.difference(&save_required).collect::<Vec<_>>()});
    require(
        result
            .as_object()
            .ok_or("schema result")?
            .values()
            .all(|v| v.as_array().is_some_and(|x| x.is_empty())),
        "source-derived restart API schema",
    )?;
    Ok(result)
}
fn inactive_route(day: &Value, c: &Value) -> R<(Value, Value)> {
    let mut route = day["route_choice"].clone();
    require(
        route["active"] == false
            && route["spec"] == "fixed (observation only)"
            && c["observer_exclusion_conditions"]["active"] == false
            && c["observer_exclusion_conditions"]["spec"] == "fixed (observation only)",
        "inactive route exclusion invalid for active or different routing",
    )?;
    let fixed = json!([
        ["counters", "cost_refreshes"],
        ["counters", "fifo_snapshot_violations"],
        ["fifo_snapshot_violations"],
        ["max_fifo_snapshot_excess_s"]
    ]);
    require(
        c["observer_excluded_paths"] == fixed,
        "inactive observer exclusion contract",
    )?;
    let mut removed = serde_json::Map::new();
    for row in array(&fixed, "observer paths")? {
        let names = list_strings(row)?;
        let refs = names.iter().map(String::as_str).collect::<Vec<_>>();
        removed.insert(names.join("/"), remove_path(&mut route, &refs)?);
    }
    Ok((route, Value::Object(removed)))
}
fn restart_and_baseline(raw: &Path, c: &Value, inv: &mut Inventory) -> R<Value> {
    let pilot = raw.join("pilot_v6");
    let checkpoint = raw.join("checkpoint_v6");
    let matrix = raw.join("campaign_v6/dt5/pareto_16");
    let full = inv.load(&pilot.join("day.json"))?;
    let save = inv.load(&checkpoint.join("save.json"))?;
    let resume = inv.load(&checkpoint.join("resume.json"))?;
    for (mode, day) in [("full", &full), ("save", &save), ("resume", &resume)] {
        report_binding(day, c, mode)?;
    }
    let state_path = checkpoint.join("state.bin");
    inv.record(&state_path)?;
    let bytes = fs::read(&state_path)?;
    let header = decode_checkpoint(&bytes, c)?;
    inv.record(&state_path)?;
    let f28 = snapshot(&full, 28800)?;
    let f86 = snapshot(&full, 86400)?;
    let r86 = snapshot(&resume, 86400)?;
    require(
        header["sha256"] == save["sha256"]
            && header["bytes"] == save["state_bytes"]
            && f28["sha256"] == header["sha256"]
            && f28["state_bytes"] == header["bytes"]
            && resume["resumed_state_sha256"] == header["sha256"]
            && num(&resume["resumed_from_s"])? == 28800.
            && num(&save["state_census"]["t"])? == 28800.
            && compare(&f86, &r86)["passed"] == true,
        "saved/resumed canonical state identity",
    )?;
    let common = list_strings(&c["common_q_report_keys_exact"])?;
    let scientific = compare(&fields(&full, &common)?, &fields(&resume, &common)?);
    let (rf, ef) = inactive_route(&full, c)?;
    let (rr, er) = inactive_route(&resume, c)?;
    let route = compare(&rf, &rr);
    let schema = schema_check(&full, &save, &resume, c)?;
    let resources = json!([
        standalone_resources(&pilot, "run", &full, false, inv)?,
        standalone_resources(&checkpoint, "save", &save, false, inv)?,
        standalone_resources(&checkpoint, "resume", &resume, false, inv)?
    ]);
    let replay = inv.load(&matrix.join("day/day.json"))?;
    report_binding(&replay, c, "full")?;
    inv.expected(
        &matrix.join("balanced/manifest.json"),
        string(&c["manifest_sha256"])?,
    )?;
    inv.expected(&matrix.join("balanced/mm.json"), string(&c["mm_sha256"])?)?;
    let (science_full, timers_full) = full_science(&full)?;
    let (science_replay, timers_replay) = full_science(&replay)?;
    let full_comparison = compare(&science_full, &science_replay);
    let a = inv.load(&pilot.join("access_0.json"))?;
    let b = inv.load(&matrix.join("day/access_0.json"))?;
    let access = compare(&a, &b);
    let digest = compare(&full_snapshots(&full)?, &full_snapshots(&replay)?);
    let passed = scientific["passed"] == true
        && route["passed"] == true
        && full_comparison["passed"] == true
        && access["passed"] == true
        && digest["passed"] == true;
    Ok(
        json!({"passed":passed,"checkpoint":header,"save_and_resume_canonical_identity":true,
        "common_scientific_comparison":scientific,"inactive_route_comparison":route,
        "excluded_inactive_observers":{"full":ef,"resume":er},"source_api_schema":schema,
        "resources":resources,"baseline_replay":{"passed":full_comparison["passed"]==true
            &&access["passed"]==true&&digest["passed"]==true,
            "science":full_comparison,"accessibility":access,"snapshots":digest,
            "excluded_timing":{"pilot":timers_full,"replay":timers_replay}},
        "old_oracle_pass_fields_consumed":false}),
    )
}
fn selected_replays(raw: &Path, c: &Value, selected: usize, inv: &mut Inventory) -> R<Value> {
    require(
        integer_json(&c["selected_policy_index"])? == selected as u64
            && c["selected_policy"] == gridrank::NAMES[selected]
            && integer_json(&c["fresh_replay_count"])? == 2
            && c["emitted_snapshot_times_s"] == json!([28800, 86400])
            && c["snapshots_s"] == json!([0, 28800, 86400])
            && c["frozen_before_new_replay_directories_exist"] == true
            && c["output_directories_present_at_freeze"] == json!([false, false])
            && num(&c["step_s"])? == 1.25
            && num(&c["final_time_s"])? == 86400.,
        "selected finest replay coverage/selection",
    )?;
    let reference = raw
        .join("campaign_v6/dt1.25")
        .join(gridrank::NAMES[selected]);
    require(
        c["reference_row"] == path(&reference)?,
        "selected reference path",
    )?;
    let original = inv.load(&reference.join("day/day.json"))?;
    let original_access = inv.load(&reference.join("day/access_0.json"))?;
    report_binding(&original, c, "full")?;
    let (original_science, original_timers) = full_science(&original)?;
    let snapshots = full_snapshots(&original)?;
    let mut results = Vec::new();
    for i in 1..=2 {
        let directory = raw.join(format!("replay_selected_finest_v6_{i}"));
        require(
            c["replay_directories"][i - 1] == path(&directory)?,
            "two frozen replay paths",
        )?;
        let day = inv.load(&directory.join("day.json"))?;
        let access = inv.load(&directory.join("access_0.json"))?;
        report_binding(&day, c, "full")?;
        let (science, timers) = full_science(&day)?;
        let sc = compare(&original_science, &science);
        let ac = compare(&original_access, &access);
        let dc = compare(&snapshots, &full_snapshots(&day)?);
        let resources = standalone_resources(&directory, "run", &day, true, inv)?;
        results.push(json!({"replay":i,"directory":directory,
            "passed":sc["passed"]==true&&ac["passed"]==true&&dc["passed"]==true,
            "scientific_comparison":sc,"accessibility_comparison":ac,
            "canonical_snapshot_comparison":dc,"resources":resources,
            "excluded_execution_values":timers}));
    }
    Ok(
        json!({"passed":results.iter().all(|v|v["passed"]==true),"fresh_replay_count":2,
        "selected_policy":gridrank::NAMES[selected],"reference_snapshots":snapshots,
        "reference_excluded_execution_values":original_timers,"fresh_replays":results}),
    )
}

fn committed_bytes(relative: &str) -> R<Vec<u8>> {
    let output = Command::new("git")
        .args([
            "-C",
            HISTORY_REPO,
            "show",
            &format!("{HISTORY_COMMIT}:{relative}"),
        ])
        .output()?;
    require(
        output.status.success(),
        "historical committed source unavailable",
    )?;
    Ok(output.stdout)
}
fn committed_file(relative: &str, path: &Path, inv: &mut Inventory) -> R<()> {
    inv.expected(path, &sha(&committed_bytes(relative)?))
}
fn source_provenance(raw: &Path, c: &Value, inv: &mut Inventory) -> R<Value> {
    require(
        c["source_commit"] == HISTORY_COMMIT && c["engine_sha256"] == ENGINE_SHA,
        "historical source/binary contract",
    )?;
    let commit = inv.text(&raw.join("bin_v6/source.commit"))?;
    require(
        commit.trim() == HISTORY_COMMIT,
        "binary source commit receipt",
    )?;
    inv.expected(&raw.join("bin_v6/metroflow-qim-run"), ENGINE_SHA)?;
    let mut files = Vec::new();
    for row in array(&c["source_files"], "committed source files")? {
        let rel = string(&row["path"])?;
        let actual = sha(&committed_bytes(rel)?);
        require(
            actual == string(&row["sha256"])?,
            "historical committed source bytes",
        )?;
        files.push(json!({"commit":HISTORY_COMMIT,"path":rel,"sha256":actual}));
    }
    Ok(
        json!({"source_commit":HISTORY_COMMIT,"engine_sha256":ENGINE_SHA,
        "source_files":files,"meaning":"verified source assertion and actual binary bytes; not a reproducible-build proof"}),
    )
}
fn local_evidence(raw: &Path, inv: &mut Inventory) -> R<Value> {
    let repo = Path::new(HISTORY_REPO);
    let artifact = repo.join("artifacts/qim_q04_nodewait_20261204");
    for name in [
        "R01.md",
        "R05.md",
        "R09.md",
        "R10.md",
        "repair5_persistent_epochs.md",
    ] {
        let rel = format!("docs/qim/q04_nodewait/{name}");
        committed_file(&rel, &repo.join(&rel), inv)?;
    }
    for name in ["theory_checks.json", "C01_red.json"] {
        let rel = format!("artifacts/qim_q04_nodewait_20261204/{name}");
        committed_file(&rel, &artifact.join(name), inv)?;
    }
    let theory = inv.load(&artifact.join("theory_checks.json"))?;
    require(
        theory["status"] == "PASS_FINITE_EXACT_ORACLE"
            && icount(&theory["fluid_partition_cases"])? == 3750
            && icount(&theory["waiting_partition_cases"])? == 2295
            && icount(&theory["fixed_path_stability_cases"])? == 729,
        "preserved finite theory census",
    )?;
    let red = inv.load(&artifact.join("C01_red.json"))?;
    require(
        red["status"] == "EXPECTED_BEHAVIORAL_RED"
            && red["exit"] == 101
            && red["failed"] == 2
            && red["passed"] == 0,
        "preserved behavioral RED record",
    )?;
    let redlog = inv.text(&raw.join("C01_red.log"))?;
    require(
        inv.text(&raw.join("C01_red.exit"))?.trim() == "101"
            && redlog.contains("test result: FAILED. 0 passed; 2 failed;")
            && redlog.contains("panicked at"),
        "actual initial behavioral RED log",
    )?;
    let local_path = raw.join("repair5_verification.json");
    committed_file(
        "artifacts/qim_q04_nodewait_20261204/repair5/repair5_verification.json",
        &local_path,
        inv,
    )?;
    let local = inv.load(&local_path)?;
    require(
        local["classification"] == "IMPLEMENTATION_VERIFIED_LOCAL"
            && local["repair_round"] == 5
            && local["maximum_repair_rounds"] == 5,
        "fifth repair local evidence",
    )?;
    for (rel, want) in local["source_sha256"]
        .as_object()
        .ok_or("local implementation source map")?
    {
        let actual = sha(&committed_bytes(rel)?);
        require(
            actual == string(want)?,
            "local repair source commit mismatch",
        )?;
        inv.expected(&repo.join(rel), &actual)?;
    }
    let mut tests = Vec::new();
    for (name, expected) in [
        ("road", 16),
        ("anchors", 3),
        ("events", 7),
        ("campaign", 47),
    ] {
        let logpath = raw.join(format!("repair5_v2_{name}.log"));
        inv.expected(&logpath, string(&local["tests"][name]["log_sha256"])?)?;
        let text = inv.text(&logpath)?;
        let summary = format!("test result: ok. {expected} passed; 0 failed; 0 ignored;");
        require(
            text.matches(&summary).count() == 1
                && inv
                    .text(&raw.join(format!("repair5_v2_{name}.exit")))?
                    .trim()
                    == "0"
                && local["tests"][name]["passed"] == expected
                && local["tests"][name]["failed"] == 0
                && local["tests"][name]["exit_code"] == 0,
            "actual local native test result",
        )?;
        tests.push(json!({"name":name,"passed":expected,"exit":0}));
    }
    inv.expected(
        &raw.join("repair5_v2_build.log"),
        string(&local["release_build"]["log_sha256"])?,
    )?;
    require(
        inv.text(&raw.join("repair5_v2_build.exit"))?.trim() == "0"
            && local["release_build"]["exit_code"] == 0,
        "actual historical release build",
    )?;
    inv.expected(
        &raw.join("partition_native_probe.log"),
        string(&local["native_physical_red"]["log_sha256"])?,
    )?;
    let physical = inv.text(&raw.join("partition_native_probe.log"))?;
    require(
        local["native_physical_red"]["classification"]
            == "ASSERTION_FAILURE_PHYSICAL_COUNTEREXAMPLE"
            && local["native_physical_red"]["exit_code"] == 101
            && inv.text(&raw.join("partition_native_probe.exit"))?.trim() == "101"
            && physical.contains("test result: FAILED. 0 passed; 1 failed;")
            && physical.contains("panicked at"),
        "actual fifth physical counterexample",
    )?;
    Ok(
        json!({"passed":true,"conditional_proof_sources_pinned":true,
        "preserved_exact_theory_assertions":6774,"preserved_initial_behavioral_red":true,
        "preserved_fifth_physical_red":true,"latest_targeted_native_tests":tests,
        "release_exit":0,"recorded_local_review":local["independent_review"],
        "old_oracles_or_tests_rerun":false}),
    )
}
fn city_contract(c: &Value, lock: &Value, raw: &Path) -> R<()> {
    require(
        c["schema"] == "q04_nodewait_contract_v1"
            && c["policies"] == json!(gridrank::NAMES)
            && c["steps_s"] == json!([5., 2.5, 1.25])
            && c["horizon_s"] == 86400
            && c["planned_new_full_days"] == 18
            && c["maximum_concurrent_children"] == 2
            && c["engine_threads"] == 1
            && c["child_wall_cap_s"] == 7200
            && c["child_address_and_rss_cap_bytes"] == CAP
            && c["gain_absolute_tolerance_vehicle_s"] == 3600
            && c["gain_relative_tolerance"] == 0.05
            && c["minimum_qualified_improvement_vehicle_s"] == 3600
            && c["curve_fraction_tolerance"] == 0.02
            && c["candidate_clock"] == "anchors"
            && c["candidate_launch_spec"] == gridrank::CandidateSpec::ANCHOR_SHORT
            && c["required_model_identity_token"] == "+source-causal-v1"
            && c["required_model_identity_tokens"]
                == json!(["+source-causal-v1", "+clock-events-v1", "+clock-anchors-v1"])
            && c["source_checkpoint"] == CHECKPOINT
            && c["source_lock"] == *lock
            && c["new_bin_dir"] == path(&raw.join("bin_v6"))?
            && c["old_binaries"][ENGINE] == OLD_ENGINE_SHA
            && c["new_binaries"][ENGINE] == ENGINE_SHA
            && c["objective"] == "sum(class ledger[2] + ledger[3]) vehicle-s; hold[4] separate"
            && c["feasibility"] == "F <= F0 and F*N0 <= F0*N by exact integer counts"
            && c["mean_tolerance"] == "max(1 second, 0.02*finer mean)",
        "unchanged original city contract",
    )?;
    for (name, hash) in c["old_binaries"].as_object().ok_or("old binary map")? {
        require(hash == &lock["bins"][name], "old binary contract")?;
        if name != ENGINE {
            require(hash == &c["new_binaries"][name], "unchanged native helper")?;
        }
    }
    require(
        c["old_binaries"].as_object().ok_or("old bins")?.len() == 3
            && c["new_binaries"].as_object().ok_or("new bins")?.len() == 3,
        "exact native binary census",
    )?;
    Ok(())
}
fn archive_preflight(raw: &Path, c: &Value, inv: &mut Inventory) -> R<()> {
    for row in array(&c["pinned_files"], "selected replay pinned files")? {
        inv.expected(Path::new(string(&row["path"])?), string(&row["sha256"])?)?;
    }
    inv.expected(
        &raw.join("bin_v6/source.commit"),
        "76604696468a6ca3c50517e8e9ee456b1fe0f96f613ab5f471047ba8b02ec227",
    )?;
    require(
        c["full_replay_execution_exclusions"] == exclusion_contract()
            && c["resource_caps"]
                == json!({"address_bytes":8589934592_u64,"engine_threads":1,
            "rss_bytes":8589934592_u64,"wall_s":7200}),
        "frozen replay exclusions/resources",
    )?;
    Ok(())
}

/// CONTRACT is current frozen full-Q04 contract; RAW is old nodewait raw root.
/// OUT is a fresh directory outside historical RAW. Only OUT/ENTRY_GATE.json is written.
pub(super) fn run(contract_path: &Path, raw_root: &Path, out: &Path) -> R<Value> {
    let started = Instant::now();
    let raw = raw_root.canonicalize()?;
    require(
        raw == Path::new("/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204"),
        "historical raw root differs from preexecution contracts",
    )?;
    require(
        !out.exists()
            && !out.starts_with(&raw)
            && !out.starts_with(Path::new(HISTORY_REPO))
            && !out.starts_with(Path::new(CHECKPOINT)),
        "fresh external closure output required",
    )?;
    let mut inv = Inventory::default();
    inv.expected(contract_path, FULL_CONTRACT_SHA)?;
    let full_contract = inv.load(contract_path)?;
    require(
        full_contract["schema"] == "metroflow-full-q04-completion-contract-v1",
        "frozen full-Q04 contract schema",
    )?;
    let city_path = raw.join("campaign_v6/contract.json");
    inv.expected(&city_path, CITY_CONTRACT_SHA)?;
    let city = inv.load(&city_path)?;
    let old_runner = Runner::new(Path::new(string(&city["old_bin_dir"])?))?;
    let new_runner = Runner::new(&raw.join("bin_v6"))?;
    let (lock, _) = gridrank::locked_coarse(Path::new(CHECKPOINT), &old_runner)?;
    city_contract(&city, &lock, &raw)?;
    for (rel, h) in lock["files"].as_object().ok_or("checkpoint source files")? {
        inv.expected(&Path::new(CHECKPOINT).join(rel), string(h)?)?;
    }
    for (dir, map) in [
        (
            Path::new(string(&city["old_bin_dir"])?).to_owned(),
            &lock["bins"],
        ),
        (raw.join("bin_v6"), &city["new_binaries"]),
    ] {
        for (name, h) in map.as_object().ok_or("historical binaries")? {
            inv.expected(&dir.join(name), string(h)?)?;
        }
    }
    let restart_path = raw.join("restart_replay_v6_precontract.json");
    inv.expected(&restart_path, RESTART_CONTRACT_SHA)?;
    let restart_c = inv.load(&restart_path)?;
    let replay_path = raw.join("replay_selected_finest_v6_precontract.json");
    inv.expected(&replay_path, REPLAY_CONTRACT_SHA)?;
    let replay_c = inv.load(&replay_path)?;
    archive_preflight(&raw, &replay_c, &mut inv)?;
    require(
        restart_c["full_replay_execution_exclusions"] == exclusion_contract()
            && restart_c["resource_caps"] == replay_c["resource_caps"]
            && restart_c["source_files"] == replay_c["source_files"],
        "consistent frozen restart/replay source contracts",
    )?;
    for (name, h) in restart_c["execution_script_sha256"]
        .as_object()
        .ok_or("checkpoint execution scripts")?
    {
        inv.expected(&raw.join(name), string(h)?)?;
    }
    for (name, h) in [
        (
            "city_oracle_anchors.py",
            "27fc5936a94fa4b775252b1ee1417c051e7a9114553952ab170b46c596b45055",
        ),
        (
            "restart_replay_v6_oracle.py",
            "e123504bd5f98ae5659a3c28aa9e46140811c570126047f7667b68b36d26ea59",
        ),
    ] {
        inv.expected(&raw.join(name), h)?;
    }
    let provenance = source_provenance(&raw, &restart_c, &mut inv)?;
    let local = local_evidence(&raw, &mut inv)?;
    let native = inv.load(&raw.join("campaign_v6/campaign.json"))?;
    require(
        native["completed_new_full_days"] == 18
            && native["admitted_new_full_days"] == 18
            && native["contract_sha256"] == CITY_CONTRACT_SHA
            && array(&native["levels"], "native three levels")?.len() == 3,
        "historical complete campaign provenance",
    )?;
    let mut rows = vec![Vec::new(), Vec::new(), Vec::new()];
    let mut ys = vec![Vec::new(), Vec::new(), Vec::new()];
    let mut refinements = Vec::new();
    for (i, name) in gridrank::NAMES.iter().enumerate() {
        let source_dir = Path::new(CHECKPOINT).join(name);
        let old = Source::read(&source_dir, &old_runner, "valley_weekday_s7")?;
        let candidate = gridrank::CandidateSpec::from_source(
            string(&old.day["run_spec"])?,
            Some(gridrank::CandidateSpec::ANCHOR_SHORT),
        )?;
        require(
            city["candidate_canonical_without_mm"] == candidate.canonical(),
            "exact candidate canonical law",
        )?;
        let mut days = Vec::new();
        let mut pair_rows = Vec::new();
        for (l, (label, step)) in gridrank::LEVELS.iter().enumerate() {
            let dir = raw.join("campaign_v6").join(label).join(name);
            for file in [
                "balanced/manifest.json",
                "balanced/mm.json",
                "day/day.json",
                "day/access_0.json",
                "day/run.execution.json",
            ] {
                inv.record(&dir.join(file))?;
            }
            let (mut row, day) =
                gridrank::load_candidate_grid(&dir, &new_runner, *step, &old, &candidate)?;
            let mm = inv.load(&dir.join("balanced/mm.json"))?;
            strict_model(&day, &old, &mm)?;
            supplemental(&day)?;
            let diagnostic = late_events(&day)?;
            let resources =
                matrix_resources(&dir, &day, &row["execution"], candidate.launch(), &mut inv)?;
            let prior = &native["levels"][l][i];
            require(
                prior["policy"] == *name && prior["step_s"] == *step && prior["source"] == old.hash,
                "native row identity/order",
            )?;
            for key in [
                "manifest_sha256",
                "mm_sha256",
                "day_sha256",
                "access_sha256",
                "requested",
                "completed",
                "failures",
                "offered",
                "execution",
            ] {
                require(
                    row[key] == prior[key],
                    &format!("raw/native row binding {key}"),
                )?;
            }
            let y = waiting_objective(&day)?;
            row["policy"] = json!(name);
            row["source"] = old.hash.clone();
            row["wait_exact"] = y.to_json();
            row["original_late_audit_check"] = diagnostic;
            row["original_resource_check"] = resources;
            ys[l].push(y);
            rows[l].push(row);
            days.push(day);
        }
        for (lo, hi) in [(0, 1), (1, 2)] {
            let demand = icount(&rows[hi][i]["offered"])?;
            let mut pair = exact_refinement(&days[lo], &days[hi], demand, 24)?;
            pair["levels"] = json!([lo, hi]);
            pair_rows.push(pair);
        }
        refinements.push(json!({"policy":name,"pairs":pair_rows}));
        old.unchanged()?;
    }
    let analysis = numeric_summary(&rows, &ys)?;
    let refinement_pass = refinements.iter().all(|r| {
        r["pairs"]
            .as_array()
            .is_some_and(|p| p.len() == 2 && p.iter().all(|x| x["passed"] == true))
    });
    let frozen_selected = usize::try_from(icount(&replay_c["selected_policy_index"])?)?;
    require(frozen_selected < 6, "selected replay policy index")?;
    let selected_match = analysis["fine_selected_index"] == json!(frozen_selected);
    let restart = restart_and_baseline(&raw, &restart_c, &mut inv)?;
    let replays = selected_replays(&raw, &replay_c, frozen_selected, &mut inv)?;
    let controls = numeric_controls()?;
    let selected_dir = Path::new(CHECKPOINT).join(gridrank::NAMES[frozen_selected]);
    let mut selected_source = serde_json::Map::new();
    selected_source.insert("checkpoint_dir".into(), json!(selected_dir));
    selected_source.insert("policy".into(), json!(gridrank::NAMES[frozen_selected]));
    for (key, rel) in [
        ("manifest_sha256", "balanced/manifest.json"),
        ("mm_sha256", "balanced/mm.json"),
        ("day_sha256", "day/day.json"),
        ("access_sha256", "day/access_0.json"),
        ("state_sha256", "state.json"),
        ("economic_sha256", "economic.json"),
        ("allocation_sha256", "allocation.json"),
        ("receipt_sha256", "receipt.json"),
        ("snapshot_sha256", "snapshot.json"),
    ] {
        selected_source.insert(key.into(), json!(inv.record(&selected_dir.join(rel))?));
    }
    gridrank::verify_locked_files(Path::new(CHECKPOINT), &lock)?;
    inv.verify()?;
    let gates = json!({"local_correction_evidence":local["passed"],
        "all_18_days_admitted":rows.iter().flatten().all(|r|r["passed"]==true),
        "all_12_original_mean_curve_pairs":refinement_pass,
        "all_5_gain_magnitudes":analysis["all_5_gain_magnitudes"],
        "same_qualified_fine_winner":analysis["same_qualified_fine_winner"]==true&&selected_match,
        "source_correct_28800_restart_to_86400":restart["passed"],
        "baseline_same_grid_replay":restart["baseline_replay"]["passed"],
        "selected_finest_two_fresh_replays":replays["passed"]==true&&selected_match,
        "numeric_predicate_controls":controls["passed"],"source_preserved":true});
    let passed = gates
        .as_object()
        .ok_or("entry gates")?
        .values()
        .all(|x| x == true);
    let evaluator = std::env::current_exe()?;
    let report = json!({"schema":"metroflow-nodewait-native-prerequisite-v1",
        "status":if passed{"VERIFIED_SCOPED_NATIVE_PREREQUISITE"}else{"BLOCKED"},
        "complete_prerequisite_pass":passed,"selected_policy":analysis["fine_selected_policy"],
        "selected_index":analysis["fine_selected_index"],"selected_source":selected_source,
        "gates":gates,"local_evidence":local,"analysis":analysis,
        "levels":rows,"full_day_refinements":refinements,"restart_and_baseline_replay":restart,
        "selected_finest_replays":replays,"numeric_predicate_controls":controls,
        "historical_provenance":provenance,"consumed_files":inv.report(),
        "native_evaluator_sha256":file_sha(&evaluator)?,
        "compiled_module_sha256":sha(include_bytes!("full_entry.rs")),
        "frozen_full_q04_contract_sha256":FULL_CONTRACT_SHA,
        "evaluator_wall_s":started.elapsed().as_secs_f64(),
        "old_oracle_pass_fields_used_as_authority":false,"python_scientific_runtime":false,
        "new_physical_runs":0,"full_q04_completion":false,
        "scope":"original fixed106000 epoch15 six-policy nodewait prerequisite only; full Q04 and parent independent coding audit remain separate",
        "historical_raw_mutated":false});
    fs::create_dir(out)?;
    write(&out.join("ENTRY_GATE.json"), &report)?;
    Ok(report)
}

fn refinement_fixture(mean: f64, sinks: f64) -> Value {
    let mut means = serde_json::Map::new();
    for key in MEANS {
        means.insert(key.into(), json!({"count":1,"mean":mean}));
    }
    json!({"car_travel_time_s":means,"hourly":(0..24).map(|i|
        json!({"hour":i,"sinks":if i==0{sinks}else{0.},"wall_s":0.})).collect::<Vec<_>>()})
}
fn wait_fixture(a: f64, b: f64) -> Value {
    json!({"road_ledger_by_class":[[1,1,a,b,0.],[0,0,0.,0.,0.],[0,0,0.,0.,0.]]})
}
fn next_float(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}
fn numeric_controls() -> R<Value> {
    let mut checks = Vec::new();
    let mut record = |name: &str, accepted: bool, expected: bool| {
        checks.push(
            json!({"name":name,"accepted":accepted,"expected_accept":expected,
            "passed":accepted==expected,"numeric_predicate_reached":true,"hash_guard_used":false}),
        );
    };
    let b = refinement_fixture(50., 0.);
    let a = refinement_fixture(51., 0.);
    record(
        "one_second_mean_exact_boundary",
        exact_refinement(&a, &b, 1000, 24)?["passed"] == true,
        true,
    );
    let a = refinement_fixture(next_float(51.), 0.);
    record(
        "one_second_mean_one_ulp_outside",
        exact_refinement(&a, &b, 1000, 24)?["passed"] == true,
        false,
    );
    let b = refinement_fixture(100., 0.);
    record(
        "relative_mean_exact_boundary",
        exact_refinement(&refinement_fixture(102., 0.), &b, 1000, 24)?["passed"] == true,
        true,
    );
    record(
        "relative_mean_one_ulp_outside",
        exact_refinement(&refinement_fixture(next_float(102.), 0.), &b, 1000, 24)?["passed"]
            == true,
        false,
    );
    let b = refinement_fixture(100., 0.);
    record(
        "curve_exact_boundary",
        exact_refinement(&refinement_fixture(100., 20.), &b, 1000, 24)?["passed"] == true,
        true,
    );
    record(
        "curve_one_ulp_outside",
        exact_refinement(&refinement_fixture(100., next_float(20.)), &b, 1000, 24)?["passed"]
            == true,
        false,
    );
    let g2 = Dyadic::from_u64(68400);
    let g3 = Dyadic::from_u64(72000);
    record(
        "absolute_gain_exact_boundary",
        gain_test(&g2, &g3)["magnitude_consistent"] == true,
        true,
    );
    record(
        "absolute_gain_one_ulp_outside",
        gain_test(&g2, &Dyadic::from_f64(next_float(72000.))?)["magnitude_consistent"] == true,
        false,
    );
    record(
        "relative_gain_exact_boundary",
        gain_test(&Dyadic::from_u64(95000), &Dyadic::from_u64(100000))["magnitude_consistent"]
            == true,
        true,
    );
    record(
        "relative_gain_one_ulp_outside",
        gain_test(
            &Dyadic::from_u64(95000),
            &Dyadic::from_f64(next_float(100000.))?,
        )["magnitude_consistent"]
            == true,
        false,
    );
    let row = json!({"requested":100,"failures":0});
    record(
        "qualified_improvement_exact_boundary",
        qualification(&row, &row, &Dyadic::from_u64(3600), &Dyadic::zero())?["passed"] == true,
        true,
    );
    let y0 = waiting_objective(&wait_fixture(9007199254740992., 3600.))?;
    let y = waiting_objective(&wait_fixture(9007199254740992., 1.))?;
    record(
        "six_leaf_exact_sum_rejects_rounded_false_gain",
        qualification(&row, &row, &y0, &y)?["passed"] == true,
        false,
    );
    let base = json!({"requested":COUNT_MAX,"failures":COUNT_MAX-2});
    let candidate = json!({"requested":COUNT_MAX-1,"failures":COUNT_MAX-2});
    record(
        "integer_cross_product_near_unit_ratio",
        qualification(&base, &candidate, &Dyadic::from_u64(10000), &Dyadic::zero())?["passed"]
            == true,
        false,
    );
    let levels = vec![vec![row.clone(); 6]; 3];
    let yy = [10000, 7000, 6000, 6000, 9000, 10000]
        .into_iter()
        .map(Dyadic::from_u64)
        .collect::<Vec<_>>();
    let mut ys = vec![yy.clone(), yy.clone(), yy];
    let summary = numeric_summary(&levels, &ys)?;
    record(
        "qualified_exact_tie_fixed_policy_order",
        summary["grid_best_indices"] == json!([2, 2, 2]),
        true,
    );
    ys[2][2] = Dyadic::from_u64(6500);
    record(
        "fine_winner_disagreement",
        numeric_summary(&levels, &ys)?["same_qualified_fine_winner"] == true,
        false,
    );
    let mut both_empty = b.clone();
    for key in [MEANS[1], MEANS[2]] {
        both_empty["car_travel_time_s"][key] = json!({"count":0,"mean":null});
    }
    record(
        "optional_both_empty_means",
        exact_refinement(&both_empty, &both_empty, 1000, 24)?["passed"] == true,
        true,
    );
    record(
        "one_empty_mean",
        exact_refinement(&both_empty, &b, 1000, 24)?["passed"] == true,
        false,
    );
    let mut absent_outward = b.clone();
    absent_outward["car_travel_time_s"][MEANS[0]] = json!({"count":0,"mean":null});
    record(
        "required_outward_both_empty",
        exact_refinement(&absent_outward, &absent_outward, 1000, 24)?["passed"] == true,
        false,
    );
    require(
        checks.iter().all(|v| v["passed"] == true),
        "native exact numeric mutation control failed",
    )?;
    Ok(json!({"passed":true,"count":checks.len(),"checks":checks,
        "scope":"controls invoke the same numeric functions used after actual input admission; no hash-only mutant rejection"}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_numeric_boundary_mutants_reach_real_consumers() {
        let report = numeric_controls().unwrap();
        assert_eq!(report["passed"], true);
        assert_eq!(report["count"], 18);
        assert!(report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["numeric_predicate_reached"] == true && v["hash_guard_used"] == false));
    }
    #[test]
    fn dyadic_covers_subnormal_integer_and_cancellation() {
        let one = Dyadic::from_u64(1);
        assert_eq!(Dyadic::from_f64(1.).unwrap(), one);
        assert_eq!(Dyadic::from_f64(-0.).unwrap(), Dyadic::zero());
        let smallest = Dyadic::from_f64(f64::from_bits(1)).unwrap();
        assert!(smallest.is_positive());
        assert!(smallest < one);
        let huge = Dyadic::from_f64(f64::MAX).unwrap();
        assert_eq!(huge.add(&one).sub(&huge), one);
        assert_eq!(huge.mul_u32(50).sub(&huge.mul_u32(49)), huge);
        assert_eq!(
            one.sub(&Dyadic::from_u64(2)),
            Dyadic::from_f64(-1.).unwrap()
        );
        assert!(Dyadic::from_f64(f64::NAN).is_err());
        assert!(Dyadic::from_f64(f64::INFINITY).is_err());
    }
    #[test]
    fn original_prefix_refinement_has_exact_coverage_and_count_rules() {
        let a = refinement_fixture(100., 0.);
        assert_eq!(exact_refinement(&a, &a, 1000, 8).unwrap()["passed"], true);
        let mut bad = a.clone();
        bad["hourly"][7]["hour"] = json!(6);
        assert!(exact_refinement(&bad, &a, 1000, 8).is_err());
        assert!(exact_refinement(&a, &a, 0, 8).is_err());
        assert!(exact_refinement(&a, &a, 1000, 25).is_err());
        bad = a.clone();
        bad["car_travel_time_s"][MEANS[0]]["count"] = json!(1.5);
        assert!(exact_refinement(&bad, &a, 1000, 8).is_err());
        bad = a.clone();
        bad["car_travel_time_s"][MEANS[0]]["mean"] = Value::Null;
        assert!(exact_refinement(&bad, &a, 1000, 8).is_err());
        assert!(icount(&json!(9007199254740993_u64)).is_err());
        assert!(icount(&json!(true)).is_err());
    }
    fn replay_fixture() -> Value {
        json!({"wall_s":1.,"peak_rss_bytes":1,
            "timing_s":{"original_registry_build":1.,"qim_integerize":1.,
                "simulation":1.,"final_check_encode":1.},
            "hourly":[{"wall_s":1.,"sinks":3.}],
            "science":1.,"state_digests":[{"time_s":28800.,"sha256":"a".repeat(64),"state_bytes":5}],
            "route_choice":{"active":false,"counters":{"cost_refreshes":1}}})
    }
    #[test]
    fn full_replay_excludes_only_frozen_execution_fields_and_compares_float_bits() {
        let a = replay_fixture();
        let mut b = a.clone();
        b["wall_s"] = json!(2.);
        b["peak_rss_bytes"] = json!(2);
        b["hourly"][0]["wall_s"] = json!(2.);
        let (x, _) = full_science(&a).unwrap();
        let (y, _) = full_science(&b).unwrap();
        assert_eq!(compare(&x, &y)["passed"], true);
        for key in ["science", "route_choice", "state_digests"] {
            let mut bad = y.clone();
            match key {
                "science" => bad[key] = json!(next_float(1.)),
                "route_choice" => bad[key]["counters"]["cost_refreshes"] = json!(2),
                _ => bad[key][0]["sha256"] = json!("b".repeat(64)),
            }
            assert_eq!(compare(&x, &bad)["passed"], false);
        }
        assert_eq!(compare(&json!({"x":1}), &json!({"x":1.0}))["passed"], false);
        assert_eq!(
            compare(&json!({"x":0.0}), &json!({"x":-0.0}))["passed"],
            false
        );
        assert_eq!(
            compare(&json!({"x":[1,2]}), &json!({"x":[1]}))["passed"],
            false
        );
        let mut missing = a.clone();
        missing["timing_s"]
            .as_object_mut()
            .unwrap()
            .remove("simulation");
        assert!(full_science(&missing).is_err());
    }
    fn put_u(data: &mut [u8], at: usize, x: u64) {
        data[at..at + 8].copy_from_slice(&x.to_le_bytes());
    }
    fn put_f(data: &mut [u8], at: usize, x: f64) {
        put_u(data, at, x.to_bits());
    }
    fn checkpoint_fixture() -> (Vec<u8>, Value, usize, usize, usize) {
        let mut data = vec![0_u8; 296];
        data[..8].copy_from_slice(b"QIMSTAT5");
        data[8..40].fill(0x11);
        for (at, x) in [(48, 3), (56, 0), (64, 495), (288, 2)] {
            put_u(&mut data, at, x);
        }
        for (at, x) in [(40, 5.), (72, 5.), (80, 1.), (104, 0.25)] {
            put_f(&mut data, at, x);
        }
        let road0 = data.len();
        for (road, source) in [(0.5, 0.), (0., 0.75)] {
            let start = data.len();
            data.resize(start + 168, 0);
            put_f(&mut data, start + 112, road);
            put_f(&mut data, start + 128, source);
        }
        data.extend_from_slice(b"opaque-engine-mm-fields");
        data.extend_from_slice(&5_f64.to_le_bytes());
        for x in [1_u64, 1, 0, 2] {
            data.extend_from_slice(&x.to_le_bytes());
        }
        let anchor = data.len();
        data.extend_from_slice(b"QIMANC01");
        for x in [1_u64, 2, 1] {
            data.extend_from_slice(&x.to_le_bytes());
        }
        let epoch0 = data.len();
        for x in [0_f64, 1., 2., 0.5] {
            data.extend_from_slice(&x.to_le_bytes());
        }
        data.extend_from_slice(&2_u64.to_le_bytes());
        for x in [0.25_f64, 0.75, 0., 0.25] {
            data.extend_from_slice(&x.to_le_bytes());
        }
        let c = json!({"checkpoint_road_cells":2,"live_checkpoint_binding_sha256":"11".repeat(32),
            "step_s":5.,"checkpoint_time_s":0.25});
        (data, c, anchor, epoch0, road0)
    }
    #[test]
    fn checkpoint_decoder_accepts_active_and_paused_epochs_and_rejects_bit_mutations() {
        let (data, c, anchor, epoch, road) = checkpoint_fixture();
        assert_eq!(decode_checkpoint(&data, &c).unwrap()["passed"], true);
        let mut mutations = Vec::new();
        for (at, x) in [
            (64, 239_u64),
            (anchor + 8, 2),
            (anchor + 16, 1),
            (anchor + 24, 4),
            (anchor - 8, 3),
        ] {
            let mut d = data.clone();
            put_u(&mut d, at, x);
            mutations.push(d);
        }
        for (at, x) in [
            (epoch + 24, next_float(0.5)),
            (road + 112, next_float(0.5)),
            (epoch + 16, -2.),
            (epoch, f64::NAN),
            (epoch, 0.5),
            (epoch + 8, 0.),
        ] {
            let mut d = data.clone();
            put_f(&mut d, at, x);
            mutations.push(d);
        }
        let mut trailing = data.clone();
        trailing.push(0);
        mutations.push(trailing);
        mutations.push(data[..data.len() - 1].to_vec());
        let mut duplicate = data.clone();
        duplicate.extend_from_slice(b"QIMANC01");
        mutations.push(duplicate);
        for mutation in mutations {
            assert!(decode_checkpoint(&mutation, &c).is_err());
        }
    }
    #[test]
    fn inactive_restart_exclusion_never_applies_to_active_routing() {
        let c = json!({"observer_exclusion_conditions":{"active":false,"spec":"fixed (observation only)"},
            "observer_excluded_paths":[["counters","cost_refreshes"],["counters","fifo_snapshot_violations"],
                ["fifo_snapshot_violations"],["max_fifo_snapshot_excess_s"]]});
        let mut day = json!({"route_choice":{"active":false,"spec":"fixed (observation only)",
            "counters":{"cost_refreshes":1,"fifo_snapshot_violations":2},
            "fifo_snapshot_violations":2,"max_fifo_snapshot_excess_s":1.,"science":7}});
        assert!(inactive_route(&day, &c).is_ok());
        day["route_choice"]["active"] = json!(true);
        assert!(inactive_route(&day, &c).is_err());
    }
}
