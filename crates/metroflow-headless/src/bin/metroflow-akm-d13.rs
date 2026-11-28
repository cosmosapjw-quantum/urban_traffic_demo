use metroflow_headless::active_kinetic::{react, split_velocity_selected, Moment, Rates};
use serde_json::{json, Value};

fn marked_gap(l: f64, h: f64, a: f64, d: f64, c: f64) -> f64 {
    c * (h - l) * (d - a) / 2.0
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 2 {
        return Err("usage: metroflow-akm-d13 REPO_ROOT".into());
    }
    let result = synthesis(Path::new(&args[1]))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_projection_different_mark_flux() {
        assert_eq!(marked_gap(0., 1., 0., 8., 1.), 4.);
        assert_eq!(marked_gap(0.5, 0.5, 0., 8., 1.), 0.);
    }
}

fn marked_discriminator() -> Result<Value, String> {
    let mut count = 0;
    let mut max_gap: f64 = 0.;
    let mut max_error: f64 = 0.;
    let rates = Rates {
        alpha: 0.2,
        nu: 0.3,
        tau: 2.,
        target: 1.,
    };
    for i in 0..4 {
        for j in i + 1..=4 {
            let (l, h) = (i as f64 / 4., j as f64 / 4.);
            for bi in 0..4 {
                for bj in bi + 1..=4 {
                    let (a, d) = (2. * bi as f64, 2. * bj as f64);
                    let x = Moment::point(0.5, 1., h, a).add(Moment::point(0.5, 1., l, d));
                    let y = Moment::point(0.5, 1., h, d).add(Moment::point(0.5, 1., l, a));
                    if x != y || !x.valid(8.) {
                        return Err("projection mismatch".into());
                    }
                    // The existing frozen reaction sees identical states.
                    if react(x, rates, 0.5).map_err(|e| e.to_string())?
                        != react(y, rates, 0.5).map_err(|e| e.to_string())?
                    {
                        return Err("local projection mismatch".into());
                    }
                    for ci in 1..=4 {
                        let c = ci as f64 / 4.;
                        let xb = c * (h * a + l * d) / 2.;
                        let yb = c * (h * d + l * a) / 2.;
                        let (_, out) =
                            split_velocity_selected(x, c, 8.).map_err(|e| e.to_string())?;
                        let gap = marked_gap(l, h, a, d, c);
                        if (yb - xb - gap).abs() > 1e-13
                            || (out.mass() - c * x.momentum()).abs() > 1e-13
                        {
                            return Err("atom flux identity mismatch".into());
                        }
                        let error = (out.birth - xb).abs().max((out.birth - yb).abs());
                        if error + 1e-13 < gap / 2. || (error - gap / 2.).abs() > 1e-13 {
                            return Err("minimax midpoint identity mismatch".into());
                        }
                        count += 1;
                        max_gap = max_gap.max(gap);
                        max_error = max_error.max(error);
                    }
                }
            }
        }
    }
    Ok(
        json!({"scope":"equal-mass same-drive atoms, velocity selection c*u; no city run",
        "cases":count,"max_exact_birth_flux_gap_veh_s":max_gap,"max_minimax_error_veh_s":max_error,
        "existing_kernel":"split_velocity_selected; local react projection equal","claim":"conditional mark nonidentifiability, not global no-go"}),
    )
}
#[cfg(test)]
mod marked_tests {
    use super::*;
    #[test]
    fn existing_kernel_discriminator() {
        let r = marked_discriminator().unwrap();
        assert_eq!(r["cases"], 400);
        assert_eq!(r["max_exact_birth_flux_gap_veh_s"], 4.0);
        assert_eq!(r["max_minimax_error_veh_s"], 2.0);
    }
}

use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};
const MANIFEST: &str = "artifacts/akm_d13_synthesis_20261129/S01_inputs.sha256";
fn pinned(root: &Path, rel: &str) -> Result<Value, String> {
    let raw = fs::read(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    let manifest = fs::read_to_string(root.join(MANIFEST)).map_err(|e| e.to_string())?;
    let hash = format!("{:x}", Sha256::digest(&raw));
    let pins: Vec<_> = manifest
        .lines()
        .filter_map(|l| l.split_once("  "))
        .filter(|(_, p)| *p == rel)
        .map(|(h, _)| h)
        .collect();
    if pins.as_slice() != [hash.as_str()] {
        return Err(format!("unbound evidence: {rel}"));
    }
    serde_json::from_slice(&raw).map_err(|e| format!("{rel}: {e}"))
}
fn num(v: &Value, p: &str) -> Result<f64, String> {
    v.pointer(p)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("invalid metric {p}"))
}
fn rows<'a>(v: &'a Value, p: &str) -> Result<&'a [Value], String> {
    v.pointer(p)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("invalid array {p}"))
}
fn close(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.)
}
fn owner_times(
    v: &Value,
    gap: u64,
    flags: (bool, bool),
) -> Result<BTreeMap<u64, (f64, f64)>, String> {
    if v["schema"] != "akm_d07_causal_lab_v1"
        || v["status"] != "EXECUTED_FOR_REVIEW"
        || v["config"]["interarrival_s"] != gap
        || v["config"]["bypass"] != flags.0
        || v["config"]["reroute"] != flags.1
        || v["config"]["seed"] != 7
        || num(v, "/time_s")? != 1800.
        || num(v, "/last_sample/pending")? != 0.
        || num(v, "/last_sample/on_road")? != 0.
    {
        return Err("D07 incompatible scope".into());
    }
    let mut m = BTreeMap::new();
    for o in rows(v, "/owners")? {
        let id = o["id"].as_u64().ok_or("invalid owner id")?;
        let birth = num(o, "/birth")?;
        let done = num(o, "/done")?;
        if done < birth
            || done > 1800.
            || o["phase"] != 2
            || m.insert(id, (birth, done - birth)).is_some()
        {
            return Err("D07 invalid/duplicate owner".into());
        }
    }
    let age = m.values().map(|x| x.1).sum::<f64>();
    if m.len() != 600 / gap as usize
        || num(v, "/last_sample/completed")? != m.len() as f64
        || !close(age, num(v, "/last_sample/completed_age_s")?)
        || !close(age / m.len() as f64, num(v, "/mean_completed_s")?)
    {
        return Err("D07 age/owner ledger mismatch".into());
    }
    Ok(m)
}
fn pair(a: &BTreeMap<u64, (f64, f64)>, b: &BTreeMap<u64, (f64, f64)>) -> Result<Value, String> {
    if a.is_empty() || a.len() != b.len() {
        return Err("D07 unpaired cohort".into());
    }
    let (mut better, mut worse, mut same) = (0, 0, 0);
    let (mut gain, mut harm, mut max_harm, mut net) = (0., 0., 0f64, 0.);
    for (id, (birth, t)) in a {
        let (bb, tt) = b.get(id).ok_or("D07 missing owner")?;
        if birth != bb {
            return Err("D07 changed birth".into());
        }
        let delta = tt - t;
        net += delta;
        if delta > 0. {
            worse += 1;
            harm += delta;
            max_harm = max_harm.max(delta);
        } else if delta < 0. {
            better += 1;
            gain -= delta;
        } else {
            same += 1;
        }
    }
    if !close(net, harm - gain) {
        return Err("D07 contrast mismatch".into());
    }
    Ok(
        json!({"n":a.len(),"better":better,"worse":worse,"same":same,"harm_fraction":worse as f64/a.len() as f64,
        "harm_veh_s":harm,"gain_veh_s":gain,"net_veh_s":net,"mean_delta_s":net/a.len() as f64,"max_harm_s":max_harm}),
    )
}
fn routing(root: &Path) -> Result<Value, String> {
    let mut out = Vec::new();
    for gap in [2, 4, 8] {
        let arm = |name: &str, flags| -> Result<_, String> {
            owner_times(
                &pinned(
                    root,
                    &format!("artifacts/akm_d07_causal_routing_20261128/S06_{gap}_{name}.json"),
                )?,
                gap,
                flags,
            )
        };
        let a = arm("baseline", (false, false))?;
        let b = arm("bypass", (true, false))?;
        let c = arm("reroute", (true, true))?;
        out.push(
            json!({"gap_s":gap,"bypass_vs_baseline":pair(&a,&b)?,"reroute_vs_bypass":pair(&b,&c)?}),
        );
    }
    Ok(
        json!({"scope":"same owner id and birth, drained synthetic D07, not city welfare","comparisons":out}),
    )
}
#[cfg(test)]
mod route_tests {
    use super::*;
    #[test]
    fn actual_owner_distribution() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let r = routing(&root).unwrap();
        assert_eq!(r["comparisons"][0]["reroute_vs_bypass"]["worse"], 128);
        assert_eq!(r["comparisons"][1]["reroute_vs_bypass"]["worse"], 33);
        assert_eq!(r["comparisons"][2]["bypass_vs_baseline"]["worse"], 2);
        assert!(
            r["comparisons"][0]["reroute_vs_bypass"]["net_veh_s"]
                .as_f64()
                .unwrap()
                < 0.
        );
        let mut a = BTreeMap::new();
        let mut b = BTreeMap::new();
        a.insert(1, (0., 2.));
        b.insert(1, (1., 1.));
        assert!(pair(&a, &b).is_err());
    }
}

fn luti_arm(v: &Value, b: bool, e: bool) -> Result<Value, String> {
    if v["schema"] != "akm_d08_luti_v1"
        || v["status"] != "EXECUTED_FOR_REVIEW"
        || v["config"]["bypass"] != b
        || v["config"]["endogenous"] != e
        || v["config"]["seed"] != 7
        || num(v, "/time_s")? != 9000.
        || v["slow_updates"] != 2
    {
        return Err("D08 scope mismatch".into());
    }
    let epochs = rows(v, "/epochs")?;
    if epochs.len() != 3 || v["completed_epochs"] != 3 {
        return Err("D08 epoch count".into());
    }
    let (mut n, mut stock) = (0., 0.);
    let mut observations = Vec::new();
    for (k, r) in epochs.iter().enumerate() {
        let start = 3600. * k as f64;
        let stamp = num(r, "/access/stamp_s")?;
        if r["index"] != k
            || num(r, "/start_s")? != start
            || stamp != start + 1800.
            || r["access"]["city_identity"] != r["city_identity"]
        {
            return Err("D08 access identity/clock".into());
        }
        let requested = num(r, "/activity/residents_requested")?;
        let placed = num(r, "/activity/residents_placed")?;
        let pending = num(r, "/activity/residents_pending")?;
        let trips = num(r, "/activity/work_trips")?;
        let inactive = num(r, "/activity/inactive_placed")?;
        if requested != 150. + 25. * k as f64
            || requested != placed + pending
            || placed != trips + inactive
            || placed > num(r, "/activity/housing")?
            || trips > num(r, "/activity/jobs")?
            || num(r, "/traffic/completed")? != trips
            || num(r, "/traffic/pending")? != 0.
            || num(r, "/traffic/road")? != 0.
        {
            return Err("D08 physical/stock ledger".into());
        }
        let births = rows(r, "/activity/births")?;
        let done = rows(r, "/traffic/done")?;
        if births.len() != trips as usize || done.len() != births.len() || trips <= 0. {
            return Err("D08 age arrays".into());
        }
        let mut s = 0.;
        for (x, y) in births.iter().zip(done) {
            let birth = x.as_f64().ok_or("birth type")?;
            let exit = y.as_f64().ok_or("done type")?;
            if !birth.is_finite() || !exit.is_finite() || birth < 0. || exit < birth || exit > 1800.
            {
                return Err("D08 age chronology".into());
            }
            s += exit - birth;
        }
        if !close(s, num(r, "/traffic/stock_veh_s")?)
            || !close(s / trips, num(r, "/traffic/mean_s")?)
        {
            return Err("D08 age stock mismatch".into());
        }
        if k < 2 {
            let g = &r["growth_after"];
            if num(g, "/consumed_access_stamp_s")? != stamp
                || num(g, "/epoch_s")? != start + 3600.
                || stamp >= num(g, "/epoch_s")?
                || !close(
                    num(g, "/allocations/0")?,
                    num(&epochs[k + 1], "/activity/residents_placed")?,
                )
                || !close(
                    num(g, "/pending_increment")?,
                    num(&epochs[k + 1], "/activity/residents_pending")?,
                )
            {
                return Err("D08 lag or growth transition mismatch".into());
            }
        } else if !r["growth_after"].is_null() {
            return Err("D08 unexpected final growth".into());
        }
        n += trips;
        stock += s;
        observations.push(
            json!({"epoch":k,"access_stamp_s":stamp,"requested":requested,"placed":placed,
            "pending":pending,"trips":trips,"inactive":inactive,"stock_veh_s":s}),
        );
    }
    Ok(json!({"trips":n,"stock_veh_s":stock,"weighted_mean_s":stock/n,"epochs":observations}))
}
fn luti(root: &Path) -> Result<Value, String> {
    let mut arms = Vec::new();
    for b in [false, true] {
        for e in [false, true] {
            let path = format!(
                "artifacts/akm_d08_rust_luti_20261128/S05_b{}_e{}.json",
                b as u8, e as u8
            );
            arms.push(luti_arm(&pinned(root, &path)?, b, e)?);
        }
    }
    let n = arms
        .iter()
        .map(|v| num(v, "/trips"))
        .collect::<Result<Vec<_>, _>>()?;
    let s = arms
        .iter()
        .map(|v| num(v, "/stock_veh_s"))
        .collect::<Result<Vec<_>, _>>()?;
    let m0 = s[2] / n[2];
    let m1 = s[3] / n[3];
    let extensive = (n[3] - n[2]) * m0;
    let intensive = n[3] * (m1 - m0);
    if !close(extensive + intensive, s[3] - s[2]) {
        return Err("D08 decomposition identity".into());
    }
    Ok(
        json!({"scope":"drained one-origin synthetic D08; changed departure profiles; not causal elasticities",
        "arm_order":["00","01","10","11"],"arms":arms,
        "interaction_trips":n[3]-n[2]-n[1]+n[0],"interaction_veh_s":s[3]-s[2]-s[1]+s[0],
        "bypass_endogenous_vs_frozen":{"delta_trips":n[3]-n[2],"delta_stock_veh_s":s[3]-s[2],
        "extensive_veh_s":extensive,"intensive_veh_s":intensive}}),
    )
}
#[cfg(test)]
mod luti_tests {
    use super::*;
    #[test]
    fn actual_factorial_and_lag() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let r = luti(&root).unwrap();
        assert_eq!(r["interaction_trips"], 75.0);
        assert_eq!(r["interaction_veh_s"], -2018.0);
        assert_eq!(r["bypass_endogenous_vs_frozen"]["extensive_veh_s"], 5180.0);
        assert!(close(
            r["bypass_endogenous_vs_frozen"]["intensive_veh_s"]
                .as_f64()
                .unwrap(),
            -7198.
        ));
        let mut bad = pinned(&root, "artifacts/akm_d08_rust_luti_20261128/S05_b1_e1.json").unwrap();
        bad["epochs"][0]["growth_after"]["consumed_access_stamp_s"] = json!(3600.);
        assert!(luti_arm(&bad, true, true).is_err());
    }
}

fn kinetics(root: &Path) -> Result<Value, String> {
    let base = "artifacts/active_kinetic_meso_20261128";
    let micro = pinned(root, &format!("{base}/R07_micro_pdmp.json"))?;
    let resp = pinned(root, &format!("{base}/R07_response_oracle.json"))?;
    let oracle = pinned(root, &format!("{base}/R07_independent_oracle.json"))?;
    if micro["schema"] != "akm_micro_pdmp_v1"
        || num(&micro, "/rates/target")? != 1.
        || oracle["status"] != "PASS"
    {
        return Err("Q1 scope mismatch".into());
    }
    let alpha = num(&micro, "/rates/alpha")?;
    let nu = num(&micro, "/rates/nu")?;
    let tau = num(&micro, "/rates/tau")?;
    if alpha <= 0. || nu <= 0. || tau <= 0. {
        return Err("stationary beta prerequisites".into());
    }
    let p = alpha / (alpha + nu);
    let variance = p * (1. - p) / (1. + (alpha + nu) * tau);
    if !close(p, num(&micro, "/stationary_mean")?)
        || !close(variance, num(&micro, "/stationary_variance")?)
    {
        return Err("Q1 stationary mismatch".into());
    }
    let m = rows(&micro, "/results")?;
    if m.len() != 2
        || num(&m[1], "/time_s")? != 200.
        || m.iter()
            .any(|r| r["within_joint_hoeffding_plus_numerical_tolerance"] != true)
    {
        return Err("Q1 micro scope".into());
    }
    let mut mx: f64 = 0.;
    for x in rows(&resp, "/results")? {
        let a = x["expected"].as_array().ok_or("complex expected")?;
        let b = x["measured"].as_array().ok_or("complex measured")?;
        if a.len() != 2 || b.len() != 2 {
            return Err("complex response shape".into());
        }
        let (ar, ai, br, bi) = (
            a[0].as_f64().ok_or("ar")?,
            a[1].as_f64().ok_or("ai")?,
            b[0].as_f64().ok_or("br")?,
            b[1].as_f64().ok_or("bi")?,
        );
        let den = ar.hypot(ai);
        if den <= 0. {
            return Err("zero response".into());
        }
        let err = (ar - br).hypot(ai - bi) / den;
        if !close(err, num(x, "/relative_error")?) {
            return Err("Q1 response recompute mismatch".into());
        }
        mx = mx.max(err);
    }
    Ok(
        json!({"scope":"frozen homogeneous PDMP and small periodic perturbation, not network stability/calibration",
        "stationary_mean":p,"stationary_variance":variance,"sample_at_200s":m[1]["micro_means_sigma_u_u2"],
        "sample_variance_200s":num(&m[1],"/sample_variance")?,"response_max_relative_error":mx,
        "prior_rational_pushforwards":oracle["rational_pushforwards"],"prior_rk4_cases":oracle["rk4_mean_cases"]}),
    )
}
fn synthesis(root: &Path) -> Result<Value, String> {
    let local = kinetics(root)?;
    let mark = marked_discriminator()?;
    let route = routing(root)?;
    let growth = luti(root)?;
    let d04 = pinned(
        root,
        "artifacts/akm_observables_owners_20261128/S09_audit.json",
    )?;
    let d05 = pinned(root, "artifacts/akm_d05_final_20261128/S09_audit.json")?;
    let d07 = pinned(
        root,
        "artifacts/akm_d07_causal_routing_20261128/S09_audit.json",
    )?;
    let d08 = pinned(root, "artifacts/akm_d08_rust_luti_20261128/S09_audit.json")?;
    let d09 = pinned(
        root,
        "artifacts/akm_d09_final_cohort_20261128/S09_audit.json",
    )?;
    let d11 = pinned(
        root,
        "artifacts/akm_d11_decision_20261128/S06_decision.json",
    )?;
    if d04["status"] != "VERIFIED_SCOPED"
        || d05["status"] != "D05_FINAL_SELECTION_VERIFIED_SCOPED_NOT_RELEASE"
        || d07["status"] != "D07_VERIFIED_SCOPED_SYNTHETIC_NOT_RELEASE"
        || d08["status"] != "D08_VERIFIED_SCOPED_LAGGED_LUTI_AND_NATIVE_ENTRY_NOT_RELEASE"
        || d09["status"] != "D09_FINAL_ATTEMPT_NOT_ACCEPTED"
        || d11["status"] != "NO_CANDIDATE_RESEARCH_DECISION"
        || d11.get("candidate_selected").is_none()
        || !d11["candidate_selected"].is_null()
        || d11["original_release"] != "UNCHANGED_BLOCKED"
        || rows(&d11, "/candidate_matrix")?.len() != 3
        || rows(&d11, "/candidate_matrix")?
            .iter()
            .any(|r| r["eligible"] != false)
    {
        return Err("terminal predecessor evidence changed".into());
    }
    let raw = fs::read(root.join("docs/v1/PLAN.json")).map_err(|e| e.to_string())?;
    let plan_hash = format!("{:x}", Sha256::digest(&raw));
    if plan_hash != "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313" {
        return Err("original PLAN changed".into());
    }
    let plan: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let nodes = rows(&plan, "/nodes")?;
    let v03 = nodes
        .iter()
        .find(|n| n["id"] == "V03")
        .ok_or("V03 missing")?;
    if v03["status"] != "BLOCKED" {
        return Err("V03 authority mismatch".into());
    }
    let q = vec![
        json!({"id":"Q1","disposition":"SCOPED_LOCAL","retained":"frozen PDMP moments, stationary variance, periodic response","unresolved":"calibration, nonlinear network wave stability"}),
        json!({"id":"Q2","disposition":"SCOPED_NEGATIVE_AND_POSITIVE","retained":"positive local maps, finite supply, marked-flux identifiability witness","unresolved":"joint refinement, ordered/marked closure, city spillback"}),
        json!({"id":"Q3","disposition":"SCOPED_SYNTHETIC","retained":"paired routing gains and harms, finite information","unresolved":"original city coupling, welfare and general effects"}),
        json!({"id":"Q4","disposition":"SCOPED_SYNTHETIC","retained":"strict lag, activity and travel stock decomposition","unresolved":"empirical calibration, full-city feedback"}),
        json!({"id":"Q5","disposition":"NONACCEPTANCE","retained":"original owner/checkpoint prefix evidence and preparation","unresolved":"fixed support deficit, full-day replay and holdout"}),
    ];
    Ok(
        json!({"schema":"akm_d13_terminal_synthesis_v1","status":"TERMINAL_RESEARCH_NO_CANDIDATE",
        "model_identity":"akm-d13-evidence-synthesis-v1","scope":"finite research synthesis; no new city trajectories or release",
        "candidate_selected":null,"questions":q,"kinetic":local,"marked_transport":mark,"routing":route,"luti":growth,
        "prior_candidate_matrix":d11["candidate_matrix"],"d09_physical_clock_s":d11["d"]["last_actual_time_s"],
        "prior_support_bound_person_trips":d11["d"]["parent_profile_uncompleted_lower_bound"],
        "original_plan_sha256":plan_hash,"original_v03_status":v03["status"],"original_plan_version":plan["version"],
        "original_plan_implemented_nodes":plan["implementation_progress"]["completed_count"],
        "original_plan_total_nodes":nodes.len(),"original_plan_accepted_nodes":nodes.iter().filter(|n|n["status"]=="ACCEPTED").count(),
        "original_full_day_campaign":"NOT_RUN_THIS_EPOCH_0_OF_9_HISTORICAL","new_city_simulations":0,
        "next":"NO_AUTOMATIC_NODE; new scientific scope requires explicit user decision"}),
    )
}
#[cfg(test)]
mod synthesis_tests {
    use super::*;
    #[test]
    fn terminal_does_not_promote_any_candidate() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let x = synthesis(&root).unwrap();
        assert_eq!(x["questions"].as_array().unwrap().len(), 5);
        assert_eq!(x["original_v03_status"], "BLOCKED");
        assert!(x["candidate_selected"].is_null());
        assert_eq!(x["new_city_simulations"], 0);
        assert!(pinned(&root, "docs/akm/RESEARCH_SSOT_KO.md").is_err());
    }
}
