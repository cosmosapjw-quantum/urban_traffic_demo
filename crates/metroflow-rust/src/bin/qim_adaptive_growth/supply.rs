//! Causal job opportunity expansion on a verified existing land-use state.
use super::{
    capacity_only, file_sha, identity, num, path, read, require, reseal, same_supply, seal, string,
    transfer, write, Runner, Source, BALANCE, R, UPDATE,
};
use _metroflow_rust::{
    frozen_city::{Case, Matrix},
    qim_luti::{spec_without_mm, State},
    qim_mm_prepare::{prepare_lineage, Service},
    v1_prepare_city::prepare_snapshot,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::Instant,
};
const LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_supply_20261203/checkpoint_sources.json"
));
#[derive(Clone, Debug)]
struct Candidate {
    id: String,
    cap: u64,
    requested: u64,
    completed: u64,
}
fn integer(v: &Value) -> R<u64> {
    let x = num(v)?;
    require(
        x.fract() == 0. && x <= u64::MAX as f64 / 2.,
        "integer count",
    )?;
    Ok(x as u64)
}
fn allocation(mut candidates: Vec<Candidate>, budget: u64) -> R<Vec<(String, u64)>> {
    require(
        candidates
            .iter()
            .all(|c| c.requested > 0 && c.completed <= c.requested),
        "invalid investment observation",
    )?;
    require(
        candidates
            .iter()
            .map(|c| c.id.as_str())
            .collect::<BTreeSet<_>>()
            .len()
            == candidates.len(),
        "duplicate investment destination",
    )?;
    candidates.sort_by(|a, b| {
        ((b.completed as u128) * (a.requested as u128))
            .cmp(&((a.completed as u128) * (b.requested as u128)))
            .then(a.id.cmp(&b.id))
    });
    let mut left = budget;
    let mut out = vec![];
    for c in candidates {
        let d = left.min(c.cap);
        if d > 0 {
            out.push((c.id, d));
            left -= d;
        }
        if left == 0 {
            break;
        }
    }
    require(left == 0, "insufficient eligible investment capacity")?;
    Ok(out)
}
fn stocks(v: &Value) -> R<BTreeMap<String, (u64, u64, u64, u64)>> {
    let mut out = BTreeMap::new();
    for b in v["blocks"].as_array().ok_or("snapshot blocks")? {
        let id = string(&b["id"])?.to_owned();
        let x = (
            integer(&b["jobs"])?,
            integer(&b["job_capacity"])?,
            integer(&b["residents"])?,
            integer(&b["housing_capacity"])?,
        );
        require(
            x.0 <= x.1 && x.2 <= x.3 && out.insert(id, x).is_none(),
            "snapshot stock",
        )?;
    }
    Ok(out)
}
fn invest(source: &Source, snap: &Value, expand: bool) -> R<(Value, Value)> {
    let st = stocks(snap)?;
    let j = st.values().map(|x| x.0).sum::<u64>();
    let p = st.values().map(|x| x.2).sum::<u64>();
    require(
        num(&source.access["full"]["total_opportunities"])? == j as f64 && p == 106000,
        "source opportunity/resident binding",
    )?;
    let mut observations = BTreeMap::<String, (u64, u64)>::new();
    for r in source.access["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("OD ledger")?
    {
        if r[2] != "\"work\"" {
            continue;
        }
        let id = string(&r[1])?.to_owned();
        let n = integer(&r[3])?;
        let c = integer(&r[4])?;
        require(
            c <= n && st.get(&id).is_some_and(|x| x.0 > 0),
            "work destination count",
        )?;
        let x = observations.entry(id).or_default();
        x.0 = x.0.checked_add(n).ok_or("work requested overflow")?;
        x.1 = x.1.checked_add(c).ok_or("work completed overflow")?;
    }
    let doors: BTreeSet<&str> = source.mm["doors"]
        .as_array()
        .ok_or("doors")?
        .iter()
        .map(|x| string(&x[0]))
        .collect::<R<_>>()?;
    let candidates: Vec<_> = st
        .iter()
        .filter_map(|(id, (jobs, cap, _, _))| {
            let (n, c) = observations.get(id).copied().unwrap_or((0, 0));
            (*jobs > 0 && *cap > *jobs && n > 0 && doors.contains(id.as_str())).then(|| Candidate {
                id: id.clone(),
                cap: (cap - jobs).min(100),
                requested: n,
                completed: c,
            })
        })
        .collect();
    let eligible = candidates.iter().map(|x| x.cap).sum::<u64>();
    let nominal = p / 2;
    let budget = if expand {
        1000u64.min(nominal.saturating_sub(j)).min(eligible)
    } else {
        0
    };
    let added = allocation(candidates.clone(), budget)?;
    let add: BTreeMap<_, _> = added.iter().cloned().collect();
    let mut next = snap.clone();
    for b in next["blocks"].as_array_mut().ok_or("snapshot blocks")? {
        let id = string(&b["id"])?.to_owned();
        if let Some(d) = add.get(&id) {
            b["jobs"] = json!(integer(&b["jobs"])? + d);
        }
    }
    let next_st = stocks(&next)?;
    require(
        st.keys().eq(next_st.keys())
            && st.iter().all(|(k, (v, cap, h, hcap))| {
                let x = next_st[k];
                x.0 >= *v && x.1 == *cap && x.2 == *h && x.3 == *hcap && (*v > 0) == (x.0 > 0)
            })
            && next_st.values().map(|x| x.0).sum::<u64>() == j + budget,
        "job stock ledger",
    )?;
    seal(&mut next, "identity")?;
    let index: BTreeMap<&str, &Candidate> = candidates.iter().map(|c| (c.id.as_str(), c)).collect();
    let details=added.iter().map(|(id,d)|->R<Value>{
        let c=index.get(id.as_str()).ok_or("allocated destination absent")?;
        Ok(json!({"block":id,"added":d,"requested":c.requested,"completed":c.completed,"local_limit":c.cap}))
    }).collect::<R<Vec<_>>>()?;
    Ok((
        next,
        json!({"stock_before":j,"stock_after":j+budget,"added":budget,"nominal_workers":nominal,"eligible_slot_budget":eligible,
        "eligible_blocks":candidates.len(),"projects":details,"rule":"rank_completed_over_requested_exact_rational; cap100/block; budget1000/epoch"}),
    ))
}
fn metrics(s: &Source) -> R<Value> {
    let f = &s.access["full"]["totals"];
    let mut wait = 0.;
    for x in s.day["road_ledger_by_class"]
        .as_array()
        .ok_or("road ledger")?
    {
        wait += num(&x[2])? + num(&x[3])?;
    }
    Ok(
        json!({"requested":f["requested"],"completed":f["completed"],"unreachable":f["unreachable"],"unfinished":f["unfinished"],"unsupported":f["unsupported"],"stranded":f["stranded"],
        "completion_fraction":num(&f["completed"])?/num(&f["requested"])?,"service_cost_s":transfer::service_cost(&s.access)?,
        "road_wait_vehicle_s":wait,"car_vehicles":s.day["vehicles"]["offered"][0],"total_opportunities":s.access["full"]["total_opportunities"]}),
    )
}
struct Context<'a> {
    root: &'a Path,
    matrix: &'a Matrix,
    case: &'a Case,
    runner: &'a Runner,
    cp: &'a Path,
    base: &'a Value,
}
fn branch(ctx: &Context<'_>, out: &Path, expand: bool) -> R<Value> {
    let Context {
        root,
        matrix,
        case,
        runner,
        cp,
        base,
    } = ctx;
    fs::create_dir(out)?;
    let mut prior_dir = cp.to_path_buf();
    let mut source = Source::read(&prior_dir, runner, &case.id)?;
    let mut rec = read(&prior_dir.join("receipt.json"))?;
    let mut state: State = serde_json::from_value(read(&prior_dir.join("state.json"))?)?;
    let mut snap = read(&prior_dir.join("snapshot.json"))?;
    require(
        rec["next"] == source.hash
            && state.epoch == 6
            && state.city_identity == string(&snap["identity"])?
            && state.mm_identity == string(&source.mm["identity"])?
            && state.pending == 0
            && state.config.rule == "B"
            && state.config.adapter == "full",
        "initial checkpoint binding",
    )?;
    let anchor = num(&rec["reference_cost_s"])?;
    let mut obs = vec![
        json!({"epoch":6,"metrics":metrics(&source)?,"stock":source.access["full"]["total_opportunities"],"rate":rec["report"]["rate_after"]}),
    ];
    let mut history = vec![];
    let mut failure = None;
    for epoch in [7u32, 8] {
        let ep = out.join(format!("epoch_{epoch}"));
        let result = (|| -> R<(Source, Value, State, Value)> {
            source.unchanged()?;
            fs::create_dir(&ep)?;
            let joint = ep.join("joint");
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
                &ep.join("joint"),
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
            let (ns, investment) = invest(&source, &snap, expand)?;
            let (mut fresh, prep) =
                prepare_snapshot(ns.clone(), case, matrix, 5.).map_err(|e| e.to_string())?;
            let mut next = state.clone();
            next.config.increment = 0;
            next.epoch = epoch;
            next.time_s += 604800.;
            next.last_projects.clear();
            next.city_identity = string(&ns["identity"])?.to_owned();
            require(
                next.city_identity == string(&fresh["calendar"]["city_identity"])?,
                "snapshot binding",
            )?;
            next.services.push("arterial-high".into());
            let growth = json!({"status":"APPLIED","growth_model":"q04_supply_v1_fixed_housing","epoch":epoch,"city_identity":state.city_identity,
                "next_city_identity":next.city_identity,"decided_at_s":next.time_s,"observed_day":[state.time_s,state.time_s+86400.],
                "population_after":106000,"increment":0,"pending":next.pending,"investment":investment,"prior":source.hash,"preparation":prep});
            next.chain.push(growth.clone());
            let mut mm = prepare_lineage(
                root,
                matrix,
                case,
                &fresh,
                Service::parse("arterial-high").map_err(|e| e.to_string())?,
                false,
                Some((&json!({"chain":next.chain}), base)),
            )
            .map_err(|e| e.to_string())?;
            same_supply(&source.mm, &mm)?;
            write(&ep.join("fresh_manifest.json"), &fresh)?;
            write(&ep.join("investment.json"), &investment)?;
            write(&ep.join("growth.json"), &growth)?;
            let latent = num(&rec["report"]["rate_after"])?;
            let c = transfer::service_cost(&source.access)?.ok_or("missing service observation")?;
            let nr = transfer::rate(latent, 0.15, Some(c), anchor);
            let report = transfer::with_supply(&jm, &mut fresh, latent, nr)?;
            require(
                report["stock"] == investment["stock_after"]
                    || num(&report["stock"])? == num(&investment["stock_after"])?,
                "new stock bound",
            )?;
            mm["q04_supply_choice"] = json!({"schema":"q04_supply_choice_v1","prior":source.hash,
                "joint_manifest_sha256":file_sha(&joint.join("manifest.json"))?,
                "growth_sha256":file_sha(&ep.join("growth.json"))?,"reference_cost_s":anchor,"prior_cost_s":c,"transfer":report});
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
            let pol = &cert["policy"];
            let tol = num(&pol["absolute_tolerance_persons"])?;
            let t = num(&report["T_new"])?;
            require(
                pol["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
                    && pol["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
                    && cert["next_mm_identity"] == bmm["identity"]
                    && pol == &bmm["work_capacity_choice"],
                "capacity provenance",
            )?;
            require(
                (num(&pol["minimum_moved_persons"])? - t).abs() <= tol
                    && (num(&pol["measured_l1_persons"])? - 2. * t).abs() <= tol
                    && transfer::excess(&bm)? <= tol
                    && tol == 1e-10 * num(&report["work"])?,
                "capacity certificate",
            )?;
            let execution = runner.day(
                &bal.join("manifest.json"),
                &bal.join("mm.json"),
                &ep.join("day"),
                86400,
                true,
            )?;
            let observed = Source::read(&ep, runner, &case.id)?;
            require(
                num(&observed.access["full"]["total_opportunities"])? == num(&report["stock"])?
                    && spec_without_mm(string(&observed.day["run_spec"])?) == state.run_spec,
                "new stock observation",
            )?;
            observed.bind_state(&mut next)?;
            require(
                serde_json::to_value(&next.stocks)? == serde_json::to_value(&state.stocks)?
                    && next.requested_inmigrants == state.requested_inmigrants,
                "housing ledger changed",
            )?;
            write(&ep.join("snapshot.json"), &ns)?;
            write(&ep.join("state.json"), &serde_json::to_value(&next)?)?;
            source.unchanged()?;
            let nrrec = json!({"epoch":epoch,"prior":source.hash,"next":observed.hash,"investment":investment,"report":report,"reference_cost_s":anchor,"prior_cost_s":c,
                "next_cost_s":transfer::service_cost(&observed.access)?,"capacity":pol,"execution":execution,"metrics":metrics(&observed)?});
            write(&ep.join("receipt.json"), &nrrec)?;
            Ok((observed, nrrec, next, ns))
        })();
        match result {
            Ok((s, r, st, sn)) => {
                println!(
                    "{}",
                    json!({"expand":expand,"epoch":epoch,"stock":r["report"]["stock"],"added":r["report"]["added_jobs"],"metrics":r["metrics"],"wall_s":r["execution"]["wall_s"]})
                );
                obs.push(json!({"epoch":epoch,"metrics":r["metrics"],"stock":r["report"]["stock"],"rate":r["report"]["rate_after"]}));
                history.push(r.clone());
                source = s;
                rec = r;
                state = st;
                snap = sn;
                prior_dir = ep;
            }
            Err(e) => {
                failure = Some(json!({"epoch":epoch,"error":e.to_string()}));
                break;
            }
        }
    }
    let result = json!({"expand":expand,"observations":obs,"history":history,"failure":failure,"passed":history.len()==2});
    write(&out.join("trajectory.json"), &result)?;
    Ok(result)
}
pub fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out] = a else {
        return Err("adaptive-supply ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK)?;
    for (f, h) in lock["files"].as_object().ok_or("checkpoint files")? {
        require(
            file_sha(&cp.join(f))? == string(h)?,
            &format!("checkpoint hash {f}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (k, v) in &runner.hashes {
        require(v == string(&lock["bins"][k])?, "binary identity")?;
    }
    let fixed = read(&root.join("artifacts/qim_q04_trajectory_20261203/campaign.json"))?;
    let rec = read(&cp.join("receipt.json"))?;
    require(
        read(&cp.join("campaign.json"))? == fixed
            && fixed["passed"] == true
            && fixed["arms"]["g1a1"]["history"][2]["next"] == rec["next"]
            && fixed["arms"]["g1a1"]["history"][2]["receipt_sha256"]
                == file_sha(&cp.join("receipt.json"))?,
        "prior campaign binding",
    )?;
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|x| x.id == "valley_weekday_s7")
        .ok_or("Valley")?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let ctx = Context {
        root: &root,
        matrix: &matrix,
        case,
        runner: &runner,
        cp: &cp,
        base: &base,
    };
    let t = Instant::now();
    let rows = std::thread::scope(|s| {
        let x = out.join("s0");
        let y = out.join("s1");
        let c = &ctx;
        let h = s.spawn(move || branch(c, &x, false).map_err(|e| e.to_string()));
        let k = s.spawn(move || branch(c, &y, true).map_err(|e| e.to_string()));
        (h.join(), k.join())
    });
    let a = rows
        .0
        .map_err(|_| "s0 worker panic")?
        .unwrap_or_else(|e| json!({"passed":false,"failure":e}));
    let b = rows
        .1
        .map_err(|_| "s1 worker panic")?
        .unwrap_or_else(|e| json!({"passed":false,"failure":e}));
    let passed = a["passed"] == true && b["passed"] == true;
    let mut comparisons = vec![];
    if passed {
        for i in 1..=2 {
            let aa = &a["observations"][i];
            let bb = &b["observations"][i];
            let mut d = BTreeMap::new();
            for k in [
                "requested",
                "completed",
                "unreachable",
                "completion_fraction",
                "service_cost_s",
                "road_wait_vehicle_s",
                "car_vehicles",
                "total_opportunities",
            ] {
                d.insert(k, num(&bb["metrics"][k])? - num(&aa["metrics"][k])?);
            }
            comparisons.push(json!({"epoch":6+i,"s1_minus_s0":d}));
        }
    }
    let result = json!({"schema":"q04_supply_feedback_v1","scope":"fixed_positive_support_fixed_population_exploratory","s0":a,"s1":b,"comparisons":comparisons,"elapsed_s":t.elapsed().as_secs_f64(),"passed":passed});
    write(&out.join("campaign.json"), &result)?;
    println!(
        "{}",
        json!({"passed":passed,"s0":result["s0"]["failure"],"s1":result["s1"]["failure"],"elapsed_s":result["elapsed_s"]})
    );
    require(passed, "supply path incomplete; raw evidence retained")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_destination_cannot_spend_capacity_twice() {
        let c = Candidate {
            id: "same".into(),
            cap: 2,
            requested: 3,
            completed: 2,
        };
        assert!(allocation(vec![c.clone(), c], 3).is_err());
    }
    #[test]
    fn ranking_rational_and_cap() {
        let x = vec![
            Candidate {
                id: "a".into(),
                cap: 2,
                requested: 3,
                completed: 2,
            },
            Candidate {
                id: "b".into(),
                cap: 2,
                requested: 4,
                completed: 3,
            },
            Candidate {
                id: "c".into(),
                cap: 2,
                requested: 6,
                completed: 4,
            },
        ];
        assert_eq!(
            allocation(x, 3).unwrap(),
            vec![("b".into(), 2), ("a".into(), 1)]
        );
    }
}

#[path="sector.rs"]
mod sector;
pub(super) fn sector_run(a:&[String])->R<()> { sector::run(a) }
pub(super) fn sector_path_run(a:&[String])->R<()> {sector::path_run(a)}
pub(super) fn land_run(a:&[String])->R<()> {sector::land_run(a)}
pub(super) fn lexland_run(a:&[String])->R<()> {sector::lexland_run(a)}
pub(super) fn pareto_run(a:&[String])->R<()> {sector::pareto_run(a)}
pub(super) fn exchange_run(a:&[String])->R<()> {sector::exchange_run(a)}

pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { sector::full_q04_frontier_run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { sector::full_q04_completion_run(a) }
