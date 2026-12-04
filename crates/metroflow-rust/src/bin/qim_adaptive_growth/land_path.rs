//! Persistent two-policy path from the reviewed epoch12 land allocation.
use super::*;
const LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_lexland_20261204/checkpoint_sources.json"
));
fn indexed<'a>(v: &'a Value) -> R<BTreeMap<&'a str, &'a Value>> {
    let mut rows = BTreeMap::new();
    for r in v["rows"].as_array().ok_or("reserve rows")? {
        require(
            rows.insert(string(&r["block"])?, r).is_none(),
            "duplicate reserve origin",
        )?;
    }
    Ok(rows)
}
fn i(v: &Value) -> R<i64> {
    Ok(i64::try_from(integer(v)?)?)
}
fn persistent_sites(src: &Source, snap: &Value, e: &Value, origin: &Value) -> R<Vec<Site>> {
    let mut v = site_census(src, snap, e)?;
    let base = indexed(origin)?;
    require(v.len() == base.len(), "origin support")?;
    for a in &mut v {
        let b = base.get(a.id.as_str()).ok_or("origin site")?;
        let j0 = i(&b["base_job"])?;
        let s0 = i(&b["base_service"])?;
        let k = i(&b["atlas_capacity"])?;
        require(
            k == a.capacity
                && j0 > 0
                && s0 > 0
                && a.job >= j0
                && a.service >= s0
                && i(&b["reserve"])? == k - j0,
            "fixed origin stock",
        )?;
        let remain = persistent_remaining(k, a.job, a.service, s0)?;
        a.reserve = remain;
        for g in 0..2 {
            a.cap[g] = if a.requested[g] > 0 {
                remain.min(100)
            } else {
                0
            };
        }
    }
    Ok(v)
}
fn validate_initial(s: &[Site], origin: &Value) -> R<()> {
    let b = indexed(origin)?;
    require(s.len() == b.len(), "initial support")?;
    for a in s {
        let r = b[a.id.as_str()];
        require(
            a.job == i(&r["base_job"])? + i(&r["job_added"])?
                && a.service == i(&r["base_service"])? + i(&r["service_added"])?
                && a.reserve == i(&r["remaining"])?,
            "initial persistent ledger",
        )?;
    }
    require(
        s.iter().map(|a| a.reserve).sum::<i64>() == 29287,
        "initial reserve total",
    )
}
fn from_record(v: &[Site], record: &Value) -> R<Vec<[i64; 2]>> {
    let map = indexed(record)?;
    require(map.len() == v.len(), "allocation support")?;
    v.iter()
        .map(|s| {
            let r = map.get(s.id.as_str()).ok_or("allocation block")?;
            Ok([i(&r["job_added"])?, i(&r["service_added"])?])
        })
        .collect()
}
fn cert_int(v: &Value) -> R<i64> {
    v.as_i64().ok_or("certificate exact integer".into())
}
fn verify_certificate(s: &[Site], x: &[[i64; 2]], name: &str, c: &Value) -> R<()> {
    feasible(s, x, BUD)?;
    let lex = match name {
        "lex_area" => true,
        "score_only" => false,
        _ => return Err("unknown land policy".into()),
    };
    let (m, u, t) = objective(s, x);
    let bound = cut(s, BUD);
    let scale = if lex {
        1 + BUD.iter().sum::<i64>() * 2030
    } else {
        1
    };
    let a = if lex { area_units(s, x)? } else { 0 };
    if lex {
        require(
            cert_int(&c["score_scale"])? == scale
                && cert_int(&c["area_scale"])? == AREA_SCALE
                && cert_int(&c["area_units"])? == a,
            "area certificate fields",
        )?;
    }
    let expected = scale
        .checked_mul(Q * m - u)
        .and_then(|v| v.checked_add(a))
        .ok_or("certificate cost overflow")?;
    require(
        m == bound
            && cert_int(&c["flow"])? == m
            && cert_int(&c["cut"])? == bound
            && cert_int(&c["score"])? == u
            && cert_int(&c["min_cost"])? == expected,
        "certificate objective",
    )?;
    let n = s.len() + 4;
    let sink = n - 1;
    let pi = c["potentials"]
        .as_array()
        .ok_or("certificate potential array")?
        .iter()
        .map(cert_int)
        .collect::<R<Vec<_>>>()?;
    require(
        pi.len() == n && pi[0] == 0 && pi.iter().all(|&p| p >= 0),
        "certificate potential domain",
    )?;
    let mut arcs = 0i64;
    let mut minrc = i128::MAX;
    let mut arc = |from: usize, to: usize, cap: i64, flow: i64, cost: i64| -> R<()> {
        require(0 <= flow && flow <= cap, "certificate flow domain")?;
        let rc = (cost as i128) + (pi[from] as i128) - (pi[to] as i128);
        if flow < cap {
            require(rc >= 0, "negative forward reduced cost")?;
            arcs += 1;
            minrc = minrc.min(rc);
        }
        if flow > 0 {
            require(-rc >= 0, "negative reverse reduced cost")?;
            arcs += 1;
            minrc = minrc.min(-rc);
        }
        Ok(())
    };
    arc(0, 1, BUD[0], t[0], 0)?;
    arc(0, 2, BUD[1], t[1], 0)?;
    for (idx, (site, v)) in s.iter().zip(x).enumerate() {
        for g in 0..2 {
            let cost = scale
                .checked_mul(Q - site.score[g])
                .and_then(|w| {
                    w.checked_add(if lex {
                        area_cost(site.density).ok()?
                    } else {
                        0
                    })
                })
                .ok_or("certificate edge cost")?;
            arc(g + 1, idx + 3, site.cap[g], v[g], cost)?;
        }
        arc(idx + 3, sink, site.reserve, v[0] + v[1], 0)?;
    }
    let aug = cert_int(&c["augmentations"])?;
    require(
        cert_int(&c["residual_arcs"])? == arcs
            && cert_int(&c["min_reduced_cost"])? as i128 == if arcs > 0 { minrc } else { 0 },
        "certificate residual census",
    )?;
    require(
        (m == 0 && aug == 0) || (m > 0 && aug >= 1 && aug <= m),
        "augmentation count domain",
    )?;
    Ok(())
}
fn validate_record(v: &[Site], a: &Value) -> R<Vec<[i64; 2]>> {
    let x = from_record(v, a)?;
    require(
        allocation_record(v, &x, string(&a["policy"])?, a["certificate"].clone())? == *a,
        "persistent allocation ledger mismatch",
    )?;
    verify_certificate(v, &x, string(&a["policy"])?, &a["certificate"])?;
    Ok(x)
}
pub(super) fn consume(
    src: &Source,
    e: &Value,
    snap: &Value,
    origin: &Value,
    a: &Value,
) -> R<(Stock, Stock)> {
    // Recompute eligibility and persistent reserve, not only hash the declaration.
    let v = persistent_sites(src, snap, e, origin)?;
    let x = if string(&a["policy"])?.starts_with("pareto_") {
        pareto::validate_cost_record(&v, src, a)?
    } else if string(&a["policy"])?.starts_with("exchange_") {
        pareto::validate_exchange_record(&v, src, a)?
    } else {
        validate_record(&v, a)?
    };
    let mut j = map(e, "jobs_by_block")?;
    let mut s = map(e, "service_opportunities_by_block")?;
    let base = indexed(origin)?;
    for (a, b) in v.iter().zip(x) {
        *j.get_mut(&a.id).ok_or("job")? += b[0] as f64;
        *s.get_mut(&a.id).ok_or("service")? += b[1] as f64;
        require(
            persistent_remaining(
                a.capacity,
                j[&a.id] as i64,
                s[&a.id] as i64,
                i(&base[a.id.as_str()]["base_service"])?,
            )? == a.reserve - b[0] - b[1],
            "reserve recurrence",
        )?;
    }
    Ok((j, s))
}
struct Ctx<'a> {
    root: &'a Path,
    matrix: &'a Matrix,
    case: &'a Case,
    runner: &'a Runner,
    cp: &'a Path,
    base: &'a Value,
    origin: &'a Value,
    origin_sha: &'a str,
    anchor: f64,
    initial_rate: f64,
}
fn branch(ctx: &Ctx<'_>, out: &Path, lex: bool) -> R<Value> {
    fs::create_dir(out)?;
    let name = if lex { "lex_area" } else { "score_only" };
    let mut prior = ctx.cp.to_owned();
    let mut latent = ctx.initial_rate;
    let mut history = vec![];
    let mut failure = None;
    let mut total_area = 0i64;
    for epoch in [13u32, 14] {
        let ep = out.join(format!("epoch_{epoch}"));
        let result = (|| -> R<Value> {
            let src = Source::read(&prior, ctx.runner, &ctx.case.id)?;
            let snap = read(&prior.join("snapshot.json"))?;
            let e = read(&prior.join("economic.json"))?;
            let state: State = serde_json::from_value(read(&prior.join("state.json"))?)?;
            let rec = read(&prior.join("receipt.json"))?;
            economic_binding(&e, &src, &snap)?;
            require(
                state.epoch + 1 == epoch
                    && state.mm_identity == string(&src.mm["identity"])?
                    && state.city_identity == string(&snap["identity"])?
                    && rec["next"] == src.hash
                    && e["reserve_sha256"] == file_sha(&prior.join("allocation.json"))?
                    && rec["allocation_sha256"] == e["reserve_sha256"]
                    && rec["economic_sha256"] == file_sha(&prior.join("economic.json"))?
                    && src.mm["q04_land_choice"]["reserve_sha256"] == e["reserve_sha256"]
                    && src.mm["q04_land_choice"]["economic_sha256"] == rec["economic_sha256"],
                "prior land ledger binding",
            )?;
            let v = persistent_sites(&src, &snap, &e, ctx.origin)?;
            if epoch == 13 {
                validate_initial(&v, ctx.origin)?;
            } else {
                require(
                    e["reserve_origin_sha256"] == ctx.origin_sha
                        && rec["reserve_origin_sha256"] == ctx.origin_sha
                        && src.mm["q04_land_choice"]["reserve_origin_sha256"] == ctx.origin_sha
                        && num(&rec["rate_after"])? == latent,
                    "persistent origin binding",
                )?;
                let prev = read(&prior.join("allocation.json"))?;
                let rows = indexed(&prev)?;
                for x in &v {
                    require(
                        i(&rows[x.id.as_str()]["remaining"])? == x.reserve,
                        "prior remaining mismatch",
                    )?;
                }
            }
            let (x, c) = solve(&v, BUD)?;
            let (y, d) = solve_lex(&v, BUD)?;
            let (m, u, _) = objective(&v, &x);
            let (m1, u1, _) = objective(&v, &y);
            let ax = area_units(&v, &x)?;
            let ay = area_units(&v, &y)?;
            require(m == m1 && u == u1 && ay <= ax, "lex priority comparison")?;
            let score = allocation_record(&v, &x, "score_only", c)?;
            let area = allocation_record(&v, &y, "lex_area", d)?;
            let selected = if lex { &area } else { &score };
            let used = if lex { ay } else { ax };
            let before = v.iter().map(|x| x.reserve).sum::<i64>();
            let remaining = before - m;
            let cmp = json!({"epoch":epoch,"policy":name,"origin_sha256":ctx.origin_sha,"prior":src.hash,
                "reserve_before":before,"reserve_after":remaining,"score_only_area_units":ax,"lex_area_units":ay,
                "area_saved_units":ax-ay,"selected_area_units":used,"area_scale":AREA_SCALE,"flow":m,"score":u,"sites":v,"score_only":score,"lex_area":area});
            fs::create_dir(&ep)?;
            write(&ep.join("candidates.json"), &cmp)?;
            let joint = ep.join("joint");
            ctx.runner.launch(
                UPDATE,
                &[
                    "joint".into(),
                    path(&prior.join("balanced/manifest.json"))?,
                    path(&prior.join("balanced/mm.json"))?,
                    path(&prior.join("day/access_0.json"))?,
                    path(&prior.join("day/day.json"))?,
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
                ju["prior_manifest_sha256"] == src.hash["manifest_sha256"]
                    && ju["prior_day_sha256"] == src.hash["day_sha256"]
                    && ju["policy"]["prior_access_sha256"] == src.hash["access_sha256"]
                    && ju["next_mm_identity"] == jmm["identity"],
                "joint lineage",
            )?;
            let prior_cost = transfer::service_cost(&src.access)?.ok_or("service cost")?;
            let rate = transfer::rate(latent, 0.15, Some(prior_cost), ctx.anchor);
            let js = file_sha(&joint.join("manifest.json"))?;
            let l = LandCtx {
                root: ctx.root,
                matrix: ctx.matrix,
                case: ctx.case,
                runner: ctx.runner,
                src: &src,
                snap: &snap,
                state: &state,
                econ: &e,
                base: ctx.base,
                joint: &jm,
                joint_sha: &js,
                rate,
                anchor: ctx.anchor,
                prior_cost,
                origin: Some((ctx.origin, ctx.origin_sha)),
            };
            // land_arm requires new directory, retain preparation beside actual day.
            let target = ep.join("actual");
            let receipt = land_arm(&l, &target, selected)?;
            let next = read(&target.join("economic.json"))?;
            let next_snap = read(&target.join("snapshot.json"))?;
            let next_src = Source::read(&target, ctx.runner, &ctx.case.id)?;
            let post = persistent_sites(&next_src, &next_snap, &next, ctx.origin)?;
            require(
                post.iter().map(|s| s.reserve).sum::<i64>() == remaining,
                "actual aggregate reserve",
            )?;
            let base = indexed(ctx.origin)?;
            let from_origin = post.iter().try_fold(0i64, |acc, x| {
                Ok::<i64, Box<dyn std::error::Error>>(
                    acc + area_cost(x.density)? * (i(&base[x.id.as_str()]["reserve"])? - x.reserve),
                )
            })?;
            let origin_area = ctx.origin["rows"]
                .as_array()
                .ok_or("origin rows")?
                .iter()
                .zip(&v)
                .try_fold(0i64, |acc, (b, x)| {
                    require(b["block"] == x.id, "origin ordering")?;
                    Ok::<i64, Box<dyn std::error::Error>>(
                        acc + area_cost(x.density)?
                            * (i(&b["job_added"])? + i(&b["service_added"])?),
                    )
                })?;
            require(
                from_origin == origin_area + total_area + used,
                "cumulative area conservation",
            )?;
            src.unchanged()?;
            let row = json!({"epoch":epoch,"policy":name,"reserve_before":before,"reserve_after":remaining,
                "flow":m,"score":u,"score_only_area_units":ax,"lex_area_units":ay,"selected_area_units":used,
                "cumulative_area_units":total_area+used,"area_from_epoch11_units":from_origin,
                "job_stock":next["job_stock"],"service_stock":next["service_stock"],"rate_after":rate,
                "metrics":receipt["metrics"],"receipt":receipt});
            write(&ep.join("transition.json"), &row)?;
            Ok(row)
        })();
        match result {
            Ok(v) => {
                total_area = i(&v["cumulative_area_units"])?;
                latent = num(&v["rate_after"])?;
                prior = ep.join("actual");
                println!(
                    "{}",
                    json!({"policy":name,"epoch":epoch,"area_units":v["selected_area_units"],"reserve":v["reserve_after"],"metrics":v["metrics"]})
                );
                history.push(v);
            }
            Err(e) => {
                failure = Some(json!({"epoch":epoch,"error":e.to_string()}));
                break;
            }
        }
    }
    let a = json!({"policy":name,"passed":history.len()==2,"history":history,"failure":failure});
    write(&out.join("trajectory.json"), &a)?;
    Ok(a)
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out] = a else {
        return Err("adaptive-lexland ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK)?;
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
    let e = read(&cp.join("economic.json"))?;
    let rec = read(&cp.join("receipt.json"))?;
    let camp = read(&cp.join("campaign.json"))?;
    let orig = read(&root.join("artifacts/qim_q04_land_20261203/campaign.json"))?;
    let parity = read(&cp.join("reviewed_parity.json"))?;
    let origin = read(&cp.join("allocation.json"))?;
    let hash = file_sha(&cp.join("allocation.json"))?;
    require(
        camp["passed"] == true
            && camp["arms"][3] == rec
            && rec["next"] == src.hash
            && camp["allocations"] == orig["allocations"]
            && camp["allocations"][3] == origin
            && parity["passed"] == true
            && parity == read(&root.join("artifacts/qim_q04_land_20261203/reviewed_parity.json"))?
            && e["epoch"] == 12
            && e["job_stock"] == 46000.
            && e["service_stock"] == 44500.
            && e["freight_declared_kg"] == 21000.
            && e["reserve_sha256"] == hash
            && rec["allocation_sha256"] == hash
            && src.mm["q04_land_choice"]["reserve_sha256"] == hash,
        "source land campaign",
    )?;
    economic_binding(&e, &src, &snap)?;
    validate_initial(&persistent_sites(&src, &snap, &e, &origin)?, &origin)?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    let anchor = num(&src.mm["q04_land_choice"]["reference_cost_s"])?;
    let initial_rate = num(&camp["rate_after"])?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    write(&out.join("reserve_origin.json"), &origin)?;
    require(
        file_sha(&out.join("reserve_origin.json"))? == hash,
        "origin byte identity",
    )?;
    let ctx = Ctx {
        root: &root,
        matrix: &matrix,
        case,
        runner: &runner,
        cp: &cp,
        base: &base,
        origin: &origin,
        origin_sha: &hash,
        anchor,
        initial_rate,
    };
    let start = Instant::now();
    let pair = std::thread::scope(|s| {
        let a = out.join("score_only");
        let b = out.join("lex_area");
        let c = &ctx;
        let x = s.spawn(move || branch(c, &a, false).map_err(|e| e.to_string()));
        let y = s.spawn(move || branch(c, &b, true).map_err(|e| e.to_string()));
        (x.join(), y.join())
    });
    let arms = [
        pair.0
            .map_err(|_| "score worker panic")?
            .unwrap_or_else(|e| json!({"policy":"score_only","passed":false,"error":e})),
        pair.1
            .map_err(|_| "lex worker panic")?
            .unwrap_or_else(|e| json!({"policy":"lex_area","passed":false,"error":e})),
    ];
    let passed = arms.iter().all(|x| x["passed"] == true);
    src.unchanged()?;
    write(
        &out.join("campaign.json"),
        &json!({"schema":"q04_lexland_path_v1","passed":passed,"prior":src.hash,"origin_sha256":hash,
        "reference_cost_s":anchor,"initial_rate":initial_rate,"arms":arms,"elapsed_s":start.elapsed().as_secs_f64()}),
    )?;
    require(passed, "incomplete lexland campaign; retained raw")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_forged_flow_certificate() {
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
        let (x, c) = solve_lex(&s, BUD).unwrap();
        let mut a = allocation_record(&s, &x, "lex_area", c).unwrap();
        assert!(validate_record(&s, &a).is_ok());
        let valid = a.clone();
        a["certificate"]["min_cost"] = json!(0);
        assert!(
            validate_record(&s, &a).is_err(),
            "forged objective certificate"
        );
        let mut a = valid.clone();
        a["certificate"]["potentials"][0] = json!(1);
        assert!(validate_record(&s, &a).is_err());
        let mut a = valid.clone();
        a["certificate"]["score_scale"] = json!(1);
        assert!(validate_record(&s, &a).is_err());
        let mut a = valid;
        a["certificate"]["residual_arcs"] = json!(0);
        assert!(validate_record(&s, &a).is_err());
    }
}

#[path = "pareto.rs"]
mod pareto;
pub(super) fn pareto_run(a: &[String]) -> R<()> {
    pareto::run(a)
}
pub(super) fn exchange_run(a: &[String]) -> R<()> {
    pareto::exchange_run(a)
}

pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { pareto::full_q04_frontier_run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { pareto::full_q04_completion_run(a) }
