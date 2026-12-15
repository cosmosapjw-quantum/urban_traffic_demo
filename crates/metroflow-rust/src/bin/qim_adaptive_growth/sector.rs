//! Matched three-sector intervention using two immutable stock templates.
//! Existing engine, historical access schema and work-capacity projection stay unchanged.
use super::super::{
    capacity_only, file_sha, identity, num, path, read, require, reseal, same_supply, seal, string,
    transfer, write, Runner, Source, BALANCE, R, UPDATE,
};
use super::{integer, invest, metrics, stocks};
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
    "/../../artifacts/qim_q04_sector_20261203/checkpoint_sources.json"
));
const PURPOSES: [&str; 3] = ["work", "school", "service"];

struct Template {
    m: Value,
    mm: Value,
    snapshot: Value,
    state: State,
    investment: Value,
    report: Value,
}
fn prep(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    source: &Source,
    snap: &Value,
    state: &State,
    base: &Value,
    joint: &Value,
    latent: f64,
    nr: f64,
    expand: bool,
) -> R<Template> {
    let (snapshot, investment) = invest(source, snap, expand)?;
    let (mut m, prep) =
        prepare_snapshot(snapshot.clone(), case, matrix, 5.).map_err(|e| e.to_string())?;
    let mut next = state.clone();
    next.config.increment = 0;
    next.epoch += 1;
    next.time_s += 604800.;
    next.last_projects.clear();
    next.city_identity = string(&snapshot["identity"])?.to_owned();
    require(
        next.city_identity == string(&m["calendar"]["city_identity"])?,
        "snapshot identity",
    )?;
    next.services.push("arterial-high".into());
    next.chain.push(json!({"status":"APPLIED","growth_model":"q04_sector_job_snapshot_v1","epoch":next.epoch,
        "city_identity":state.city_identity,"next_city_identity":next.city_identity,"decided_at_s":next.time_s,
        "observed_day":[state.time_s,state.time_s+86400.],"population_after":106000,"increment":0,"pending":next.pending,
        "investment":investment,"prior":source.hash,"preparation":prep}));
    let mm = prepare_lineage(
        root,
        matrix,
        case,
        &m,
        Service::parse("arterial-high").map_err(|e| e.to_string())?,
        false,
        Some((&json!({"chain":next.chain}), base)),
    )
    .map_err(|e| e.to_string())?;
    same_supply(&source.mm, &mm)?;
    let report = transfer::with_supply(joint, &mut m, latent, nr)?;
    require(
        num(&report["stock"])? == num(&investment["stock_after"])?,
        "template job stock",
    )?;
    Ok(Template {
        m,
        mm,
        snapshot,
        state: next,
        investment,
        report,
    })
}
fn purpose_label(cal: &Value, id: &Value) -> R<String> {
    let i = integer(id)? as usize;
    Ok(serde_json::from_str::<String>(string(&cal["labels"][i])?)?)
}
fn block_label(cal: &Value, id: &Value) -> R<String> {
    let i = integer(id)? as usize;
    let v: Value = serde_json::from_str(string(&cal["labels"][i])?)?;
    Ok(string(&v["block_id"])?.to_owned())
}
fn target<'a>(cal: &'a Value, g: &str) -> R<&'a Value> {
    let mut found = None;
    for t in cal["targets"].as_array().ok_or("targets")? {
        if purpose_label(cal, &t[0])? == g {
            require(found.is_none(), "duplicate purpose")?;
            found = Some(t);
        }
    }
    found.ok_or_else(|| format!("missing purpose {g}").into())
}
fn stock_map(cal: &Value, g: &str) -> R<BTreeMap<String, f64>> {
    let t = target(cal, g)?;
    let mut m = BTreeMap::new();
    for r in t[6].as_array().ok_or("stock rows")? {
        let b = block_label(cal, &r[0])?;
        let v = num(&r[1])?;
        require(v > 0. && m.insert(b, v).is_none(), "positive unique stock")?;
    }
    require(
        (m.values().sum::<f64>() - num(&t[4])?).abs() <= 1e-8,
        "purpose stock sum",
    )?;
    Ok(m)
}
fn work_payload(m: &Value) -> R<Value> {
    let c = &m["calendar"];
    let t = target(c, "work")?;
    let rows = c["destination_choice"]
        .as_array()
        .ok_or("choices")?
        .iter()
        .filter(|r| r[1] == t[0])
        .cloned()
        .collect::<Vec<_>>();
    Ok(
        json!({"target":t,"choices":rows,"homes":c["homes"],"modes":c["modes"],"profiles":c["profiles"]}),
    )
}
fn template_compatibility(t: &[Template; 2]) -> R<()> {
    let strip = |v: &Value, fields: &[&str]| -> R<Value> {
        let mut x = v.clone();
        let o = x.as_object_mut().ok_or("template object")?;
        for f in fields {
            o.remove(*f);
        }
        Ok(x)
    };
    require(
        strip(
            &t[0].m["static"],
            &["identity", "city_identity", "schedule_identity"],
        )? == strip(
            &t[1].m["static"],
            &["identity", "city_identity", "schedule_identity"],
        )?,
        "static common fields",
    )?;
    require(
        strip(
            &t[0].m["calendar"],
            &[
                "city_identity",
                "schedule_identity",
                "targets",
                "destination_choice",
                "freight",
            ],
        )? == strip(
            &t[1].m["calendar"],
            &[
                "city_identity",
                "schedule_identity",
                "targets",
                "destination_choice",
                "freight",
            ],
        )?,
        "calendar common fields",
    )?;
    for g in PURPOSES {
        let a = stock_map(&t[0].m["calendar"], g)?;
        let b = stock_map(&t[1].m["calendar"], g)?;
        require(
            a.keys().eq(b.keys()) && a.iter().all(|(k, v)| b[k] >= *v),
            "fixed positive sector support",
        )?;
    }
    require(
        num(&t[0].report["stock"])? == 42000. && num(&t[1].report["stock"])? == 43000.,
        "locked stock levels",
    )?;
    Ok(())
}
fn choose(mask: usize, g: &str) -> R<usize> {
    require(mask < 8, "mask outside cube")?;
    match g {
        "work" => Ok(mask & 1),
        "school" | "service" => Ok((mask >> 1) & 1),
        _ => Err("unknown purpose".into()),
    }
}
fn compose(t: &[Template; 2], mask: usize) -> R<(Value, Value)> {
    let j = mask & 1;
    let s = (mask >> 1) & 1;
    let f = (mask >> 2) & 1;
    let mut m = t[j].m.clone();
    let mut targets = Vec::new();
    for row in t[0].m["calendar"]["targets"]
        .as_array()
        .ok_or("target rows")?
    {
        let g = purpose_label(&t[0].m["calendar"], &row[0])?;
        targets.push(target(&t[choose(mask, &g)?].m["calendar"], &g)?.clone());
    }
    let mut choices = Vec::new();
    // Preserve original order and exact row payload, including sparse row omission.
    for k in 0..2 {
        let c = &t[k].m["calendar"];
        for row in c["destination_choice"].as_array().ok_or("choice rows")? {
            let g = purpose_label(c, &row[1])?;
            if choose(mask, &g)? == k {
                choices.push(row.clone());
            }
        }
    }
    choices.sort_by_key(|r| {
        (
            r[0].as_u64().unwrap_or(u64::MAX),
            r[1].as_u64().unwrap_or(u64::MAX),
        )
    });
    m["calendar"]["targets"] = json!(targets);
    m["calendar"]["destination_choice"] = json!(choices);
    m["calendar"]["freight"] = t[f].m["calendar"]["freight"].clone();
    let c = &m["calendar"];
    let job = stock_map(c, "work")?;
    let school = stock_map(c, "school")?;
    let service = stock_map(c, "service")?;
    require(school == service, "school/service shared within S")?;
    let fs = stock_map(&t[f].m["calendar"], "work")?;
    let fj = fs.values().sum::<f64>();
    let mut cargo = BTreeMap::new();
    for r in c["freight"].as_array().ok_or("freight")? {
        let id = string(&r[0])?
            .strip_prefix("freight:")
            .ok_or("freight id")?
            .to_owned();
        let b = block_label(c, &r[1])?;
        let v = num(&r[2])?;
        require(
            id == b
                && fs
                    .get(&b)
                    .is_some_and(|x| (v - 1000. * x / fj).abs() <= 1e-10)
                && cargo.insert(b, v).is_none(),
            "independent freight stock",
        )?;
    }
    require(
        cargo.keys().eq(fs.keys()) && (cargo.values().sum::<f64>() - 1000.).abs() <= 1e-8,
        "freight fluid mass",
    )?;
    let actual = stocks(&t[j].snapshot)?;
    require(
        actual.iter().filter(|(_, x)| x.0 > 0).count() == job.len()
            && job
                .iter()
                .all(|(b, v)| actual.get(b).is_some_and(|x| x.0 as f64 == *v)),
        "physical job snapshot",
    )?;
    require(
        num(&target(c, "work")?[3])? == (106000. / 2_f64).min(job.values().sum::<f64>()),
        "work demand cap",
    )?;
    require(
        num(&target(c, "school")?[3])? + num(&target(c, "service")?[3])?
            <= service.values().sum::<f64>(),
        "service combined cap",
    )?;
    let mut economic = json!({"schema":"q04_sector_economic_v1","identity":"","mask":mask,"epoch":9,
        "physical_job_snapshot":t[j].snapshot["identity"],"population":106000,"jobs_by_block":job,
        "service_opportunities_by_block":service,"freight_attraction_index_by_block":fs,"freight_declared_kg_by_block":cargo,
        "job_stock":42000+1000*j,"service_stock":42000+1000*s,"freight_index":42000+1000*f,"freight_declared_kg":1000,
        "scope":"jobs physical; service proxy and freight index synthetic, fixed support, not independent floor-area capacity"});
    seal(&mut economic, "identity")?;
    Ok((m, economic))
}
fn purpose_observations(source: &Source) -> R<Value> {
    let c = &source.m["calendar"];
    let mut maps = BTreeMap::new();
    for g in PURPOSES {
        maps.insert(g.to_owned(), stock_map(c, g)?);
    }
    // [requests, completed, cost, observed stock] per (purpose,origin).
    let mut seen = BTreeSet::new();
    let mut groups = BTreeMap::<(String, String), [f64; 4]>::new();
    for row in source.access["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("purpose OD")?
    {
        require(
            row.as_array().is_some_and(|r| r.len() == 6),
            "purpose OD shape",
        )?;
        let o = string(&row[0])?.to_owned();
        let d = string(&row[1])?.to_owned();
        let g = serde_json::from_str::<String>(string(&row[2])?)?;
        let n = integer(&row[3])? as f64;
        let k = integer(&row[4])? as f64;
        let cost = num(&row[5])?;
        require(
            n > 0. && k <= n && seen.insert((g.clone(), o.clone(), d.clone())),
            "distinct positive OD census",
        )?;
        let stock = *maps
            .get(&g)
            .and_then(|m| m.get(&d))
            .ok_or("OD outside purpose stock")?;
        let x = groups.entry((g, o)).or_default();
        x[0] += n;
        x[1] += k;
        x[2] += cost;
        x[3] += stock;
    }
    // Global totals are insufficient: a transferred count could leave them
    // invariant while corrupting the origin-conditioned coverage weights.
    let mut origins = BTreeMap::<String, (u64, u64)>::new();
    for ((_, o), v) in &groups {
        let x = origins.entry(o.clone()).or_default();
        x.0 =
            x.0.checked_add(v[0] as u64)
                .ok_or("origin request overflow")?;
        x.1 =
            x.1.checked_add(v[1] as u64)
                .ok_or("origin completion overflow")?;
    }
    let mut seen_origins = BTreeSet::new();
    for row in source.access["full"]["rows"]
        .as_array()
        .ok_or("full origin rows")?
    {
        let o = string(&row["block"])?.to_owned();
        let n = integer(&row["requested"])?;
        let k = if n == 0 && row.get("completed").is_none() {
            0
        } else {
            integer(&row["completed"])?
        };
        require(
            seen_origins.insert(o.clone())
                && k <= n
                && origins.remove(&o).unwrap_or_default() == (n, k),
            "purpose origin census differs",
        )?;
    }
    require(origins.is_empty(), "purpose origin absent from full census")?;
    let mut out = BTreeMap::new();
    let mut sum_n = 0.;
    let mut sum_k = 0.;
    for g in PURPOSES {
        let total = maps[g].values().sum::<f64>();
        let mut n = 0.;
        let mut k = 0.;
        let mut costs = 0.;
        let mut cover = 0.;
        let mut origins = 0;
        for ((p, _), v) in &groups {
            if p != g {
                continue;
            }
            require(v[3] <= total + 1e-8, "observed stock coverage")?;
            n += v[0];
            k += v[1];
            costs += v[2];
            cover += v[0] * v[3] / total;
            origins += 1;
        }
        sum_n += n;
        sum_k += k;
        let demand = num(&target(c, g)?[3])?;
        out.insert(
            g,
            json!({"stock":total,"declared_outward":demand,"requested":n,"completed":k,
            "requested_minus_declared":n-demand,"observed_origins":origins,
            "requested_weighted_destination_coverage":(n>0.).then(||cover/n),
            "completion_fraction":(n>0.).then(||k/n),
            "full_denominator_cost_s":(n>0.).then(||(costs+(n-k)*86400.)/n)}),
        );
    }
    require(
        sum_n == num(&source.access["full"]["totals"]["requested"])?
            && sum_k == num(&source.access["full"]["totals"]["completed"])?,
        "purpose totals",
    )?;
    Ok(json!(out))
}
fn arm(
    runner: &Runner,
    case: &Case,
    source: &Source,
    t: &[Template; 2],
    out: &Path,
    mask: usize,
    joint_sha: &str,
) -> R<Value> {
    fs::create_dir(out)?;
    let (mut m, mut economic) = compose(t, mask)?;
    economic["prior"] = source.hash.clone();
    seal(&mut economic, "identity")?;
    write(&out.join("economic.json"), &economic)?;
    let j = mask & 1;
    let mut mm = t[j].mm.clone();
    mm["q04_sector_choice"] = json!({"schema":"q04_sector_choice_v1","mask":mask,"prior":source.hash,
        "economic_identity":economic["identity"],"economic_sha256":file_sha(&out.join("economic.json"))?,
        "joint_manifest_sha256":joint_sha,"job_template_report":t[j].report,"service_template_report":t[(mask>>1)&1].report});
    reseal(&mut m, &mut mm)?;
    identity(&m, &mm)?;
    let prop = out.join("proposal");
    fs::create_dir(&prop)?;
    write(&prop.join("manifest.json"), &m)?;
    write(&prop.join("mm.json"), &mm)?;
    let bal = out.join("balanced");
    runner.launch(
        BALANCE,
        &[
            "balance".into(),
            path(&prop.join("manifest.json"))?,
            path(&prop.join("mm.json"))?,
            path(&bal)?,
        ],
        &out.join("balance"),
        None,
    )?;
    let bm = read(&bal.join("manifest.json"))?;
    let bmm = read(&bal.join("mm.json"))?;
    identity(&bm, &bmm)?;
    capacity_only(&m, &bm)?;
    let cert = read(&bal.join("update.json"))?;
    let pol = &cert["policy"];
    let w = num(&target(&m["calendar"], "work")?[3])?;
    let tol = num(&pol["absolute_tolerance_persons"])?;
    let excess = transfer::excess(&m)?;
    require(
        pol["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
            && pol["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
            && cert["next_mm_identity"] == bmm["identity"]
            && pol == &bmm["work_capacity_choice"]
            && bmm["q04_sector_choice"] == mm["q04_sector_choice"],
        "balance provenance",
    )?;
    require(
        tol == 1e-10 * w
            && (num(&pol["minimum_moved_persons"])? - excess).abs() <= tol
            && (num(&pol["measured_l1_persons"])? - 2. * excess).abs() <= tol
            && transfer::excess(&bm)? <= tol,
        "work balance",
    )?;
    write(&out.join("work_payload.json"), &work_payload(&bm)?)?;
    let exec = runner.day(
        &bal.join("manifest.json"),
        &bal.join("mm.json"),
        &out.join("day"),
        86400,
        true,
    )?;
    let observed = Source::read(out, runner, &case.id)?;
    require(
        observed.mm["q04_sector_choice"]["economic_sha256"]
            == file_sha(&out.join("economic.json"))?
            && num(&observed.access["full"]["total_opportunities"])?
                == num(&economic["job_stock"])?
            && spec_without_mm(string(&observed.day["run_spec"])?) == t[j].state.run_spec,
        "observed sector binding",
    )?;
    let p = purpose_observations(&observed)?;
    let mut met = metrics(&observed)?;
    for g in PURPOSES {
        for k in [
            "requested",
            "completed",
            "completion_fraction",
            "full_denominator_cost_s",
            "requested_weighted_destination_coverage",
        ] {
            met[format!("{g}_{k}")] = p[g][k].clone();
        }
    }
    for k in ["unfinished", "unsupported", "stranded"] {
        require(num(&met[k])? == 0., "outward fate incomplete")?;
    }
    met["cargo_requested_kg"] = observed.day["cargo_kg"]["requested"].clone();
    met["cargo_delivered_kg"] = observed.day["cargo_kg"]["delivered"].clone();
    met["freight_vehicles"] = observed.day["vehicles"]["offered"][1].clone();
    met["freight_consignment_mean_s"] =
        observed.day["freight"]["consignment_delivery_delay_s"]["mean"].clone();
    let mut state = t[j].state.clone();
    observed.bind_state(&mut state)?;
    write(&out.join("state.json"), &serde_json::to_value(state)?)?;
    write(&out.join("snapshot.json"), &t[j].snapshot)?;
    source.unchanged()?;
    let rec = json!({"passed":true,"mask":mask,"prior":source.hash,"next":observed.hash,"economic_identity":economic["identity"],
        "economic_sha256":file_sha(&out.join("economic.json"))?,"work_payload_sha256":file_sha(&out.join("work_payload.json"))?,
        "capacity":pol,"purpose_observations":p,"metrics":met,"execution":exec});
    write(&out.join("receipt.json"), &rec)?;
    Ok(rec)
}
fn mobius(mut a: [f64; 8]) -> [f64; 8] {
    for b in [1, 2, 4] {
        for m in 0..8 {
            if m & b != 0 {
                a[m] -= a[m ^ b];
            }
        }
    }
    a
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_path, cp, bins, out] = a else {
        return Err("adaptive-sector ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_path))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK)?;
    for (f, h) in lock["files"].as_object().ok_or("locked files")? {
        require(
            file_sha(&cp.join(f))? == string(h)?,
            &format!("checkpoint hash {f}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (k, v) in &runner.hashes {
        require(v == string(&lock["bins"][k])?, "binary hash")?;
    }
    let (matrix, _) = Matrix::load(Path::new(matrix_path))?;
    let case = matrix
        .cases
        .iter()
        .find(|x| x.id == "valley_weekday_s7")
        .ok_or("Valley")?;
    let source = Source::read(&cp, &runner, &case.id)?;
    let receipt = read(&cp.join("receipt.json"))?;
    let camp = read(&cp.join("campaign.json"))?;
    let reviewed = read(&cp.join("reviewed_parity.json"))?;
    let original = read(&root.join("artifacts/qim_q04_supply_20261203/campaign.json"))?;
    require(
        camp["passed"] == true
            && camp["s1"]["history"][1] == receipt
            && receipt["next"] == source.hash
            && camp["comparisons"] == original["comparisons"]
            && reviewed["passed"] == true
            && reviewed
                == read(&root.join("artifacts/qim_q04_supply_20261203/reviewed_parity.json"))?,
        "reviewed source lineage",
    )?;
    let state: State = serde_json::from_value(read(&cp.join("state.json"))?)?;
    let snap = read(&cp.join("snapshot.json"))?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    require(
        state.epoch == 8
            && state.pending == 0
            && state.city_identity == string(&snap["identity"])?
            && state.mm_identity == string(&source.mm["identity"])?,
        "slow checkpoint",
    )?;
    let latent = num(&receipt["report"]["rate_after"])?;
    let anchor = num(&receipt["reference_cost_s"])?;
    let c = transfer::service_cost(&source.access)?.ok_or("service cost")?;
    let nr = transfer::rate(latent, 0.15, Some(c), anchor);
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let start = Instant::now();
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
        ju["prior_manifest_sha256"] == source.hash["manifest_sha256"]
            && ju["prior_day_sha256"] == source.hash["day_sha256"]
            && ju["policy"]["prior_access_sha256"] == source.hash["access_sha256"]
            && ju["next_mm_identity"] == jmm["identity"],
        "joint provenance",
    )?;
    let joint_sha = file_sha(&joint.join("manifest.json"))?;
    let t = [
        prep(
            &root, &matrix, case, &source, &snap, &state, &base, &jm, latent, nr, false,
        )?,
        prep(
            &root, &matrix, case, &source, &snap, &state, &base, &jm, latent, nr, true,
        )?,
    ];
    template_compatibility(&t)?;
    for (i, x) in t.iter().enumerate() {
        let d = out.join(format!("template_{i}"));
        fs::create_dir(&d)?;
        write(&d.join("manifest.json"), &x.m)?;
        write(&d.join("mm_before_seal.json"), &x.mm)?;
        write(&d.join("snapshot.json"), &x.snapshot)?;
        write(&d.join("state.json"), &serde_json::to_value(&x.state)?)?;
        write(&d.join("investment.json"), &x.investment)?;
        write(&d.join("report.json"), &x.report)?;
    }
    let prep_wall = start.elapsed().as_secs_f64();
    let mut arms = Vec::new();
    for lo in (0..8).step_by(2) {
        let pair = std::thread::scope(|s| {
            let mut hs = vec![];
            for mask in lo..lo + 2 {
                let p = out.join(format!("arm_{mask}"));
                let r = &runner;
                let src = &source;
                let t = &t;
                let h = joint_sha.as_str();
                hs.push(s.spawn(move || {
                    (
                        mask,
                        arm(r, case, src, t, &p, mask, h).map_err(|e| e.to_string()),
                    )
                }));
            }
            hs.into_iter().map(|h| h.join()).collect::<Vec<_>>()
        });
        for result in pair {
            let (mask, r) = result.map_err(|_| "worker panic")?;
            let v = r.unwrap_or_else(|e| json!({"passed":false,"mask":mask,"error":e}));
            println!(
                "{}",
                json!({"mask":mask,"passed":v["passed"],"metrics":v["metrics"],"error":v["error"]})
            );
            arms.push(v);
        }
    }
    let mut contrasts = BTreeMap::new();
    let passed = arms.len() == 8 && arms.iter().all(|v| v["passed"] == true);
    if passed {
        for mask in 0..8 {
            require(
                arms[mask]["mask"] == mask
                    && arms[mask]["work_payload_sha256"] == arms[mask & 1]["work_payload_sha256"],
                "work projection sector invariance",
            )?;
        }
        for k in arms[0]["metrics"].as_object().ok_or("metrics")?.keys() {
            let mut y = [0.; 8];
            for i in 0..8 {
                y[i] = num(&arms[i]["metrics"][k])?;
            }
            let co = mobius(y);
            require(
                (co[1..].iter().sum::<f64>() - (y[7] - y[0])).abs()
                    <= 1e-9 * (1. + y.iter().map(|v| v.abs()).sum::<f64>()),
                "Mobius closure",
            )?;
            contrasts.insert(k, json!({"vertices":y,"coefficients":co,"total":y[7]-y[0]}));
        }
    }
    source.unchanged()?;
    let res = json!({"schema":"q04_sector_factorial_v1","scope":"single lagged transition; J=1 S=2 F=4","passed":passed,"arms":arms,
        "contrasts":contrasts,"shared_preparations":{"joint_updates":1,"stock_templates":2,"wall_s":prep_wall},
        "elapsed_s":start.elapsed().as_secs_f64(),"work_payload_invariant":passed,"prior":source.hash,
        "prior_rate":latent,"next_rate":nr,"reference_cost_s":anchor,"prior_cost_s":c});
    write(&out.join("campaign.json"), &res)?;
    require(passed, "incomplete factorial; preserve partial arms")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn purpose_ledger_must_reconcile_each_origin() {
        let source = Source {
            dir: std::path::PathBuf::new(),
            m: json!({"calendar":{"labels":["\"work\"","\"school\"","\"service\"","{\"block_id\":\"d\"}"],
                "targets":[[0,0,0,1.,1.,false,[[3,1.]]],[1,0,0,1.,1.,false,[[3,1.]]],[2,0,0,1.,1.,false,[[3,1.]]]]}}),
            mm: Value::Null,
            day: Value::Null,
            hash: Value::Null,
            access: json!({"full":{"choice_by_purpose_od":[["a","d","\"work\"",1.,1.,4.],["a","d","\"school\"",1.,1.,5.],["a","d","\"service\"",1.,1.,6.]],
                "totals":{"requested":3.,"completed":3.},"rows":[{"block":"a","requested":2.,"completed":2.},{"block":"b","requested":1.,"completed":1.}]}}),
        };
        assert!(purpose_observations(&source).is_err());
        let mut good = source;
        good.access["full"]["rows"] = json!([{"block":"a","requested":3.,"completed":3.},{"block":"b","requested":0.,"no_observation":true}]);
        assert!(purpose_observations(&good).is_ok());
    }
    #[test]
    fn transform_inverts() {
        let v = [1., 3., 4., 6., 5., 7., 8., 19.];
        let c = mobius(v);
        assert_eq!(c, [1., 2., 3., 0., 4., 0., 0., 9.]);
        for m in 0..8 {
            assert_eq!(
                (0..8).filter(|i| i & m == *i).map(|i| c[i]).sum::<f64>(),
                v[m]
            );
        }
    }
    #[test]
    fn separate_sector_bits() {
        assert_eq!(choose(2, "work").unwrap(), 0);
        assert_eq!(choose(2, "school").unwrap(), 1);
        assert!(choose(8, "work").is_err());
    }
}

#[path="sector_path.rs"]
mod sector_path;
pub(super) fn path_run(a:&[String])->R<()> {sector_path::run(a)}
pub(super) fn land_run(a:&[String])->R<()> {sector_path::land_run(a)}
pub(super) fn lexland_run(a:&[String])->R<()> {sector_path::lexland_run(a)}
pub(super) fn pareto_run(a:&[String])->R<()> {sector_path::pareto_run(a)}
pub(super) fn exchange_run(a:&[String])->R<()> {sector_path::exchange_run(a)}

pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { sector_path::full_q04_frontier_run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { sector_path::full_q04_completion_run(a) }
