//! This proposal must remain separate from the canonical acceptance plan.
use metroflow_control::{file_sha, read_json, require, Result};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn source() -> (Value, String) {
    (
        read_json(&root().join("results/q08_event_cost_20261212/convergence.json")).unwrap(),
        std::fs::read_to_string(root().join("docs/research/METROFLOW_CONVERGENCE_DAG_KO.md"))
            .unwrap(),
    )
}
#[test]
fn proposed_graph_matches_authority_files_and_rendered_edges() {
    let (v, m) = source();
    verify(&v, &m).unwrap();
}
#[test]
fn reject_back_edge_dangling_output_bad_authority_and_false_promotion() {
    let (v, m) = source();
    for (key, x) in [
        ("/nodes/0/deps", serde_json::json!(["SYNTH"])),
        ("/nodes/1/deps", serde_json::json!(["UNKNOWN"])),
        ("/nodes/1/outputs/0", serde_json::json!("../lost")),
        ("/nodes/2/stop", Value::Null),
        ("/plan_sha256", Value::String("0".repeat(64))),
        ("/release_accepted", Value::Bool(true)),
    ] {
        let mut bad = v.clone();
        *bad.pointer_mut(key).unwrap() = x;
        assert!(verify(&bad, &m).is_err(), "{key}");
    }
    assert!(verify(&v, &m.replace("BASE --> TRIP", "CLOCK --> TRIP")).is_err());
}

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing {key}"))
}
fn path(s: &str) -> bool {
    !s.is_empty()
        && Path::new(s)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}
fn verify(v: &Value, m: &str) -> Result<()> {
    let active_plan = root().join("docs/qim/PLAN.json");
    let plan = if matches!(read_json(&active_plan)?["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")) {
        root().join("artifacts/q09_production_release_20261213/PLAN_1_4.json")
    } else {
        active_plan
    };
    require(
        v["schema"] == 1
            && v["release_accepted"] == false
            && v["plan_sha256"] == file_sha(&plan)?
            && v["plan_version"] == "1.4.0"
            && v["plan_version"] == read_json(&plan)?["version"]
            && v["baseline_commit"] == "4d1aa4faa05908d3c9b355952f2829554db585da"
            && v["terminal"] == "SYNTH"
            && v["historical_refinement"] == "13/15",
        "authority or scope",
    )?;
    let rows = v["nodes"].as_array().ok_or("nodes")?;
    require(
        rows.len() == 16 && m.matches("### ").count() == 16,
        "node count",
    )?;
    let mut seen = BTreeSet::new();
    let mut used = BTreeSet::new();
    let mut edges = BTreeSet::new();
    let mut blocked = Vec::new();
    for n in rows {
        let id = field(n, "id")?;
        require(
            id.bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
            "bad node id",
        )?;
        let deps = n["deps"].as_array().ok_or("deps")?;
        require(deps.is_empty() == (id == "BASE"), "source")?;
        let mut names = vec![];
        for d in deps {
            let p = d.as_str().ok_or("invalid parent")?;
            require(
                seen.contains(p) && edges.insert((p.to_owned(), id.to_owned())),
                "missing, repeated or non-topological edge",
            )?;
            used.insert(p);
            names.push(p);
        }
        require(seen.insert(id), "duplicate id")?;
        let section = m
            .split_once(&format!("### {id} · {}\n", field(n, "title")?))
            .ok_or_else(|| format!("heading {id}"))?
            .1
            .split("### ")
            .next()
            .unwrap();
        let pri = n["priority"]
            .as_u64()
            .filter(|p| *p <= 2)
            .ok_or("priority")?;
        let status = field(n, "status")?;
        require(matches!(status, "PLANNED" | "BLOCKED"), "status")?;
        if status == "BLOCKED" {
            blocked.push(id);
        }
        let parents = if names.is_empty() {
            "없음".to_string()
        } else {
            names.join(", ")
        };
        require(
            section.contains(&format!("**P{pri} · {status} · 선행 {parents}**")),
            "status mismatch",
        )?;
        for k in [
            "question", "method", "action", "cost", "pass", "fail", "stop",
        ] {
            require(section.contains(field(n, k)?), &format!("{id} prose: {k}"))?;
        }
        for key in ["inputs", "outputs"] {
            let a = n[key].as_array().filter(|a| !a.is_empty()).ok_or("paths")?;
            let mut unique = BTreeSet::new();
            for f in a {
                let s = f.as_str().ok_or("invalid filename")?;
                require(path(s) && unique.insert(s), "unsafe or repeated path")?;
                if key == "inputs" {
                    require(root().join(s).exists() && section.contains(s), s)?;
                } else {
                    require(section.contains(&format!("{id}/{s}")), s)?;
                }
            }
        }
    }
    // A finite DAG with one sink has a path from each vertex to that sink.
    require(
        seen.difference(&used).copied().collect::<Vec<_>>() == ["SYNTH"],
        "disconnected branch",
    )?;
    require(
        blocked == ["VALIDATE", "SHAPE", "ARCHIVE", "PACKAGE"],
        "decision boundaries",
    )?;
    let label = |s: &str| s.trim().split('[').next().unwrap().to_owned();
    for (left, right) in m.lines().filter_map(|line| line.split_once(" --> ")) {
        require(edges.remove(&(label(left), label(right))), "extra arrow")?;
    }
    require(edges.is_empty(), "missing arrow")
}
