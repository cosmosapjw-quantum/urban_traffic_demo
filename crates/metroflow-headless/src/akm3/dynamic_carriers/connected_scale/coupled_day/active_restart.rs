//! E6 trusted local active-state checkpoint. No replay of saved prefix.
use super::*;
const SCHEMA: &str = "akm4-e6-active-fixed-v0";
const INNER_CAP: u64 = 64 * 1024 * 1024;
const OUTER_CAP: u64 = 32 * 1024 * 1024;
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    schema: String,
    source_sha256: String,
    registry_sha256: String,
    population: usize,
    day: usize,
    tick: u64,
    prior: Vec<Epoch>,
    extra: Vec<usize>,
    input_sha256: String,
    state_sha256: String,
    road_file_sha256: String,
    road_bytes: u64,
    executed: u64,
    skipped: u64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Outer {
    context_sha256: String,
    context: Context,
}
fn registered(n: usize, day: usize) -> Result<u64> {
    match (n, day) {
        (1000 | 100000, 0) => Ok(30600 * HZ),
        (100000, 1) => Ok(63000 * HZ),
        _ => Err("unregistered active cut".into()),
    }
}
fn bounded(path: &Path, cap: u64) -> Result<Vec<u8>> {
    let mut raw = vec![];
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(cap + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    need(raw.len() as u64 <= cap, "checkpoint byte cap")?;
    Ok(raw)
}
fn active_summary(p: &Plan, s: &State) -> Result<Value> {
    let mut by_edge = vec![];
    let mut spans = 0u64;
    let mut pending_spans = 0u64;
    let mut partial = 0u64;
    for (i, (q, w)) in s.queues.iter().zip(&s.pending).enumerate() {
        let a = q.iter().map(|x| x.hi - x.lo).sum::<u64>();
        let b = w.iter().map(|x| x.hi - x.lo).sum::<u64>();
        spans += q.len() as u64;
        pending_spans += w.len() as u64;
        partial += q
            .iter()
            .chain(w)
            .filter(|x| x.lo > 0 || x.hi < p.road.rank(x.owner))
            .count() as u64;
        by_edge.push(json!([
            i,
            a,
            b,
            s.ds[i].now.a,
            s.ds[i].now.b,
            s.ds[i].eligible()?,
            s.ds[i].vacancy()?
        ]));
    }
    let active = s
        .runs
        .iter()
        .filter(|r| r.status == RunStatus::Active)
        .count();
    let index = manifest_index::ManifestIndex::new(&p.road, s)?;
    need(
        active > 0 && spans + pending_spans > 0,
        "checkpoint is not active",
    )?;
    Ok(
        json!({"tick":s.tick,"absolute_tick":p.road.absolute_start+s.tick,"state_sha256":sha(s)?,"input_sha256":sha(&p.road)?,
 "active_runs":active,"queue_spans":spans,"pending_spans":pending_spans,"partial_spans":partial,"by_edge":by_edge,
 "onboard_people":s.people.iter().filter(|x|matches!(x.phase,Phase::On{..})).count(),
 "egress_people":s.people.iter().filter(|x|matches!(x.phase,Phase::Egress{..})).count(),
 "due_buckets":index.due.len(),"due_people":index.due.values().map(|v|v.len()).sum::<usize>(),
 "completed_legs":s.people.iter().map(|x|x.completed.len()).sum::<usize>(),
 "inflight_cargo":s.cargo.iter().filter(|x|matches!(x,CargoState::On{..})).count(),
 "events":s.events.len(),"departure_cursor":s.cursor}),
    )
}
fn verify_prior(base: &Plan, c: &Context) -> Result<()> {
    need(c.prior.len() == c.day, "prior length")?;
    let mut extra = vec![];
    for (day, e) in c.prior.iter().enumerate() {
        let p = day_input(base, &extra, true, day)?;
        need(
            e.day == day
                && e.absolute_start_tick == day as u64 * DAY
                && e.observation_tick == day as u64 * DAY + NOON
                && e.update_tick == (day as u64 + 1) * DAY,
            "prior epoch clock",
        )?;
        need(
            e.extra_before == extra
                && e.rows.len() == base.residents.len()
                && e.input_sha256 == sha(&p.road)?
                && e.topology_sha256 == p.topology_sha256,
            "prior source",
        )?;
        for (row, r) in e.rows.iter().zip(&p.residents) {
            let release = r
                .depart
                .zip(r.return_requested)
                .map(|(a, b)| [a + START, b + START]);
            need(
                row.0 == r.id
                    && row.1 == r.home
                    && row.2 == r.mode
                    && row.3 == r.destination
                    && row.4 == release,
                "prior owner source",
            )?;
        }
        let m = metrics(&e.rows)?;
        let dig = sha(&e
            .rows
            .iter()
            .map(|r| (&r.0, &r.1, &r.2, &r.3, &r.4))
            .collect::<Vec<_>>())?;
        need(
            m == e.metrics && m.completed == m.requested && dig == e.source_od_sha256,
            "prior owner metrics",
        )?;
        need(
            e.boundary.quiescent
                && e.boundary.all_people_returned
                && e.boundary.all_vehicles_returned
                && e.boundary.all_carriers_done
                && e.boundary.all_cargo_delivered
                && e.boundary.road_empty_mature,
            "prior boundary",
        )?;
        need(
            e.road_completed_runs == e.physical_runs as u64
                && e.physical_runs == p.road.trips.len()
                && e.physical_vehicles == p.road.vehicle_ids.len()
                && e.road_cancelled_runs == 0
                && e.road_active_runs == 0
                && e.cargo_requested_g == 1000000
                && e.cargo_delivered_g == 1000000
                && e.road_totals.len() == p.road.edges.len()
                && e.road_totals.iter().all(|v| v[0] == v[1]),
            "prior terminal ledger",
        )?;
        need(
            e.executed_steps.checked_add(e.skipped_steps) == Some(DAY / p.road.step),
            "prior step partition",
        )?;
        let new = activate(&base.residents, &extra, &m.access, true)?;
        need(new == e.activated_after, "prior activation")?;
        extra.extend(new);
        let mut cap = [0usize; 16];
        for &i in &extra {
            cap[destination(i, base.residents[i].home)] += 1;
        }
        need(cap == e.destination_spare_used, "prior opportunity stock")?;
    }
    need(extra == c.extra, "activation context")?;
    Ok(())
}
fn save_active(raw: &[u8], n: usize, day: usize, dir: &Path) -> Result<Value> {
    let cut = registered(n, day)?;
    let base = build_base(raw, n)?;
    let mut prior = vec![];
    let mut extra = vec![];
    for k in 0..day {
        let e = epoch(&base, &extra, true, true, k)?;
        need(e.boundary.quiescent, "prior day did not drain")?;
        extra.extend(&e.activated_after);
        prior.push(e);
    }
    let p = day_input(&base, &extra, true, day)?;
    let (s, executed, skipped, _, _) = road_segment(&p.road, true, State::new(&p.road)?, cut)?;
    let mut out = active_summary(&p, &s)?;
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    let t = Instant::now();
    let road_bytes = save(&s, &p.road, &dir.join("road.json"))?;
    let data = bounded(&dir.join("road.json"), INNER_CAP)?;
    need(data.len() as u64 == road_bytes, "inner size")?;
    let c = Context {
        schema: SCHEMA.into(),
        source_sha256: hash_bytes(raw),
        registry_sha256: sha(&base.residents)?,
        population: n,
        day,
        tick: cut,
        prior,
        extra,
        input_sha256: sha(&p.road)?,
        state_sha256: sha(&s)?,
        road_file_sha256: hash_bytes(&data),
        road_bytes,
        executed,
        skipped,
    };
    let envelope = Outer {
        context_sha256: sha(&c)?,
        context: c,
    };
    let bytes = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
    need(bytes.len() as u64 <= OUTER_CAP, "outer checkpoint cap")?;
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join("context.json"))
        .map_err(|e| e.to_string())?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(|e| e.to_string())?;
    File::open(
        dir.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .and_then(|f| f.sync_all())
    .map_err(|e| e.to_string())?;
    out["day"] = json!(day);
    out["population"] = json!(n);
    out["road_bytes"] = json!(road_bytes);
    out["outer_bytes"] = json!(bytes.len());
    out["encode_io_s"] = json!(t.elapsed().as_secs_f64());
    out["road_file_sha256"] = json!(envelope.context.road_file_sha256);
    out["context_sha256"] = json!(envelope.context_sha256);
    out["prior_days"] = json!(day);
    out["extra_count"] = json!(envelope.context.extra.len());
    out["prefix_steps"] = json!(executed + skipped);
    Ok(out)
}
fn resume_active(raw: &[u8], dir: &Path) -> Result<Value> {
    let t = Instant::now();
    let bytes = bounded(&dir.join("context.json"), OUTER_CAP)?;
    let env: Outer = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let c = env.context;
    need(
        c.schema == SCHEMA && env.context_sha256 == sha(&c)? && c.source_sha256 == hash_bytes(raw),
        "outer checkpoint identity/digest",
    )?;
    need(
        c.tick == registered(c.population, c.day)?,
        "registered cut mismatch",
    )?;
    let base = build_base(raw, c.population)?;
    need(
        c.registry_sha256 == sha(&base.residents)?,
        "registry identity",
    )?;
    verify_prior(&base, &c)?;
    let p = day_input(&base, &c.extra, true, c.day)?;
    need(
        c.input_sha256 == sha(&p.road)?
            && c.executed.checked_add(c.skipped) == Some(c.tick / p.road.step),
        "active input/step identity",
    )?;
    let road_path = dir.join("road.json");
    let data = bounded(&road_path, INNER_CAP)?;
    need(
        data.len() as u64 == c.road_bytes && hash_bytes(&data) == c.road_file_sha256,
        "road file digest",
    )?;
    drop(data);
    let s = load(&p.road, &road_path)?;
    need(
        s.tick == c.tick && sha(&s)? == c.state_sha256,
        "loaded state identity",
    )?;
    let mut receipt = active_summary(&p, &s)?;
    receipt["decode_validate_s"] = json!(t.elapsed().as_secs_f64());
    let (s, exec, skip, work, times) = road_segment(&p.road, true, s, DAY)?;
    need(
        exec + skip == (DAY - c.tick) / p.road.step,
        "resume suffix steps",
    )?;
    let (e, _) = finish_epoch(
        &base,
        &c.extra,
        true,
        c.day,
        &p,
        s,
        c.executed + exec,
        c.skipped + skip,
        work,
        times,
        0.,
        false,
    )?;
    let mut extra = c.extra;
    extra.extend(&e.activated_after);
    let proceed = e.boundary.quiescent;
    let mut epochs = c.prior;
    epochs.push(e);
    if proceed {
        for day in c.day + 1..3 {
            let e = epoch(&base, &extra, true, true, day)?;
            let good = e.boundary.quiescent;
            extra.extend(&e.activated_after);
            epochs.push(e);
            if !good {
                break;
            }
        }
    }
    let done = epochs.len() == 3 && epochs.iter().all(|e| e.boundary.quiescent);
    let arm = Arm {
        schema: E3.into(),
        population: c.population,
        bypass: true,
        feedback: true,
        source_sha256: hash_bytes(raw),
        initial_registry_sha256: sha(&base.residents)?,
        status: if done {
            "COMPLETE_THREE_DAYS".into()
        } else {
            "BLOCKED_AT_DAY_BOUNDARY".into()
        },
        epochs,
        release_accepted: false,
    };
    receipt["day"] = json!(c.day);
    receipt["population"] = json!(c.population);
    receipt["suffix_executed"] = json!(exec);
    receipt["suffix_skipped"] = json!(skip);
    receipt["suffix_steps"] = json!(exec + skip);
    receipt["prefix_reintegrated_steps"] = json!(0);
    receipt["prior_days_reintegrated"] = json!(0);
    Ok(json!({"arm":arm,"resume":receipt}))
}
pub fn command(a: &[String]) -> Result<Value> {
    match a {
        [mode, path, n, day, dir] if mode == "checkpoint" => save_active(
            &fs::read(path).map_err(|e| e.to_string())?,
            n.parse().map_err(|_| "population")?,
            day.parse().map_err(|_| "day")?,
            Path::new(dir),
        ),
        [mode, path, dir] if mode == "resume" => {
            resume_active(&fs::read(path).map_err(|e| e.to_string())?, Path::new(dir))
        }
        _ => Err("usage checkpoint MANIFEST N DAY DIRECTORY | resume MANIFEST DIRECTORY".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_active_state_checkpoint_is_written() -> Result<()> {
        let m=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json");
        let raw = fs::read(m).map_err(|e| e.to_string())?;
        let p = std::env::temp_dir().join(format!("metroflow-e6-test-{}", std::process::id()));
        let v = save_active(&raw, 1000, 0, &p)?;
        assert!(v["active_runs"].as_u64().unwrap() > 0);
        assert!(p.join("road.json").is_file() && p.join("context.json").is_file());
        let restored = resume_active(&raw, &p)?;
        assert_eq!(
            restored["arm"],
            serde_json::to_value(run(&raw, 1000, true, true, None)?).unwrap()
        );
        fs::remove_file(p.join("road.json")).unwrap();
        fs::remove_file(p.join("context.json")).unwrap();
        fs::remove_dir(p).unwrap();
        Ok(())
    }
    #[test]
    fn registered_cut_rejects_unsupported() {
        assert!(registered(10000, 0).is_err());
        assert!(registered(1000, 1).is_err());
        assert_eq!(registered(100000, 1).unwrap(), 63000 * HZ);
    }
}
