//! Advisory plan tools only. No receipt, authorization, or release is inferred.
use std::collections::BTreeSet;
const DAG: &str = include_str!("DAG.tsv");
const GUIDE: &str = include_str!("README.md");
const PLAN: &str = include_str!("NODES_KO.md");
const IDS:&str="B00 B01 R01 R02 R03 R04 R05 R06 R07 R08 R09 R10 C01 C02 C03 C04 C05 C06 C07 C08 C09 C10 V01 V02 V03 P01 P02";
struct Node<'a> {
    id: &'a str,
    deps: Vec<&'a str>,
}
fn parse<'a>(table: &'a str, guide: &str, plan: &str) -> Vec<Node<'a>> {
    let mut lines = table.lines();
    assert_eq!(lines.next(), Some("id\tdeps\ttitle"));
    let mut ids = IDS.split_whitespace();
    let mut headings = plan.lines().filter(|l| l.starts_with("### "));
    let mut seen = BTreeSet::new();
    let mut nodes = vec![];
    let mut mer = String::from("flowchart TD\n");
    let mut edges = String::new();
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, pr, name] = fields[..] else {
            panic!("invalid row {line}")
        };
        assert_eq!(ids.next(), Some(id), "missing, repeated or out of order");
        assert_eq!(headings.next().unwrap(), format!("### {id} {name}"));
        mer.push_str(&format!("  {id}[\"{id} {name}\"]\n"));
        let mut deps = vec![];
        if pr == "-" {
            assert_eq!(id, "B00");
        } else {
            for p in pr.split(',') {
                assert!(
                    seen.contains(p) && !deps.contains(&p),
                    "invalid edge {p} -> {id}"
                );
                deps.push(p);
                edges.push_str(&format!("  {p} --> {id}\n"));
            }
        }
        assert!(seen.insert(id));
        nodes.push(Node { id, deps });
    }
    assert!(ids.next().is_none() && headings.next().is_none());
    assert_eq!(
        guide
            .split_once("```mermaid\n")
            .unwrap()
            .1
            .split_once("```")
            .unwrap()
            .0,
        mer + &edges
    );
    for n in &nodes {
        let a = impact(&nodes, &[n.id]);
        assert!(a.contains("P02"), "disconnected node");
        if n.id.starts_with('R') {
            assert!(a.contains("R10"));
        }
        if n.id.starts_with('C') {
            assert!(a.contains("C10"));
        }
    }
    for start in ["B01", "R10", "C10", "V01", "V02", "V03", "P01"] {
        let a = impact(&nodes, &[start]);
        let suffix = nodes.iter().skip_while(|n| n.id != start);
        assert!(
            suffix.into_iter().all(|n| a.contains(n.id)),
            "barrier bypassed"
        );
    }
    nodes
}
fn impact<'a>(nodes: &[Node<'a>], changed: &[&str]) -> BTreeSet<&'a str> {
    let mut stale = BTreeSet::new();
    for id in changed {
        assert!(nodes.iter().any(|n| n.id == *id), "unknown {id}");
    }
    for n in nodes {
        if changed.contains(&n.id) || n.deps.iter().any(|id| stale.contains(id)) {
            stale.insert(n.id);
        }
    }
    stale
}
fn ready<'a>(nodes: &[Node<'a>], done: &[&str]) -> Vec<&'a str> {
    let mut known = BTreeSet::new();
    for id in done {
        let n = nodes.iter().find(|n| n.id == *id).expect("unknown node");
        assert!(
            n.deps.iter().all(|p| done.contains(p)),
            "missing prerequisite for {id}"
        );
        assert!(known.insert(*id), "repeated {id}");
    }
    nodes
        .iter()
        .filter(|n| !known.contains(n.id) && n.deps.iter().all(|p| known.contains(p)))
        .map(|n| n.id)
        .collect()
}
fn main() {
    let nodes = parse(DAG, GUIDE, PLAN);
    let args: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    println!(
        "PLAN_ONLY nodes={} edges={}",
        nodes.len(),
        nodes.iter().map(|n| n.deps.len()).sum::<usize>()
    );
    match &words[..] {
        [] => (),
        ["ready", ids @ ..] => println!(
            "eligible after declared evidence check: {:?}",
            ready(&nodes, ids)
        ),
        ["impact", ids @ ..] if !ids.is_empty() => {
            let a = impact(&nodes, ids);
            println!(
                "invalidate: {}",
                nodes
                    .iter()
                    .filter(|n| a.contains(n.id))
                    .map(|n| n.id)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        _ => panic!("expected ready [VERIFIED_IDS...] or impact CHANGED_IDS..."),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start_and_resume() {
        let n = parse(DAG, GUIDE, PLAN);
        assert_eq!(ready(&n, &[]), vec!["B00"]);
        assert_eq!(ready(&n, &["B00", "B01", "R01"]), vec!["R02", "R07"]);
        assert!(ready(&n, &IDS.split_whitespace().collect::<Vec<_>>()).is_empty());
    }
    #[test]
    fn changes() {
        let n = parse(DAG, GUIDE, PLAN);
        let a = impact(&n, &["C03"]);
        assert!(a.contains("C06") && a.contains("P02") && !a.contains("C07"));
        assert_eq!(impact(&n, &["B00"]).len(), 27);
    }
    #[test]
    #[should_panic]
    fn cycle() {
        parse(&DAG.replace("R02\tR01", "R02\tC10"), GUIDE, PLAN);
    }
    #[test]
    #[should_panic]
    fn drift() {
        parse(DAG, &GUIDE.replace("P01 --> P02", "C10 --> P02"), PLAN);
    }
    #[test]
    #[should_panic]
    fn skip() {
        ready(&parse(DAG, GUIDE, PLAN), &["B00", "R01"]);
    }
    #[test]
    #[should_panic]
    fn unknown() {
        impact(&parse(DAG, GUIDE, PLAN), &["C11"]);
    }
    #[test]
    #[should_panic]
    fn twice() {
        ready(&parse(DAG, GUIDE, PLAN), &["B00", "B00"]);
    }
    #[test]
    #[should_panic]
    fn missing() {
        parse(DAG, GUIDE, &PLAN.replace("### R05", "## R05"));
    }
}
