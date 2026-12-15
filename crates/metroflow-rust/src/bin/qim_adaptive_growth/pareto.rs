//! Same-prior area/lagged mean travel cost tradeoff; not marginal congestion pricing.
use super::*;
const LOCK_PARETO: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_pareto_20261204/checkpoint_sources.json"
));
const WEIGHTS: [i64; 4] = [0, 1, 4, 16];
fn name(l: i64) -> String {
    format!("pareto_{l}")
}
fn weight(s: &str) -> R<i64> {
    let l = s
        .strip_prefix("pareto_")
        .ok_or("Pareto policy")?
        .parse::<i64>()?;
    require(WEIGHTS.contains(&l) && s == name(l), "Pareto weight")?;
    Ok(l)
}
fn rounded_cost(c: f64, k: u64) -> R<u64> {
    require(
        c.is_finite() && c >= 0. && k <= 106000 && c <= 86400. * k as f64,
        "completed time domain",
    )?;
    Ok(c.round() as u64)
}
fn rounded_mean(c: u64, n: u64) -> R<i64> {
    require(n > 0 && n <= 106000 && c <= 86400 * n, "lagged mean domain")?;
    Ok(((2 * c + n) / (2 * n)) as i64)
}
fn tau(s: &[Site], src: &Source) -> R<Vec<[i64; 2]>> {
    let mut ledger = BTreeMap::<(&str, usize), (u64, u64, u64)>::new();
    for row in src.access["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("purpose OD")?
    {
        let g = match string(&row[2])? {
            "\"work\"" => 0,
            "\"service\"" => 1,
            _ => continue,
        };
        let d = string(&row[1])?;
        let n = integer(&row[3])?;
        let k = integer(&row[4])?;
        require(n > 0 && k <= n && n <= 106000, "lagged count domain")?;
        let c = rounded_cost(num(&row[5])?, k)?;
        let a = ledger.entry((d, g)).or_default();
        a.0 = a.0.checked_add(n).ok_or("request sum")?;
        a.1 = a.1.checked_add(k).ok_or("completion sum")?;
        a.2 =
            a.2.checked_add(c)
                .and_then(|v| v.checked_add(86400 * (n - k)))
                .ok_or("time sum")?;
    }
    let mut out = Vec::with_capacity(s.len());
    for site in s {
        let mut v = [0; 2];
        for g in 0..2 {
            let (n, k, c) = ledger.remove(&(site.id.as_str(), g)).unwrap_or_default();
            require(
                n == site.requested[g] && k == site.completed[g],
                "lagged OD census",
            )?;
            v[g] = if n == 0 { 0 } else { rounded_mean(c, n)? };
        }
        out.push(v);
    }
    require(ledger.is_empty(), "lagged OD support")?;
    Ok(out)
}
fn coeff(s: &[Site], t: &[[i64; 2]], l: i64) -> R<(Vec<[i64; 2]>, i64)> {
    require(
        WEIGHTS.contains(&l)
            && s.len() == t.len()
            && !s.is_empty()
            && t.iter().flatten().all(|&v| (0..=86400).contains(&v)),
        "lagged coefficient domain",
    )?;
    let b = s
        .iter()
        .zip(t)
        .map(|(site, v)| {
            let a = area_cost(site.density)?;
            Ok([a + l * v[0], a + l * v[1]])
        })
        .collect::<R<Vec<[i64; 2]>>>()?;
    let lo = b.iter().flatten().min().copied().ok_or("empty coeff")?;
    let hi = b.iter().flatten().max().copied().ok_or("empty coeff")?;
    let w = 1 + BUD.iter().sum::<i64>() * (hi - lo);
    let c = s
        .iter()
        .zip(b)
        .map(|(site, v)| {
            [
                w * (Q - site.score[0]) + v[0],
                w * (Q - site.score[1]) + v[1],
            ]
        })
        .collect();
    Ok((c, w))
}
fn proxy(t: &[[i64; 2]], x: &[[i64; 2]]) -> R<i64> {
    require(t.len() == x.len(), "proxy dimensions")?;
    t.iter().zip(x).try_fold(0i64, |sum, (c, v)| {
        sum.checked_add(c[0] * v[0] + c[1] * v[1])
            .ok_or("proxy overflow".into())
    })
}
fn check_cost(s: &[Site], x: &[[i64; 2]], t: &[[i64; 2]], l: i64, c: &Value) -> R<()> {
    feasible(s, x, BUD)?;
    let (costs, w) = coeff(s, t, l)?;
    let (m, u, tot) = objective(s, x);
    let a = area_units(s, x)?;
    let p = proxy(t, x)?;
    let v = w
        .checked_mul(Q * m - u)
        .and_then(|v| v.checked_add(a + l * p))
        .ok_or("weighted objective overflow")?;
    require(
        m == cut(s, BUD)
            && cert_int(&c["flow"])? == m
            && cert_int(&c["cut"])? == m
            && cert_int(&c["score"])? == u
            && cert_int(&c["min_cost"])? == v
            && cert_int(&c["lambda"])? == l
            && cert_int(&c["score_scale"])? == w
            && cert_int(&c["area_units"])? == a
            && cert_int(&c["proxy_seconds"])? == p
            && cert_int(&c["area_scale"])? == AREA_SCALE,
        "Pareto objective certificate",
    )?;
    let n = s.len() + 4;
    let sink = n - 1;
    let pi = c["potentials"]
        .as_array()
        .ok_or("potential list")?
        .iter()
        .map(cert_int)
        .collect::<R<Vec<_>>>()?;
    require(
        pi.len() == n && pi[0] == 0 && pi.iter().all(|&v| v >= 0),
        "potential domain",
    )?;
    let mut arcs = 0;
    let mut minrc = i128::MAX;
    let mut arc = |u: usize, v: usize, cap: i64, f: i64, cost: i64| -> R<()> {
        require(0 <= f && f <= cap, "residual flow")?;
        let z = cost as i128 + pi[u] as i128 - pi[v] as i128;
        if f < cap {
            require(z >= 0, "negative forward residual cost")?;
            minrc = minrc.min(z);
            arcs += 1;
        }
        if f > 0 {
            require(-z >= 0, "negative reverse residual cost")?;
            minrc = minrc.min(-z);
            arcs += 1;
        }
        Ok(())
    };
    arc(0, 1, BUD[0], tot[0], 0)?;
    arc(0, 2, BUD[1], tot[1], 0)?;
    for (i, (s, x)) in s.iter().zip(x).enumerate() {
        for g in 0..2 {
            arc(g + 1, i + 3, s.cap[g], x[g], costs[i][g])?;
        }
        arc(i + 3, sink, s.reserve, x[0] + x[1], 0)?;
    }
    let aug = cert_int(&c["augmentations"])?;
    require(
        cert_int(&c["residual_arcs"])? == arcs
            && cert_int(&c["min_reduced_cost"])? as i128 == if arcs > 0 { minrc } else { 0 },
        "residual census",
    )?;
    require(
        (m == 0 && aug == 0) || (m > 0 && aug >= 1 && aug <= m),
        "augmentation census",
    )?;
    Ok(())
}
fn candidate(s: &[Site], t: &[[i64; 2]], l: i64) -> R<Value> {
    let (c, w) = coeff(s, t, l)?;
    let (x, mut cert) = solve_costs(s, BUD, &c)?;
    cert["lambda"] = json!(l);
    cert["score_scale"] = json!(w);
    cert["area_units"] = json!(area_units(s, &x)?);
    cert["area_scale"] = json!(AREA_SCALE);
    cert["proxy_seconds"] = json!(proxy(t, &x)?);
    check_cost(s, &x, t, l, &cert)?;
    allocation_record(s, &x, &name(l), cert)
}
pub(super) fn validate_cost_record(v: &[Site], src: &Source, a: &Value) -> R<Vec<[i64; 2]>> {
    let l = weight(string(&a["policy"])?)?;
    let x = from_record(v, a)?;
    require(
        allocation_record(v, &x, &name(l), a["certificate"].clone())? == *a,
        "Pareto allocation ledger",
    )?;
    let t = tau(v, src)?;
    check_cost(v, &x, &t, l, &a["certificate"])?;
    Ok(x)
}
fn nondominated(x: &[(i64, f64)]) -> Vec<usize> {
    (0..x.len())
        .filter(|&i| !(0..x.len()).any(|j| x[j].0 <= x[i].0 && x[j].1 <= x[i].1 && x[j] != x[i]))
        .collect()
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out] = a else {
        return Err("adaptive-pareto ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK_PARETO)?;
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
    let start = Instant::now();
    // Solve each scalar problem independently; physical runs are separately capped.
    let mut allocations = vec![];
    for l in WEIGHTS {
        allocations.push(candidate(&sites, &t, l)?);
    }
    for pair in allocations.windows(2) {
        let x = &pair[0]["certificate"];
        let y = &pair[1]["certificate"];
        require(
            x["flow"] == y["flow"]
                && x["score"] == y["score"]
                && cert_int(&x["area_units"])? <= cert_int(&y["area_units"])?
                && cert_int(&x["proxy_seconds"])? >= cert_int(&y["proxy_seconds"])?,
            "proxy monotonicity",
        )?;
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
        &json!({"prior":src.hash,"origin_sha256":hash,"sites":sites,"tau":t,"allocations":allocations,"weights":WEIGHTS}),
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
    for lo in [0usize, 2] {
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
    let mut actual = vec![];
    if passed {
        for (a, r) in allocations.iter().zip(&arms) {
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
            actual.push((
                cert_int(&a["certificate"]["area_units"])?,
                num(&r["metrics"]["road_wait_vehicle_s"])?,
            ));
        }
    }
    let front = nondominated(&actual);
    src.unchanged()?;
    write(
        &out.join("campaign.json"),
        &json!({"schema":"q04_pareto_v1","passed":passed,"prior":src.hash,"origin_sha256":hash,"weights":WEIGHTS,
        "allocations":allocations,"arms":arms,"rate_after":rate,"actual_nondominated_indices":front,"elapsed_s":start.elapsed().as_secs_f64()}),
    )?;
    require(passed, "incomplete Pareto campaign; raw retained")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forged_proxy_and_cost_bounds_rejected() {
        let s = [Site {
            id: "a".into(),
            job: 1,
            service: 1,
            capacity: 3,
            reserve: 2,
            area_m2: 1000.,
            density: 450.,
            cap: [1, 1],
            score: [Q, Q],
            requested: [1, 1],
            completed: [1, 1],
        }];
        let t = [[300, 500]];
        let a = candidate(&s, &t, 16).unwrap();
        let x = from_record(&s, &a).unwrap();
        assert!(check_cost(&s, &x, &t, 16, &a["certificate"]).is_ok());
        assert!(check_cost(&s, &x, &[[300, 501]], 16, &a["certificate"]).is_err());
        let mut c = a["certificate"].clone();
        c["min_cost"] = json!(0);
        assert!(check_cost(&s, &x, &t, 16, &c).is_err());
        assert!(solve_costs(&s, BUD, &[[i64::MAX, i64::MAX]]).is_err());
        assert!(solve_costs(&s, BUD, &[[-1, 0]]).is_err());
    }
    #[test]
    fn exact_rounding_and_sampled_front() {
        assert_eq!(rounded_cost(10.5, 1).unwrap(), 11);
        assert!(rounded_cost(86401., 1).is_err());
        assert_eq!(rounded_mean(11, 2).unwrap(), 6);
        assert!(rounded_mean(0, 0).is_err());
        assert_eq!(
            nondominated(&[(1, 4.), (2, 2.), (2, 3.), (1, 4.)]),
            vec![0, 1, 3]
        );
    }
    #[test]
    fn weighted_flow_preserves_score() {
        let make = |id: &str, density, score| Site {
            id: id.into(),
            job: 1,
            service: 1,
            capacity: 2,
            reserve: 1,
            area_m2: 1000.,
            density,
            cap: [1, 0],
            score: [score, 0],
            requested: [1, 0],
            completed: [1, 0],
        };
        // same score, higher lambda shifts toward faster site under a one-slot budget
        let s = [make("a", 450., Q), make("b", 15., Q)];
        let (c, _) = coeff(&s, &[[1000, 0], [1, 0]], 16).unwrap();
        let (x, _) = solve_costs(&s, [1, 0], &c).unwrap();
        assert_eq!(x, vec![[0, 0], [1, 0]]);
        let s = [make("a", 450., Q), make("b", 15., Q - 1)];
        let (c, _) = coeff(&s, &[[1000, 0], [1, 0]], 16).unwrap();
        let (x, _) = solve_costs(&s, [1, 0], &c).unwrap();
        assert_eq!(x, vec![[1, 0], [0, 0]]);
    }
}

#[path = "exchange.rs"]
mod exchange;
pub(super) fn exchange_run(a: &[String]) -> R<()> {
    exchange::run(a)
}
pub(super) fn validate_exchange_record(v: &[Site], src: &Source, a: &Value) -> R<Vec<[i64; 2]>> {
    exchange::validate(v, src, a)
}

pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { exchange::full_q04_frontier_run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { exchange::full_q04_completion_run(a) }
