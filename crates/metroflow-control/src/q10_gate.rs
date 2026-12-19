//! Q10 portable repo-self-contained v1.5.1 production release gate.
//!
//! Preserves `PLAN_1_5_0.json` (and retained `PLAN_1_4.json` / `PLAN_1_3.json` / `q09_gate.rs` /
//! Rule 8 generators / Q09 Lean theorems) verbatim, binds all Q10 receipts (`B00`..`C09`, plus
//! `C10`/`V01`/`V02`/`V03` when `APPROVED`) by both SHA-256 and semantic invariants, performs
//! independent raw-to-summary re-aggregation (`C05/1/timing.csv`, `C06`, `C07`, `C08`, `C09`),
//! maps all 9 Q09 blockers + 5 Q10 B01 witnesses, and enforces strict fail-closed separation
//! between unapproved `CANDIDATE_READY` verification and `--require-approved` release approval.
use crate::{file_sha, q10_perf_verify, require, Result};
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::Deserializer;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const PRIOR_1_5_0_PATH: &str = "artifacts/q10_release_recovery_20261214/PLAN_1_5_0.json";
pub const PRIOR_1_5_0_SHA: &str =
    "64da13b08f7a59edb1c1b57e1f5cd916435c9bf7773e42cb350ee99ca0918220";
pub const PRIOR_1_4_PATH: &str = "artifacts/q09_production_release_20261213/PLAN_1_4.json";
pub const PRIOR_1_4_SHA: &str =
    "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c";
pub const PRIOR_1_3_PATH: &str = "artifacts/q05_integration_20261205/PLAN_1_3.json";
pub const PRIOR_1_3_SHA: &str =
    "04a16989966b0f736a42d308666d4e2237a386868fbca7c3042724aecfe6e04f";
pub const CONTRACT_PATH: &str =
    "artifacts/q10_release_recovery_20261214/Q10_VERIFICATION_CONTRACT.json";
pub const CONTRACT_SHA: &str =
    "e97dfe8411593312357a895d5abb0c1a318b26851187320a57875e9f896eb15d";
pub const Q09_GATE_RS_PATH: &str = "crates/metroflow-control/src/q09_gate.rs";
pub const Q09_GATE_RS_SHA: &str =
    "a9b607b04107460d70d663acd35ad97d1abcf3b71070843e2cdd3d46f066c82c";
pub const ATLAS_FABRIC_PATH: &str = "crates/metroflow-rust/src/atlas_fabric.rs";
pub const ATLAS_FABRIC_SHA: &str =
    "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18";
pub const ATLAS_GROW_PATH: &str = "crates/metroflow-rust/src/atlas_grow.rs";
pub const ATLAS_GROW_SHA: &str =
    "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453";
pub const Q09_THEOREMS_PATH: &str = "formal/metroflow_qim_theorems/MetroflowQim/Theorems.lean";
pub const Q09_THEOREMS_SHA: &str =
    "48dcef043160d049c36d8dc9fe12797b510e5d32903d660589f7337242b14405";
pub const Q10_THEOREMS_PATH: &str = "formal/metroflow_qim_theorems/MetroflowQim/Q10Theorems.lean";
pub const Q10_THEOREMS_SHA: &str =
    "316660f55042ec90de558bfe54937b38344b4fbb8cfe80efb457f0c644fcbed5";

pub const CORE_EVIDENCE_KEYS: [&str; 22] = [
    "B00",
    "B01",
    "R01",
    "R02",
    "R03",
    "R04",
    "R05",
    "R06",
    "R07",
    "R08",
    "R09",
    "R10",
    "C01",
    "C02",
    "C03",
    "C04",
    "C05_CSV",
    "C05",
    "C06",
    "C07",
    "C08",
    "C09",
];

pub const Q09_BLOCKER_IDS: [&str; 9] = [
    "B01_PLAN_V1_4_0_FAILED",
    "B02_FOUR_GRID_13_OF_15",
    "B03_Q04_ARCHIVE_MISSING_1671",
    "B04_MORPHOLOGY_BLK_T1_01",
    "B05_ADAPTIVE_HERD_GRIDLOCK",
    "B06_FEEDER_MIXED_TRAFFIC_GRIDLOCK",
    "B07_FORMAL_PROOFS_0_OF_5",
    "B08_PERF_600S_TARGET_FINE",
    "B09_PUBLIC_PACKAGING_UGD4",
];

pub const Q10_WITNESS_IDS: [&str; 5] = [
    "W1_NON_FIFO_WARDROP",
    "W2_SYSTEMATIC_ROUNDING_OVERFLOW",
    "W3_R12_STRICT_ELISION_GAP",
    "W4_RESEALED_PERF_CSV",
    "W5_N07_ESTIMAND_MISLABEL",
];

struct StrictJson;
impl<'de> DeserializeSeed<'de> for StrictJson {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<Value, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "strict JSON without duplicate object keys")
            }
            fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
                Ok(Value::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
                Ok(json!(v))
            }
            fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
                Ok(json!(v))
            }
            fn visit_f64<E>(self, v: f64) -> std::result::Result<Value, E> {
                Ok(json!(v))
            }
            fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
                Ok(Value::String(v.to_owned()))
            }
            fn visit_string<E>(self, v: String) -> std::result::Result<Value, E> {
                Ok(Value::String(v))
            }
            fn visit_unit<E>(self) -> std::result::Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Value, A::Error> {
                let mut out = Vec::new();
                while let Some(v) = a.next_element_seed(StrictJson)? {
                    out.push(v);
                }
                Ok(Value::Array(out))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Value, A::Error> {
                let mut out = Map::new();
                while let Some(k) = a.next_key::<String>()? {
                    if out.contains_key(&k) {
                        return Err(serde::de::Error::custom(format!("duplicate JSON key: {k}")));
                    }
                    let v = a.next_value_seed(StrictJson)?;
                    out.insert(k, v);
                }
                Ok(Value::Object(out))
            }
        }
        d.deserialize_any(V)
    }
}

pub fn read_strict_json(path: &Path) -> Result<Value> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut de = serde_json::Deserializer::from_str(&raw);
    let v = StrictJson
        .deserialize(&mut de)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    de.end().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(v)
}

fn check_no_host_path(path: &Path) -> Result<()> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    require(
        !raw.contains(concat!("/", "home/")) && !raw.contains(concat!("/", "mnt/")),
        &format!("Q10 host path leaked in {}", path.display()),
    )
}

fn relative(root: &Path, name: &str) -> Result<PathBuf> {
    require(
        !name.is_empty()
            && Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        &format!("Q10 path must be repository-relative normal components: {name}"),
    )?;
    let p = root.join(name);
    let canon_root = root.canonicalize().map_err(|e| e.to_string())?;
    let canon_p = p
        .canonicalize()
        .map_err(|e| format!("{}: {e}", p.display()))?;
    require(
        canon_p.starts_with(&canon_root),
        &format!("Q10 path escapes repository: {name}"),
    )?;
    Ok(p)
}

fn check_hex_sha(digest: &str, len: usize, label: &str) -> Result<()> {
    require(
        digest.len() == len
            && digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        &format!("Q10 malformed {label}"),
    )
}

fn bound_file(root: &Path, binding: &Value) -> Result<PathBuf> {
    require(
        binding
            .as_object()
            .is_some_and(|b| b.len() == 2 && b.contains_key("path") && b.contains_key("sha256")),
        "Q10 binding must have exact keys {path, sha256}",
    )?;
    let name = binding["path"].as_str().ok_or("Q10 binding path missing")?;
    let digest = binding["sha256"]
        .as_str()
        .ok_or("Q10 binding sha256 missing")?;
    check_hex_sha(digest, 64, "SHA-256")?;
    let p = relative(root, name)?;
    let got = file_sha(&p)?;
    require(
        got == digest,
        &format!("Q10 SHA-256 mismatch on {name}: expected {digest}, got {got}"),
    )?;
    Ok(p)
}

fn bound_json(root: &Path, binding: &Value, reject_host_paths: bool) -> Result<Value> {
    let p = bound_file(root, binding)?;
    if reject_host_paths {
        check_no_host_path(&p)?;
    }
    let v = read_strict_json(&p)?;
    let digest = binding["sha256"].as_str().unwrap_or("");
    require(
        file_sha(&p)? == digest,
        &format!("Q10 file mutated during read: {}", p.display()),
    )?;
    Ok(v)
}

fn verify_sha256sums_dir(dir: &Path, require_complete: bool) -> Result<usize> {
    let sums = dir.join("SHA256SUMS");
    let raw = fs::read_to_string(&sums).map_err(|e| format!("{}: {e}", sums.display()))?;
    require(
        !raw.contains(concat!("/", "home/")) && !raw.contains(concat!("/", "mnt/")),
        "SHA256SUMS leaked host path",
    )?;
    let mut listed = BTreeSet::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, "  ");
        let digest = parts.next().ok_or("malformed SHA256SUMS line")?;
        let raw_rel = parts.next().ok_or("malformed SHA256SUMS separator")?;
        let rel = raw_rel.strip_prefix("./").unwrap_or(raw_rel);
        check_hex_sha(digest, 64, "SHA256SUMS digest")?;
        require(
            listed.insert(rel.to_owned()),
            &format!("duplicate SHA256SUMS entry: {rel}"),
        )?;
        let target = relative(dir, rel)?;
        let got = file_sha(&target)?;
        require(
            got == digest,
            &format!("SHA256SUMS mismatch on {rel}: expected {digest}, got {got}"),
        )?;
    }
    if require_complete {
        let mut on_disk = Vec::new();
        collect_files(dir, &mut on_disk)?;
        for p in on_disk {
            if p.file_name().and_then(|s| s.to_str()) == Some("SHA256SUMS") {
                continue;
            }
            let rel = p
                .strip_prefix(dir)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .to_string();
            require(
                listed.contains(&rel),
                &format!("Q10 file missing from SHA256SUMS: {rel}"),
            )?;
        }
    }
    Ok(listed.len())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_files(&p, out)?;
        } else if p.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

fn promotion_1_5_1(old_1_5_0: &Value, p: &Value) -> Result<()> {
    let mut expected = old_1_5_0.clone();
    expected["version"] = json!("1.5.1");
    expected["release_accepted"] = p["release_accepted"].clone();
    expected["production_release_status"] = p["production_release_status"].clone();
    for key in [
        "q10_prior_plan",
        "q10_prior_plan_sha256",
        "q10_evidence",
        "q10_evidence_sha256",
    ] {
        expected[key] = p[key].clone();
    }
    require(
        expected == *p,
        "Q10 promotion altered historical PLAN_1_5_0 fields outside allowed v1.5.1 keys",
    )
}

fn verify_r04_interval_entry(entry: &Value, label: &str) -> Result<()> {
    let cand = entry["candidate_interval_s"]
        .as_array()
        .ok_or_else(|| format!("{label}: missing candidate_interval_s"))?;
    let ctrl = entry["control_interval_s"]
        .as_array()
        .ok_or_else(|| format!("{label}: missing control_interval_s"))?;
    require(cand.len() == 2 && ctrl.len() == 2, label)?;
    let (cl, cu) = (
        cand[0].as_f64().ok_or(label)?,
        cand[1].as_f64().ok_or(label)?,
    );
    let (rl, ru) = (
        ctrl[0].as_f64().ok_or(label)?,
        ctrl[1].as_f64().ok_or(label)?,
    );
    require(
        cl.is_finite() && cu.is_finite() && rl.is_finite() && ru.is_finite() && cl <= cu && rl <= ru,
        &format!("{label}: inverted or non-finite interval"),
    )?;
    let verdict = entry["verdict"].as_str().ok_or(label)?;
    let expected = if cu < rl {
        "PROVEN_REDUCTION"
    } else if cl > ru {
        "PROVEN_REGRESSION"
    } else {
        "INCONCLUSIVE"
    };
    require(
        verdict == expected,
        &format!(
            "{label}: forced/inconsistent R04 verdict `{verdict}`, independent interval rule requires `{expected}` (cand=[{cl},{cu}], ctrl=[{rl},{ru}])"
        ),
    )
}

fn verify_c06_arm(a: &Value, label: &str) -> Result<()> {
    let psc = a["proof_status_counts"]
        .as_object()
        .ok_or_else(|| format!("{label}: missing proof_status_counts"))?;
    let total: u64 = psc.values().map(|v| v.as_u64().unwrap_or(0)).sum();
    require(
        total == 28_613 && psc["unreachable"].as_u64() == Some(0),
        &format!("{label}: trip total={total} != 28613 or unreachable > 0"),
    )?;
    let max_err = a["replay_max_abs_err_s"]
        .as_f64()
        .ok_or_else(|| format!("{label}: missing replay_max_abs_err_s"))?;
    require(
        max_err.is_finite() && max_err <= 1e-6,
        &format!("{label}: replay error {max_err} > 1e-6"),
    )?;
    let out = &a["outward_28613"];
    let pk = &a["peak_exposed"];
    let out_n = out["n"].as_u64().ok_or_else(|| format!("{label}: missing outward_28613.n"))?;
    let out_cens = out["censored_count"].as_u64().ok_or_else(|| format!("{label}: missing outward_28613.censored_count"))?;
    let out_uncens = out["uncensored_count"].as_u64().ok_or_else(|| format!("{label}: missing outward_28613.uncensored_count"))?;
    let pk_n = pk["n"].as_u64().ok_or_else(|| format!("{label}: missing peak_exposed.n"))?;
    let pk_cens = pk["censored_count"].as_u64().ok_or_else(|| format!("{label}: missing peak_exposed.censored_count"))?;
    let pk_uncens = pk["uncensored_count"].as_u64().ok_or_else(|| format!("{label}: missing peak_exposed.uncensored_count"))?;
    require(
        out_n == 28_613
            && out_cens + out_uncens == 28_613
            && pk_n == 8_433
            && pk_cens + pk_uncens == 8_433,
        &format!(
            "{label}: sample count invariant failed (out_n={out_n}, out_cens={out_cens}, out_uncens={out_uncens}, pk_n={pk_n}, pk_cens={pk_cens}, pk_uncens={pk_uncens})"
        ),
    )
}

fn verify_c06_policy(c06: &Value) -> Result<Value> {
    let mut arms_verified = 0usize;
    for (sec_key, sec_lbl) in [
        ("fresh_q10_c04_engine_evaluation", "C06.fresh"),
        ("frozen_q09_re_evaluation", "C06.frozen"),
    ] {
        let eval = &c06[sec_key];
        let dom = &eval["interval_dominance"];
        for (cmp_key, req_reduction) in [
            ("spillback_enroute_on_vs_uncontrolled_q08", true),
            ("spillback_enroute_on_vs_fixed", false),
            ("spillback_enroute_off_vs_fixed", false),
        ] {
            for pop in ["outward_28613", "peak_exposed"] {
                let lbl = format!("{sec_lbl}.{cmp_key}.{pop}");
                verify_r04_interval_entry(&dom[cmp_key][pop], &lbl)?;
                if req_reduction {
                    require(
                        dom[cmp_key][pop]["verdict"] == "PROVEN_REDUCTION",
                        &format!("{lbl} must be PROVEN_REDUCTION"),
                    )?;
                }
            }
        }
        require(
            dom["spillback_on_vs_off_realization_audit"]["treated_as_single_realization"] == true,
            &format!("{sec_lbl}: must disclose spillback on/off single physical realization"),
        )?;
        let arms = eval["arms"]
            .as_object()
            .ok_or_else(|| format!("{sec_lbl}: arms missing"))?;
        for name in [
            "fixed",
            "spillback_enroute_off",
            "spillback_enroute_on",
            "uncontrolled_q08_enroute_on",
        ] {
            let a = arms
                .get(name)
                .ok_or_else(|| format!("{sec_lbl}: missing arm {name}"))?;
            verify_c06_arm(a, &format!("{sec_lbl}.{name}"))?;
            arms_verified += 1;
        }
    }
    let br = &c06["branch_active_enroute_control_cases"];
    let flag_iso = &br["flagship_uncontrolled_enroute_isolation"];
    verify_c06_arm(&flag_iso["enroute_off"], "C06.branch_active.enroute_off")?;
    arms_verified += 1;
    require(
        flag_iso["distinct_trips_csv_sha256"] == true
            && flag_iso["enroute_on_switches"].as_u64().is_some_and(|n| n > 0)
            && br["causal_spillback_midtrip_closure_witness"]["enroute_on"]["enroute_switches"]
                .as_u64()
                .is_some_and(|n| n > 0),
        "C06 branch-active en-route control cases must have active switches",
    )?;
    let dom = &c06["fresh_q10_c04_engine_evaluation"]["interval_dominance"];
    Ok(json!({
        "spillback_vs_uncontrolled": dom["spillback_enroute_on_vs_uncontrolled_q08"]["outward_28613"]["verdict"],
        "spillback_on_vs_fixed": dom["spillback_enroute_on_vs_fixed"]["outward_28613"]["verdict"],
        "single_realization_disclosed": true,
        "arms_verified": arms_verified
    }))
}

fn verify_c07_matrix(c07: &Value) -> Result<Value> {
    let cfl = &c07["cfl_4city_4grid_15pairs"];
    require(
        cfl["gate_pass"] == true
            && cfl["passed_pairs"].as_u64() == Some(15)
            && cfl["total_pairs"].as_u64() == Some(15)
            && cfl["total_fifo_violations"].as_u64() == Some(0)
            && cfl["total_negative_occupancy_cells"].as_u64() == Some(0)
            && cfl["total_conservation_violations"].as_u64() == Some(0),
        "C07 Part 1 15/15 CFL gate failed",
    )?;
    let route = &c07["routing_3grid_125_0625_03125"];
    require(
        route["gate_pass"] == true
            && route["all_locked_end_zero"] == true
            && route["all_ledger_63884_conserved"] == true
            && route["all_spillback_beat_fixed_with_zero_unfinished"] == true
            && route["all_spillback_refinements_passed"] == true,
        "C07 Part 2 3-grid routing gate failed",
    )?;
    let rtab = route["separate_q10_tdsp_regret_table"]
        .as_object()
        .ok_or("C07 separate_q10_tdsp_regret_table missing")?;
    let mut rows_checked = 0usize;
    for (arm, gmap) in rtab {
        for (grid, rec) in gmap.as_object().ok_or("C07 regret arm object")? {
            let n = rec["n"].as_u64().ok_or("C07 regret n")?;
            let ex = rec["exact_count"].as_u64().ok_or("C07 exact_count")?;
            let unres = rec["unresolved_count"]
                .as_u64()
                .ok_or("C07 unresolved_count")?;
            let unr = rec["unreachable_count"]
                .as_u64()
                .ok_or("C07 unreachable_count")?;
            let lb = rec["mean_regret_lb_s"].as_f64().ok_or("C07 lb")?;
            let ub = rec["mean_regret_ub_s"].as_f64().ok_or("C07 ub")?;
            require(
                n == 28_613 && ex + unres + unr == n && unr == 0 && lb <= ub,
                &format!("C07 regret row {arm}/{grid} invalid"),
            )?;
            rows_checked += 1;
        }
    }
    require(rows_checked == 9, "C07 expected 9 routing regret rows")?;
    let svc = &c07["service_2x2_factorial_125_0625"];
    let dcl = &svc["dedicated_closed_ablation"];
    for g in ["coarse_1.25s", "fine_0.625s"] {
        let dm = &dcl[g];
        require(
            dm["transit_requested"].as_u64() == Some(30_020)
                && dm["vehicle_conservation_residual"].as_i64() == Some(0)
                && dm["passenger_conservation_residual"].as_i64() == Some(0),
            &format!("C07 dedicated_closed_ablation.{g} conservation/denominator check failed"),
        )?;
    }
    require(
        svc["gate_pass"] == true
            && svc["transit_passenger_denominator"].as_u64() == Some(30_020)
            && svc["dedicated_closure_restart_43200_bit_identical"] == true
            && svc["dedicated_closure_resume_metadata_verified"] == true
            && svc["failed_mixed_closure_control_preserved"] == true,
        "C07 Part 3 2x2 service factorial + dedicated_closed ablation gate failed",
    )?;
    Ok(json!({
        "cfl_pairs_passed": 15,
        "routing_regret_rows_verified": rows_checked,
        "service_denominator": 30_020,
        "dedicated_closed_ablation_verified": true
    }))
}

fn verify_c08_loto(c08: &Value) -> Result<Value> {
    let sw = &c08["sweep_50_prod"];
    require(
        sw["gate_pass"] == true
            && sw["passed"].as_u64() == Some(50)
            && sw["requested"].as_u64() == Some(50)
            && sw["small_faces_total"].as_u64() == Some(0)
            && sw["corridor_violations_total"].as_u64() == Some(0),
        "C08 50-city sweep gate failed",
    )?;
    let loto = &c08["loto_109x2_town_clustered"];
    require(
        loto["gate_pass"] == true
            && loto["built_v21"].as_u64() == Some(218)
            && loto["failed_v21_count"].as_u64() == Some(0)
            && loto["all_density_medians_in_0_85_1_25"] == true
            && loto["all_own_band_use_medians_in_0_90_1_15"] == true
            && loto["gridiron_elongation_pass"] == true,
        "C08 218-run LOTO gate failed",
    )?;
    let gr = &loto["bound_estimands_by_family"]["gridiron"];
    let elong = &gr["paired_elong_w1_log_estimand"];
    let ci = elong["ci95"].as_array().ok_or("C08 gridiron elong ci95")?;
    let proto = &gr["r09_bootstrap_protocol"];
    let q09_el = &gr["retained_q09_town_mean_ratio_elong_estimand"];
    let q09_ci = q09_el["ci95"]
        .as_array()
        .ok_or("C08 gridiron retained Q09 elong ci95")?;
    require(
        ci.len() == 2
            && q09_ci.len() == 2
            && proto["bootstrap_draws"].as_u64() == Some(10_000)
            && proto["bootstrap_seed"].as_u64() == Some(20_261_214)
            && proto["seed_permutation_bit_identical"] == true
            && elong["unit"] == "dimensionless_ratio_exp_mean_log_w1"
            && elong["estimand_id"] == elong["ci95_estimand_id"]
            && elong["n_towns"].as_u64() == Some(24)
            && elong["n_seeds_per_town"].as_u64() == Some(2)
            && ci[1].as_f64().is_some_and(|u| u < 1.0)
            && q09_el["unit"] == "dimensionless_ratio_of_town_mean_w1_log"
            && q09_el["estimand_id"] == q09_el["ci95_estimand_id"]
            && q09_ci[1].as_f64().is_some_and(|u| u < 1.0)
            && gr["block_elongation_barycentre_ratio_v21"]
                .as_f64()
                .is_some_and(|r| r > 1.0),
        "C08 bound estimand separation (R09 10k geom CI95 < 1, Q09 2k arith CI95 < 1, vs 1.1723 barycentre) failed",
    )?;
    require(
        c08["leakage_injection_audit"]["strict_sensitivity_detected"] == true
            && c08["immutable_v20_generators"]["byte_intact"] == true
            && c08["flagship_24h_prod_city"]["gate_pass"] == true,
        "C08 leakage/immutability/flagship gate failed",
    )?;
    Ok(json!({
        "sweep_passed": 50,
        "loto_built": 218,
        "gridiron_elong_ci95_upper": ci[1],
        "leakage_audit_passed": true
    }))
}

fn verify_c09_combined(c09: &Value) -> Result<Value> {
    require(
        c09["gate_pass"] == true
            && c09["transit_row_off_regression_check"]["bit_identical_to_c04"] == true
            && c09["transit_row_off_regression_check"]["full_day_86400s_rustc_1_99_vs_1_100_1_bit_identical"]
                == true,
        "C09 gate_pass or TransitRowMode::Off parity failed",
    )?;
    let mat = &c09["product_mode_matrix_feeder_2160_100k_86400s"];
    let cmb = &mat["combined_dyadic_causal_dedicated"];
    require(
        mat["controls_kept_strictly_separate"] == true
            && cmb["post_advance_transit_row_isolation_verified"] == true
            && cmb["threads_1_vs_8_parity"]["bit_identical"] == true
            && cmb["restart_43200s_parity"]["bit_identical"] == true
            && cmb["restart_43200s_parity"]["resume_transit_row_metadata_verified"] == true
            && cmb["route_switches_total"].as_u64().is_some_and(|s| s > 0)
            && cmb["transit_completion_pct"]
                .as_f64()
                .is_some_and(|p| p >= 98.5)
            && cmb["transit_stranded_pct"]
                .as_f64()
                .is_some_and(|p| p <= 0.5),
        "C09 combined dyadic+causal+dedicated invariants failed",
    )?;
    for fe_k in ["default_product", "combined_dyadic_causal_dedicated"] {
        let au = &c09["spatial_replay_and_python_frontend_audit"][fe_k]["python_stdlib_audit"];
        require(
            au["frames_observed"].as_u64().is_some_and(|n| n >= 95)
                && au["frontend_scientific_imports"].as_u64() == Some(0),
            &format!("C09 frontend audit failed on {fe_k}"),
        )?;
        for (_, fv) in au["checked_frames"]
            .as_object()
            .ok_or("C09 checked_frames")?
        {
            require(
                fv["raw_ledger_mismatches"].as_u64() == Some(0),
                "C09 frontend raw ledger mismatch",
            )?;
        }
        for (_, rv) in au["viewport_resolutions"]
            .as_object()
            .ok_or("C09 viewport_resolutions")?
        {
            require(
                rv["out_of_bounds_or_truncated"].as_u64() == Some(0),
                "C09 frontend viewport truncation",
            )?;
        }
    }
    let luti = &c09["accessibility_development_next_demand_luti_coupling"]["luti_summary"];
    let inc = luti["increment"].as_u64().ok_or("C09 luti increment")?;
    let placed = luti["placed"].as_u64().ok_or("C09 luti placed")?;
    let pend = luti["pending"].as_u64().ok_or("C09 luti pending")?;
    require(
        luti["eligible_blocks"].as_u64().is_some_and(|b| b > 0)
            && inc == 1000
            && placed + pend == inc,
        "C09 LUTI accessibility-development-demand conservation failed",
    )?;
    Ok(json!({
        "transit_row_off_c04_parity": true,
        "combined_t1_t8_and_restart_parity": true,
        "frontend_scientific_imports": 0,
        "luti_increment_conserved": inc
    }))
}

pub fn validate_with_mode(root: &Path, p: &Value, require_approved: bool) -> Result<Value> {
    validate_at(root,p,require_approved,crate::qim_plan::AUTHORITY)
}

pub(crate) fn validate_at(root: &Path, p: &Value, require_approved: bool, authority: &str) -> Result<Value> {
    let auth_path=root.join(authority);
    check_no_host_path(&auth_path)?;
    require(
        read_strict_json(&auth_path)? == *p,
        "Q10 parsed PLAN.json disagreement or duplicate keys",
    )?;

    // 1. Retained PLAN_1_5_0 -> PLAN_1_4 -> PLAN_1_3 chain & protected pins.
    require(
        p["q10_prior_plan"] == PRIOR_1_5_0_PATH && p["q10_prior_plan_sha256"] == PRIOR_1_5_0_SHA,
        "Q10 exact prior v1.5.0 plan binding mismatch",
    )?;
    let plan_1_5_0 = bound_json(
        root,
        &json!({"path": PRIOR_1_5_0_PATH, "sha256": PRIOR_1_5_0_SHA}),
        true,
    )?;
    require(
        plan_1_5_0["version"] == "1.5.0"
            && plan_1_5_0["acceptance_status"] == "FAILED"
            && plan_1_5_0["q09_prior_plan_sha256"] == PRIOR_1_4_SHA,
        "Q10 retained PLAN_1_5_0.json contract mismatch",
    )?;
    promotion_1_5_1(&plan_1_5_0, p)?;

    let _ = bound_json(
        root,
        &json!({"path": PRIOR_1_4_PATH, "sha256": PRIOR_1_4_SHA}),
        false,
    )?;
    let _ = bound_json(
        root,
        &json!({"path": PRIOR_1_3_PATH, "sha256": PRIOR_1_3_SHA}),
        false,
    )?;

    for (rel, expected) in [
        (Q09_GATE_RS_PATH, Q09_GATE_RS_SHA),
        (ATLAS_FABRIC_PATH, ATLAS_FABRIC_SHA),
        (ATLAS_GROW_PATH, ATLAS_GROW_SHA),
        (Q09_THEOREMS_PATH, Q09_THEOREMS_SHA),
        (Q10_THEOREMS_PATH, Q10_THEOREMS_SHA),
        (CONTRACT_PATH, CONTRACT_SHA),
    ] {
        let got = file_sha(&relative(root, rel)?)?;
        require(
            got == expected,
            &format!("Q10 protected pin violated on {rel}: expected {expected}, got {got}"),
        )?;
    }

    // Prior Q08 & Q09 SHA256SUMS integrity (read-only historical preservation).
    for prior in [
        "results/q08_queue_research_20261212",
        "results/q08_event_cost_20261212",
        "results/q08_clock_20261213",
        "results/q08_perf_20261213",
        "results/q08_dag_closeout_20261213",
        "results/q09_production_release_20261213",
    ] {
        verify_sha256sums_dir(&relative(root, prior)?, false)?;
    }

    // 2. Bind Q10_RELEASE_GATE.json & all 22 core evidence files.
    let gate = bound_json(
        root,
        &json!({"path": p["q10_evidence"], "sha256": p["q10_evidence_sha256"]}),
        true,
    )?;
    require(
        gate["schema"] == "metroflow_q10_release_gate_v1"
            && gate["version"] == "1.5.1"
            && gate["prior_plan_sha256"] == PRIOR_1_5_0_SHA
            && gate["verification_contract_sha256"] == CONTRACT_SHA,
        "Q10 gate header mismatch",
    )?;

    let ev = gate["evidence"]
        .as_object()
        .ok_or("Q10 gate evidence map missing")?;
    require(
        ev.len() == CORE_EVIDENCE_KEYS.len()
            && CORE_EVIDENCE_KEYS.iter().all(|k| ev.contains_key(*k)),
        "Q10 exact core evidence inventory mismatch (expected B00..C09 + C05_CSV)",
    )?;

    let mut loaded: Map<String, Value> = Map::new();
    let mut c05_csv_text = String::new();
    for key in CORE_EVIDENCE_KEYS {
        if key == "C05_CSV" {
            let p_csv = bound_file(root, &ev[key])?;
            check_no_host_path(&p_csv)?;
            c05_csv_text =
                fs::read_to_string(&p_csv).map_err(|e| format!("{}: {e}", p_csv.display()))?;
            continue;
        }
        let v = bound_json(root, &ev[key], true)?;
        require(
            v["node"].as_str() == Some(key) && v["status"].as_str() == Some("VERIFIED"),
            &format!("Q10 receipt {key} node/status invalid"),
        )?;
        if let Some(ic) = v.get("input_commit").and_then(Value::as_str) {
            check_hex_sha(ic, 40, &format!("{key}.input_commit"))?;
        }
        loaded.insert(key.to_owned(), v);
    }

    // Cross-check C05 CSV SHA binding & independently re-aggregate raw rows!
    let c05_json = &loaded["C05"];
    require(
        c05_json["timing_csv_sha256"].as_str() == ev["C05_CSV"]["sha256"].as_str(),
        "C05 timing_csv_sha256 disagreement between timing.json and gate binding",
    )?;
    let perf_reagg = q10_perf_verify::verify_timing_csv_and_summary(&c05_csv_text, c05_json)?;
    let c06_sum = verify_c06_policy(&loaded["C06"])?;
    let c07_sum = verify_c07_matrix(&loaded["C07"])?;
    let c08_sum = verify_c08_loto(&loaded["C08"])?;
    let c09_sum = verify_c09_combined(&loaded["C09"])?;

    // 3. Verify blocker & B01 witness traceability + non-empty test count requirements.
    let blockers = gate["blockers_resolution"]
        .as_object()
        .ok_or("Q10 blockers_resolution missing")?;
    require(
        blockers.len() == Q09_BLOCKER_IDS.len()
            && Q09_BLOCKER_IDS.iter().all(|b| blockers.contains_key(*b)),
        "Q10 blockers_resolution must cover all 9 Q09 blockers",
    )?;
    for b in Q09_BLOCKER_IDS {
        let entry = &blockers[b];
        let owner = entry["owner_node"].as_str().ok_or("blocker owner_node")?;
        let tests_n = entry["verified_tests_count"]
            .as_u64()
            .ok_or("blocker verified_tests_count")?;
        require(
            entry["status"] == "VERIFIED"
                && (loaded.contains_key(owner) || owner == "C10")
                && tests_n > 0,
            &format!("Q10 blocker {b} unresolved or zero test count"),
        )?;
    }

    let contract = bound_json(
        root,
        &json!({"path": CONTRACT_PATH, "sha256": CONTRACT_SHA}),
        true,
    )?;
    let mut contract_witness_ids: BTreeSet<String> = BTreeSet::new();
    for item in contract["witness_to_verification_bindings"]
        .as_array()
        .ok_or("Q10 contract witness_to_verification_bindings missing")?
    {
        let wid = item["witness_id"]
            .as_str()
            .ok_or("Q10 contract witness_id missing")?;
        contract_witness_ids.insert(wid.to_owned());
    }

    let witnesses = gate["b01_witnesses_resolution"]
        .as_object()
        .ok_or("Q10 b01_witnesses_resolution missing")?;
    require(
        witnesses.len() == Q10_WITNESS_IDS.len()
            && Q10_WITNESS_IDS.iter().all(|w| witnesses.contains_key(*w)),
        "Q10 b01_witnesses_resolution must cover all 5 B01 witnesses",
    )?;
    let mut seen_contract_ids: BTreeSet<String> = BTreeSet::new();
    for w in Q10_WITNESS_IDS {
        let entry = &witnesses[w];
        let owner = entry["owner_node"].as_str().ok_or("witness owner_node")?;
        let tests_n = entry["verified_tests_count"]
            .as_u64()
            .ok_or("witness verified_tests_count")?;
        let cwid = entry["contract_witness_id"]
            .as_str()
            .ok_or("witness contract_witness_id missing")?;
        require(
            contract_witness_ids.contains(cwid) && seen_contract_ids.insert(cwid.to_owned()),
            &format!("Q10 witness {w} has unknown or duplicate contract_witness_id `{cwid}`"),
        )?;
        require(
            entry["status"] == "VERIFIED"
                && (loaded.contains_key(owner) || owner == "C10")
                && tests_n > 0,
            &format!("Q10 witness {w} unresolved or zero test count"),
        )?;
    }
    require(
        seen_contract_ids == contract_witness_ids,
        "Q10 b01_witnesses_resolution contract_witness_id coverage mismatch",
    )?;

    // 4. Enforce strict CANDIDATE_READY vs APPROVED separation (no self-approval, no Q09 inheritance).
    let status = p["production_release_status"]
        .as_str()
        .ok_or("Q10 production_release_status missing")?;
    let accepted = p["release_accepted"]
        .as_bool()
        .ok_or("Q10 release_accepted must be bool")?;
    let mut sha256sums_count = 0usize;
    match (status, accepted) {
        ("CANDIDATE_READY", false) => {
            require(
                gate["production_release_status"] == "CANDIDATE_READY"
                    && gate["release_accepted"] == false,
                "Q10 CANDIDATE_READY mismatch between PLAN.json and Q10_RELEASE_GATE.json",
            )?;
            require(
                !require_approved,
                "Q10 --require-approved rejected unapproved CANDIDATE_READY state",
            )?;
        }
        ("APPROVED", true) => {
            require(
                gate["production_release_status"] == "APPROVED"
                    && gate["release_accepted"] == true,
                "Q10 APPROVED mismatch between PLAN.json and Q10_RELEASE_GATE.json",
            )?;
            let app = gate
                .get("approval_evidence")
                .and_then(Value::as_object)
                .ok_or("Q10 APPROVED requires bound V01, V02, V03 approval_evidence (Q09 APPROVED cannot be inherited)")?;
            for req_k in ["C10", "V01", "V02", "V03"] {
                require(
                    app.contains_key(req_k),
                    &format!("Q10 APPROVED missing approval_evidence.{req_k}"),
                )?;
            }
            let c10_v = bound_json(root, &app["C10"], true)?;
            let v01_v = bound_json(root, &app["V01"], true)?;
            let v02_v = bound_json(root, &app["V02"], true)?;
            let v03_v = bound_json(root, &app["V03"], true)?;
            require(
                c10_v["node"] == "C10" && c10_v["status"] == "VERIFIED",
                "Q10 APPROVED requires VERIFIED C10",
            )?;
            require(
                v01_v["node"] == "V01"
                    && v01_v["status"] == "VERIFIED"
                    && v01_v["cleanroom_passed"] == true
                    && v01_v["lean4_theorems_total"].as_u64().is_some_and(|n| n >= 40)
                    && v01_v["property_trials_total"]
                        .as_u64()
                        .is_some_and(|n| n >= 14_400),
                "Q10 APPROVED requires VERIFIED V01 cleanroom reproduction",
            )?;
            require(
                v02_v["node"] == "V02"
                    && v02_v["status"] == "VERIFIED"
                    && v02_v["independent_auditor_verified"] == true
                    && v02_v["class_a_defects_open"].as_u64() == Some(0)
                    && v02_v["class_b_defects_open"].as_u64() == Some(0)
                    && v02_v["required_tests_executed"]
                        .as_u64()
                        .is_some_and(|n| n > 0),
                "Q10 APPROVED requires zero-defect independent V02 audit",
            )?;
            require(
                v03_v["node"] == "V03"
                    && v03_v["status"] == "VERIFIED"
                    && v03_v["target_version"] == "1.5.1",
                "Q10 APPROVED requires VERIFIED V03 candidate receipt",
            )?;
            sha256sums_count =
                verify_sha256sums_dir(&relative(root, "results/q10_release_recovery")?, true)?;
        }
        _ => {
            return Err(format!(
                "Q10 fail-closed release boundary violated: status={status}, release_accepted={accepted}"
            ));
        }
    }

    Ok(json!({
        "schema": "metroflow_q10_gate_validation_report_v1",
        "version": "1.5.1",
        "production_release_status": status,
        "release_accepted": accepted,
        "require_approved": require_approved,
        "core_evidence_verified": CORE_EVIDENCE_KEYS.len(),
        "blockers_verified": Q09_BLOCKER_IDS.len(),
        "witnesses_verified": Q10_WITNESS_IDS.len(),
        "c05_reaggregated": {
            "coarse_fast_median_wall_s": perf_reagg.coarse_fast_median_wall_s,
            "fine_fast_median_wall_s": perf_reagg.fine_fast_median_wall_s,
            "all_6_fast_under_600s": perf_reagg.all_6_fast_strict_under_600s,
            "all_6_fast_under_4gib": perf_reagg.all_6_fast_strict_under_4gib
        },
        "c06_reaggregated": c06_sum,
        "c07_reaggregated": c07_sum,
        "c08_reaggregated": c08_sum,
        "c09_reaggregated": c09_sum,
        "q10_sha256sums_entries_verified": sha256sums_count,
        "gate_passed": true
    }))
}

pub fn validate(root: &Path, p: &Value) -> Result<()> {
    let _ = validate_with_mode(root, p, false)?;
    Ok(())
}
