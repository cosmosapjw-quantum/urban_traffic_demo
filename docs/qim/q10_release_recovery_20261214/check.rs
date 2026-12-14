//! Structural aid only. A successful check is not a scientific or publication verdict.
use std::collections::{BTreeMap, BTreeSet};
const TABLE: &str = include_str!("DAG.tsv");
const PLAN: &str = include_str!("README.md");
const ORDER: &str = "B00 B01 R01 R02 R03 R04 R05 R06 R07 R08 R09 R10 C01 C02 C03 C04 C05 C06 C07 C08 C09 C10 V01 V02 V03 P01 P02";
type Graph<'a> = BTreeMap<&'a str, Vec<&'a str>>;

fn graph<'a>(table: &'a str, plan: &str) -> Graph<'a> {
    let mut g = Graph::new();
    let mut docs = BTreeSet::new();
    let mut lines = table.lines();
    let mut diagram = String::from("flowchart TD\n");
    let mut edges = String::new();
    let mut ids = ORDER.split_whitespace();
    assert_eq!(lines.next(), Some("id\tdepends\ttitle\tevidence"));
    let mut headers = plan.lines().filter(|x| x.starts_with("### "));
    for row in lines {
        let v: Vec<_> = row.split('\t').collect();
        let [id, deps, title, name] = v[..] else {
            panic!("malformed row {row}")
        };
        assert_eq!(ids.next(), Some(id), "missing, extra or out-of-order ID");
        assert!(!title.is_empty() && !name.is_empty() && docs.insert(name));
        assert_eq!(headers.next().unwrap(), format!("### {id} {title}"));
        diagram.push_str(&format!("  {id}[\"{id} {title}\"]\n"));
        let mut d = Vec::new();
        if deps == "-" {
            assert_eq!(id, "B00");
        } else {
            for parent in deps.split(',') {
                assert!(
                    g.contains_key(parent) && !d.contains(&parent),
                    "invalid dependency {parent} -> {id}"
                );
                edges.push_str(&format!("  {parent} --> {id}\n"));
                d.push(parent);
            }
        }
        g.insert(id, d);
    }
    assert!(ids.next().is_none() && headers.next().is_none());
    let block = plan
        .split_once("```mermaid\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    assert_eq!(block, format!("{diagram}{edges}"), "diagram mismatch");
    for id in ORDER.split_whitespace() {
        let reached = affected(&g, id);
        assert!(reached.contains("P02"), "orphan {id}");
        if id.starts_with('R') {
            assert!(reached.contains("R10"));
        }
        if id.starts_with('C') {
            assert!(reached.contains("C10"));
        }
    }
    for (child, parent) in [
        ("R01", "B01"),
        ("C01", "R10"),
        ("V01", "C10"),
        ("V02", "V01"),
        ("V03", "V02"),
        ("P01", "V03"),
        ("P02", "P01"),
    ] {
        assert_eq!(g[child], vec![parent]);
    }
    assert!(
        affected(&g, "R10")
            .iter()
            .filter(|x| x.starts_with('C'))
            .count()
            == 10
    );
    g
}
fn affected<'a>(g: &Graph<'a>, start: &str) -> BTreeSet<&'a str> {
    assert!(g.contains_key(start), "unknown ID {start}");
    let mut found = BTreeSet::new();
    for id in ORDER.split_whitespace() {
        if id == start || g[id].iter().any(|p| found.contains(p)) {
            found.insert(id);
        }
    }
    found
}
fn main() {
    let g = graph(TABLE, PLAN);
    println!(
        "PLAN_ONLY nodes={} edges={} first=B00 terminal=P02",
        g.len(),
        g.values().map(Vec::len).sum::<usize>()
    );
    for id in std::env::args().skip(1) {
        let a = affected(&g, &id);
        println!(
            "{id} invalidate: {}",
            ORDER
                .split_whitespace()
                .filter(|x| a.contains(x))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn propagation() {
        let g = graph(TABLE, PLAN);
        let a = affected(&g, "C02");
        assert!(a.contains("C06") && a.contains("P02") && !a.contains("C08"));
        assert_eq!(affected(&g, "B00").len(), 27);
    }
    #[test]
    #[should_panic]
    fn cycle() {
        graph(&TABLE.replace("B01\tB00", "B01\tP02"), PLAN);
    }
    #[test]
    #[should_panic]
    fn missing() {
        graph(&TABLE.replace("C05\tR10", "C05\tR99"), PLAN);
    }
    #[test]
    #[should_panic]
    fn duplicate() {
        graph(&TABLE.replace("R02\t", "R01\t"), PLAN);
    }
    #[test]
    #[should_panic]
    fn drift() {
        graph(TABLE, &PLAN.replace("V03 --> P01", "V01 --> P01"));
    }
    #[test]
    #[should_panic]
    fn unknown() {
        affected(&graph(TABLE, PLAN), "C99");
    }
}
