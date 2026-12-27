//! Offline planning tool, not the product acceptance gate. Run at repository root.
use std::{collections::BTreeSet as Set, env, fs, path::Path, process::Command};

type Res<T> = Result<T, String>;
const DAG: &str = include_str!("DAG.tsv");
const NOTES: &str = include_str!("NODES_KO.md");

const ROOT: &str = "results/q17_release";
const IDS:&str="B00 B01 B02 B03 R01 R02 R03 R04 R05 R06 R07 R08 R09 R10 C01 C02 C03 C04 C05 C06 C07 C08 C09 C10 V01 V02 V03 P01 P02 P03";
#[derive(Debug)]
struct Node<'a> {
    id: &'a str,
    deps: Vec<&'a str>,
}
fn need(b: bool, s: impl Into<String>) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn graph<'a>(s: &'a str, notes: &str) -> Res<Vec<Node<'a>>> {
    let mut rows = s.lines();
    need(rows.next() == Some("id\tdeps\ttitle"), "bad header")?;
    let mut result = vec![];
    let mut seen = Set::new();
    for line in rows {
        let f: Vec<_> = line.split('\t').collect();
        need(f.len() == 3 && !f[2].is_empty(), format!("bad row {line}"))?;
        let id = f[0];
        let deps = if f[1] == "-" {
            vec![]
        } else {
            f[1].split(',').collect::<Vec<_>>()
        };
        need(
            (id == "B00") == deps.is_empty()
                && deps.iter().copied().collect::<Set<_>>().len() == deps.len()
                && deps.iter().all(|p| seen.contains(p)),
            format!("unknown, duplicated or non-prior dependency {id}"),
        )?;
        need(seen.insert(id), format!("duplicate id {id}"))?;
        let title = format!("## {id} {}", f[2]);
        need(
            notes.lines().filter(|l| *l == title).count() == 1,
            format!("missing/duplicate title {id}"),
        )?;
        result.push(Node { id, deps });
    }
    need(
        result.iter().map(|n| n.id).eq(IDS.split_whitespace()),
        "unexpected node list",
    )?;
    let parents="- B00 B00 B00 B01 R01,B03 B02 R03 R03,R04 B02 B03,R03 R07 R08,R02,R06 R01,R02,R05,R06,R09 R10 C01 R10 C03 C04 R10 C02,C03,C04,C06 C07 C02,C05,C06,C08 C09 C10 V01 V02 V03 P01 P02";
    need(
        result
            .iter()
            .map(|n| {
                if n.deps.is_empty() {
                    "-".into()
                } else {
                    n.deps.join(",")
                }
            })
            .eq(parents.split_whitespace()),
        "dependency mismatch",
    )?;
    need(
        notes.lines().filter(|s| s.starts_with("## ")).count() == result.len(),
        "extra sections",
    )?;
    for n in &result {
        need(impact(&result, n.id)?.contains("P03"), "unconnected node")?;
        for (prefix, gate) in [("C", "R10"), ("V", "C10"), ("P", "V03")] {
            if n.id.starts_with(prefix) {
                need(
                    impact(&result, gate)?.contains(n.id),
                    format!("{} bypasses {gate}", n.id),
                )?;
            }
        }
    }
    Ok(result)
}
fn impact<'a>(nodes: &[Node<'a>], id: &str) -> Res<Set<&'a str>> {
    let mut out = Set::new();
    for n in nodes {
        if n.id == id || n.deps.iter().any(|d| out.contains(d)) {
            out.insert(n.id);
        }
    }
    need(!out.is_empty(), format!("unknown node {id}"))?;
    Ok(out)
}

const CASES: &str = include_str!("ISSUES.tsv");
const CASE_ROUTES: &[(&str, &str)] = &[
    ("D01", "B01 R01 R10 C01 C09 C10 V01 V02 V03 P01 P02 P03"),
    (
        "D02",
        "B03 R02 R09 R10 C02 C07 C08 C09 C10 V01 V02 V03 P01 P02 P03",
    ),
    (
        "D03",
        "B03 R07 R08 R09 R10 C07 C08 C09 C10 V01 V02 V03 P01 P02 P03",
    ),
    ("D04", "B02 R05 R10 C05 C09 C10 V01 V02 V03 P01 P02 P03"),
    ("D05", "B02 R04 R10 C04 C09 C10 V01 V02 V03 P01 P02 P03"),
    ("D06", "B02 R03 R10 C03 C04 C09 C10 V01 V02 V03 P01 P02 P03"),
    ("D07", "B02 R06 R10 C06 C09 C10 V01 V02 V03 P01 P02 P03"),
    ("D08", "B01 R01 R10 C01 C09 C10 V01 V02 V03 P01 P02 P03"),
    (
        "J01",
        "B03 R07 R08 R09 R10 C02 C07 C08 C09 C10 V01 V02 V03 P01 P02 P03",
    ),
];
fn issue_map(nodes: &[Node<'_>], map: &str) -> Res<()> {
    let mut rows = map.lines();
    need(rows.next() == Some("issue\tname\troute"), "issue header")?;
    for &(issue, route) in CASE_ROUTES {
        let c: Vec<_> = rows.next().unwrap_or_default().split('\t').collect();
        need(
            c.len() == 3 && c[0] == issue && !c[1].is_empty() && c[2] == route,
            format!("issue route {issue}"),
        )?;
        let path: Vec<_> = route.split_whitespace().collect();
        for pair in path.windows(2) {
            need(
                pair[0] != pair[1] && impact(nodes, pair[0])?.contains(pair[1]),
                format!("disconnected {issue}"),
            )?;
        }
    }
    need(rows.next().is_none(), "extra issue")
}
fn required(id: &str) -> Set<&'static str> {
    std::iter::once("NODE")
        .chain(
            CASE_ROUTES
                .iter()
                .filter(|(_, r)| r.split_whitespace().any(|x| x == id))
                .map(|r| r.0),
        )
        .collect()
}
type Active<'a> = std::collections::BTreeMap<&'a str, (u32, String)>;
fn parents(n: &Node<'_>, live: &Active<'_>) -> Res<String> {
    let mut v = vec![];
    for &dep in &n.deps {
        let (seq, h) = live
            .get(dep)
            .ok_or_else(|| format!("missing parent {dep} for {}", n.id))?;
        v.push(format!("{dep}@{seq}@{h}"));
    }
    Ok(if v.is_empty() {
        "-".into()
    } else {
        v.join(",")
    })
}
fn replay<'a>(
    nodes: &[Node<'a>],
    log: &str,
    mut verify: impl FnMut(&str, u32, &str, &str, Option<&str>) -> Res<()>,
) -> Res<Active<'a>> {
    let mut live = Active::new();
    let mut seq = std::collections::BTreeMap::new();
    need(log.is_empty() || log.ends_with('\n'), "truncated ledger")?;
    for row in log.lines() {
        let c: Vec<_> = row.split('\t').collect();
        need(c.len() == 4 && hex(c[3]), format!("bad ledger row {row}"))?;
        let n = nodes
            .iter()
            .find(|n| n.id == c[0])
            .ok_or_else(|| format!("unknown node {}", c[0]))?;
        let id = n.id;
        let count = seq.entry(id).or_insert(0u32);
        *count = count.checked_add(1).ok_or("attempt overflow")?;
        need(c[1] == count.to_string(), format!("bad attempt {id}"))?;
        let state = c[2];
        need(
            matches!(state, "PASS" | "FAIL" | "REOPEN" | "BLOCKED"),
            format!("bad state {state}"),
        )?;
        if state == "REOPEN" {
            need(live.contains_key(id), format!("reopen inactive {id}"))?;
        }
        let parent = if state == "PASS" {
            Some(parents(n, &live)?)
        } else {
            None
        };
        verify(id, *count, state, c[3], parent.as_deref())?;
        for x in impact(nodes, id)? {
            live.remove(x);
        }
        if state == "PASS" {
            live.insert(id, (*count, c[3].to_owned()));
        }
    }
    Ok(live)
}
fn hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
fn evidence_file(path: &Path) -> Res<()> {
    for p in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        let md = fs::symlink_metadata(p).map_err(|e| format!("{} {e}", p.display()))?;
        need(
            !md.file_type().is_symlink(),
            format!("unexpected link {}", p.display()),
        )?;
        if p == path {
            need(
                md.is_file() && md.len() > 0,
                format!("empty or non-file {}", path.display()),
            )?;
        }
    }
    Ok(())
}
fn verify_hash(path: &Path, hash: &str) -> Res<()> {
    evidence_file(path)?;
    need(
        hash.len() == 64
            && hash
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f')),
        "invalid sha256",
    )?;
    let out = Command::new("sha256sum")
        .arg("--")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    need(
        out.status.success()
            && String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                == Some(hash),
        format!("changed evidence {}", path.display()),
    )
}
fn field<'a>(s: &'a str, name: &str) -> Res<&'a str> {
    let mut fields = s.lines().filter_map(|l| l.strip_prefix(name));
    let v = fields.next().ok_or_else(|| format!("missing {name}"))?;
    need(fields.next().is_none(), format!("duplicate {name}"))?;
    Ok(v)
}
fn audit(dir: &Path, id: &str, report: &str, parents: &str) -> Res<()> {
    need(
        field(report, "Q17-PARENTS ")? == parents,
        format!("stale parents {id}"),
    )?;
    let p = dir.join("audit.tsv");
    verify_hash(&p, field(report, "Q17-AUDIT ")?)?;
    let s = fs::read_to_string(p).map_err(|e| e.to_string())?;
    let mut lines = s.lines();
    need(
        lines.next() == Some("issue\tevidence\tsha256"),
        "bad audit header",
    )?;
    let mut left = required(id);
    let mut hashes = Set::new();
    for row in lines {
        let c: Vec<_> = row.split('\t').collect();
        need(
            c.len() == 3
                && left.remove(c[0])
                && c[1] == format!("{}.json", c[0])
                && hashes.insert(c[2]),
            format!("invalid evidence row for {id}"),
        )?;
        verify_hash(&dir.join(c[1]), c[2])?;
    }
    need(left.is_empty(), format!("missing evidence {id} {left:?}"))
}
fn status<'a>(nodes: &[Node<'a>]) -> Res<Active<'a>> {
    let path = Path::new(ROOT).join("events.tsv");
    let mut log = String::new();
    for a in path.ancestors().filter(|a| !a.as_os_str().is_empty()) {
        match fs::symlink_metadata(a) {
            Ok(m) => {
                need(
                    !m.file_type().is_symlink() && if a == path { m.is_file() } else { m.is_dir() },
                    "invalid ledger path",
                )?;
                if a == path {
                    log = fs::read_to_string(a).map_err(|e| e.to_string())?;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    }
    replay(nodes, &log, |id, n, state, hash, parents| {
        let dir = Path::new(ROOT).join(id).join(n.to_string());
        let p = dir.join("report.md");
        verify_hash(&p, hash)?;
        let doc = fs::read_to_string(p).map_err(|e| e.to_string())?;
        need(
            doc.lines().next() == Some(format!("# {id} {n} {state}").as_str())
                && doc
                    .lines()
                    .skip(1)
                    .any(|l| !l.trim().is_empty() && !l.starts_with("Q17-")),
            format!("bad report {id}"),
        )?;
        if let Some(ps) = parents {
            audit(&dir, id, &doc, ps)?;
            payloads(&dir, &doc)?;
        }
        Ok(())
    })
}
fn ready<'a>(nodes: &[Node<'a>], live: &Active<'_>) -> Vec<&'a str> {
    nodes
        .iter()
        .filter(|n| !live.contains_key(n.id) && parents(n, live).is_ok())
        .map(|n| n.id)
        .collect()
}
const FIXTURES: &str = include_str!("CASES.tsv");
fn cases(data: &str) -> Res<usize> {
    let mut lines = data.lines();
    need(
        lines.next() == Some("case\tissue\tkind\tinput\texpect"),
        "case header",
    )?;
    let mut counts = [[0; 2]; 8];
    for line in lines {
        let f: Vec<_> = line.split('\t').collect();
        need(
            f.len() == 5 && f.iter().all(|x| !x.trim().is_empty() && x.trim() == *x),
            "bad case columns",
        )?;
        let i = CASE_ROUTES[..8]
            .iter()
            .position(|(id, _)| *id == f[1])
            .ok_or("case issue")?;
        let j = match f[2] {
            "POS" => 0,
            "NEG" => 1,
            _ => return Err("case kind".into()),
        };
        counts[i][j] += 1;
        let id = format!(
            "{}_{}{:02}",
            f[1],
            if j == 0 { 'P' } else { 'N' },
            counts[i][j]
        );
        need(
            f[0] == id
                && (f[4] == "OK") == (j == 0)
                && f[4]
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c == b'_' || c.is_ascii_digit()),
            format!("case mismatch {id}"),
        )?;
    }
    need(
        counts
            == [
                [1, 11],
                [2, 15],
                [3, 7],
                [2, 6],
                [2, 7],
                [3, 9],
                [2, 8],
                [2, 9],
            ],
        "missing cases",
    )?;
    Ok(counts.iter().flatten().sum())
}
// All local payloads use flat names. The product gate also has to inspect their meaning.
fn payloads(dir: &Path, doc: &str) -> Res<()> {
    let m = dir.join("files.tsv");
    verify_hash(&m, field(doc, "Q17-FILES ")?)?;
    let entries = fs::read_to_string(&m).map_err(|e| e.to_string())?;
    let mut names = Set::from(["report.md".to_string(), "files.tsv".to_string()]);
    let mut lines = entries.lines();
    need(lines.next() == Some("file\tsha256"), "bad files header")?;
    for line in lines {
        let (name, h) = line.split_once('\t').ok_or("bad file row")?;
        need(
            !name.is_empty()
                && !name.starts_with('.')
                && name
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
                && names.insert(name.to_string()),
            "unsafe or repeated file",
        )?;
        verify_hash(&dir.join(name), h)?;
    }
    need(
        names.contains("context.json") && names.contains("audit.tsv"),
        "context or audit missing",
    )?;
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let s = entry
            .map_err(|e| e.to_string())?
            .file_name()
            .into_string()
            .map_err(|_| "bad file name")?;
        need(names.contains(&s), format!("unlisted evidence {s}"))?;
    }
    Ok(())
}
fn rein(v: &[Node<'_>]) -> Res<()> {
    // The output is an ephemeral metadata simulation request. No REIN ledger is changed.
    let path = Path::new("docs/qim/q17_release_20261228/DAG.tsv");
    need(
        fs::read_to_string(path).map_err(|e| e.to_string())? == DAG,
        "changed DAG",
    )?;
    let hash = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    let hexstr = String::from_utf8_lossy(&hash.stdout);
    let h = hexstr
        .split_whitespace()
        .next()
        .ok_or("sha256sum failure")?;
    need(hash.status.success() && hex(h), "missing sha")?;
    let mut outputs = vec![];
    for (n, row) in v.iter().zip(DAG.lines().skip(1)) {
        let title = row.split('\t').nth(2).ok_or("title")?;
        need(
            !title.contains(['"', '\\']) && !title.chars().any(char::is_control),
            "invalid title",
        )?;
        let parents = n
            .deps
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(",");
        outputs.push(format!(
            r#"{{"id":"{0}","node":"{0}","parents":[{parents}],"scope":"{title}"}}"#,
            n.id
        ));
    }
    println!(
        r#"{{"op":"simulate","events":[{{"kind":"start_v2","intent":{{"goal":"MetroFlow Q17 v1.5.6","invariants":"Rust computation, Python frontend only. Preserve Q16. First lawful grant and complete antichains.","acceptance":"D01-D08 and J01, independent evidence, V03, real publication and P03 restore"}},"source":{{"origin":"authority","ref":"docs/qim/q17_release_20261228/DAG.tsv","sha256":"{h}"}},"max_questions":3,"outputs":[{}]}}]}}"#,
        outputs.join(",")
    );
    Ok(())
}
fn run() -> Res<()> {
    let v = graph(DAG, NOTES)?;
    issue_map(&v, CASES)?;
    let count = cases(FIXTURES)?;
    let args: Vec<_> = env::args().skip(1).collect();
    let find = |id: &str| {
        v.iter()
            .find(|n| n.id == id)
            .ok_or_else(|| format!("unknown node {id}"))
    };
    match args.as_slice() {
        [c] if c == "check" => println!(
            "nodes={} issues={} cases={count} planning_only=true",
            v.len(),
            CASE_ROUTES.len()
        ),
        [c] if c == "rein" => rein(&v)?,
        [c] if c == "status" => {
            let live = status(&v)?;
            println!(
                "recorded={}/{} ready={} release_verified_by_tool=false",
                live.len(),
                v.len(),
                ready(&v, &live).join(",")
            );
        }
        [c, id] if c == "impact" => {
            let a = impact(&v, id)?;
            println!(
                "{}",
                v.iter()
                    .filter(|n| a.contains(n.id))
                    .map(|n| n.id)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        [c, id] if c == "required" => {
            find(id)?;
            println!("{}", required(id).into_iter().collect::<Vec<_>>().join(" "));
        }
        [c, id] if c == "parents" => println!("{}", parents(find(id)?, &status(&v)?)?),
        _ => {
            return Err(
                "usage: q17 check | rein | status | impact ID | required ID | parents ID".into(),
            )
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g() -> Vec<Node<'static>> {
        graph(DAG, NOTES).unwrap()
    }
    fn event(id: &str, i: u32, state: &str) -> String {
        format!("{id}\t{i}\t{state}\t{}\n", "a".repeat(64))
    }
    fn all() -> String {
        IDS.split_whitespace()
            .map(|id| event(id, 1, "PASS"))
            .collect()
    }
    fn apply(s: &str) -> Res<Active<'static>> {
        replay(&g(), s, |_, _, _, _, _| Ok(()))
    }
    #[test]
    fn start() {
        assert_eq!(ready(&g(), &apply("").unwrap()), ["B00"]);
    }
    #[test]
    fn baseline() {
        assert_eq!(
            ready(&g(), &apply(&event("B00", 1, "PASS")).unwrap()),
            ["B01", "B02", "B03"]
        );
    }
    #[test]
    fn complete() {
        let live = apply(&all()).unwrap();
        assert_eq!(live.len(), 30);
        assert!(ready(&g(), &live).is_empty());
    }
    #[test]
    fn edges() {
        for n in g() {
            for dep in n.deps {
                let bad = DAG.replace(&format!("{}\t", n.id), &format!("{}\t{dep},", n.id));
                assert!(graph(&bad, NOTES).is_err());
            }
        }
        for bad in [
            DAG.replace("C08\tC07", "C08\tC08"),
            DAG.replace("C02,C05,C06,C08", "C02,C05,C06"),
            DAG.replace("C01\tR10", "C01\tR01"),
        ] {
            assert!(graph(&bad, NOTES).is_err())
        }
    }
    #[test]
    fn invalid_ledger() {
        for bad in [
            event("P03", 1, "PASS"),
            event("B00", 2, "PASS"),
            event("B00", 1, "REOPEN"),
            event("B00", 1, "yes"),
            event("ZZZ", 1, "PASS"),
            event("B00", 1, "PASS").replace("aa", "FF"),
            event("B00", 1, "PASS").trim().to_owned(),
        ] {
            assert!(apply(&bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn causal_failure() {
        let h = apply(&(all() + &event("C07", 2, "FAIL") + &event("C07", 3, "PASS"))).unwrap();
        assert_eq!(ready(&g(), &h), ["C08"]);
        assert!(h.contains_key("C05") && !h.contains_key("P03"));
    }
    #[test]
    fn reopen() {
        let h = apply(&(all() + &event("C04", 2, "REOPEN"))).unwrap();
        for key in ["C04", "C05", "C07", "C08", "C09", "V03", "P03"] {
            assert!(!h.contains_key(key));
        }
        assert!(h.contains_key("C06") && h.contains_key("C02"));
    }
    #[test]
    fn blocked() {
        assert!(apply(&(all() + &event("V01", 2, "BLOCKED") + &event("V02", 2, "PASS"))).is_err());
    }
    #[test]
    fn refreshed_parent() {
        let h = apply(&(all() + &event("C03", 2, "PASS"))).unwrap();
        assert_eq!(ready(&g(), &h), ["C04"]);
        assert!(parents(g().iter().find(|n| n.id == "C04").unwrap(), &h)
            .unwrap()
            .starts_with("C03@2@"));
    }
    #[test]
    fn all_routes() {
        issue_map(&g(), CASES).unwrap();
        for n in [
            "R10", "C09", "C10", "V01", "V02", "V03", "P01", "P02", "P03",
        ] {
            assert_eq!(required(n).len(), 10);
        }
        assert_eq!(required("C04"), Set::from(["NODE", "D05", "D06"]));
        assert_eq!(required("C08"), Set::from(["NODE", "D02", "D03", "J01"]));
        for bad in [
            CASES.replace("J01", "D08"),
            CASES.replace("V02 ", ""),
            CASES.replace("C04 ", "C05 "),
            CASES.replace("P03", "P02"),
        ] {
            assert!(issue_map(&g(), &bad).is_err())
        }
    }
    #[test]
    fn query_coverage() {
        let q = include_str!("QUERIES.tsv");
        let w = include_str!("WIKI_COUNTS.tsv");
        let mut rows = q.lines();
        let mut actual = w.lines();
        assert_eq!(rows.next(), Some("node\tprimary\tchallenge"));
        assert_eq!(actual.next(), Some("node\tquery\treturned_k8"));
        for id in IDS.split_whitespace() {
            let f: Vec<_> = rows.next().unwrap().split('\t').collect();
            assert_eq!(f.len(), 3);
            assert_eq!(f[0], id);
            assert_ne!(f[1], f[2]);
            for term in &f[1..] {
                let a: Vec<_> = actual.next().unwrap().split('\t').collect();
                assert!(
                    !term.is_empty()
                        && a.len() == 3
                        && a[0] == id
                        && a[1] == *term
                        && a[2].parse::<u32>().unwrap() <= 8
                );
            }
        }
        assert!(actual.next().is_none() && rows.next().is_none());
    }
    #[test]
    fn contracts() {
        assert_eq!(cases(FIXTURES).unwrap(), 89);
        assert!(cases(&FIXTURES.replace("D05_N01", "D05_N02")).is_err());
        assert!(cases(&FIXTURES.replace("EVIDENCE_ROOT", "OK")).is_err());
        assert!(cases(&FIXTURES.lines().take(89).collect::<Vec<_>>().join("\n")).is_err());
    }
    #[test]
    fn tamper() {
        let temp = env::temp_dir().join(format!("mf-q17-check-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let d = |p: &Path| {
            String::from_utf8(
                Command::new("sha256sum")
                    .arg("--")
                    .arg(p)
                    .output()
                    .unwrap()
                    .stdout,
            )
            .unwrap()[..64]
                .to_string()
        };
        let file = temp.join("NODE.json");
        let m = temp.join("audit.tsv");
        fs::write(&file, "{}").unwrap();
        let manifest = format!("issue\tevidence\tsha256\nNODE\tNODE.json\t{}\n", d(&file));
        fs::write(&m, &manifest).unwrap();
        let doc = || format!("Q17-PARENTS -\nQ17-AUDIT {}", d(&m));
        let report = doc();
        audit(&temp, "B00", &report, "-").unwrap();
        assert!(audit(&temp, "B00", &report, "stale").is_err());
        assert!(audit(&temp, "B00", &format!("{report}\n{report}"), "-").is_err());
        assert!(audit(&temp, "B01", &report, "-").is_err());
        fs::write(&m, manifest.replace("NODE.json", "../NODE.json")).unwrap();
        assert!(audit(&temp, "B00", &doc(), "-").is_err());
        fs::write(&m, manifest).unwrap();
        let manifest_path = temp.join("files.tsv");
        let ctx = temp.join("context.json");
        let payload = temp.join("mutations.tsv");
        fs::write(&ctx, "{}").unwrap();
        fs::write(&payload, "PASS\n").unwrap();
        fs::write(
            &manifest_path,
            format!(
                "file\tsha256\naudit.tsv\t{}\nNODE.json\t{}\ncontext.json\t{}\nmutations.tsv\t{}\n",
                d(&m),
                d(&file),
                d(&ctx),
                d(&payload)
            ),
        )
        .unwrap();
        let mdoc = format!("Q17-FILES {}", d(&manifest_path));
        payloads(&temp, &mdoc).unwrap();
        fs::write(&payload, "FAIL\n").unwrap();
        assert!(payloads(&temp, &mdoc).is_err());
        fs::write(&payload, "PASS\n").unwrap();
        fs::write(temp.join("extra"), "unregistered").unwrap();
        assert!(payloads(&temp, &mdoc).is_err());
        fs::write(&file, "changed").unwrap();
        assert!(audit(&temp, "B00", &report, "-").is_err());
        #[cfg(unix)]
        {
            let link = temp.join("other");
            fs::write(&link, "{}").unwrap();
            fs::remove_file(&file).unwrap();
            std::os::unix::fs::symlink(&link, &file).unwrap();
            assert!(audit(&temp, "B00", &report, "-").is_err());
        }
        fs::remove_dir_all(&temp).unwrap();
    }
}
