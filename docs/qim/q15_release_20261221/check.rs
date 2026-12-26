//! Offline planning tool, not the product acceptance gate. Run at repository root.
use std::{collections::BTreeSet as Set, env, fs, path::Path, process::Command};

type Res<T> = Result<T, String>;
const DAG: &str = include_str!("DAG.tsv");
const NOTES: &str = include_str!("NODES_KO.md");
const CYCLE: &str = include_str!("cycle.tsv");
const ROOT: &str = "results/q15_release";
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
    let parents = "- B00 B00 B00 B01 B01 R01,R02 B02 R04 R05 B03 R02,R07 R03,R06,R07,R08 R09 R10 C01 C01 C02,C03 C03 C05 C03 C04,C06,C07 C08 C09 C10 V01 V02 V03 P01 P02";
    need(
        result
            .iter()
            .map(|n| {
                if n.deps.is_empty() {
                    String::from("-")
                } else {
                    n.deps.join(",")
                }
            })
            .eq(parents.split_whitespace()),
        "unexpected Q15 dependency contract",
    )?;
    for (prefix, barrier) in [
        ("B", "R10"),
        ("R", "R10"),
        ("C", "C10"),
        ("V", "V03"),
        ("P", "P03"),
    ] {
        for n in result.iter().filter(|n| n.id.starts_with(prefix)) {
            need(
                impact(&result, n.id)?.contains(barrier),
                format!("disconnected {} from {barrier}", n.id),
            )?;
        }
    }
    for n in &result {
        for (gate, prefix) in [("R10", "C"), ("C10", "V"), ("V03", "P")] {
            if n.id.starts_with(prefix) {
                need(
                    impact(&result, gate)?.contains(n.id),
                    format!("{} bypasses {gate}", n.id),
                )?;
            }
        }
    }
    for (a, b) in [
        ("B01", "R01"),
        ("B01", "R02"),
        ("B02", "R04"),
        ("B03", "R07"),
        ("R02", "R08"),
        ("R07", "R08"),
        ("C03", "C05"),
        ("C03", "C07"),
        ("C01", "C02"),
        ("C01", "C03"),
        ("C01", "C05"),
        ("C01", "C07"),
        ("C02", "C04"),
        ("C03", "C04"),
        ("C05", "C06"),
        ("C06", "C08"),
        ("C07", "C08"),
        ("C04", "C08"),
        ("R07", "R09"),
        ("R08", "R09"),
        ("R03", "R09"),
        ("R06", "R09"),
        ("C04", "C09"),
        ("C08", "C09"),
        ("V01", "V02"),
        ("V02", "V03"),
        ("P01", "P02"),
        ("P02", "P03"),
    ] {
        need(
            impact(&result, a)?.contains(b),
            format!("missing {a} -> {b}"),
        )?;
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
fn cycle(s: &str) -> Res<()> {
    let mut rows = s.lines();
    need(
        rows.next() == Some("from\tto\trequired_m\tavailable_integer_m\ttarget_return_queue_empty"),
        "bad witness header",
    )?;
    let mut cells = Set::new();
    let mut prev = 130u32;
    for line in rows {
        let v = line.split('\t').collect::<Vec<_>>();
        need(
            v.len() == 5 && v[4] == "true",
            "edge lacks empty return queue",
        )?;
        let n = v[..4]
            .iter()
            .map(|a| a.parse::<u32>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        need(
            n[0] == prev && cells.insert(prev) && n[2] > n[3],
            format!("invalid edge {line}"),
        )?;
        prev = n[1];
    }
    need(
        prev == 130 && cells.len() == 12,
        "not the closed 12-cell witness",
    )
}
fn replay<'a, F>(nodes: &[Node<'a>], log: &str, mut verify: F) -> Res<Set<&'a str>>
where
    F: FnMut(&str, u32, &str, &str) -> Res<()>,
{
    let mut live = Set::new();
    let mut seq = std::collections::BTreeMap::new();
    for line in log.lines() {
        let cols = line.split('\t').collect::<Vec<_>>();
        need(cols.len() == 4, format!("bad ledger row {line}"))?;
        let id = cols[0];
        let n = nodes
            .iter()
            .find(|n| n.id == id)
            .ok_or_else(|| format!("unknown ledger node {id}"))?;
        let count = seq.entry(id).or_insert(0u32);
        *count += 1;
        need(
            cols[1] == count.to_string(),
            format!("nonconsecutive attempt {id}"),
        )?;
        let state = cols[2];
        let hash = cols[3];
        need(
            matches!(state, "PASS" | "FAIL" | "BLOCKED" | "REOPEN"),
            format!("invalid state {id}"),
        )?;
        need(
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "expected sha256",
        )?;
        verify(id, *count, state, hash)?;
        for affected in impact(nodes, id)? {
            live.remove(affected);
        }
        if state == "PASS" {
            need(
                n.deps.iter().all(|d| live.contains(d)),
                format!("predecessor missing for {id}"),
            )?;
            live.insert(n.id);
        }
    }
    Ok(live)
}
const CASES: &str = include_str!("ISSUES.tsv");
const CASE_HEADER: &str =
    "issue\tbaseline\ttheory\trepair\tintegration\tchallenge\tsignoff\treinstall";
const CASE_ROUTES: &[(&str, &str)] = &[
    ("CACHE-SUM", "R08 C03 C09"),
    ("CACHE-SET", "R08 C03 C09"),
    ("RESTART-TIME", "R07 C03 C09"),
    ("TRIP-CSV", "R07 C07 C09"),
    ("HTML", "R07 C07 C09"),
    ("ZIP-LINK", "R08 C10 V01"),
    ("RUST-LEDGER", "R08 C03 C09"),
];
fn issue_map(nodes: &[Node<'_>], map: &str) -> Res<()> {
    let mut lines = map.lines();
    need(lines.next() == Some(CASE_HEADER), "bad issue header")?;
    for &(issue, route) in CASE_ROUTES {
        let cols: Vec<_> = lines.next().unwrap_or("").split('\t').collect();
        need(
            cols.len() == 8
                && cols[0] == issue
                && cols[1..].join(" ") == format!("B03 {route} V02 V03 P03"),
            format!("wrong or missing issue route {issue}"),
        )?;
        for edge in cols[1..].windows(2) {
            need(
                edge[0] != edge[1] && impact(nodes, edge[0])?.contains(edge[1]),
                format!("unreachable {issue} {} -> {}", edge[0], edge[1]),
            )?;
        }
    }
    need(lines.next().is_none(), "unexpected issue row")
}
fn required(id: &str) -> Set<&'static str> {
    CASES
        .lines()
        .skip(1)
        .filter_map(|r| {
            let (issue, route) = r.split_once('\t')?;
            route.split('\t').any(|p| p == id).then_some(issue)
        })
        .collect()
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
fn audit_rows<F>(id: &str, body: &str, mut verify_row: F) -> Res<()>
where
    F: FnMut(&str, &str) -> Res<()>,
{
    let mut left = required(id);
    let mut lines = body.lines();
    need(
        lines.next() == Some("issue\tevidence\tsha256"),
        "bad audit header",
    )?;
    for line in lines {
        let c: Vec<_> = line.split('\t').collect();
        need(
            c.len() == 3 && left.remove(c[0]),
            format!("unexpected or duplicate case in {id}"),
        )?;
        let name = c[1];
        need(
            !name.is_empty()
                && !name.starts_with('.')
                && !matches!(name, "report.md" | "audit.tsv")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
            format!("invalid evidence filename {name}"),
        )?;
        verify_row(name, c[2])?;
    }
    need(left.is_empty(), format!("missing cases in {id} {left:?}"))
}
fn audit_pass(dir: &Path, id: &str, report: &str) -> Res<()> {
    if required(id).is_empty() {
        return Ok(());
    }
    let hashes: Vec<_> = report
        .lines()
        .filter_map(|line| line.strip_prefix("Q15-AUDIT "))
        .collect();
    need(
        hashes.len() == 1,
        format!("expected Q15-AUDIT binding for {id}"),
    )?;
    let manifest = dir.join("audit.tsv");
    verify_hash(&manifest, hashes[0])?;
    let body = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    audit_rows(id, &body, |name, hash| verify_hash(&dir.join(name), hash))
}
fn verify(id: &str, attempt: u32, state: &str, hash: &str) -> Res<()> {
    let path = format!("{ROOT}/{id}/{attempt}/report.md");
    verify_hash(Path::new(&path), hash)?;
    let content = fs::read_to_string(&path).map_err(|e| format!("{path} {e}"))?;
    need(
        content.lines().next() == Some(format!("# {id} {attempt} {state}").as_str())
            && content.lines().skip(1).any(|l| !l.trim().is_empty()),
        format!("bad report {path}"),
    )?;
    if state == "PASS" {
        audit_pass(Path::new(&path).parent().unwrap(), id, &content)?;
    }
    Ok(())
}
fn ready<'a>(nodes: &[Node<'a>], live: &Set<&str>) -> Vec<&'a str> {
    nodes
        .iter()
        .filter(|n| !live.contains(n.id) && n.deps.iter().all(|p| live.contains(p)))
        .map(|n| n.id)
        .collect()
}
fn run() -> Res<()> {
    let v = graph(DAG, NOTES)?;
    cycle(CYCLE)?;
    issue_map(&v, CASES)?;
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "check" => {
            println!(
                "nodes={} witness_edges=12 local_checks=7 planning_only=true",
                v.len()
            )
        }
        [cmd, id] if cmd == "required" => {
            need(v.iter().any(|n| n.id == id), format!("unknown node {id}"))?;
            println!("{}", required(id).into_iter().collect::<Vec<_>>().join(" "));
        }
        [cmd, id] if cmd == "impact" => {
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
        [cmd] if cmd == "status" => {
            let path = format!("{ROOT}/events.tsv");
            let log = if Path::new(&path).try_exists().map_err(|e| e.to_string())? {
                fs::read_to_string(&path).map_err(|e| e.to_string())?
            } else {
                println!("no ledger in this checkout");
                String::new()
            };
            let live = replay(&v, &log, verify)?;
            println!(
                "recorded={}/{} ready={} release_verified_by_tool=false",
                live.len(),
                v.len(),
                ready(&v, &live).join(",")
            );
        }
        _ => return Err("usage: q15 check | status | impact ID | required ID".into()),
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
    fn event(id: &str, num: u32, state: &str) -> String {
        format!("{id}\t{num}\t{state}\t{}\n", "a".repeat(64))
    }
    fn history() -> String {
        IDS.split_whitespace()
            .map(|id| event(id, 1, "PASS"))
            .collect()
    }
    fn apply(log: &str) -> Res<Set<&'static str>> {
        replay(&g(), log, |_, _, _, _| Ok(()))
    }
    #[test]
    fn initial() {
        assert_eq!(ready(&g(), &apply("").unwrap()), ["B00"]);
    }
    #[test]
    fn parallel() {
        assert_eq!(
            ready(&g(), &apply(&event("B00", 1, "PASS")).unwrap()),
            ["B01", "B02", "B03"]
        );
    }
    #[test]
    fn barriers() {
        assert!(graph(&DAG.replace("C08\tC04,C06,C07", "C08\tC04,C06"), NOTES).is_err());
        assert!(graph(&DAG.replace("C01\tR10", "C01\tR01"), NOTES).is_err());
    }
    #[test]
    fn cycle_or_duplicate() {
        assert!(graph(&DAG.replace("B02\tB00", "B02\tB02"), NOTES).is_err());
        assert!(graph(&DAG.replace("C02,C03", "C02,C02,C03"), NOTES).is_err());
    }
    #[test]
    fn missing_receipt() {
        assert!(replay(&g(), &event("B00", 1, "PASS"), |_, _, _, _| Err(
            "missing".into()
        ))
        .is_err());
    }
    #[test]
    fn no_skips() {
        assert!(apply(&event("P03", 1, "PASS")).is_err());
        assert!(apply(&event("B00", 2, "PASS")).is_err());
        assert!(apply(&event("B00", 1, "YES")).is_err());
    }
    #[test]
    fn valid_history() {
        let l = apply(&history()).unwrap();
        assert_eq!(l.len(), 30);
        assert!(ready(&g(), &l).is_empty());
    }
    #[test]
    fn reopen_preserves_independent() {
        let l = apply(&(history() + &event("C06", 2, "REOPEN"))).unwrap();
        assert!(l.contains("C07") && l.contains("C04") && !l.contains("P03"));
        assert_eq!(ready(&g(), &l), ["C06"]);
    }
    #[test]
    fn repaired_node_does_not_revive_children() {
        let l = apply(&(history() + &event("C07", 2, "FAIL") + &event("C07", 3, "PASS"))).unwrap();
        assert_eq!(ready(&g(), &l), ["C08"]);
    }
    #[test]
    fn blocked_is_not_pass() {
        let l = apply(&(event("B00", 1, "PASS") + &event("B02", 1, "BLOCKED"))).unwrap();
        assert_eq!(ready(&g(), &l), ["B01", "B02", "B03"]);
    }
    #[test]
    fn witness() {
        cycle(CYCLE).unwrap();
        assert!(cycle(&CYCLE.replace("130\t135\t5\t1", "130\t135\t5\t5")).is_err());
        assert!(cycle(&CYCLE.replace("true", "false")).is_err());
    }
    #[test]
    fn unknown() {
        assert!(impact(&g(), "P04").is_err());
        assert!(graph(DAG, "").is_err());
    }
    #[test]
    fn re_pass_invalidates() {
        let l = apply(&(history() + &event("C04", 2, "PASS"))).unwrap();
        assert_eq!(ready(&g(), &l), ["C08"]);
        assert!(l.contains("C06") && l.contains("C07") && !l.contains("V03"));
    }
    #[test]
    fn missing_edge() {
        for edge in ["C04,", "C06,", ",C07", "R03,", "R06,", "R07,", ",R08"] {
            assert!(graph(&DAG.replace(edge, ""), NOTES).is_err(), "{edge}");
        }
    }
    #[test]
    fn event_order() {
        assert!(apply(&(event("B00", 1, "PASS") + &event("R01", 1, "PASS"))).is_err());
        assert!(
            apply(&(history() + &event("V03", 2, "BLOCKED") + &event("P01", 2, "PASS"))).is_err()
        );
    }
    #[test]
    fn corrupted_hash() {
        assert!(apply(&event("B00", 1, "PASS").replace("aa", "FF")).is_err());
        assert!(apply(&event("B00", 1, "PASS").replace("aa", "a")).is_err());
    }
    #[test]
    fn routes_cover_all_cases() {
        issue_map(&g(), CASES).unwrap();
        for id in ["B03", "V02", "V03", "P03"] {
            assert_eq!(required(id).len(), 7);
        }
        assert_eq!(required("C03").len(), 4);
        assert_eq!(required("C07").len(), 2);
        assert_eq!(required("V01"), Set::from(["ZIP-LINK"]));
        assert!(required("B00").is_empty());
    }
    #[test]
    fn wrong_route_fails() {
        for bad in [
            CASES.replace("CACHE-SET", "CACHE-SUM"),
            CASES.replace("C09", "C10"),
            CASES.replace("V02", "V01"),
            CASES.replace("P03", "P02"),
            CASES.lines().take(7).collect::<Vec<_>>().join("\n"),
        ] {
            assert!(issue_map(&g(), &bad).is_err());
        }
    }
    #[test]
    fn route_reopen() {
        let live = apply(&(history() + &event("C03", 2, "REOPEN"))).unwrap();
        for id in ["C04", "C05", "C06", "C07", "C08", "P03"] {
            assert!(!live.contains(id));
        }
        assert!(live.contains("C02"));
        assert_eq!(ready(&g(), &live), ["C03"]);
        let live = apply(&(history() + &event("C03", 2, "PASS"))).unwrap();
        assert_eq!(ready(&g(), &live), ["C04", "C05", "C07"]);
    }
    #[test]
    fn new_edges() {
        for (a, b) in [
            ("R02,R07", "R07"),
            ("R02,R07", "R02"),
            ("C05\tC03", "C05\tC01"),
            ("C07\tC03", "C07\tC01"),
        ] {
            assert!(graph(&DAG.replace(a, b), NOTES).is_err());
        }
    }
    #[test]
    fn required_rows() {
        let sample =
            "issue\tevidence\tsha256\nTRIP-CSV\tcheck.json\tHASH\nHTML\tcheck.json\tHASH\n";
        assert!(audit_rows("C07", sample, |_, _| Ok(())).is_ok());
        for bad in [
            sample.replace("HTML", "TRIP-CSV"),
            sample.replace("HTML", "CACHE-SET"),
            sample.replace("check.json", "../other"),
            sample.replace("check.json", "report.md"),
            sample.lines().take(2).collect::<Vec<_>>().join("\n"),
        ] {
            assert!(audit_rows("C07", &bad, |_, _| Ok(())).is_err());
        }
        assert!(audit_rows("C07", sample, |_, _| Err("changed".into())).is_err());
    }
    #[test]
    fn manifest_binding() {
        let temp = env::temp_dir().join(format!("mf-q15-check-{}", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let doc = temp.join("restore.json");
        let manifest = temp.join("audit.tsv");
        let digest = |path: &Path| {
            String::from_utf8(Command::new("sha256sum").arg(path).output().unwrap().stdout).unwrap()
                [..64]
                .to_string()
        };
        fs::write(&doc, "fixture").unwrap();
        fs::write(
            &manifest,
            format!(
                "issue\tevidence\tsha256\nZIP-LINK\trestore.json\t{}\n",
                digest(&doc)
            ),
        )
        .unwrap();
        let report = format!("Q15-AUDIT {}", digest(&manifest));
        assert!(audit_pass(&temp, "V01", &report).is_ok());
        assert!(audit_pass(&temp, "V01", "missing").is_err());
        assert!(audit_pass(&temp, "V01", &format!("{report}\n{report}")).is_err());
        fs::write(&doc, "different").unwrap();
        assert!(audit_pass(&temp, "V01", &report).is_err());
        fs::write(&doc, "fixture").unwrap();
        fs::write(&manifest, "changed").unwrap();
        assert!(audit_pass(&temp, "V01", &report).is_err());
        fs::remove_dir_all(&temp).unwrap();
    }
}
