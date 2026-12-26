//! Q14 (v1.5.3) raw-reaggregating release gate.
//!
//! Preserves v1.5.2 (`artifacts/q14_release/PLAN_1_5_2.json`) and Q13 historical
//! receipts verbatim while keeping candidate verification strictly separate from
//! `--require-approved` production approval (`V03`). Re-aggregates raw fields from
//! C04, C08/2, C09/1, C10/1, live Defect 1 & 2 invariants, `events.tsv` DAG replay,
//! host-path hygiene, and non-circular `candidate.sha256`.
use crate::{
    file_sha,
    q10_gate::read_strict_json,
    q10_tdsp::{CertifiedTdspGraph, SolveBudget, SolveStatus, TripQuery},
    q10_theory::{ExPostGraph, PathDomain},
    q13_gate, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fs,
    path::Path,
};

pub const A: &str = "artifacts/q14_release";
pub const Q: &str = "results/q14_release";
pub const PRIOR: &str = "artifacts/q14_release/PLAN_1_5_2.json";
pub const PREVIOUS_SHA: &str =
    "3716cc3a0000babb2a0e1cd4cc8dd944be93ebda725800dbe197eaaa12b58a5e";
pub const CANDIDATE_FILE: &str = "artifacts/q14_release/candidate.sha256";
pub const APPROVAL_FILE: &str = "artifacts/q14_release/approval.json";
pub const DAG_FILE: &str = "docs/qim/q14_release_20261220/DAG.tsv";
pub const EVENTS_FILE: &str = "results/q14_release/events.tsv";

const FORBIDDEN_IN_CANDIDATE_EXACT: &[&str] = &[
    "artifacts/q14_release/candidate.sha256",
    "artifacts/q14_release/approval.json",
    "docs/qim/PLAN.json",
    "docs/qim/RESEARCH_SSOT_KO.md",
    "docs/qim/RELEASE_NOTES_v1.5.3_KO.md",
    "results/q14_release/events.tsv",
    "results/q14_release/C10/1/report.md",
];
const FORBIDDEN_IN_CANDIDATE_PREFIXES: &[&str] = &[
    "results/q14_release/V01/",
    "results/q14_release/V02/",
    "results/q14_release/V03/",
    "results/q14_release/P01/",
    "results/q14_release/P02/",
    "results/q14_release/P03/",
];

const PRE_FREEZE_NODES: &[&str] = &[
    "B00", "B01", "B02", "B03", "R01", "R02", "R03", "R04", "R05", "R06", "R07", "R08", "R09",
    "R10", "C01", "C02", "C03", "C04", "C05", "C06", "C07", "C08", "C09",
];
const APPROVAL_NODES: &[&str] = &["C10", "V01", "V02"];

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn is_forbidden_candidate_entry(name: &str) -> bool {
    FORBIDDEN_IN_CANDIDATE_EXACT.contains(&name)
        || FORBIDDEN_IN_CANDIDATE_PREFIXES
            .iter()
            .any(|p| name.starts_with(p))
        || (name.starts_with("results/q14_release/C10/") && name.ends_with("/report.md"))
}

pub fn inventory(root: &Path, path: &Path) -> Result<usize> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q14 inventory")?;
        require(
            !is_forbidden_candidate_entry(name),
            &format!("circular/post-freeze entry forbidden in candidate.sha256: {name}"),
        )?;
        require(
            is_hex64(sha)
                && !name.is_empty()
                && !name.starts_with('/')
                && !name.contains("..")
                && found.insert(name)
                && file_sha(&root.join(name))? == sha,
            &format!("duplicate or changed Q14 evidence {name}"),
        )?;
    }
    require(!found.is_empty(), "empty Q14 inventory")?;
    Ok(found.len())
}

fn contains_leaked_host_path(text: &str) -> bool {
    for prefix in ["/home/", "/mnt/"] {
        let mut rest = text;
        while let Some(pos) = rest.find(prefix) {
            let after = &rest[pos + prefix.len()..];
            if after
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                return true;
            }
            rest = after;
        }
    }
    false
}

fn scan_host_paths_dir(dir: &Path, hits: &mut Vec<String>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let p = entry.path();
        if p.is_dir() {
            scan_host_paths_dir(&p, hits)?;
        } else if p.is_file() {
            if let Ok(text) = fs::read_to_string(&p) {
                if contains_leaked_host_path(&text) {
                    hits.push(p.display().to_string());
                }
            }
        }
    }
    Ok(())
}

fn check_no_host_paths(root: &Path) -> Result<()> {
    let mut hits = Vec::new();
    scan_host_paths_dir(&root.join(Q), &mut hits)?;
    scan_host_paths_dir(&root.join(A), &mut hits)?;
    let rn = root.join("docs/qim/RELEASE_NOTES_v1.5.3_KO.md");
    if rn.is_file() {
        if let Ok(text) = fs::read_to_string(&rn) {
            if contains_leaked_host_path(&text) {
                hits.push(rn.display().to_string());
            }
        }
    }
    require(
        hits.is_empty(),
        &format!("host path leaked in release artifact(s): {}", hits.join(", ")),
    )
}

fn load_dag_dependents(root: &Path) -> Result<(Vec<String>, BTreeMap<String, Vec<String>>)> {
    let text = fs::read_to_string(root.join(DAG_FILE)).map_err(|e| format!("read DAG.tsv: {e}"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty DAG.tsv")?;
    require(header == "id\tdeps\ttitle", "unexpected DAG.tsv header")?;
    let mut nodes = Vec::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        require(cols.len() == 3, &format!("bad DAG row: {line}"))?;
        let id = cols[0].to_owned();
        nodes.push(id.clone());
        dependents.entry(id.clone()).or_default();
        if cols[1] != "-" {
            for dep in cols[1].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                dependents.entry(dep.to_owned()).or_default().push(id.clone());
            }
        }
    }
    Ok((nodes, dependents))
}

fn replay_events(root: &Path) -> Result<BTreeMap<String, (u64, String)>> {
    let (nodes, dependents) = load_dag_dependents(root)?;
    let node_set: BTreeSet<&str> = nodes.iter().map(String::as_str).collect();
    let ev_text =
        fs::read_to_string(root.join(EVENTS_FILE)).map_err(|e| format!("read events.tsv: {e}"))?;
    let mut next_attempt: BTreeMap<String, u64> = BTreeMap::new();
    let mut active_pass: BTreeMap<String, (u64, String)> = BTreeMap::new();
    for raw in ev_text.lines().filter(|l| !l.trim().is_empty()) {
        let cols: Vec<&str> = raw.split('\t').collect();
        require(cols.len() == 4, &format!("malformed events.tsv row: {raw}"))?;
        let (id, att_s, state, sha) = (cols[0], cols[1], cols[2], cols[3]);
        require(node_set.contains(id), &format!("unknown DAG node in events.tsv: {id}"))?;
        let att: u64 = att_s
            .parse()
            .map_err(|_| format!("bad attempt number in events.tsv: {raw}"))?;
        let expected_att = next_attempt.get(id).copied().unwrap_or(1);
        require(
            att == expected_att,
            &format!("non-sequential attempt for {id}: got {att}, want {expected_att}"),
        )?;
        next_attempt.insert(id.to_owned(), att + 1);
        require(
            matches!(state, "PASS" | "FAIL" | "BLOCKED" | "REOPEN"),
            &format!("invalid state in events.tsv: {state}"),
        )?;
        require(is_hex64(sha), &format!("invalid report sha in events.tsv: {sha}"))?;
        let report_path = root.join(format!("{Q}/{id}/{att}/report.md"));
        let report_txt = fs::read_to_string(&report_path)
            .map_err(|e| format!("missing report {}: {e}", report_path.display()))?;
        let first_line = report_txt.lines().next().unwrap_or("");
        require(
            first_line == format!("# {id} {att} {state}"),
            &format!("report header mismatch for {id} {att}: got {first_line:?}"),
        )?;
        require(
            file_sha(&report_path)? == sha,
            &format!("report SHA mismatch for {id} {att}"),
        )?;
        if state == "PASS" {
            active_pass.insert(id.to_owned(), (att, sha.to_owned()));
        } else {
            // Invalidate this node and every transitive DAG descendant.
            let mut q = VecDeque::new();
            let mut seen = BTreeSet::new();
            q.push_back(id.to_owned());
            seen.insert(id.to_owned());
            while let Some(cur) = q.pop_front() {
                active_pass.remove(&cur);
                if let Some(children) = dependents.get(&cur) {
                    for ch in children {
                        if seen.insert(ch.clone()) {
                            q.push_back(ch.clone());
                        }
                    }
                }
            }
        }
    }
    Ok(active_pass)
}

fn check_live_defects_1_and_2() -> Result<()> {
    // Defect 1: CertifiedTdspGraph immutable rebuild & generation safety.
    let make_ex = |succ: Vec<Vec<u32>>, free: Vec<f64>, cell: usize, a: f64, b: f64| -> ExPostGraph {
        let n = free.len();
        let mut windows = vec![vec![]; n];
        windows[cell].push((a, b, 0.0));
        let mut bin_delays = vec![HashMap::new(); 1440];
        bin_delays[0].insert((n - 1) as u32, 100.0);
        ExPostGraph {
            n_cells: n,
            n_turns: succ.iter().map(Vec::len).sum(),
            succ,
            car_free: free,
            v_car: 10.0,
            windows,
            bin_delays,
            n_windows: 1,
            n_delay_entries: 1,
        }
    };
    let four_cells = || {
        make_ex(
            vec![vec![1, 2], vec![3], vec![1], vec![]],
            vec![1.0, 1.0, 59.0, 1.0],
            3,
            61.0,
            200.0,
        )
    };
    let g1 = four_cells();
    let mut cg = CertifiedTdspGraph::from_expost(&g1)?;
    let d1 = cg.graph_digest().to_owned();
    let h1 = cg.reverse_h_free_with_next(3);
    let mut invalid = g1.clone();
    invalid.car_free[1] = f64::NAN;
    require(cg.rebuild_from_expost(&invalid).is_err(), "defect1: invalid rebuild must fail")?;
    require(cg.generation() == 1 && cg.graph_digest() == d1, "defect1: failed rebuild altered state")?;
    let mut g2 = four_cells();
    g2.windows[3].clear();
    g2.n_windows = 0;
    cg.rebuild_from_expost(&g2)?;
    let r2 = cg
        .solve_batch(
            &[TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 }],
            PathDomain::SimpleCell,
            SolveBudget::default(),
        )?
        .remove(0);
    require(
        cg.generation() == 2 && r2.status == SolveStatus::Exact && r2.lower_s == 62.0 && r2.upper_s == 62.0,
        "defect1: rebuilt graph failed Exact 62.0 check",
    )?;
    let mut sc = crate::q10_tdsp::TdspScratch::new(cg.n_cells());
    require(
        cg.solve_trip_with_hfree(
            TripQuery { trip_id: 0, start: 0, target: 3, t0: 0.0 },
            PathDomain::SimpleCell,
            &h1,
            SolveBudget::default(),
            &mut sc,
        )
        .is_err(),
        "defect1: cross-generation ReverseHFree must be rejected",
    )?;

    // Defect 2: unified half-open closure rounding (160.0 s 3-way bit parity).
    let t0 = 1.0 - 2.0f64.powi(-48);
    let b = 59.0_f64.next_down();
    let ex = make_ex(vec![vec![1], vec![]], vec![1.0, 1.0], 0, 0.0, b);
    let cg2 = CertifiedTdspGraph::from_expost(&ex)?;
    let c_old = ex.replay_path(&[0, 1], 0, 1, t0, PathDomain::SimpleCell)?;
    let c_new = cg2.replay_path(&[0, 1], 0, 1, t0, PathDomain::SimpleCell)?;
    let expected = ((b + 1.0) + 1.0 + 100.0) - t0;
    require(
        c_old.to_bits() == c_new.to_bits()
            && c_new.to_bits() == expected.to_bits()
            && c_new == 160.0,
        "defect2: 160.0 s closure rounding parity failed",
    )?;
    Ok(())
}

fn check_c04_parity(root: &Path) -> Result<()> {
    let p = read_strict_json(&root.join(format!("{Q}/C04/1/old-input-parity.json")))?;
    let arms = p["arms"].as_array().ok_or("C04 missing arms array")?;
    require(arms.len() == 14, "C04 expected 14 arms")?;
    let mut sum_pairs = 0u64;
    let mut sum_replays = 0u64;
    for a in arms {
        let tr = a["trips"].as_u64().ok_or("C04 arm trips")?;
        let dr = a["dual_api_replays"].as_u64().ok_or("C04 arm dual_api_replays")?;
        require(tr == 28_613 && dr == 2 * tr, "C04 arm row/replay count mismatch")?;
        sum_pairs += tr;
        sum_replays += dr;
    }
    require(
        sum_pairs == 400_582
            && sum_replays == 801_164
            && p["arms_checked"] == 14
            && p["paired_rows"] == sum_pairs
            && p["dual_api_replays"] == sum_replays
            && p["bit_mismatches"] == 0
            && p["false_exact"] == 0
            && p["inverted_intervals"] == 0
            && p["policy_reaggregation_exact_match"] == true,
        "C04 raw re-aggregation failed",
    )
}

fn check_c08_service_and_drain(root: &Path) -> Result<()> {
    let design_txt = fs::read_to_string(root.join(format!("{Q}/R06/1/design.tsv")))
        .map_err(|e| format!("read design.tsv: {e}"))?;
    let mut dlines = design_txt.lines().filter(|l| !l.trim().is_empty());
    let _dh = dlines.next().ok_or("empty design.tsv")?;
    let mut design: BTreeMap<(String, String), (u64, u64, u64, String)> = BTreeMap::new();
    for l in dlines {
        let c: Vec<&str> = l.split('\t').collect();
        require(c.len() == 12, "bad design.tsv row")?;
        let denom: u64 = c[7].parse().map_err(|_| "bad denom")?;
        let min_c: u64 = c[8].parse().map_err(|_| "bad min_completed")?;
        let max_s: u64 = c[9].parse().map_err(|_| "bad max_stranded")?;
        design.insert((c[0].to_owned(), c[1].to_owned()), (denom, min_c, max_s, c[10].to_owned()));
    }
    require(design.len() == 12, "expected 12 design rows")?;

    let svc_txt = fs::read_to_string(root.join(format!("{Q}/C08/2/service.tsv")))
        .map_err(|e| format!("read C08/2/service.tsv: {e}"))?;
    let mut slines = svc_txt.lines().filter(|l| !l.trim().is_empty());
    let header = slines.next().ok_or("empty service.tsv")?;
    let cols_h: Vec<&str> = header.split('\t').collect();
    let idx = |name: &str| -> Result<usize> {
        cols_h
            .iter()
            .position(|&h| h == name)
            .ok_or_else(|| format!("missing service.tsv column {name}"))
    };
    let (i_arm, i_grid, i_locked, i_treq, i_tcomp, i_tstr, i_cons, i_fifo, i_sha, i_rc) = (
        idx("arm")?,
        idx("grid")?,
        idx("locked_end")?,
        idx("transit_requested")?,
        idx("transit_completed")?,
        idx("transit_stranded")?,
        idx("cons_viol")?,
        idx("fifo_viol")?,
        idx("state_digest")?,
        idx("exit_code")?,
    );
    let mut seen = BTreeSet::new();
    for line in slines {
        let c: Vec<&str> = line.split('\t').collect();
        require(c.len() == cols_h.len(), "malformed service.tsv row")?;
        let key = (c[i_arm].to_owned(), c[i_grid].to_owned());
        let (denom, min_c, max_s, lock_req) = design
            .get(&key)
            .ok_or_else(|| format!("unexpected service.tsv arm {key:?}"))?;
        require(seen.insert(key.clone()), &format!("duplicate service.tsv arm {key:?}"))?;
        let rc: i64 = c[i_rc].parse().map_err(|_| "bad exit_code")?;
        let locked: u64 = c[i_locked].parse().map_err(|_| "bad locked_end")?;
        let treq: u64 = c[i_treq].parse().map_err(|_| "bad transit_requested")?;
        let tcomp: u64 = c[i_tcomp].parse().map_err(|_| "bad transit_completed")?;
        let tstr: u64 = c[i_tstr].parse().map_err(|_| "bad transit_stranded")?;
        let cons: u64 = c[i_cons].parse().map_err(|_| "bad cons_viol")?;
        let fifo: u64 = c[i_fifo].parse().map_err(|_| "bad fifo_viol")?;
        require(rc == 0 && is_hex64(c[i_sha]), &format!("service row bad rc/sha {key:?}"))?;
        require(treq == *denom && *denom == 30_020, &format!("wrong transit denominator {key:?}: {treq}"))?;
        require(cons == 0 && fifo == 0, &format!("conservation/FIFO violation in {key:?}"))?;
        if lock_req == "0" {
            require(locked == 0, &format!("unexpected lock in {key:?}: {locked}"))?;
        } else if lock_req == ">0" {
            require(locked > 0, &format!("negative control failed to lock in {key:?}"))?;
        }
        require(
            (tcomp as u128) * 1000 >= *min_c as u128,
            &format!("transit completion below threshold in {key:?}: {tcomp}/{treq}"),
        )?;
        require(
            (tstr as u128) * 1000 <= *max_s as u128,
            &format!("transit stranded above threshold in {key:?}: {tstr}/{treq}"),
        )?;
    }
    require(seen.len() == 12, "C08/2/service.tsv must have all 12 arms")?;

    let drain = read_strict_json(&root.join(format!("{Q}/C08/2/drain.json")))?;
    let arms = drain["arms"].as_object().ok_or("drain.json missing arms")?;
    for key in ["mixed_closure_coarse", "mixed_closure_fine"] {
        let d = arms.get(key).ok_or_else(|| format!("drain.json missing {key}"))?;
        require(
            d["permanently_blocked"].as_u64() == Some(0)
                && d["physical_cycles_at_drain_end"].as_u64() == Some(0)
                && d["conservation_ok"] == true
                && d["qim_check_ok"] == true,
            &format!("repaired drain failed for {key}"),
        )?;
    }
    for key in ["mixed_closure_legacy_off_coarse", "mixed_closure_legacy_off_fine"] {
        let d = arms.get(key).ok_or_else(|| format!("drain.json missing control {key}"))?;
        require(
            d["permanently_blocked"].as_u64().unwrap_or(0) > 0
                && d["physical_cycles_at_drain_end"].as_u64().unwrap_or(0) > 0,
            &format!("negative control drain must remain locked for {key}"),
        )?;
    }
    Ok(())
}

fn check_c09_integration(root: &Path) -> Result<()> {
    // Combined + 96-frame dual views + 1t==8t + 43,200 s restart + River LUTI.
    let comb = read_strict_json(&root.join(format!("{Q}/C09/1/combined.json")))?;
    let sp = comb["spatial_replay_and_python_frontend_audit"]
        .as_object()
        .ok_or("combined.json missing spatial audit")?;
    for view in ["combined_dyadic_causal_dedicated", "default_product"] {
        let v = sp.get(view).ok_or_else(|| format!("missing spatial view {view}"))?;
        let pa = &v["python_stdlib_audit"];
        let unobs = pa["unobserved_digest_times_s"]
            .as_array()
            .ok_or("missing unobserved_digest_times_s")?;
        require(
            pa["frames_observed"].as_u64() == Some(96)
                && unobs.is_empty()
                && pa["audit_language"] == "rust"
                && pa["frontend_scientific_imports"].as_u64() == Some(0)
                && pa["checked_frames"]["first_900s"]["time_s"].as_f64() == Some(900.0)
                && pa["checked_frames"]["first_900s"]["raw_ledger_mismatches"].as_u64() == Some(0)
                && pa["checked_frames"]["last_86400s"]["time_s"].as_f64() == Some(86400.0)
                && pa["checked_frames"]["last_86400s"]["frame_index"].as_u64() == Some(95)
                && pa["checked_frames"]["last_86400s"]["raw_ledger_mismatches"].as_u64() == Some(0),
            &format!("spatial 96-frame audit failed for {view}"),
        )?;
    }
    let cd = &comb["product_mode_matrix_feeder_2160_100k_86400s"]["combined_dyadic_causal_dedicated"];
    let t1_86400 = cd["threads_1_vs_8_parity"]["t1_86400s_sha256"].as_str().ok_or("t1 sha")?;
    let t8_86400 = cd["threads_1_vs_8_parity"]["t8_86400s_sha256"].as_str().ok_or("t8 sha")?;
    let t1_43200 = cd["threads_1_vs_8_parity"]["t1_43200s_sha256"].as_str().ok_or("t1 43200 sha")?;
    let t8_43200 = cd["threads_1_vs_8_parity"]["t8_43200s_sha256"].as_str().ok_or("t8 43200 sha")?;
    let sv_43200 = cd["restart_43200s_parity"]["save_43200s_sha256"].as_str().ok_or("save sha")?;
    let rs_86400 = cd["restart_43200s_parity"]["resume_86400s_sha256"].as_str().ok_or("resume sha")?;
    require(
        t1_86400 == t8_86400
            && t1_43200 == t8_43200
            && sv_43200 == t1_43200
            && rs_86400 == t1_86400
            && cd["run_1t"]["conservation"]["bus_completed"].as_u64() == Some(30_020)
            && cd["run_1t"]["conservation"]["bus_stranded"].as_u64() == Some(0)
            && cd["run_1t"]["physics_audit"]["conservation_violations"].as_u64() == Some(0)
            && cd["run_1t"]["physics_audit"]["fifo_violations"].as_u64() == Some(0),
        "combined.json determinism/restart/conservation failed",
    )?;
    let luti = &comb["accessibility_development_next_demand_luti_coupling"];
    require(
        luti["luti_summary"]["status"] == "APPLIED"
            && luti["luti_summary"]["placed"].as_u64() == Some(1_000)
            && luti["luti_summary"]["pending"].as_u64() == Some(0)
            && luti["next_demand_3600s_smoke"]["physics_audit"]["conservation_violations"].as_u64() == Some(0),
        "combined.json LUTI coupling failed",
    )?;

    // Matrix: 3-city 86,400 s contract + 15 CFL + 3-grid routing + service.
    let mat = read_strict_json(&root.join(format!("{Q}/C09/1/matrix.json")))?;
    let tc = mat["three_city_original_contract"].as_object().ok_or("missing 3-city contract")?;
    for city in ["river_weekday_s17", "coastal_weekend_s41", "valley_weekday_s7"] {
        let c = tc.get(city).ok_or_else(|| format!("missing 3-city {city}"))?;
        require(
            c["horizon_s"].as_f64() == Some(86400.0)
                && c["repeats_3_bit_identical"] == true
                && c["restart_28800_to_86400_bit_identical"] == true
                && c["max_repeat_wall_s"].as_f64().is_some_and(|w| w <= 7200.0)
                && c["max_repeat_peak_rss_bytes"].as_u64().is_some_and(|r| r <= 8 * 1024 * 1024 * 1024),
            &format!("3-city contract failed for {city}"),
        )?;
    }
    require(
        mat["cfl_4city_4grid_15pairs"]["passed_pairs"].as_u64() == Some(15)
            && mat["cfl_4city_4grid_15pairs"]["total_conservation_violations"].as_u64() == Some(0)
            && mat["cfl_4city_4grid_15pairs"]["total_fifo_violations"].as_u64() == Some(0)
            && mat["routing_3grid_125_0625_03125"]["all_locked_end_zero"] == true
            && mat["routing_3grid_125_0625_03125"]["all_ledger_63884_conserved"] == true
            && mat["service_2x2_factorial_125_0625"]["mixed_closure_restart_43200_bit_identical"] == true
            && mat["service_2x2_factorial_125_0625"]["dedicated_closure_restart_43200_bit_identical"] == true
            && mat["service_2x2_factorial_125_0625"]["legacy_off_negative_control_locked"] == true,
        "matrix.json raw re-aggregation failed",
    )?;

    // Policy: finite fresh uncontrolled_q08_enroute_on + positive branch-active witness.
    let pol = read_strict_json(&root.join(format!("{Q}/C09/1/policy.json")))?;
    let uon = &pol["fresh_q10_c04_engine_evaluation"]["arms"]["uncontrolled_q08_enroute_on"];
    let ub = uon["outward_28613"]["mean_regret_ub_s"].as_f64().ok_or("policy unctrl ub")?;
    require(
        uon["locked_end"].as_u64() == Some(0)
            && uon["on_road_end"].as_u64() == Some(0)
            && uon["enroute_switches_outward"].as_u64().unwrap_or(0) > 0
            && ub.is_finite()
            && pol["branch_active_enroute_control_cases"]["causal_spillback_midtrip_closure_witness"]["enroute_on_switches_positive"] == true,
        "policy.json raw re-aggregation failed",
    )?;

    // Morphology & LOTO.
    let loto = read_strict_json(&root.join(format!("{Q}/C09/1/loto.json")))?;
    let lk = &loto["leakage_injection_audit"];
    require(
        loto["sweep_50_prod"]["passed"].as_u64() == loto["sweep_50_prod"]["requested"].as_u64()
            && loto["sweep_50_prod"]["corridor_violations_total"].as_u64() == Some(0)
            && loto["loto_109x2_town_clustered"]["failed_v21_count"].as_u64() == Some(0)
            && loto["loto_109x2_town_clustered"]["total_realizations"].as_u64() == Some(218)
            && loto["flagship_24h_prod_city"]["repeat_bit_identical"] == true
            && loto["flagship_24h_prod_city"]["restart_bit_identical"] == true
            && loto["flagship_24h_prod_city"]["on_road_end"].as_u64() == Some(0)
            && lk["leaked_all_towns_cal_sha256"] != lk["loto_excluded_town_cal_sha256"],
        "loto.json raw re-aggregation failed",
    )?;
    Ok(())
}

fn check_c10_profile(root: &Path) -> Result<()> {
    let prof = read_strict_json(&root.join(format!("{Q}/C10/1/profile.json")))?;
    let lanes = prof["lanes"].as_object().ok_or("profile.json missing lanes")?;
    let want_slots = ["0A", "1B", "2B", "3A", "4A", "5B", "6P"];
    let rss_lim = 4u64 * 1024 * 1024 * 1024;
    for lane_name in ["coarse", "fine"] {
        let lane = lanes.get(lane_name).ok_or_else(|| format!("profile missing lane {lane_name}"))?;
        require(
            lane["physical_parity_A_vs_B_verified"] == true
                && lane["v153_terminal_86400_observed_verified"] == true,
            &format!("profile lane {lane_name} missing physical/terminal-86400 parity verification"),
        )?;
        let runs = lane["runs"].as_array().ok_or("profile lane missing runs")?;
        require(runs.len() == 7, &format!("profile lane {lane_name} expected 7 runs"))?;
        let mut ref_a_states: Option<&Value> = None;
        let mut ref_b_states: Option<&Value> = None;
        for (r, want_slot) in runs.iter().zip(want_slots.iter()) {
            let slot = r["slot"].as_str().ok_or("run missing slot")?;
            require(slot == *want_slot, &format!("profile lane {lane_name} unexpected slot {slot}"))?;
            let idle = r["idle_fraction"].as_f64().unwrap_or(0.0);
            require(idle >= 0.75, &format!("profile {lane_name} {slot} idle {idle} < 0.75"))?;
            let states = &r["states"];
            require(states.as_array().is_some_and(|a| a.len() == 4), "profile states len != 4")?;
            if slot.ends_with('A') {
                if let Some(ra) = ref_a_states {
                    require(states == ra, &format!("profile {lane_name} {slot} A-group state digest diverged"))?;
                } else {
                    ref_a_states = Some(states);
                }
            } else if slot.ends_with('B') {
                if let Some(rb) = ref_b_states {
                    require(states == rb, &format!("profile {lane_name} {slot} B-group state digest diverged"))?;
                } else {
                    ref_b_states = Some(states);
                }
            } else if slot == "6P" {
                require(
                    r["locked_end"].as_u64() == Some(0) && r["on_road_end"].as_u64() == Some(0),
                    &format!("profile {lane_name} 6P did not finish clean (locked_end/on_road_end)"),
                )?;
                if r["cycle_guard_holds"].as_u64() == Some(0) {
                    let ra = ref_a_states.ok_or("profile missing 0A reference before 6P")?;
                    require(states == ra, &format!("profile {lane_name} 6P holds==0 diverged from A"))?;
                }
            }
            if !slot.ends_with('A') {
                let wall = r["wall_s"].as_f64().unwrap_or(f64::INFINITY);
                let rss = r["peak_rss_bytes"].as_u64().unwrap_or(u64::MAX);
                require(
                    wall < 600.0 && rss < rss_lim,
                    &format!("profile {lane_name} {slot} exceeded design budget: wall={wall} rss={rss}"),
                )?;
            }
        }
    }
    Ok(())
}

pub fn validate_plan(root: &Path, p: &Value, require_approved: bool) -> Result<()> {
    require(
        read_strict_json(&root.join(crate::qim_plan::AUTHORITY))? == *p,
        "PLAN differs from strict JSON",
    )?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS_SHA,
        "missing or altered PLAN_1_5_2 baseline",
    )?;
    let mut expected = read_strict_json(&root.join(PRIOR))?;
    let accepted = p["release_accepted"] == true;
    expected["version"] = json!("1.5.3");
    expected["q14_prior_plan"] = json!(PRIOR);
    expected["q14_prior_plan_sha256"] = json!(PREVIOUS_SHA);
    expected["release_accepted"] = json!(accepted);
    expected["production_release_status"] = json!(if accepted {
        "APPROVED"
    } else {
        "CANDIDATE_READY"
    });
    if let Some(ev) = p.get("q14_evidence") {
        expected["q14_evidence"] = ev.clone();
        expected["q14_evidence_sha256"] = p
            .get("q14_evidence_sha256")
            .cloned()
            .ok_or("missing q14_evidence_sha256")?;
    }
    if accepted {
        let ap_path = root.join(APPROVAL_FILE);
        let approval_sha = file_sha(&ap_path)?;
        expected["q14_approval_sha256"] = json!(approval_sha);
        let approval = read_strict_json(&ap_path)?;
        let pin = p["q14_evidence_sha256"]
            .as_str()
            .ok_or("approved v1.5.3 requires q14_evidence_sha256")?;
        require(
            approval["version"] == "1.5.3"
                && approval["candidate"] == pin
                && approval["status"] == "APPROVED",
            "invalid Q14 approval record",
        )?;
    }
    require(expected == *p, "v1.5.3 PLAN diverged from retained PLAN_1_5_2")?;
    if require_approved && !accepted {
        return Err("Q14 release requires V03 approval (approval missing)".into());
    }
    q13_gate::validate_retained(root)?;
    Ok(())
}

/// Validates raw evidence files, host-path hygiene, DAG replay, live Defect 1 & 2
/// invariants, and C10 profile thresholds (called both by `validate` and tamper tests).
pub fn validate_evidence_files(root: &Path) -> Result<BTreeMap<String, (u64, String)>> {
    check_no_host_paths(root)?;
    let active_pass = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        require(
            active_pass.contains_key(id),
            &format!("missing active PASS in events.tsv for {id}"),
        )?;
    }
    check_live_defects_1_and_2()?;
    check_c04_parity(root)?;
    check_c08_service_and_drain(root)?;
    check_c09_integration(root)?;
    check_c10_profile(root)?;
    Ok(active_pass)
}

/// Checks `approval.json` binds every active approval-node report SHA-256.
pub fn check_approval_reports(root: &Path, active_pass: &BTreeMap<String, (u64, String)>) -> Result<()> {
    let approval = read_strict_json(&root.join(APPROVAL_FILE))?;
    let reports = approval["reports"]
        .as_object()
        .ok_or("approval.json missing reports map")?;
    for &id in APPROVAL_NODES {
        let (_att, sha) = active_pass
            .get(id)
            .ok_or_else(|| format!("missing active PASS in events.tsv for approved node {id}"))?;
        require(
            reports.get(id).and_then(Value::as_str) == Some(sha.as_str()),
            &format!("approval.json report SHA mismatch for {id}"),
        )?;
    }
    Ok(())
}

/// Checks full Q14 candidate/release readiness by raw-reaggregating all evidence,
/// replaying `events.tsv`, verifying live Defect 1 & 2 invariants, scanning for host
/// paths, and verifying non-circular `candidate.sha256` (plus `approval.json` when
/// `--require-approved` is set).
pub fn validate(root: &Path, p: &Value, require_approved: bool) -> Result<usize> {
    validate_plan(root, p, require_approved)?;
    let mut missing = Vec::new();
    let cand_path = root.join(CANDIDATE_FILE);
    if !cand_path.is_file() {
        missing.push("artifacts/q14_release/candidate.sha256 (freeze at C10)");
    }
    if p.get("q14_evidence_sha256").is_none() {
        missing.push("docs/qim/PLAN.json q14_evidence_sha256 (freeze at C10)");
    }
    if !missing.is_empty() {
        return Err(format!("Q14 candidate incomplete: {}", missing.join("; ")));
    }
    let pin = p["q14_evidence_sha256"]
        .as_str()
        .ok_or("invalid q14_evidence_sha256")?;
    require(
        p["q14_evidence"] == CANDIDATE_FILE && file_sha(&cand_path)? == pin,
        "wrong Q14 candidate pin",
    )?;
    let n = inventory(root, &cand_path)?;
    let active_pass = validate_evidence_files(root)?;
    if require_approved {
        check_approval_reports(root, &active_pass)?;
    }
    Ok(n)
}

pub const RETAINED_Q14_CANDIDATE_SHA: &str =
    "de9a03b0fd1064d7e0221f046395eaeb704248a9d152490dc210d7d62bfe5f38";
pub const RETAINED_Q14_APPROVAL_SHA: &str =
    "1a2d617998bcbc00baff3aa92469301272a69330131db2b554dd9e1290bae220";

/// Exact v1.5.3 source files intentionally superseded by v1.5.4 (Q15).
/// Historical v1.5.3 PLAN, candidate manifest, approval, and evidence remain strictly pinned.
pub const SUPERSEDED_Q14_SOURCES: &[&str] = &[
    "crates/metroflow-control/src/bin/metroflow-archive-port.rs",
    "crates/metroflow-control/src/bin/metroflow-q08-validate-design.rs",
    "crates/metroflow-control/src/bin/metroflow-q10-city-traffic.rs",
    "crates/metroflow-control/src/bin/metroflow-q10-morphology.rs",
    "crates/metroflow-control/src/bin/metroflow-q10-policy-eval.rs",
    "crates/metroflow-control/src/bin/metroflow-q10-product-integration.rs",
    "crates/metroflow-control/src/bin/metroflow-q14-service-matrix.rs",
    "crates/metroflow-control/src/bin/metroflow-release-audit.rs",
    "crates/metroflow-control/src/bin/metroflow-validate-proof-shape.rs",
    "crates/metroflow-control/src/lib.rs",
    "crates/metroflow-control/src/main.rs",
    "crates/metroflow-control/src/q10_tdsp.rs",
    "crates/metroflow-control/src/q10_theory.rs",
    "crates/metroflow-control/src/q14_gate.rs",
    "crates/metroflow-control/src/qim_exec_replay.rs",
    "crates/metroflow-control/src/qim_grid_run.rs",
    "crates/metroflow-control/src/qim_plan.rs",
    "crates/metroflow-control/tests/cli.rs",
    "crates/metroflow-control/tests/q08_archive_port.rs",
    "crates/metroflow-control/tests/q08_convergence_dag.rs",
    "crates/metroflow-control/tests/q13_frames.rs",
    "crates/metroflow-control/tests/q14_gate.rs",
    "crates/metroflow-rust/src/bin/metroflow-qim-run.rs",
    "crates/metroflow-rust/src/lib.rs",
    "crates/metroflow-rust/src/v1_engine.rs",
    "crates/metroflow-rust/src/v1_qim_adaptive_route.rs",
    "crates/metroflow-rust/src/v1_qim_cycle_guard.rs",
    "crates/metroflow-rust/src/v1_qim_engine.rs",
    "crates/metroflow-rust/src/v1_qim_mm.rs",
    "crates/metroflow-rust/src/v1_qim_road.rs",
    "crates/metroflow-rust/src/v1_qim_route.rs",
    "crates/metroflow-rust/src/v1_qim_snapshot.rs",
];

fn inventory_retained(root: &Path, path: &Path) -> Result<usize> {
    let s = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found = BTreeSet::new();
    for line in s.lines() {
        let (sha, name) = line.split_once("  ").ok_or("malformed Q14 inventory")?;
        require(
            !is_forbidden_candidate_entry(name),
            &format!("circular/post-freeze entry forbidden in candidate.sha256: {name}"),
        )?;
        require(
            is_hex64(sha)
                && !name.is_empty()
                && !name.starts_with('/')
                && !name.contains("..")
                && found.insert(name),
            &format!("duplicate or malformed retained Q14 evidence {name}"),
        )?;
        if SUPERSEDED_Q14_SOURCES.contains(&name) {
            require(
                root.join(name).is_file(),
                &format!("missing superseded Q14 source {name}"),
            )?;
            continue;
        }
        require(
            file_sha(&root.join(name))? == sha,
            &format!("changed retained Q14 evidence {name}"),
        )?;
    }
    require(!found.is_empty(), "empty Q14 inventory")?;
    Ok(found.len())
}

/// Validates the frozen historical Q14 (v1.5.3) chain retained under v1.5.4.
pub fn validate_retained(root: &Path) -> Result<usize> {
    let plan_153_path = root.join(crate::q15_gate::PRIOR);
    require(
        file_sha(&plan_153_path)? == crate::q15_gate::PREVIOUS_SHA,
        "missing or altered retained PLAN_1_5_3",
    )?;
    let p = read_strict_json(&plan_153_path)?;
    require(
        file_sha(&root.join(PRIOR))? == PREVIOUS_SHA,
        "missing or altered retained PLAN_1_5_2",
    )?;
    let cand_path = root.join(CANDIDATE_FILE);
    require(
        file_sha(&cand_path)? == RETAINED_Q14_CANDIDATE_SHA,
        "wrong retained Q14 candidate pin",
    )?;
    let ap_path = root.join(APPROVAL_FILE);
    require(
        file_sha(&ap_path)? == RETAINED_Q14_APPROVAL_SHA,
        "wrong retained Q14 approval pin",
    )?;
    let approval = read_strict_json(&ap_path)?;
    require(
        p["version"] == "1.5.3"
            && p["release_accepted"] == true
            && p["production_release_status"] == "APPROVED"
            && p["q14_prior_plan"] == PRIOR
            && p["q14_prior_plan_sha256"] == PREVIOUS_SHA
            && p["q14_evidence"] == CANDIDATE_FILE
            && p["q14_evidence_sha256"] == RETAINED_Q14_CANDIDATE_SHA
            && p["q14_approval_sha256"] == RETAINED_Q14_APPROVAL_SHA
            && approval["version"] == "1.5.3"
            && approval["candidate"] == RETAINED_Q14_CANDIDATE_SHA
            && approval["status"] == "APPROVED",
        "invalid retained Q14 approval or plan",
    )?;
    let n = inventory_retained(root, &cand_path)?;
    q13_gate::validate_retained(root)?;
    let active_pass = replay_events(root)?;
    for &id in PRE_FREEZE_NODES {
        require(
            active_pass.contains_key(id),
            &format!("missing active PASS in retained Q14 events.tsv for {id}"),
        )?;
    }
    check_approval_reports(root, &active_pass)?;
    Ok(n)
}
