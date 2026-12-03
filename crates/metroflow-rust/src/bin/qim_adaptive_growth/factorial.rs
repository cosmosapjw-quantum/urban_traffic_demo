//! Matched one-step interventions on a byte-locked, previously executed slow
//! checkpoint. Reuse the common growth and preference preparations, not the
//! outcomes. The 11 arm preserves the historical transition metadata.
use super::{
    capacity_only, file_sha, identity, num, path, read, require, reseal, same_supply, string,
    transfer, write, Runner, Source, BALANCE, R, UPDATE,
};
use _metroflow_rust::{
    frozen_city::{Case, Matrix},
    qim_luti::{spec_without_mm, step, State},
    qim_mm_prepare::{prepare_lineage, Service},
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path, time::Instant};

const LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_factorial_20261203/checkpoint_sources.json"
));

struct Growth {
    state: State,
    snapshot: Value,
    manifest: Value,
    mm: Value,
    summary: Value,
}

fn prepare_growth(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    prior: &State,
    snapshot: &Value,
    source: &Source,
    base: &Value,
    increment: u64,
) -> R<Growth> {
    let mut state = prior.clone();
    state.config.increment = increment;
    let (mut next, snapshot, manifest, mut summary) =
        step(matrix, case, &state, snapshot.clone(), &source.access).map_err(|e| e.to_string())?;
    summary["next_service"] = json!("arterial-high");
    next.services.push("arterial-high".into());
    *next.chain.last_mut().ok_or("missing growth lineage")? = summary.clone();
    let mm = prepare_lineage(
        root,
        matrix,
        case,
        &manifest,
        Service::parse("arterial-high").map_err(|e| e.to_string())?,
        false,
        Some((&json!({"chain":next.chain}), base)),
    )
    .map_err(|e| e.to_string())?;
    same_supply(&source.mm, &mm)?;
    let pop0 = prior.stocks.iter().map(|s| s.residents()).sum::<u64>();
    let pop1 = next.stocks.iter().map(|s| s.residents()).sum::<u64>();
    require(
        next.epoch == prior.epoch + 1
            && next.requested_inmigrants == prior.requested_inmigrants + increment
            && pop1 >= pop0
            && pop1 - pop0 + next.pending == increment + prior.pending,
        "growth ledger",
    )?;
    if increment == 0 {
        require(
            prior.pending == 0
                && next.pending == 0
                && pop1 == pop0
                && serde_json::to_value(&next.stocks)? == serde_json::to_value(&prior.stocks)?,
            "zero-growth stock must be invariant",
        )?;
    }
    Ok(Growth {
        state: next,
        snapshot,
        manifest,
        mm,
        summary,
    })
}

fn metrics(source: &Source) -> R<Value> {
    let f = &source.access["full"]["totals"];
    let requested = num(&f["requested"])?;
    require(requested > 0., "positive outward demand required")?;
    let completed = num(&f["completed"])?;
    let mut delay = 0.;
    for x in source.day["road_ledger_by_class"]
        .as_array()
        .ok_or("road ledger")?
    {
        delay += num(&x[2])? + num(&x[3])?;
    }
    let cost = transfer::service_cost(&source.access)?.ok_or("no service observation")?;
    let imp = source.access["full"]["rows"]
        .as_array()
        .ok_or("access rows")?;
    let mut score = 0.;
    let mut total = 0.;
    for row in imp {
        let n = num(&row["requested"])?;
        if n > 0. {
            let s = num(&row["impedance_mean"])?;
            require(s <= 1., "invalid impedance")?;
            score += n * s;
            total += n;
        }
    }
    require(total == requested, "impedance denominator")?;
    Ok(json!({
        "requested":requested, "completed":completed, "completion_fraction":completed/requested,
        "unreachable":num(&f["unreachable"])?,
        "unfinished":num(&f["unfinished"])?,
        "unsupported":num(&f["unsupported"])?,
        "stranded":num(&f["stranded"])?,
        "service_cost_s":cost,
        "car_vehicles":num(&source.day["vehicles"]["offered"][0])?,
        "road_wait_vehicle_s":delay,
        "impedance_mean":score/requested
    }))
}

fn effects(y: [f64; 4]) -> Value {
    let [a, b, c, d] = y; // 00, 01, 10, 11; growth first index
    let dg = c - a;
    let da = b - a;
    let i = (d - c) - (b - a);
    json!({"y00":a,"y01":b,"y10":c,"y11":d,
        "growth_at_A0":dg,"adaptation_at_G0":da,"interaction":i,
        "growth_symmetric":dg+i/2.,"adaptation_symmetric":da+i/2.,
        "total":d-a})
}

fn check_physics(a: &Source, b: &Source) -> R<bool> {
    // Distinguish semantic physical observation equality from identity fields.
    for k in [
        "persons",
        "vehicles",
        "cargo_kg",
        "freight",
        "product",
        "road_ledger_by_class",
        "road_totals",
        "offer_entry_audit",
        "car_travel_time_s",
        "qim_choice_by_purpose_od",
        "qim_choice_by_purpose_hour",
    ] {
        require(
            !a.day[k].is_null() && !b.day[k].is_null(),
            "missing physical field",
        )?;
        if a.day[k] != b.day[k] {
            return Ok(false);
        }
    }
    let mm = |v: &Value| -> R<Value> {
        let mut v = v["multimodal"].clone();
        v.as_object_mut()
            .ok_or("missing multimodal report")?
            .remove("input_identity");
        Ok(v)
    };
    let hours = |v: &Value| -> R<Value> {
        let mut h = v["hourly"].clone();
        let rows = h.as_array_mut().ok_or("missing hourly report")?;
        require(rows.len() == 24, "full-day hourly report")?;
        for x in rows {
            x.as_object_mut().ok_or("hour row")?.remove("wall_s");
        }
        Ok(h)
    };
    Ok(a.access["full"] == b.access["full"]
        && mm(&a.day)? == mm(&b.day)?
        && hours(&a.day)? == hours(&b.day)?)
}

fn arm(
    out: &Path,
    case: &Case,
    runner: &Runner,
    source: &Source,
    g: &Growth,
    choice: &Value,
    choice_sha: &str,
    latent: f64,
    next_rate: f64,
    anchor: f64,
    cost: Option<f64>,
    name: &str,
) -> R<Value> {
    let ep = out.join(name);
    fs::create_dir(&ep)?;
    let mut next = g.state.clone();
    let mut fresh = g.manifest.clone();
    let mut mm = g.mm.clone();
    write(&ep.join("fresh_manifest.json"), &fresh)?;
    write(&ep.join("growth.json"), &g.summary)?;
    let report = transfer::transfer(choice, &mut fresh, &case.day, latent, next_rate)?;
    mm["q04_growth_choice"] = json!({"schema":"q04_lagged_growth_v1","prior":source.hash,
        "joint_manifest_sha256":choice_sha,"growth_sha256":file_sha(&ep.join("growth.json"))?,
        "reference_cost_s":anchor,"prior_cost_s":cost,"transfer":report});
    reseal(&mut fresh, &mut mm)?;
    let prop = ep.join("proposal");
    fs::create_dir(&prop)?;
    write(&prop.join("manifest.json"), &fresh)?;
    write(&prop.join("mm.json"), &mm)?;
    let bal = ep.join("balanced");
    runner.launch(
        BALANCE,
        &[
            "balance".into(),
            path(&prop.join("manifest.json"))?,
            path(&prop.join("mm.json"))?,
            path(&bal)?,
        ],
        &ep.join("balance"),
        None,
    )?;
    let bm = read(&bal.join("manifest.json"))?;
    let bmm = read(&bal.join("mm.json"))?;
    identity(&bm, &bmm)?;
    capacity_only(&fresh, &bm)?;
    let cert = read(&bal.join("update.json"))?;
    let policy = &cert["policy"];
    let tol = num(&policy["absolute_tolerance_persons"])?;
    let t = num(&report["T_new"])?;
    require(
        policy["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
            && policy["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
            && cert["next_mm_identity"] == bmm["identity"]
            && policy == &bmm["work_capacity_choice"],
        "capacity provenance",
    )?;
    require(
        (num(&policy["minimum_moved_persons"])? - t).abs() <= tol
            && (num(&policy["measured_l1_persons"])? - 2. * t).abs() <= tol
            && transfer::excess(&bm)? <= tol
            && tol == 1e-10 * num(&report["work"])?,
        "capacity result",
    )?;
    let exec = runner.day(
        &bal.join("manifest.json"),
        &bal.join("mm.json"),
        &ep.join("day"),
        86400,
        true,
    )?;
    let observed = Source::read(&ep, runner, &case.id)?;
    require(
        spec_without_mm(string(&observed.day["run_spec"])?) == next.run_spec,
        "run law changed",
    )?;
    observed.bind_state(&mut next)?;
    require(
        next.stocks.iter().map(|s| s.residents()).sum::<u64>() as f64
            == num(&report["population_after"])?,
        "growth state mass",
    )?;
    write(&ep.join("state.json"), &serde_json::to_value(&next)?)?;
    write(&ep.join("snapshot.json"), &g.snapshot)?;
    source.unchanged()?;
    let m = metrics(&observed)?;
    let receipt = json!({"arm":name,"epoch":next.epoch,"case":case.id,"prior":source.hash,"next":observed.hash,
        "reference_cost_s":anchor,"prior_cost_s":cost,"next_cost_s":transfer::service_cost(&observed.access)?,
        "report":report,"capacity":policy,"fates":observed.access["full"]["totals"],"pending":next.pending,
        "execution":exec,"metrics":m});
    write(&ep.join("receipt.json"), &receipt)?;
    Ok(receipt)
}

fn admitted(all: bool, stock: bool, control: &Value, restart: &Value) -> bool {
    all && stock && control["physical_equal"] == true && restart["passed"] == true
}

pub fn run(args: &[String]) -> R<()> {
    let [root, matrix_p, checkpoint_root, bins, case_id, out] = args else {
        return Err("adaptive-factorial ROOT MATRIX CHECKPOINT_ROOT BIN_DIR CASE NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let checkpoints = Path::new(checkpoint_root).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "locked release matrix differs",
    )?;
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| &c.id == case_id)
        .ok_or("unknown case")?;
    let city = case.id.split('_').next().ok_or("city")?;
    let lock: Value = serde_json::from_str(LOCK)?;
    let row = &lock["cases"][city];
    let dir = checkpoints.join(string(&row["directory"])?);
    for (p, h) in row["files"].as_object().ok_or("locked checkpoint files")? {
        require(
            file_sha(&dir.join(p))? == string(h)?,
            &format!("locked checkpoint hash differs: {p}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (bin, h) in &runner.hashes {
        require(
            h == string(&lock["bins"][bin])?,
            "locked engine/helper binary differs",
        )?;
    }
    let prior_dir = dir.join("epoch_2");
    let expected_dir = dir.join("epoch_3");
    let source = Source::read(&prior_dir, &runner, case_id)?;
    let expected = Source::read(&expected_dir, &runner, case_id)?;
    let receipt = read(&prior_dir.join("receipt.json"))?;
    let campaign = read(&root.join(format!(
        "artifacts/qim_q04_growth_20261203/{city}_campaign.json"
    )))?;
    require(
        receipt == campaign["epochs"][1]
            && receipt["next"] == source.hash
            && campaign["epochs"][2]["next"] == expected.hash,
        "committed campaign binding",
    )?;
    let prior: State = serde_json::from_value(read(&prior_dir.join("state.json"))?)?;
    let snapshot = read(&prior_dir.join("snapshot.json"))?;
    let base = read(&dir.join("baseline_manifest.json"))?;
    require(
        prior.config.case == *case_id
            && prior.epoch == 2
            && prior.pending == 0
            && prior.config.increment == 1000
            && prior.chain.len() == 2
            && prior.services.len() == 3
            && prior.city_identity == string(&snapshot["identity"])?
            && prior.mm_identity == string(&source.mm["identity"])?
            && prior.run_city_identity == string(&source.m["calendar"]["city_identity"])?
            && prior.manifest_static_identity == string(&source.m["static"]["identity"])?
            && prior.run_spec == spec_without_mm(string(&source.day["run_spec"])?),
        "slow checkpoint binding",
    )?;
    let anchor = num(&receipt["reference_cost_s"])?;
    let latent = num(&receipt["report"]["rate_after"])?;
    let r0 = if case.day == "weekday" { 0.15 } else { 0.4 };
    let cost = transfer::service_cost(&source.access)?;
    let nr = transfer::rate(latent, r0, cost, anchor);
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let joint = out.join("joint");
    let t0 = Instant::now();
    runner.launch(
        UPDATE,
        &[
            "joint".into(),
            path(&prior_dir.join("balanced/manifest.json"))?,
            path(&prior_dir.join("balanced/mm.json"))?,
            path(&prior_dir.join("day/access_0.json"))?,
            path(&prior_dir.join("day/day.json"))?,
            "7200".into(),
            path(&joint)?,
        ],
        &out.join("joint"),
        None,
    )?;
    let jm = read(&joint.join("manifest.json"))?;
    let jmm = read(&joint.join("mm.json"))?;
    identity(&jm, &jmm)?;
    let ju = read(&joint.join("update.json"))?;
    require(
        ju["prior_manifest_sha256"] == source.hash["manifest_sha256"]
            && ju["prior_day_sha256"] == source.hash["day_sha256"]
            && ju["policy"]["prior_access_sha256"] == source.hash["access_sha256"]
            && ju["next_mm_identity"] == jmm["identity"],
        "joint provenance",
    )?;
    let joint_sha = file_sha(&joint.join("manifest.json"))?;
    let mut growths = Vec::new();
    for increment in [0, 1000] {
        growths.push(prepare_growth(
            &root, &matrix, case, &prior, &snapshot, &source, &base, increment,
        )?);
    }
    let prep_wall = t0.elapsed().as_secs_f64();
    let mut arms = BTreeMap::new();
    for (gidx, g) in growths.iter().enumerate() {
        for aidx in 0..=1 {
            let name = format!("g{gidx}a{aidx}");
            let (choice, sha, rate) = if aidx == 0 {
                (&source.m, string(&source.hash["manifest_sha256"])?, latent)
            } else {
                (&jm, joint_sha.as_str(), nr)
            };
            let res = arm(
                &out, case, &runner, &source, g, choice, sha, latent, rate, anchor, cost, &name,
            );
            let row = match res {
                Ok(v) => {
                    println!(
                        "{}",
                        json!({"arm":name,"metrics":v["metrics"],"passed":true})
                    );
                    v
                }
                Err(e) => {
                    let v = json!({"arm":name,"error":e.to_string(),"passed":false});
                    println!("{v}");
                    v
                }
            };
            arms.insert(name, row);
        }
    }
    let all = arms.values().all(|a| a.get("metrics").is_some());
    let mut contrasts = BTreeMap::new();
    let mut restart = json!({"passed":false,"reason":"missing 11 arm"});
    let mut control = json!({"observed":false});
    if arms["g0a0"].get("metrics").is_some() {
        let actual = Source::read(&out.join("g0a0"), &runner, case_id)?;
        control = json!({"observed":true,"physical_equal":check_physics(&source,&actual)?,
            "prior_metrics":metrics(&source)?,"arm_metrics":metrics(&actual)?});
    }
    if arms["g1a1"].get("metrics").is_some() {
        let actual = Source::read(&out.join("g1a1"), &runner, case_id)?;
        let mut equal = BTreeMap::new();
        for f in [
            "balanced/manifest.json",
            "balanced/mm.json",
            "state.json",
            "snapshot.json",
            "day/access_0.json",
        ] {
            equal.insert(
                f,
                file_sha(&out.join("g1a1").join(f))? == file_sha(&expected_dir.join(f))?,
            );
        }
        let final_hash = |s: &Source| -> R<String> {
            Ok(string(
                &s.day["state_digests"]
                    .as_array()
                    .and_then(|v| v.last())
                    .ok_or("final digest")?["sha256"],
            )?
            .to_owned())
        };
        let digest = final_hash(&actual)? == final_hash(&expected)?;
        let physical = check_physics(&actual, &expected)?;
        restart = json!({"passed":equal.values().all(|x|*x)&&digest&&physical,
            "equal_files":equal,"final_digest_equal":digest,"physical_equal":physical,
            "actual_final_digest":final_hash(&actual)?,"expected_final_digest":final_hash(&expected)?});
    }
    let mut stock_equal = true;
    if all {
        for g in 0..=1 {
            let a = read(&out.join(format!("g{g}a0/state.json")))?;
            let b = read(&out.join(format!("g{g}a1/state.json")))?;
            stock_equal &= a["stocks"] == b["stocks"]
                && a["pending"] == b["pending"]
                && a["city_identity"] == b["city_identity"];
        }
        require(
            stock_equal,
            "matched growth stock differs across adaptation arms",
        )?;
        for k in arms["g0a0"]["metrics"].as_object().ok_or("metrics")?.keys() {
            let y = [
                num(&arms["g0a0"]["metrics"][k])?,
                num(&arms["g0a1"]["metrics"][k])?,
                num(&arms["g1a0"]["metrics"][k])?,
                num(&arms["g1a1"]["metrics"][k])?,
            ];
            contrasts.insert(k.clone(), effects(y));
        }
    }
    source.unchanged()?;
    expected.unchanged()?;
    let result = json!({"schema":"q04_matched_factorial_v1","case":case_id,"checkpoint":source.hash,
        "prior_state_sha256":file_sha(&prior_dir.join("state.json"))?,
        "shared_preparations":{"growth":2,"joint_update":1,"wall_s":prep_wall},
        "arms":arms,"contrasts":contrasts,"matched_stock":stock_equal&&all,
        "no_intervention_control":control,"slow_restart":restart,"all_arms_completed":all,
        "passed":admitted(all,stock_equal,&control,&restart)});
    write(&out.join("factorial.json"), &result)?;
    println!(
        "{}",
        json!({"all_arms_completed":all,"slow_restart":restart,"control":control})
    );
    require(
        result["passed"] == true,
        "factorial or restart check failed; retain arm evidence",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_op_and_restart_required_for_admission() {
        let c = json!({"physical_equal":true});
        let r = json!({"passed":true});
        assert!(admitted(true, true, &c, &r));
        assert!(!admitted(true, true, &json!({"physical_equal":false}), &r));
        assert!(!admitted(true, true, &json!({}), &r));
        assert!(!admitted(true, true, &c, &json!({"passed":false})));
        assert!(!admitted(false, true, &c, &r));
        assert!(!admitted(true, false, &c, &r));
    }
    #[test]
    fn exact_interaction_and_symmetric_split() {
        let v = effects([2., 5., 7., 16.]);
        assert_eq!(v["interaction"], 6.);
        assert_eq!(v["growth_at_A0"], 5.);
        assert_eq!(v["adaptation_at_G0"], 3.);
        assert_eq!(v["growth_symmetric"], 8.);
        assert_eq!(v["adaptation_symmetric"], 6.);
        assert_eq!(v["total"], 14.);
    }
    #[test]
    fn additive_and_negative() {
        assert_eq!(effects([10., 8., 11., 9.])["interaction"], 0.);
        assert_eq!(effects([0., 4., 7., 5.])["interaction"], -6.);
    }
}

#[path = "trajectory.rs"]
mod trajectory;
pub(super) fn trajectory_run(a:&[String])->R<()> {trajectory::run(a)}
