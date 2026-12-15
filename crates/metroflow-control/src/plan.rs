//! Read the finite AKM3 authority; never infer scientific or release completion.
use crate::{file_sha, require, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path},
};
const BASE: &str = "bcbc8cee059fea5e298246087b38c1e150b71527";
const PLAN_SHA: &str = "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313";
const MATRIX_SHA: &str = "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a";
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub requires: Vec<String>,
    pub requires_terminal: Vec<String>,
    pub status: String,
    pub attempts_used: u64,
    pub max_attempts: u64,
    pub question: String,
    pub theory: String,
    pub implementation: String,
    pub experiment: String,
    pub optimization: String,
    pub gate: String,
    pub failure: String,
    pub python_port: String,
    #[serde(default)]
    pub evidence: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub plan_id: String,
    pub version: String,
    pub baseline: String,
    pub scientific_authority: String,
    pub release_authority: String,
    pub previous_epoch: String,
    pub maximum_work_in_progress: u64,
    pub maximum_total_attempts: u64,
    pub physical_horizon_s: u64,
    pub population: u64,
    pub wall_s: u64,
    pub peak_rss_bytes: u64,
    pub address_space_bytes: u64,
    pub original_accounting_bytes: u64,
    pub original_matrix: String,
    pub original_matrix_sha256: String,
    pub original_plan_sha256: String,
    pub release_accepted: bool,
    pub automatic_restart: bool,
    pub nodes: Vec<Node>,
}
fn passed(s: &str) -> bool {
    matches!(s, "VERIFIED_SCOPED" | "ACCEPTED")
}
fn terminal(s: &str) -> bool {
    passed(s) || matches!(s, "STOPPED" | "BLOCKED_TERMINAL")
}
fn known(s: &str) -> bool {
    terminal(s) || matches!(s, "PLANNED" | "READY" | "IN_PROGRESS" | "BLOCKED")
}
fn safe_relative(p: &str) -> bool {
    !p.is_empty()
        && Path::new(p)
            .components()
            .all(|x| matches!(x, Component::Normal(_)))
}
pub fn load(root: &Path) -> Result<Plan> {
    serde_json::from_value(crate::read_json(&root.join("docs/akm3/PLAN.json"))?)
        .map_err(|e| e.to_string())
}
pub fn validate(p: &Plan, root: &Path) -> Result<Value> {
    require(
        p.plan_id == "METROFLOW-AKM3" && p.version == "3.0.0" && p.baseline == BASE,
        "plan identity",
    )?;
    require(
        p.scientific_authority == "docs/akm3/PLAN.json"
            && p.release_authority == "docs/v1/PLAN.json"
            && p.previous_epoch == "docs/akm2/RESEARCH_SSOT_KO.md",
        "authority",
    )?;
    require(
        p.maximum_work_in_progress == 2
            && p.maximum_total_attempts == 30
            && p.physical_horizon_s == 86400
            && p.population == 100000
            && p.wall_s == 7200
            && p.peak_rss_bytes == 8 * 1024u64.pow(3)
            && p.address_space_bytes == 8 * 1024u64.pow(3)
            && p.original_accounting_bytes == 6 * 1024u64.pow(3),
        "unchanged resource and physical target",
    )?;
    require(
        !p.release_accepted && !p.automatic_restart,
        "release or epoch cannot be promoted here",
    )?;
    require(
        p.original_matrix == "scenarios/v1/release_matrix.json"
            && p.original_matrix_sha256 == MATRIX_SHA
            && p.original_plan_sha256 == PLAN_SHA,
        "original binding",
    )?;
    require(
        file_sha(&root.join(&p.release_authority))? == PLAN_SHA
            && file_sha(&root.join(&p.original_matrix))? == MATRIX_SHA,
        "original product bytes changed",
    )?;
    require(
        p.nodes.len() == 16
            && p.nodes.iter().map(|n| n.max_attempts).sum::<u64>() == p.maximum_total_attempts,
        "node/attempt count",
    )?;
    let by: BTreeMap<_, _> = p.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    require(by.len() == p.nodes.len(), "duplicate node")?;
    let wip = p.nodes.iter().filter(|n| n.status == "IN_PROGRESS").count() as u64;
    require(wip <= p.maximum_work_in_progress, "WIP limit")?;
    for (i, n) in p.nodes.iter().enumerate() {
        require(
            n.id == format!("K{i:02}")
                && known(&n.status)
                && n.attempts_used <= n.max_attempts
                && n.max_attempts == if i == 0 || i == 15 { 1 } else { 2 },
            "node identity/status/attempt",
        )?;
        require(
            [
                &n.title,
                &n.question,
                &n.theory,
                &n.implementation,
                &n.experiment,
                &n.optimization,
                &n.gate,
                &n.failure,
                &n.python_port,
            ]
            .iter()
            .all(|x| !x.trim().is_empty()),
            "missing node contract",
        )?;
        let deps: Vec<_> = n.requires.iter().chain(&n.requires_terminal).collect();
        require(
            deps.iter().collect::<BTreeSet<_>>().len() == deps.len()
                && deps
                    .iter()
                    .all(|k| by.contains_key(k.as_str()) && k.as_str() < n.id.as_str()),
            "bad dependency or cycle",
        )?;
        if terminal(&n.status) {
            let e = n
                .evidence
                .as_deref()
                .ok_or("terminal node missing evidence")?;
            require(
                safe_relative(e) && root.join(e).is_file(),
                "terminal evidence unavailable",
            )?;
        } else {
            require(
                n.attempts_used < n.max_attempts,
                "nonterminal attempts exhausted",
            )?;
        }
        if passed(&n.status) || matches!(n.status.as_str(), "READY" | "IN_PROGRESS") {
            require(
                n.requires.iter().all(|k| passed(&by[k.as_str()].status))
                    && n.requires_terminal
                        .iter()
                        .all(|k| terminal(&by[k.as_str()].status)),
                "prerequisite mismatch",
            )?;
        }
    }
    let ready: Vec<_> = p
        .nodes
        .iter()
        .filter(|n| {
            matches!(n.status.as_str(), "PLANNED" | "READY")
                && n.requires.iter().all(|k| passed(&by[k.as_str()].status))
                && n.requires_terminal
                    .iter()
                    .all(|k| terminal(&by[k.as_str()].status))
        })
        .map(|n| n.id.as_str())
        .collect();
    let next: Vec<_> = ready
        .iter()
        .take((p.maximum_work_in_progress - wip) as usize)
        .collect();
    Ok(
        json!({"status":"VALID_SCIENCE_PLAN_NOT_RELEASE","version":p.version,"nodes":p.nodes.len(),
        "scoped_or_accepted":p.nodes.iter().filter(|n|passed(&n.status)).count(),"terminal":p.nodes.iter().filter(|n|terminal(&n.status)).count(),
        "attempts_used":p.nodes.iter().map(|n|n.attempts_used).sum::<u64>(),"attempts_limit":p.maximum_total_attempts,
        "ready":ready,"next":next,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"automatic_restart":false}),
    )
}
pub fn views(p: &Plan) -> Result<Vec<(&'static str, String)>> {
    let mut dot = String::from("digraph AKM3 {\n  rankdir=LR;\n  node [shape=box];\n");
    let mut mer = String::from("flowchart TD\n");
    let mut md = String::from("# AKM3 상세 노드 실행계획\n\n");
    for n in &p.nodes {
        let id = &n.id;
        let label = format!("{id} {} [{}]", n.title, n.status);
        let q = serde_json::to_string(&label).map_err(|e| e.to_string())?;
        dot += &format!("  {id} [label={q}];\n");
        mer += &format!("  {id}[{q}]\n");
        for k in &n.requires {
            dot += &format!("  {k} -> {id};\n");
            mer += &format!("  {k} --> {id}\n");
        }
        for k in &n.requires_terminal {
            dot += &format!("  {k} -> {id} [style=dashed,label=\"terminal\"];\n");
            mer += &format!("  {k} -. terminal .-> {id}\n");
        }
        let deps = |d: &Vec<String>| {
            if d.is_empty() {
                "없음".into()
            } else {
                d.join(", ")
            }
        };
        md+=&format!("## {id} {}\n- 선행: {}; terminal: {}\n- 상태: {}; 사용 시도: {}/{}\n- 연구 질문: {}\n- 이론 및 증명: {}\n- 구현: {}\n- 실제 실험: {}\n- 최적화 연구: {}\n- 완료 기준: {}\n- 실패·중단: {}\n- Python 전환 범위: {}\n\n",n.title,deps(&n.requires),deps(&n.requires_terminal),n.status,n.attempts_used,n.max_attempts,n.question,n.theory,n.implementation,n.experiment,n.optimization,n.gate,n.failure,n.python_port);
    }
    dot += "}\n";
    Ok(vec![
        ("DAG.dot", dot),
        ("DAG.mmd", mer),
        ("NODES_KO.md", format!("{}\n", md.trim_end())),
    ])
}
pub fn command(root: &Path, mode: &str) -> Result<Value> {
    let p = load(root)?;
    let result = validate(&p, root)?;
    match mode {
        "next" => {}
        "validate" | "render" => {
            for (name, content) in views(&p)? {
                let path = root.join("docs/akm3").join(name);
                if mode == "render" {
                    std::fs::write(&path, &content).map_err(|e| e.to_string())?;
                } else {
                    require(
                        std::fs::read_to_string(&path).map_err(|e| e.to_string())? == content,
                        &format!("stale generated view {name}"),
                    )?;
                }
            }
        }
        _ => return Err("plan mode must be validate, next or render".into()),
    }
    Ok(result)
}
