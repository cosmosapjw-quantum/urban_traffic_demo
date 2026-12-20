//! C04 offline historical parity audit: replays all 14 frozen Q13 arms x 28,613 trips
//! through BOTH `ExPostGraph::replay_path` and `CertifiedTdspGraph::replay_path` (801,164 replays),
//! checks zero bit mismatches, zero false Exact claims, zero inverted intervals, and re-aggregates
//! the frozen Q13 policy JSON via `metroflow-q13-compare` and `metroflow-q13-policy`.
#[allow(dead_code)]
#[path = "metroflow-q13-compare.rs"]
mod compare;
#[allow(dead_code)]
#[path = "metroflow-q13-policy.rs"]
mod policy;

use metroflow_control::{
    file_sha,
    q10_gate::read_strict_json as read,
    q10_tdsp::{CertifiedTdspGraph, SolveStatus, TripSolveResult},
    q10_theory::{load_outward_cars, ExPostGraph, PathDomain},
    q13_gate, require, Result,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct StreamRow {
    route: TripSolveResult,
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn io<T>(v: std::io::Result<T>) -> Result<T> {
    v.map_err(|e| e.to_string())
}

fn unpack(raw: &Path, id: &str, dst: &Path) -> Result<()> {
    let input = io(fs::File::open(raw.join(format!("{id}.zst"))))?;
    io(zstd::stream::copy_decode(input, io(fs::File::create(dst))?))
}

fn pstr(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    require(
        args.len() == 2 && args[0] == "--root",
        "usage: metroflow-q14-old-parity --root REPO_ROOT",
    )?;
    let root = Path::new(&args[1]);
    let raw = root.join(q13_gate::A).join("raw");
    let c06 = root.join(q13_gate::Q).join("C06/1");
    q13_gate::inventory(&raw, &raw.join("SHA256SUMS"))?;

    let tmp = std::env::temp_dir().join(format!(
        "metroflow-q14-c04-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    io(fs::create_dir(&tmp))?;
    let _scratch = Scratch(tmp.clone());
    for sub in ["witness", "comparisons", "arm"] {
        io(fs::create_dir(tmp.join(sub)))?;
    }
    for side in ["on.json", "off.json"] {
        io(fs::copy(raw.join(side), tmp.join("witness").join(side)))?;
    }
    let manifest = tmp.join("manifest.json");
    let man_id = io(fs::read_to_string(raw.join("manifest")))?;
    unpack(&raw, man_id.trim(), &manifest)?;
    require(
        file_sha(&manifest)? == metroflow_control::q10_perf_verify::COARSE_MANIFEST_SHA256,
        "wrong city manifest",
    )?;

    let mut keys = BTreeMap::new();
    for line in io(fs::read_to_string(c06.join("keys.tsv")))?.lines() {
        let (label, key) = line.split_once('\t').ok_or("bad key")?;
        require(
            keys.insert(label.to_string(), key.to_string()).is_none(),
            "duplicate stream key",
        )?;
    }
    let mut arms = BTreeMap::new();
    for line in io(fs::read_to_string(raw.join("arms.tsv")))?.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        require(
            fields.len() == 3
                && arms
                    .insert(
                        fields[0].to_owned(),
                        (fields[1].to_owned(), fields[2].to_owned()),
                    )
                    .is_none(),
            "bad arm row",
        )?;
    }
    require(arms.len() == 14 && keys.len() == 28, "incomplete frozen campaign")?;
    for set in ["q09", "q10", "fresh"] {
        let fixed = &arms.get(&format!("{set}-fixed")).ok_or("fixed arm")?.0;
        unpack(&raw, fixed, &tmp.join(format!("{set}.csv")))?;
    }

    let mut paired_rows = 0u64;
    let mut dual_api_replays = 0u64;
    let mut bit_mismatches = 0u64;
    let mut false_exact = 0u64;
    let mut inverted_intervals = 0u64;
    let mut arm_stats = Vec::new();

    for (label, (trips_sha, traj_sha)) in arms {
        let (set, arm) = label.split_once('-').ok_or("arm label")?;
        let dir = tmp.join("arm");
        let trips_p = dir.join("trips.csv");
        let traj_p = dir.join("link_traj.json");
        unpack(&raw, &trips_sha, &trips_p)?;
        unpack(&raw, &traj_sha, &traj_p)?;

        let ex_graph = ExPostGraph::load(&manifest, &traj_p)?;
        let cg_graph = CertifiedTdspGraph::from_expost(&ex_graph)?;
        let trips = load_outward_cars(&trips_p)?;
        require(trips.len() == 28_613, "unexpected cohort size")?;

        let mut arm_replays = 0u64;
        for kind in ["legacy", "candidate"] {
            let key = keys
                .remove(&format!("{label}-{kind}"))
                .ok_or("missing stream key")?;
            let dst = tmp.join(kind);
            unpack(&raw, &key, &dst)?;
            let reader = BufReader::new(io(fs::File::open(&dst))?);
            let mut count = 0usize;
            for line in reader.lines() {
                let row: StreamRow = serde_json::from_str(&io(line)?).map_err(|e| e.to_string())?;
                let r = &row.route;
                let t = &trips[count];
                require(r.trip_id == count && r.domain == PathDomain::SimpleCell, "row id mismatch")?;
                let ex_cost =
                    ex_graph.replay_path(&r.incumbent_path, t.first, t.last, t.offer, r.domain)?;
                let cg_cost =
                    cg_graph.replay_path(&r.incumbent_path, t.first, t.last, t.offer, r.domain)?;
                if ex_cost.to_bits() != cg_cost.to_bits()
                    || cg_cost.to_bits() != r.upper_s.to_bits()
                    || cg_cost.to_bits() != r.replay_cost_s.to_bits()
                {
                    bit_mismatches += 1;
                }
                if r.lower_s > r.upper_s || r.lower_s < 0.0 || r.status == SolveStatus::Unreachable {
                    inverted_intervals += 1;
                }
                if r.status.is_exact() && r.lower_s != r.upper_s {
                    false_exact += 1;
                }
                count += 1;
                arm_replays += 1;
            }
            require(count == 28_613, "short stream")?;
        }
        paired_rows += 28_613;
        dual_api_replays += arm_replays;

        if set == "fresh" {
            let day = tmp.join("fresh").join(arm);
            io(fs::create_dir_all(&day))?;
            unpack(&raw, &format!("day-{arm}"), &day.join("day.json"))?;
        }
        let v = compare::evaluate(&[
            pstr(&manifest),
            pstr(&dir),
            pstr(&tmp.join(format!("{set}.csv"))),
            pstr(&tmp.join("legacy")),
            pstr(&tmp.join("candidate")),
            pstr(&tmp.join("q09.csv")),
        ])?;
        require(
            v["trips_sha256"] == trips_sha && v["trajectory_sha256"] == traj_sha,
            "input digest mismatch",
        )?;
        false_exact += v["refuted_prior_exact_ids"]
            .as_array()
            .map_or(0, |a| a.len() as u64);
        io(fs::write(
            tmp.join("comparisons").join(format!("{label}.json")),
            v.to_string(),
        ))?;
        arm_stats.push(json!({
            "arm": label,
            "trips": 28613,
            "dual_api_replays": arm_replays,
            "trips_sha256": trips_sha,
            "trajectory_sha256": traj_sha,
            "graph_digest": cg_graph.graph_digest(),
            "all_fifo": cg_graph.all_fifo()
        }));
    }

    let policy_val: Value = policy::evaluate(&[
        pstr(&tmp),
        pstr(&root.join("results/q10_release_recovery/C06/2/policy.json")),
    ])?;
    let expected_policy = read(&c06.join("policy.json"))?;
    let policy_exact_match = policy_val == expected_policy;
    require(
        policy_exact_match
            && policy_val["criteria_met"] == true
            && bit_mismatches == 0
            && false_exact == 0
            && inverted_intervals == 0,
        "C04 historical parity gate failed",
    )?;

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "schema": "metroflow.q14.c04_old_input_parity.v1",
            "arms_checked": arm_stats.len(),
            "paired_rows": paired_rows,
            "dual_api_replays": dual_api_replays,
            "bit_mismatches": bit_mismatches,
            "false_exact": false_exact,
            "inverted_intervals": inverted_intervals,
            "policy_reaggregation_exact_match": policy_exact_match,
            "policy_comparisons": policy_val["fresh"]["comparisons"],
            "arms": arm_stats
        }))
        .map_err(|e| e.to_string())?
    );
    Ok(())
}
