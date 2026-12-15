//! Finite policy paths with independently lagged observations after the common prefix.
use super::{
    arm, check_physics, effects, file_sha, identity, metrics, num, path, prepare_growth, read,
    require, string, transfer, write, Runner, Source, R, UPDATE,
};
use _metroflow_rust::{
    frozen_city::{Case, Matrix},
    qim_luti::{spec_without_mm, State},
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};
const LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_trajectory_20261203/checkpoint_sources.json"
));
const NAMES: [&str; 4] = ["g0a0", "g0a1", "g1a0", "g1a1"];
const R0: f64 = 0.15;
const THETA: f64 = 7200.;
fn phi(c: f64, anchor: f64) -> f64 {
    R0 / 2. + R0 / (1. + ((c - anchor) / THETA).exp())
}
fn state_binding(s: &State, snap: &Value, source: &Source, case: &Case, epoch: u32) -> R<()> {
    require(
        s.epoch == epoch
            && s.config.case == case.id
            && s.config.adapter == "full"
            && s.config.rule == "B"
            && s.chain.len() == epoch as usize
            && s.services.len() == epoch as usize + 1
            && s.city_identity == string(&snap["identity"])?
            && s.mm_identity == string(&source.mm["identity"])?
            && s.run_city_identity == string(&source.m["calendar"]["city_identity"])?
            && s.manifest_static_identity == string(&source.m["static"]["identity"])?
            && s.run_spec == spec_without_mm(string(&source.day["run_spec"])?)
            && s.stocks.iter().map(|x| x.residents()).sum::<u64>() as f64
                == num(&source.m["calendar"]["config"][0])?,
        "slow state identity",
    )
}
fn stocks(s: &State) -> BTreeMap<String, u64> {
    s.stocks
        .iter()
        .map(|x| (x.id.clone(), x.residents()))
        .collect()
}
fn common_origin(
    initial: &BTreeMap<String, u64>,
    a: &BTreeMap<String, u64>,
    b: &BTreeMap<String, u64>,
) -> R<()> {
    require(
        initial.keys().eq(a.keys())
            && initial.keys().eq(b.keys())
            && initial.iter().all(|(k, v)| a[k] >= *v && b[k] >= *v),
        "initial overlap",
    )
}
fn overlap(a: &BTreeMap<String, u64>, b: &BTreeMap<String, u64>) -> R<(f64, f64, u64)> {
    let pa: u64 = a.values().sum();
    let pb: u64 = b.values().sum();
    require(pa > 0 && pb > 0 && a.keys().eq(b.keys()), "stock support")?;
    let common: u64 = a.iter().map(|(k, v)| (*v).min(b[k])).sum();
    let tv = 0.5
        * a.iter()
            .map(|(k, v)| (*v as f64 / pa as f64 - b[k] as f64 / pb as f64).abs())
            .sum::<f64>();
    let bound = 1. - common as f64 / pa.max(pb) as f64;
    require(tv <= bound + 1e-12, "overlap inequality")?;
    Ok((tv, bound, common))
}
fn observation(rec: &Value, s: &State, source: &Source) -> R<Value> {
    let mut x = metrics(source)?;
    for k in [
        "service",
        "service_requested",
        "service_cap_loss",
        "rate_after",
        "T_new",
    ] {
        x[k] = json!(num(&rec["report"][k])?);
    }
    x["population"] = json!(s.stocks.iter().map(|b| b.residents()).sum::<u64>());
    x["pending"] = json!(s.pending);
    x["reference_cost_s"] = json!(num(&rec["reference_cost_s"])?);
    x["prior_cost_s"] = rec["prior_cost_s"].clone();
    x["epoch"] = json!(s.epoch);
    Ok(x)
}
struct Context<'a> {
    root: &'a Path,
    matrix: &'a Matrix,
    case: &'a Case,
    runner: &'a Runner,
    cp: &'a Path,
    base: &'a Value,
    steps: u32,
}
fn branch(ctx: &Context<'_>, name: &str, dir: &Path) -> R<Value> {
    let Context {
        root,
        matrix,
        case,
        runner,
        cp,
        base,
        steps,
    } = ctx;
    fs::create_dir(dir)?;
    let mut prior_dir = cp.join(name);
    let mut source = Source::read(&prior_dir, runner, &case.id)?;
    let mut rec = read(&prior_dir.join("receipt.json"))?;
    require(
        rec["next"] == source.hash && rec["arm"] == name,
        "initial arm binding",
    )?;
    let mut state: State = serde_json::from_value(read(&prior_dir.join("state.json"))?)?;
    let mut snap = read(&prior_dir.join("snapshot.json"))?;
    state_binding(&state, &snap, &source, case, 3)?;
    let initial = state.clone();
    let increment = if name.starts_with("g1") { 1000 } else { 0 };
    let adapt = name.ends_with("a1");
    require(
        state.config.increment == increment && state.pending == 0,
        "initial arm policy",
    )?;
    let anchor = num(&rec["reference_cost_s"])?;
    let rstart = num(&rec["report"]["rate_after"])?;
    let mut reconstructed = rstart;
    let mut obs = vec![observation(&rec, &state, &source)?];
    let mut history = vec![];
    let mut error = None;
    for k in 1..=*steps {
        let epoch = 3 + k;
        let result = (|| -> R<(Source, Value, State, Value, Value)> {
            source.unchanged()?;
            let latent = num(&rec["report"]["rate_after"])?;
            let c = transfer::service_cost(&source.access)?.ok_or("missing service observation")?;
            let nr = if adapt {
                transfer::rate(latent, R0, Some(c), anchor)
            } else {
                latent
            };
            if adapt {
                reconstructed = 0.5 * reconstructed + 0.5 * phi(c, anchor);
            }
            require((nr - reconstructed).abs() <= 1e-14, "rate memory residual")?;
            let update_dir = dir.join(format!("joint_{epoch}"));
            let (choice, choice_sha) = if adapt {
                runner.launch(
                    UPDATE,
                    &[
                        "joint".into(),
                        path(&prior_dir.join("balanced/manifest.json"))?,
                        path(&prior_dir.join("balanced/mm.json"))?,
                        path(&prior_dir.join("day/access_0.json"))?,
                        path(&prior_dir.join("day/day.json"))?,
                        "7200".into(),
                        path(&update_dir)?,
                    ],
                    &dir.join(format!("joint_{epoch}")),
                    None,
                )?;
                let m = read(&update_dir.join("manifest.json"))?;
                let mm = read(&update_dir.join("mm.json"))?;
                identity(&m, &mm)?;
                let u = read(&update_dir.join("update.json"))?;
                require(
                    u["prior_manifest_sha256"] == source.hash["manifest_sha256"]
                        && u["prior_day_sha256"] == source.hash["day_sha256"]
                        && u["policy"]["prior_access_sha256"] == source.hash["access_sha256"]
                        && u["next_mm_identity"] == mm["identity"],
                    "own prior joint binding",
                )?;
                (m, file_sha(&update_dir.join("manifest.json"))?)
            } else {
                (
                    source.m.clone(),
                    string(&source.hash["manifest_sha256"])?.to_owned(),
                )
            };
            let g = prepare_growth(root, matrix, case, &state, &snap, &source, base, increment)?;
            let label = format!("epoch_{epoch}");
            let nrrec = arm(
                dir,
                case,
                runner,
                &source,
                &g,
                &choice,
                &choice_sha,
                latent,
                nr,
                anchor,
                Some(c),
                &label,
            )?;
            let ep = dir.join(&label);
            let next = Source::read(&ep, runner, &case.id)?;
            let ns: State = serde_json::from_value(read(&ep.join("state.json"))?)?;
            let ss = read(&ep.join("snapshot.json"))?;
            state_binding(&ns, &ss, &next, case, epoch)?;
            require(
                nrrec["prior"] == source.hash
                    && nrrec["next"] == next.hash
                    && nrrec["reference_cost_s"] == rec["reference_cost_s"]
                    && ns.config.increment == increment
                    && ns.requested_inmigrants
                        == initial.requested_inmigrants + k as u64 * increment,
                "branch causal ledger",
            )?;
            let before = stocks(&state);
            let after = stocks(&ns);
            require(
                before.keys().eq(after.keys()) && before.iter().all(|(i, h)| after[i] >= *h),
                "monotone stock support",
            )?;
            require(
                after.values().sum::<u64>() + ns.pending
                    == initial.stocks.iter().map(|x| x.residents()).sum::<u64>()
                        + initial.pending
                        + k as u64 * increment,
                "telescoped migrants",
            )?;
            if name == "g0a0" {
                require(check_physics(&source, &next)?, "00 changed physical output")?;
            }
            let row = observation(&nrrec, &ns, &next)?;
            Ok((next, nrrec, ns, ss, row))
        })();
        match result {
            Ok((next, nr, ns, ss, row)) => {
                prior_dir = dir.join(format!("epoch_{epoch}"));
                println!(
                    "{}",
                    json!({"arm":name,"epoch":epoch,"metrics":row,"wall_s":nr["execution"]["wall_s"]})
                );
                history.push(json!({"epoch":epoch,"receipt_sha256":file_sha(&prior_dir.join("receipt.json"))?,
                    "state_sha256":file_sha(&prior_dir.join("state.json"))?,"rate_reconstructed":reconstructed,
                    "next":next.hash,"wall_s":nr["execution"]["wall_s"],"rss_bytes":nr["execution"]["peak_rss_bytes"]}));
                obs.push(row);
                source = next;
                rec = nr;
                state = ns;
                snap = ss;
            }
            Err(e) => {
                error = Some(json!({"epoch":epoch,"error":e.to_string()}));
                break;
            }
        }
    }
    source.unchanged()?;
    let result = json!({"arm":name,"observations":obs,"history":history,"failure":error,"completed_new":history.len(),"passed":history.len()==*steps as usize});
    write(&dir.join("trajectory.json"), &result)?;
    Ok(result)
}
fn numeric_effect(rows: [&Value; 4], key: &str) -> R<Value> {
    Ok(effects([
        num(&rows[0][key])?,
        num(&rows[1][key])?,
        num(&rows[2][key])?,
        num(&rows[3][key])?,
    ]))
}
fn accumulate(rows: &[Value], key: &str) -> R<f64> {
    rows.iter().map(|v| num(&v[key])).sum()
}
pub fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, steps, workers, out] = a else {
        return Err(
            "adaptive-trajectory ROOT MATRIX CHECKPOINT_ROOT BIN_DIR STEPS WORKERS NEW_DIR".into(),
        );
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    let n: u32 = steps.parse()?;
    let workers: usize = workers.parse()?;
    require(
        (1..=3).contains(&n) && (1..=2).contains(&workers),
        "bounded trajectory",
    )?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK)?;
    for (f, h) in lock["files"].as_object().ok_or("lock files")? {
        require(
            file_sha(&cp.join(f))? == string(h)?,
            &format!("checkpoint hash {f}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (k, v) in &runner.hashes {
        require(v == string(&lock["bins"][k])?, "binary identity")?;
    }
    let fixed = read(&root.join("artifacts/qim_q04_factorial_20261203/valley_factorial.json"))?;
    require(
        read(&cp.join("factorial.json"))? == fixed && fixed["passed"] == true,
        "factorial lock",
    )?;
    for name in NAMES {
        require(
            read(&cp.join(name).join("receipt.json"))? == fixed["arms"][name],
            "arm checkpoint receipt",
        )?;
    }
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == "valley_weekday_s7")
        .ok_or("Valley")?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    let initial: State = serde_json::from_value(read(&cp.join("common_state.json"))?)?;
    let initial_stock = stocks(&initial);
    let p0: u64 = initial_stock.values().sum();
    require(initial.epoch == 2 && p0 == 102000, "common origin")?;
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
        steps: n,
    };
    let t0 = Instant::now();
    let mut all = BTreeMap::new();
    for chunk in NAMES.chunks(workers) {
        let rows = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|&name| {
                    let c = &ctx;
                    let dir = out.join(name);
                    s.spawn(move || (name, branch(c, name, &dir).map_err(|e| e.to_string())))
                })
                .collect();
            handles.into_iter().map(|h| h.join()).collect::<Vec<_>>()
        });
        for row in rows {
            let (name, v) = row.map_err(|_| "arm worker panic")?;
            let v=v.unwrap_or_else(|e|json!({"arm":name,"passed":false,"completed_new":0,"failure":{"error":e},"observations":[]}));
            all.insert(name, v);
        }
    }
    let complete = all
        .values()
        .map(|a| a["completed_new"].as_u64().unwrap_or(0))
        .min()
        .unwrap_or(0) as usize;
    let initial_available = all
        .values()
        .all(|a| a["observations"].as_array().is_some_and(|x| !x.is_empty()));
    let mut daily = vec![];
    let mut cumulative = BTreeMap::new();
    let mut rate_bound = 0.;
    let mut max_rate_error: f64 = 0.;
    if initial_available {
        for j in 0..=complete {
            let rows = NAMES.map(|k| &all[k]["observations"][j]);
            let ep = 3 + j;
            let mut e = BTreeMap::new();
            for k in [
                "requested",
                "completed",
                "unreachable",
                "completion_fraction",
                "car_vehicles",
                "road_wait_vehicle_s",
                "service_cost_s",
                "impedance_mean",
                "service",
                "rate_after",
                "population",
                "T_new",
            ] {
                e.insert(k, numeric_effect(rows, k)?);
            }
            let sdir = |name: &str| -> PathBuf {
                if j == 0 {
                    cp.join(name)
                } else {
                    out.join(name).join(format!("epoch_{ep}"))
                }
            };
            let read_stock = |name| -> R<BTreeMap<String, u64>> {
                let s: State = serde_json::from_value(read(&sdir(name).join("state.json"))?)?;
                Ok(stocks(&s))
            };
            let a = read_stock("g1a0")?;
            let b = read_stock("g1a1")?;
            common_origin(&initial_stock, &a, &b)?;
            let (tv, bound, common) = overlap(&a, &b)?;
            let coarse =
                1. - p0 as f64 / (a.values().sum::<u64>().max(b.values().sum::<u64>()) as f64);
            require(bound <= coarse + 1e-12, "common-origin bound")?;
            require(
                rows[1]["reference_cost_s"] == rows[3]["reference_cost_s"],
                "rate anchor pair",
            )?;
            let actual = (num(&rows[1]["rate_after"])? - num(&rows[3]["rate_after"])?).abs();
            if j == 0 {
                rate_bound = actual;
            } else {
                rate_bound = 0.5 * rate_bound
                    + 0.5 * R0 / (4. * THETA)
                        * (num(&rows[1]["prior_cost_s"])? - num(&rows[3]["prior_cost_s"])?).abs();
            }
            require(actual <= rate_bound + 1e-14, "rate difference envelope")?;
            max_rate_error = max_rate_error.max((actual - rate_bound).max(0.));
            daily.push(json!({"epoch":ep,"effects":e,"housing_tv":tv,"housing_overlap_bound":bound,"housing_common_origin_bound":coarse,
                "common_residents":common,"rate_difference":actual,"rate_difference_bound":rate_bound}));
        }
        // Sum only sampled representative days including the verified epoch3 prefix.
        for key in [
            "requested",
            "completed",
            "unreachable",
            "car_vehicles",
            "road_wait_vehicle_s",
        ] {
            let y = NAMES.map(|k| {
                accumulate(
                    &all[k]["observations"].as_array().unwrap()[..=complete],
                    key,
                )
            });
            let [a, b, c, d] = y;
            let e = effects([a?, b?, c?, d?]);
            let is: f64 = daily
                .iter()
                .map(|v| v["effects"][key]["interaction"].as_f64().unwrap())
                .sum();
            require(
                (num_signed(&e["interaction"])? - is).abs() <= 1e-7 * is.abs().max(1.),
                "cumulative contrast",
            )?;
            cumulative.insert(key, e);
        }
        let mut fractions = [0.; 4];
        for (i, k) in NAMES.iter().enumerate() {
            let rows = &all[k]["observations"].as_array().unwrap()[..=complete];
            fractions[i] = accumulate(rows, "completed")? / accumulate(rows, "requested")?;
        }
        cumulative.insert("completion_fraction_ratio_of_sums", effects(fractions));
    }
    let passed =
        initial_available && complete == n as usize && all.values().all(|a| a["passed"] == true);
    let result = json!({"schema":"q04_trajectory_v1","case":case.id,"new_steps_requested":n,"workers":workers,"common_new_horizon":complete,
        "arms":all,"daily":daily,"cumulative_sampled_days":cumulative,"rate_envelope_violation":max_rate_error,
        "elapsed_s":t0.elapsed().as_secs_f64(),"passed":passed});
    write(&out.join("campaign.json"), &result)?;
    println!(
        "{}",
        json!({"passed":passed,"common_new_horizon":complete,"elapsed_s":result["elapsed_s"]})
    );
    require(passed, "trajectory incomplete; retain partial evidence")
}
fn num_signed(v: &Value) -> R<f64> {
    v.as_f64()
        .filter(|v| v.is_finite())
        .ok_or("finite signed metric".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unequal_common_origin_support_is_error_not_panic() {
        let initial = BTreeMap::from([("a".into(), 3), ("b".into(), 1)]);
        let missing = BTreeMap::from([("a".into(), 3), ("c".into(), 1)]);
        assert!(common_origin(&initial, &initial, &missing).is_err());
        assert!(common_origin(&initial, &initial, &initial).is_ok());
    }
    #[test]
    fn overlap_bound() {
        let a = BTreeMap::from([("a".into(), 3), ("b".into(), 1)]);
        let b = BTreeMap::from([("a".into(), 4), ("b".into(), 4)]);
        let (t, u, c) = overlap(&a, &b).unwrap();
        assert_eq!(t, 0.25);
        assert_eq!(u, 0.5);
        assert_eq!(c, 4);
    }
    #[test]
    fn memory() {
        let r = 0.15;
        let anchor = 1000.;
        let a = transfer::rate(r, R0, Some(500.), anchor);
        assert!((a - (r + phi(500., anchor)) / 2.).abs() < 1e-15);
    }
}
