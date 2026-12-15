//! Source-bound, three-step lagged Q03 campaign using existing native kernels.
//! This controller changes no acceptance thresholds and never promotes a release.
use crate::{
    file_sha,
    qim_acceptance::{self as acceptance, count, number, path, write, Harness, Prepared},
    qim_plan as plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};

const UPDATE: &str = "metroflow-qim-mode-next";
const BALANCE: &str = "metroflow-qim-work-balance";
const ENGINE: &str = "metroflow-qim-run";
const AUDIT: &str = "metroflow-qim-access-audit";
const STEPS: usize = 3;

struct Source {
    prepared: Prepared,
    day: std::path::PathBuf,
    access: std::path::PathBuf,
    day_sha: String,
    access_sha: String,
}
impl Source {
    fn load(case: &str, man: &Path, mm: &Path, day: &Path, access: &Path) -> Result<Self> {
        Ok(Self {
            prepared: Prepared::supplied(man, mm, case)?,
            day: day.to_owned(),
            access: access.to_owned(),
            day_sha: file_sha(day)?,
            access_sha: file_sha(access)?,
        })
    }
    fn unchanged(&self) -> Result<()> {
        self.prepared.unchanged()?;
        require(
            file_sha(&self.day)? == self.day_sha && file_sha(&self.access)? == self.access_sha,
            "causal source receipt changed",
        )
    }
    fn identity(&self) -> Value {
        json!({"manifest_sha256":self.prepared.manifest_sha,
            "mm_sha256":self.prepared.mm_sha, "day_sha256":self.day_sha,
            "access_sha256":self.access_sha,
            "schedule_identity":self.prepared.manifest_value["calendar"]["schedule_identity"],
            "static_identity":self.prepared.manifest_value["static"]["identity"],
            "mm_identity":self.prepared.mm_value["identity"]})
    }
    fn validate(&self, h: &Harness) -> Result<Value> {
        self.unchanged()?;
        let day = read_json(&self.day)?;
        let access = read_json(&self.access)?;
        self.prepared
            .check_receipt(&day, &h.hashes[ENGINE], 86400, false)?;
        self.prepared.check_access(&access, &day)?;
        require(
            day["threads"] == 1
                && day["python_runtime_dependency"] == "none"
                && day["step_s"].as_f64() == Some(5.),
            "causal day execution mode mismatch",
        )?;
        for (a, d) in [
            ("choice_by_purpose_hour", "qim_choice_by_purpose_hour"),
            ("choice_by_purpose_od", "qim_choice_by_purpose_od"),
        ] {
            require(
                !access["full"][a].is_null() && access["full"][a] == day[d],
                "causal choice observer missing or inconsistent",
            )?;
        }
        fates(&access)
    }
}

fn fates(access: &Value) -> Result<Value> {
    let totals = &access["full"]["totals"];
    let get = |key| count(&totals[key], key);
    let requested = get("requested")?;
    let completed = get("completed")?;
    let unreachable = get("unreachable")?;
    let unfinished = get("unfinished")?;
    let unsupported = get("unsupported")?;
    let stranded = get("stranded")?;
    let accounted = [completed, unreachable, unfinished, unsupported]
        .iter()
        .try_fold(0u64, |a, b| {
            a.checked_add(*b).ok_or("fate count overflow".to_owned())
        })?;
    require(
        requested == accounted && stranded <= unfinished,
        "outward fate ledger does not close",
    )?;
    require(unsupported == 0, "Q03 source contains unsupported requests")?;
    Ok(
        json!({"requested":requested,"completed":completed,"unreachable":unreachable,
        "unfinished":unfinished,"unsupported":unsupported,"stranded":stranded}),
    )
}

/// The choice kernels may replace only their own policy records in the sidecar.
fn fixed_service(prior: &Value, next: &Value) -> Result<()> {
    let strip = |value: &Value| -> Result<Value> {
        let mut out = value.clone();
        let fields = out.as_object_mut().ok_or("sidecar object required")?;
        for key in [
            "identity",
            "manifest_static_identity",
            "mode_choice",
            "time_choice",
            "destination_choice",
            "joint_choice",
            "work_capacity_choice",
        ] {
            fields.remove(key);
        }
        Ok(out)
    };
    require(
        strip(prior)? == strip(next)?,
        "joint/capacity update changed fixed service or geometry",
    )
}

fn joint_binding(source: &Source, result: &Value, candidate: &Prepared) -> Result<()> {
    require(
        result["prior_manifest_sha256"] == source.prepared.manifest_sha
            && result["prior_day_sha256"] == source.day_sha
            && result["policy"]["prior_access_sha256"] == source.access_sha
            && result["policy"]["prior_mm_identity"] == source.prepared.mm_value["identity"]
            && result["policy"]["prior_schedule_identity"]
                == source.prepared.manifest_value["calendar"]["schedule_identity"]
            && result["next_schedule_identity"]
                == candidate.manifest_value["calendar"]["schedule_identity"]
            && result["next_static_identity"] == candidate.manifest_value["static"]["identity"]
            && result["next_mm_identity"] == candidate.mm_value["identity"]
            && result["policy"] == candidate.mm_value["joint_choice"],
        "joint update is not bound to the common prior day and produced input",
    )
}
fn capacity_only(prior: &Value, next: &Value) -> Result<()> {
    let work = prior["calendar"]["labels"]
        .as_array()
        .ok_or("calendar labels")?
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            v.as_str()
                .and_then(|s| serde_json::from_str::<String>(s).ok())
                .filter(|s| s == "work")
                .map(|_| i as u64)
        })
        .collect::<Vec<_>>();
    require(work.len() == 1, "one work purpose label required")?;
    let strip = |value: &Value| -> Result<(Value, BTreeMap<(u64, u64), Value>)> {
        let mut out = value.clone();
        let cal = out["calendar"].as_object_mut().ok_or("calendar object")?;
        cal.remove("schedule_identity");
        let choices = cal
            .remove("destination_choice")
            .unwrap_or_else(|| json!([]));
        let mut other = BTreeMap::new();
        for row in choices.as_array().ok_or("destination choice rows")? {
            require(
                row.as_array().is_some_and(|r| r.len() == 3),
                "destination choice tuple",
            )?;
            let h = row[0].as_u64().ok_or("home label")?;
            let g = row[1].as_u64().ok_or("purpose label")?;
            if g != work[0] {
                require(
                    other.insert((h, g), row[2].clone()).is_none(),
                    "duplicate nonwork choice",
                )?;
            }
        }
        let st = out["static"].as_object_mut().ok_or("static object")?;
        st.remove("identity");
        st.remove("schedule_identity");
        Ok((out, other))
    };
    require(
        strip(prior)? == strip(next)?,
        "capacity correction changed a nonwork factor or fixed field",
    )
}

fn capacity_binding(joint: &Prepared, next: &Prepared, update: &Value) -> Result<Value> {
    capacity_only(&joint.manifest_value, &next.manifest_value)?;
    let p = &update["policy"];
    require(
        p["model"] == "qim_sparse_work_capacity_l1_v1"
            && p["scope"] == "continuous_daily_work_capacity_only"
            && p["prior_manifest_sha256"] == joint.manifest_sha
            && p["prior_sidecar_sha256"] == joint.mm_sha
            && p["prior_schedule_identity"]
                == joint.manifest_value["calendar"]["schedule_identity"]
            && p["prior_mm_identity"] == joint.mm_value["identity"]
            && update["next_schedule_identity"]
                == next.manifest_value["calendar"]["schedule_identity"]
            && update["next_static_identity"] == next.manifest_value["static"]["identity"]
            && update["next_mm_identity"] == next.mm_value["identity"]
            && p == &next.mm_value["work_capacity_choice"],
        "capacity correction source/output binding mismatch",
    )?;
    let d = number(&p["demand"], "work demand")?;
    let cap = number(&p["capacity"], "work capacity")?;
    let tol = number(
        &p["absolute_tolerance_persons"],
        "work certificate tolerance",
    )?;
    require(
        d > 0. && d <= cap && tol == 1e-10 * d,
        "work capacity contract mismatch",
    )?;
    let moved = number(&p["minimum_moved_persons"], "moved mass")?;
    let l1 = number(&p["measured_l1_persons"], "work L1")?;
    for key in [
        "after_excess_persons",
        "max_after_excess",
        "max_row_residual_persons",
        "column_total_residual_persons",
    ] {
        require(
            number(&p[key], key)? <= tol,
            "work capacity certificate residual",
        )?;
    }
    require(
        (l1 - 2. * moved).abs() <= tol,
        "work capacity minimum-L1 certificate",
    )?;
    require(
        count(&p["next_overrides"], "support")? <= count(&p["new_support_upper"], "support bound")?,
        "work support certificate",
    )?;
    Ok(
        json!({"passed":true, "demand":d, "capacity":cap, "moved_persons":moved,
        "l1_persons":l1, "after_excess_persons":p["after_excess_persons"],
        "max_row_residual_persons":p["max_row_residual_persons"],
        "absolute_tolerance_persons":tol}),
    )
}
fn compare(h: &Harness, before: &Prepared, after: &Prepared, stem: &Path) -> Result<Value> {
    h.launch(
        UPDATE,
        &[
            "compare".into(),
            path(&before.manifest)?,
            path(&after.manifest)?,
        ],
        stem,
        None,
    )?;
    let result = read_json(&stem.with_extension("stdout"))?;
    require(
        result["fixed_fields_preserved"] == true,
        "manifest physical fields changed",
    )?;
    Ok(result)
}
fn composition_certificate(
    provisional: &Value,
    correction: &Value,
    total: &Value,
    cap: &Value,
) -> Result<Value> {
    let a = number(&correction["outward_persons"], "total outward persons")?;
    require(a > 0., "positive total outward person mass required")?;
    require(
        correction["mode_tv"].as_f64() == Some(0.) && correction["time_tv"].as_f64() == Some(0.),
        "capacity correction changed mode/time distribution",
    )?;
    let tv = number(&correction["joint_tv"], "capacity joint TV")?;
    let moved = number(&cap["moved_persons"], "capacity moved mass")?;
    let l1 = number(&cap["l1_persons"], "capacity L1")?;
    let mass_tol = number(
        &cap["absolute_tolerance_persons"],
        "capacity mass tolerance",
    )?;
    let l1_tv = l1 / (2. * a);
    let moved_tv = moved / a;
    let l1_residual = (tv - l1_tv).abs();
    let moved_residual = (tv - moved_tv).abs();
    let moved_tolerance = mass_tol / (2. * a) + 1e-12;
    require(
        l1_residual <= 1e-12 && moved_residual <= moved_tolerance,
        "capacity TV composition identity failed",
    )?;
    let provisional_tv = number(&provisional["joint_tv"], "provisional joint TV")?;
    let total_tv = number(&total["joint_tv"], "total joint TV")?;
    require(
        total_tv <= provisional_tv + tv + 1e-10,
        "composed joint TV triangle bound failed",
    )?;
    Ok(
        json!({"passed":true,"outward_persons":a,"correction_joint_tv":tv,
        "l1_over_twice_outward":l1_tv,"moved_over_outward":moved_tv,
        "l1_identity_residual":l1_residual,"l1_identity_tolerance":1e-12,
        "moved_identity_residual":moved_residual,"moved_identity_tolerance":moved_tolerance,
        "total_joint_tv":total_tv,"triangle_upper":provisional_tv+tv,
        "triangle_roundoff_tolerance":1e-10,"nonwork_factors_unchanged":true}),
    )
}

fn one_step(
    h: &Harness,
    case: &str,
    source: &Source,
    dir: &Path,
    epoch: usize,
) -> Result<(Source, Value)> {
    let before_fates = source.validate(h)?;
    let joint_dir = dir.join("joint");
    h.launch(
        UPDATE,
        &[
            "joint".into(),
            path(&source.prepared.manifest)?,
            path(&source.prepared.mm)?,
            path(&source.access)?,
            path(&source.day)?,
            "7200".into(),
            path(&joint_dir)?,
        ],
        &dir.join("prepare_joint"),
        None,
    )?;
    let joint = Prepared::supplied(
        &joint_dir.join("manifest.json"),
        &joint_dir.join("mm.json"),
        case,
    )?;
    let joint_report = read_json(&joint_dir.join("update.json"))?;
    joint_binding(source, &joint_report, &joint)?;
    fixed_service(&source.prepared.mm_value, &joint.mm_value)?;
    let provisional_comparison = compare(h, &source.prepared, &joint, &dir.join("compare_joint"))?;
    let balanced_dir = dir.join("balanced");
    h.launch(
        BALANCE,
        &[
            "balance".into(),
            path(&joint.manifest)?,
            path(&joint.mm)?,
            path(&balanced_dir)?,
        ],
        &dir.join("prepare_capacity"),
        None,
    )?;
    let balanced = Prepared::supplied(
        &balanced_dir.join("manifest.json"),
        &balanced_dir.join("mm.json"),
        case,
    )?;
    fixed_service(&joint.mm_value, &balanced.mm_value)?;
    let capacity_report = read_json(&balanced_dir.join("update.json"))?;
    let capacity = capacity_binding(&joint, &balanced, &capacity_report)?;
    let total_comparison = compare(h, &source.prepared, &balanced, &dir.join("compare_total"))?;
    let correction_comparison = compare(h, &joint, &balanced, &dir.join("compare_capacity"))?;
    let composition = composition_certificate(
        &provisional_comparison,
        &correction_comparison,
        &total_comparison,
        &capacity,
    )?;
    // No later observation is read until the updated day's independent process exits.
    let day_dir = dir.join("day");
    let day = h.day_observed(&balanced, &day_dir, 86400, true, true)?;
    let next = Source::load(
        case,
        &balanced.manifest,
        &balanced.mm,
        &day_dir.join("day.json"),
        &day_dir.join("access_0.json"),
    )?;
    let after_fates = next.validate(h)?;
    let audit_path = dir.join("access_audit.json");
    h.launch(
        AUDIT,
        &[path(dir)?, path(&audit_path)?, "1".into(), "auto".into()],
        &dir.join("audit"),
        None,
    )?;
    let audit = read_json(&audit_path)?;
    require(
        audit["records"] == 1 && audit["violations"] == 0,
        "adaptive day native access audit failed",
    )?;
    source.unchanged()?;
    joint.unchanged()?;
    balanced.unchanged()?;
    let summary = json!({"epoch":epoch,"passed":true,"prior":source.identity(),"next":next.identity(),
        "joint_update_sha256":file_sha(&joint_dir.join("update.json"))?,
        "capacity_update_sha256":file_sha(&balanced_dir.join("update.json"))?,
        "common_prior_observation":true, "fixed_service_preserved":true,
        "before_fates":before_fates,"after_fates":after_fates,
        "provisional_comparison":provisional_comparison,"capacity_comparison":correction_comparison,
        "total_comparison":total_comparison,"capacity":capacity,"composition_certificate":composition,
        "access_audit_sha256":file_sha(&audit_path)?,
        "day_resource":{"wall_s":day["wall_s"],"peak_rss_bytes":day["peak_rss_bytes"],
            "execution_sha256":file_sha(&day_dir.join("run.execution.json"))?},
        "fluid_people":day["calendar_totals_fluid"][0],
        "fluid_vehicles":day["calendar_totals_fluid"][1]});
    Ok((next, summary))
}

fn run_city(h: &Harness, case: &str, inputs: &Path, out: &Path, horizon: u64) -> Result<Value> {
    let mut source = Source::load(
        case,
        &inputs.join("manifest.json"),
        &inputs.join("mm.json"),
        &inputs.join("day.json"),
        &inputs.join("access.json"),
    )?;
    let initial = source.identity();
    source.validate(h)?;
    let mut days = Vec::new();
    for epoch in 1..=STEPS {
        let dir = out.join(format!("epoch_{epoch}"));
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        eprintln!("Q03 {case} adaptive day {epoch}/{STEPS}");
        match one_step(h, case, &source, &dir, epoch) {
            Ok((next, summary)) => {
                write(&dir.join("epoch_receipt.json"), &summary)?;
                days.push(summary);
                source = next;
            }
            Err(error) => {
                let failure =
                    json!({"epoch":epoch,"passed":false,"prior":source.identity(),"error":error});
                write(&dir.join("epoch_receipt.json"), &failure)?;
                days.push(failure);
                return Ok(json!({"case":case,"status":"FAILED","initial":initial,
                    "adaptive_days":days,"candidate_acceptance":{"status":"NOT_RUN"}}));
            }
        }
    }
    let final_input = source.identity();
    let acceptance_dir = out.join("acceptance");
    fs::create_dir(&acceptance_dir).map_err(|e| e.to_string())?;
    eprintln!("Q03 {case} adapted-input acceptance");
    let result = acceptance::run_supplied_case(h, case, &acceptance_dir, horizon, &source.prepared)
        .unwrap_or_else(|error| json!({"case":case,"status":"FAILED","error":error}));
    write(&acceptance_dir.join("case_receipt.json"), &result)?;
    source.unchanged()?;
    let accepted = result["status"] == "VERIFIED_SCOPED"
        && result["source_manifest_sha256"] == source.prepared.manifest_sha
        && result["source_mm_sha256"] == source.prepared.mm_sha;
    Ok(
        json!({"case":case,"status":if accepted {"VERIFIED_SCOPED"} else {"FAILED"},
        "initial":initial,"adaptive_days":days,"final_input":final_input,
        "candidate_acceptance":result,
        "candidate_acceptance_sha256":file_sha(&acceptance_dir.join("case_receipt.json"))?}),
    )
}

pub fn command(bins: &Path, args: &[String]) -> Result<Value> {
    let mut options = BTreeMap::new();
    for pair in args.chunks(2) {
        require(pair.len() == 2
            && ["--root","--inputs","--out","--case"].contains(&pair[0].as_str())
            && options.insert(pair[0].as_str(), pair[1].as_str()).is_none(),
            "usage: metroflow qim-q03-campaign --root REPO --inputs INPUT_ROOT --out NEW_OUT [--case CASE]")?;
    }
    let root = Path::new(options.get("--root").copied().unwrap_or("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let p = plan::validate(&root)?;
    let plan_sha = file_sha(&root.join(plan::AUTHORITY))?;
    let input_root = Path::new(options.get("--inputs").copied().ok_or("missing --inputs")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let selection = options.get("--case").copied().unwrap_or("all");
    require(
        selection == "all" || plan::CASES.contains(&selection),
        "unknown Q03 campaign case",
    )?;
    let bins = bins.canonicalize().map_err(|e| e.to_string())?;
    let h = Harness::with_extra(root, bins, &[UPDATE, BALANCE])?;
    let out = Path::new(options.get("--out").copied().ok_or("missing --out")?);
    fs::create_dir(out).map_err(|e| format!("new Q03 output required: {e}"))?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let mut cases = Vec::new();
    for case in plan::CASES
        .iter()
        .filter(|&&c| selection == "all" || selection == c)
    {
        let dir = out.join(case);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let horizon = plan::refinement_horizon(p["version"].as_str().unwrap(), case);
        let result = run_city(&h, case, &input_root.join(case), &dir, horizon)
            .unwrap_or_else(|error| json!({"case":case,"status":"FAILED","error":error}));
        write(&dir.join("case_receipt.json"), &result)?;
        cases.push(result);
    }
    let unchanged = h.unchanged().is_ok() && file_sha(&h.root.join(plan::AUTHORITY))? == plan_sha;
    let passed = unchanged
        && !cases.is_empty()
        && cases.iter().all(|c| {
            c["status"] == "VERIFIED_SCOPED"
                && c["adaptive_days"].as_array().is_some_and(|days| {
                    days.len() == STEPS && days.iter().all(|d| d["passed"] == true)
                })
        });
    let controller = std::env::current_exe().map_err(|e| e.to_string())?;
    let report = json!({"schema":"metroflow_qim_q03_campaign_v1","scope":selection,
        "status":if passed {"VERIFIED_SCOPED"} else {"FAILED"},
        "passed":passed,"adaptive_steps":STEPS,"theta_s":7200,"relaxation":0.5,
        "matrix_sha256":plan::MATRIX_SHA,"plan_sha256":plan_sha,
        "contract_version":p["version"],"candidate_spec":plan::CANDIDATE_SPEC,
        "controller_sha256":file_sha(&controller)?,"executables":h.hashes,
        "source_files_unchanged":unchanged,"cases":cases,
        "release_accepted":false,"original_exact_credit":0,
        "claim":"three causal factorized joint updates with fluid work-capacity restoration and final adapted-input acceptance"});
    write(&out.join("campaign.json"), &report)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fate_closure_includes_every_outcome_and_stranded_subset() {
        let good = json!({"full":{"totals":{"requested":10,"completed":7,"unreachable":2,
            "unfinished":1,"unsupported":0,"stranded":1}}});
        assert!(fates(&good).is_ok());
        let mut v = good.clone();
        v["full"]["totals"]["stranded"] = json!(2);
        assert!(fates(&v).is_err());
        let mut v = good.clone();
        v["full"]["totals"]["requested"] = json!(11);
        assert!(fates(&v).is_err());
        let mut v = good;
        v["full"]["totals"]["completed"] = json!(7.5);
        assert!(fates(&v).is_err());
    }
    #[test]
    fn fixed_sidecar_rejects_supply_drift_but_allows_policy_records() {
        let before = json!({"identity":"a","manifest_static_identity":"x",
            "service":{"runs":5},"rules":[2],"mode_choice":{"old":1}});
        let mut next = before.clone();
        next["identity"] = json!("b");
        next["joint_choice"] = json!({"updated":true});
        assert!(fixed_service(&before, &next).is_ok());
        next["service"]["runs"] = json!(4);
        assert!(fixed_service(&before, &next).is_err());
    }

    #[test]
    fn capacity_only_rejects_nonwork_or_mode_edits() {
        let prior = json!({"calendar":{"labels":["\"work\"","\"service\""],"modes":[1],
            "profiles":[1],"schedule_identity":"old",
            "destination_choice":[[0,0,[[2,1.]]],[0,1,[[3,1.]]]]},
            "static":{"identity":"old","schedule_identity":"old","step_s":5.}});
        let mut next = prior.clone();
        next["calendar"]["destination_choice"][0][2][0][1] = json!(2.);
        next["calendar"]["schedule_identity"] = json!("new");
        next["static"]["identity"] = json!("new");
        next["static"]["schedule_identity"] = json!("new");
        assert!(capacity_only(&prior, &next).is_ok());
        let mut bad = next.clone();
        bad["calendar"]["destination_choice"][1][2][0][1] = json!(2.);
        assert!(capacity_only(&prior, &bad).is_err());
        next["calendar"]["modes"][0] = json!(2);
        assert!(capacity_only(&prior, &next).is_err());
    }
    #[test]
    fn composition_uses_whole_outward_mass_and_measured_work_correction() {
        let p = json!({"joint_tv":0.2});
        let c = json!({"joint_tv":0.1,"outward_persons":10.,"mode_tv":0.,"time_tv":0.});
        let t = json!({"joint_tv":0.25});
        let cap = json!({"moved_persons":1.,"l1_persons":2.,"absolute_tolerance_persons":1e-8});
        assert!(composition_certificate(&p, &c, &t, &cap).is_ok());
        let mut bad = c.clone();
        bad["outward_persons"] = json!(20.);
        assert!(composition_certificate(&p, &bad, &t, &cap).is_err());
        let mut bad = c.clone();
        bad["time_tv"] = json!(0.01);
        assert!(composition_certificate(&p, &bad, &t, &cap).is_err());
        assert!(composition_certificate(&p, &c, &json!({"joint_tv":0.31}), &cap).is_err());
    }
}
