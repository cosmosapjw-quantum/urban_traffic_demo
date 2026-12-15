//! Matched fixed-area, fixed-score finite exchange poll. No smoothness assumption.
use super::*;
const LOCK_EXCHANGE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_exchange_20261204/checkpoint_sources.json"
));
const POLICIES: [&str; 6] = [
    "pareto_16",
    "exchange_j25",
    "exchange_j50",
    "exchange_s25",
    "exchange_s50",
    "exchange_joint50",
];
const ETA: f64 = 3600.;
#[derive(Clone, Debug, serde::Serialize, PartialEq, Eq)]
struct Direction {
    sector: usize,
    donor: usize,
    receiver: usize,
    donor_id: String,
    receiver_id: String,
    hmax: i64,
    delta_tau_s: i64,
}
fn direction(
    s: &[Site],
    t: &[[i64; 2]],
    x: &[[i64; 2]],
    g: usize,
    excluded: &BTreeSet<usize>,
) -> R<Direction> {
    feasible(s, x, BUD)?;
    require(g < 2 && t.len() == s.len(), "direction dimensions")?;
    // A receiver's feasibility depends only on its own current allocation.
    let mut groups = BTreeMap::<(i64, i64), Vec<usize>>::new();
    for (i, a) in s.iter().enumerate() {
        if excluded.contains(&i) || a.cap[g] - x[i][g] < 50 || a.reserve - x[i][0] - x[i][1] < 50 {
            continue;
        }
        groups
            .entry((area_cost(a.density)?, a.score[g]))
            .or_default()
            .push(i);
    }
    for v in groups.values_mut() {
        v.sort_by_key(|&i| (t[i][g], &s[i].id));
    }
    let mut best: Option<((i64, &str, &str), usize, usize)> = None;
    for (i, a) in s.iter().enumerate() {
        if excluded.contains(&i) || x[i][g] < 50 {
            continue;
        }
        if let Some(v) = groups.get(&(area_cost(a.density)?, a.score[g])) {
            // At most the first two entries need inspection to exclude self.
            if let Some(&j) = v.iter().take(2).find(|&&j| j != i) {
                let delta = t[j][g] - t[i][g];
                require(
                    delta >= 0,
                    "negative same-area exchange contradicts reference optimum",
                )?;
                let key = (delta, a.id.as_str(), s[j].id.as_str());
                if best.as_ref().is_none_or(|(b, _, _)| key < *b) {
                    best = Some((key, i, j));
                }
            }
        }
    }
    let ((delta, _, _), i, j) = best.ok_or("no feasible 50-slot exchange")?;
    let max = x[i][g]
        .min(s[j].cap[g] - x[j][g])
        .min(s[j].reserve - x[j][0] - x[j][1]);
    require(max >= 50 && i != j, "direction feasibility")?;
    Ok(Direction {
        sector: g,
        donor: i,
        receiver: j,
        donor_id: s[i].id.clone(),
        receiver_id: s[j].id.clone(),
        hmax: max,
        delta_tau_s: delta,
    })
}
fn directions(s: &[Site], t: &[[i64; 2]], x: &[[i64; 2]]) -> R<[Direction; 2]> {
    let j = direction(s, t, x, 0, &BTreeSet::new())?;
    let excluded = BTreeSet::from([j.donor, j.receiver]);
    let z = direction(s, t, x, 1, &excluded)?;
    Ok([j, z])
}
fn amplitudes(name: &str) -> R<[i64; 2]> {
    match name {
        "exchange_j25" => Ok([25, 0]),
        "exchange_j50" => Ok([50, 0]),
        "exchange_s25" => Ok([0, 25]),
        "exchange_s50" => Ok([0, 50]),
        "exchange_joint50" => Ok([50, 50]),
        _ => Err("unknown exchange policy".into()),
    }
}
fn exchanged(
    s: &[Site],
    t: &[[i64; 2]],
    base: &Value,
    x0: &[[i64; 2]],
    d: &[Direction; 2],
    name: &str,
) -> R<Value> {
    let hs = amplitudes(name)?;
    let mut x = x0.to_vec();
    let mut delta = 0i64;
    for (g, a) in d.iter().enumerate() {
        let h = hs[g];
        require(
            a.sector == g
                && h <= a.hmax
                && a.donor != a.receiver
                && a.receiver < s.len()
                && a.donor < s.len()
                && area_cost(s[a.donor].density)? == area_cost(s[a.receiver].density)?
                && s[a.donor].score[g] == s[a.receiver].score[g],
            "exchange witness domain",
        )?;
        x[a.donor][g] -= h;
        x[a.receiver][g] += h;
        delta += h * a.delta_tau_s;
    }
    feasible(s, &x, BUD)?;
    let (m, u, tot) = objective(s, &x);
    let (m0, u0, t0) = objective(s, x0);
    let area = area_units(s, &x)?;
    let p = proxy(t, &x)?;
    require(
        (m, u, tot) == (m0, u0, t0)
            && area == area_units(s, x0)?
            && p - proxy(t, x0)? == delta
            && delta >= 0,
        "exchange conservation",
    )?;
    let cert = json!({"kind":"FINITE_FEASIBLE_EXCHANGE_NOT_OPTIMALITY_CERTIFICATE","reference_policy":"pareto_16",
        "reference_score":base["score"],"reference_flow":base["total"],"reference_proxy_seconds":base["certificate"]["proxy_seconds"],
        "area_scale":AREA_SCALE,"area_units":area,"proxy_seconds":p,"proxy_delta_seconds":delta,"amplitudes":hs,"directions":d});
    allocation_record(s, &x, name, cert)
}
pub(super) fn validate(s: &[Site], src: &Source, a: &Value) -> R<Vec<[i64; 2]>> {
    let t = tau(s, src)?;
    let base = candidate(s, &t, 16)?;
    let x = from_record(s, &base)?;
    let d = directions(s, &t, &x)?;
    require(
        exchanged(s, &t, &base, &x, &d, string(&a["policy"])?)? == *a,
        "noncanonical or infeasible exchange ledger",
    )?;
    from_record(s, a)
}
fn outcome(m: &Value) -> R<(u64, u64, f64)> {
    let n = integer(&m["requested"])?;
    let k = integer(&m["completed"])?;
    let y = num(&m["road_wait_vehicle_s"])?;
    require(
        n > 0
            && k <= n
            && y >= 0.
            && integer(&m["unreachable"])? == n - k
            && integer(&m["unsupported"])? == 0
            && integer(&m["unfinished"])? == 0
            && integer(&m["stranded"])? == 0,
        "poll outcome domain",
    )?;
    Ok((n, n - k, y))
}
fn selection(arms: &[Value]) -> R<Value> {
    require(
        arms.len() == POLICIES.len()
            && arms
                .iter()
                .zip(POLICIES)
                .all(|(a, n)| a["passed"] == true && a["policy"] == n),
        "incomplete poll",
    )?;
    let (n0, f0, y0) = outcome(&arms[0]["metrics"])?;
    let mut best = 0;
    let mut best_y = y0;
    let mut rows = vec![];
    let mut y = vec![];
    for (i, a) in arms.iter().enumerate() {
        let (n, f, v) = outcome(&a["metrics"])?;
        let good = f <= f0 && (f as u128) * (n0 as u128) <= (f0 as u128) * (n as u128);
        let gain = y0 - v;
        let eligible = good && gain >= ETA;
        if i > 0 && eligible && v < best_y {
            best = i;
            best_y = v;
        }
        rows.push(json!({"policy":POLICIES[i],"requested":n,"failures":f,"wait_vehicle_s":v,"improvement_vehicle_s":gain,
            "completion_constraint":good,"eligible_improvement":eligible}));
        y.push(v);
    }
    let r = |a: usize, b: usize| {
        json!({"delta25_vehicle_s":y[a]-y0,"delta50_vehicle_s":y[b]-y0,
        "slope25_vehicle_s_per_slot":(y[a]-y0)/25.,"slope50_vehicle_s_per_slot":(y[b]-y0)/50.,
        "curvature_vehicle_s":y[b]-2.*y[a]+y0})
    };
    Ok(
        json!({"selected_index":best,"selected_policy":POLICIES[best],"eta_vehicle_s":ETA,"improvement_vehicle_s":y0-best_y,
        "rows":rows,"work_response":r(1,2),"service_response":r(3,4),
        "mixed_response_vehicle_s":y[5]-y[2]-y[4]+y0,"scope":"finite evaluated set at dt5; no derivative or uniform numerical error certificate"}),
    )
}
fn day_semantic(mut d: Value) -> R<Value> {
    for h in d["hourly"].as_array_mut().ok_or("hourly rows")? {
        h.as_object_mut().ok_or("hourly row")?.remove("wall_s");
    }
    let obj = d.as_object_mut().ok_or("day object")?;
    for k in ["wall_s", "peak_rss_bytes", "timing_s"] {
        obj.remove(k);
    }
    Ok(d)
}
fn reference_parity(cp: &Path, out: &Path, ref_rec: &Value, rec: &Value) -> R<Value> {
    let mut equal = 0;
    for f in [
        "balanced/manifest.json",
        "balanced/mm.json",
        "economic.json",
        "allocation.json",
        "snapshot.json",
        "state.json",
        "day/access_0.json",
    ] {
        require(
            file_sha(&cp.join(f))? == file_sha(&out.join(f))?,
            &format!("baseline exact prior file {f}"),
        )?;
        equal += 1;
    }
    require(
        day_semantic(read(&cp.join("day/day.json"))?)?
            == day_semantic(read(&out.join("day/day.json"))?)?
            && ref_rec["metrics"] == rec["metrics"]
            && ref_rec["purpose_observations"] == rec["purpose_observations"],
        "baseline prior science parity",
    )?;
    Ok(json!({"passed":true,"byte_equal_files":equal,"scientific_fields_equal":true}))
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out] = a else {
        return Err("adaptive-exchange ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK_EXCHANGE)?;
    for (k, v) in lock["files"].as_object().ok_or("checkpoint files")? {
        require(
            file_sha(&cp.join(k))? == string(v)?,
            &format!("checkpoint hash {k}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (k, v) in &runner.hashes {
        require(v == string(&lock["bins"][k])?, "helper hash")?;
    }
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == "valley_weekday_s7")
        .ok_or("Valley")?;
    let src = Source::read(&cp, &runner, &case.id)?;
    let snap = read(&cp.join("snapshot.json"))?;
    let econ = read(&cp.join("economic.json"))?;
    let state: State = serde_json::from_value(read(&cp.join("state.json"))?)?;
    let rec = read(&cp.join("receipt.json"))?;
    let camp = read(&cp.join("campaign.json"))?;
    let orig = read(&root.join("artifacts/qim_q04_lexland_20261204/campaign.json"))?;
    let parity = read(&cp.join("reviewed_parity.json"))?;
    let origin = read(&cp.join("reserve_origin.json"))?;
    let hash = file_sha(&cp.join("reserve_origin.json"))?;
    let prior_alloc = read(&cp.join("allocation.json"))?;
    let alloc_hash = file_sha(&cp.join("allocation.json"))?;
    let prev = &camp["arms"][1]["history"][1];
    require(
        camp["passed"] == true
            && prev["receipt"] == rec
            && rec["next"] == src.hash
            && camp["origin_sha256"] == hash
            && orig["origin_sha256"] == hash
            && prev["metrics"] == orig["arms"][1]["history"][1]["metrics"]
            && parity["passed"] == true
            && parity
                == read(&root.join("artifacts/qim_q04_lexland_20261204/reviewed_parity.json"))?
            && econ["epoch"] == 14
            && econ["job_stock"] == 48000.
            && econ["service_stock"] == 45500.
            && econ["freight_declared_kg"] == 21000.
            && state.epoch == 14
            && state.mm_identity == string(&src.mm["identity"])?
            && state.city_identity == string(&snap["identity"])?
            && econ["reserve_origin_sha256"] == hash
            && rec["reserve_origin_sha256"] == hash
            && src.mm["q04_land_choice"]["reserve_origin_sha256"] == hash
            && rec["allocation_sha256"] == alloc_hash
            && econ["reserve_sha256"] == alloc_hash
            && src.mm["q04_land_choice"]["reserve_sha256"] == alloc_hash
            && rec["economic_sha256"] == file_sha(&cp.join("economic.json"))?
            && src.mm["q04_land_choice"]["economic_sha256"] == rec["economic_sha256"],
        "prior lex checkpoint",
    )?;
    economic_binding(&econ, &src, &snap)?;
    let sites = persistent_sites(&src, &snap, &econ, &origin)?;
    let ix = indexed(&prior_alloc)?;
    require(
        ix.len() == sites.len() && sites.iter().map(|s| s.reserve).sum::<i64>() == 26287,
        "persistent reserve census",
    )?;
    for s in &sites {
        require(
            i(&ix.get(s.id.as_str()).ok_or("prior site")?["remaining"])? == s.reserve,
            "prior reserve mismatch",
        )?;
    }
    let t = tau(&sites, &src)?;
    let prev_candidates = read(&cp.join("reference_candidates.json"))?;
    let prev_campaign = read(&cp.join("reference_campaign.json"))?;
    let prev_parity = read(&cp.join("reference_parity.json"))?;
    let ref_rec = read(&cp.join("reference/receipt.json"))?;
    let ref_source = Source::read(&cp.join("reference"), &runner, &case.id)?;
    require(
        prev_campaign["passed"] == true
            && prev_campaign["prior"] == src.hash
            && prev_candidates["prior"] == src.hash
            && prev_campaign["allocations"] == prev_candidates["allocations"]
            && prev_campaign["arms"][3] == ref_rec
            && ref_rec["next"] == ref_source.hash
            && prev_parity["passed"] == true
            && prev_parity
                == read(&root.join("artifacts/qim_q04_pareto_20261204/reviewed_parity.json"))?
            && prev_candidates["sites"] == json!(sites)
            && prev_candidates["tau"] == json!(t),
        "prior reference binding",
    )?;
    let start = Instant::now();
    let base = candidate(&sites, &t, 16)?;
    require(
        base == prev_candidates["allocations"][3]
            && base == read(&cp.join("reference/allocation.json"))?,
        "baseline exact allocation",
    )?;
    let x0 = from_record(&sites, &base)?;
    let d = directions(&sites, &t, &x0)?;
    let mut allocations = vec![base.clone()];
    for name in &POLICIES[1..] {
        allocations.push(exchanged(&sites, &t, &base, &x0, &d, name)?);
    }
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    fs::copy(
        cp.join("reserve_origin.json"),
        out.join("reserve_origin.json"),
    )?;
    write(
        &out.join("candidates.json"),
        &json!({"prior":src.hash,"origin_sha256":hash,"sites":sites,"tau":t,"directions":d,"allocations":allocations}),
    )?;
    let joint = out.join("joint");
    runner.launch(
        UPDATE,
        &[
            "joint".into(),
            path(&cp.join("balanced/manifest.json"))?,
            path(&cp.join("balanced/mm.json"))?,
            path(&cp.join("day/access_0.json"))?,
            path(&cp.join("day/day.json"))?,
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
        ju["prior_manifest_sha256"] == src.hash["manifest_sha256"]
            && ju["prior_day_sha256"] == src.hash["day_sha256"]
            && ju["policy"]["prior_access_sha256"] == src.hash["access_sha256"]
            && ju["next_mm_identity"] == jmm["identity"],
        "joint lineage",
    )?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    let anchor = num(&rec["reference_cost_s"])?;
    let prior_cost = transfer::service_cost(&src.access)?.ok_or("prior service cost")?;
    let rate = transfer::rate(num(&rec["rate_after"])?, 0.15, Some(prior_cost), anchor);
    let js = file_sha(&joint.join("manifest.json"))?;
    let ctx = LandCtx {
        root: &root,
        matrix: &matrix,
        case,
        runner: &runner,
        src: &src,
        snap: &snap,
        state: &state,
        econ: &econ,
        base: &base,
        joint: &jm,
        joint_sha: &js,
        rate,
        anchor,
        prior_cost,
        origin: Some((&origin, &hash)),
    };
    let mut arms = vec![];
    for lo in [0usize, 2, 4] {
        let pair = std::thread::scope(|scope| {
            let mut h = vec![];
            for a in &allocations[lo..lo + 2] {
                let c = &ctx;
                let p = out.join(a["policy"].as_str().unwrap());
                h.push(scope.spawn(move || land_arm(c, &p, a).map_err(|e| e.to_string())));
            }
            h.into_iter().map(|v| v.join()).collect::<Vec<_>>()
        });
        for (i, v) in pair.into_iter().enumerate() {
            let r = v.map_err(|_| "arm panic")?.unwrap_or_else(
                |e| json!({"passed":false,"policy":allocations[lo+i]["policy"],"error":e}),
            );
            println!(
                "{}",
                json!({"policy":r["policy"],"passed":r["passed"],"metrics":r["metrics"],"error":r["error"]})
            );
            arms.push(r);
        }
    }
    let passed = arms.iter().all(|r| r["passed"] == true);
    let mut choice = Value::Null;
    let mut parity = Value::Null;
    if passed {
        parity = reference_parity(
            &cp.join("reference"),
            &out.join("pareto_16"),
            &ref_rec,
            &arms[0],
        )?;
        for a in &allocations {
            let p = out.join(string(&a["policy"])?);
            let ns = read(&p.join("snapshot.json"))?;
            let ne = read(&p.join("economic.json"))?;
            let obs = Source::read(&p, &runner, &case.id)?;
            let post = persistent_sites(&obs, &ns, &ne, &origin)?;
            let x = indexed(a)?;
            require(
                post.iter().map(|v| v.reserve).sum::<i64>() == 26287 - cert_int(&a["total"])?,
                "post reserve",
            )?;
            for v in &post {
                require(
                    i(&x[v.id.as_str()]["remaining"])? == v.reserve,
                    "post reserve row",
                )?;
            }
        }
        choice = selection(&arms)?;
        write(&out.join("selection.json"), &choice)?;
    }
    src.unchanged()?;
    ref_source.unchanged()?;
    write(
        &out.join("campaign.json"),
        &json!({"schema":"q04_exchange_v1","passed":passed,"prior":src.hash,"origin_sha256":hash,
        "reference_parity":parity,"directions":d,"allocations":allocations,"arms":arms,"selection":choice,"rate_after":rate,"elapsed_s":start.elapsed().as_secs_f64()}),
    )?;
    require(passed, "incomplete exchange campaign; retained raw")
}
#[cfg(test)]
mod tests {
    use super::*;
    fn site(id: &str, density: f64) -> Site {
        Site {
            id: id.into(),
            job: 1,
            service: 1,
            capacity: 101,
            reserve: 100,
            area_m2: 10000.,
            density,
            cap: [100, 100],
            score: [Q, Q],
            requested: [1, 1],
            completed: [1, 1],
        }
    }
    #[test]
    fn actual_archived_poll_vectors_and_witnesses_recomputed() {
        let c: Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../artifacts/qim_q04_exchange_20261204/candidates.json"
        )))
        .unwrap();
        let s: Vec<Site> = serde_json::from_value(c["sites"].clone()).unwrap();
        let t: Vec<[i64; 2]> = serde_json::from_value(c["tau"].clone()).unwrap();
        let b = candidate(&s, &t, 16).unwrap();
        assert_eq!(b, c["allocations"][0]);
        let x = from_record(&s, &b).unwrap();
        let ds = directions(&s, &t, &x).unwrap();
        assert_eq!(json!(ds), c["directions"]);
        for (i, p) in POLICIES.iter().enumerate().skip(1) {
            assert_eq!(
                exchanged(&s, &t, &b, &x, &ds, p).unwrap(),
                c["allocations"][i]
            );
        }
    }
    #[test]
    fn canonical_disjoint_exchange() {
        let s = [
            site("a", 250.),
            site("b", 250.),
            site("c", 250.),
            site("d", 250.),
        ];
        let x = [[50, 0], [0, 0], [0, 50], [0, 0]];
        let t = [[10, 50], [11, 50], [15, 10], [16, 12]];
        let d = directions(&s, &t, &x).unwrap();
        assert_eq!((d[0].donor, d[0].receiver, d[0].delta_tau_s), (0, 1, 1));
        assert_eq!((d[1].donor, d[1].receiver, d[1].delta_tau_s), (2, 3, 2));
        let base = allocation_record(&s, &x, "pareto_16", json!({"proxy_seconds":1000})).unwrap();
        let a = exchanged(&s, &t, &base, &x, &d, "exchange_joint50").unwrap();
        assert_eq!(
            from_record(&s, &a).unwrap(),
            vec![[0, 0], [50, 0], [0, 0], [0, 50]]
        );
        assert_eq!(a["certificate"]["proxy_delta_seconds"], 150);
        let mut bad = t;
        bad[1][0] = 9;
        assert!(directions(&s, &bad, &x).is_err());
    }
    #[test]
    fn selection_respects_failures_and_threshold() {
        let mut a = vec![];
        for (i, name) in POLICIES.into_iter().enumerate() {
            let (n, f, y) = match i {
                0 => (100, 2, 10000.),
                1 => (100, 3, 0.),
                2 => (99, 2, 0.),
                3 => (100, 2, 7000.),
                4 => (100, 2, 5000.),
                _ => (100, 1, 5000.),
            };
            a.push(json!({"passed":true,"policy":name,"metrics":{"requested":n,"completed":n-f,"unreachable":f,"road_wait_vehicle_s":y,"unsupported":0,"unfinished":0,"stranded":0}}));
        }
        assert_eq!(selection(&a).unwrap()["selected_policy"], "exchange_s50");
        a[4]["metrics"]["road_wait_vehicle_s"] = json!(7000.);
        a[5]["metrics"]["road_wait_vehicle_s"] = json!(7000.);
        assert_eq!(selection(&a).unwrap()["selected_policy"], "pareto_16");
        a[3]["passed"] = json!(false);
        assert!(selection(&a).is_err());
    }
}

#[path = "full_frontier.rs"]
mod full_frontier;
pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { full_frontier::run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { full_frontier::completion_run(a) }
