//! Existing AKM4 E3: bounded daily activity activation on the K09/K07 reference.
//! Fixed master population, two strictly lagged updates, no new research DAG.
use super::*;
const E3: &str = "akm4-e3-k09-daily-activity-v0";
const DAY: u64 = 86400 * HZ;
const NOON: u64 = 43200 * HZ;
const FAST: u64 = 120 * HZ;
fn need(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn eligible(g: u64, d: u64) -> bool {
    d > 0 && g <= d && g >= d.div_ceil(2)
}
fn quota(n: usize) -> usize {
    n.div_ceil(1600)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Row(
    usize,
    usize,
    Mode,
    Option<usize>,
    Option<[u64; 2]>,
    Vec<u64>,
);
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Metrics {
    requested: u64,
    completed: u64,
    censored: u64,
    truncated_ticks: u64,
    completed_chains: u64,
    cross_side_requested: u64,
    cross_side_completed: u64,
    by_mode: BTreeMap<Mode, [u64; 3]>,
    access: [[u64; 2]; 16],
}
fn metrics(rows: &[Row]) -> Result<Metrics> {
    let mut m = Metrics {
        requested: 0,
        completed: 0,
        censored: 0,
        truncated_ticks: 0,
        completed_chains: 0,
        cross_side_requested: 0,
        cross_side_completed: 0,
        by_mode: BTreeMap::new(),
        access: [[0; 2]; 16],
    };
    for (i, r) in rows.iter().enumerate() {
        need(r.0 == i && r.1 < 16, "resident identity")?;
        let mode = m.by_mode.entry(r.2).or_default();
        mode[0] += 1;
        if r.2 == Mode::Stationary {
            need(
                r.3.is_none() && r.4.is_none() && r.5.is_empty(),
                "stationary source",
            )?;
            continue;
        }
        let dest = r.3.ok_or("destination")?;
        let t = r.4.ok_or("release")?;
        need(
            dest < 16 && dest != r.1 && t[0] < t[1] && t[1] < DAY && r.5.len() <= 2,
            "owner itinerary",
        )?;
        m.requested += 2;
        mode[1] += 2;
        let k = r.5.len() as u64;
        m.completed += k;
        mode[2] += k;
        m.completed_chains += u64::from(k == 2);
        if side(dest) != side(r.1) {
            m.cross_side_requested += 2;
            m.cross_side_completed += k;
        }
        m.access[r.1][1] += 1;
        if let Some(&a) = r.5.first() {
            need(a >= t[0] && a <= DAY, "outward arrival")?;
            if a <= NOON && a - t[0] <= FAST {
                m.access[r.1][0] += 1;
            }
        }
        if k == 2 {
            need(
                r.5[1] >= r.5[0] + DWELL && r.5[1] >= t[1] && r.5[1] <= DAY,
                "return causality",
            )?;
        }
        for (j, &release) in t.iter().enumerate() {
            m.truncated_ticks += r.5.get(j).copied().unwrap_or(DAY) - release;
        }
    }
    m.censored = m.requested - m.completed;
    Ok(m)
}
fn activate(
    base: &[Resident],
    extra: &[usize],
    access: &[[u64; 2]; 16],
    on: bool,
) -> Result<Vec<usize>> {
    let n = base.len();
    let r = quota(n);
    let mut stock = [0usize; 16];
    let mut used = [0usize; 16];
    let mut already = BTreeSet::new();
    for &i in extra {
        let p = base.get(i).ok_or("activation ID")?;
        need(
            p.id == i && p.mode == Mode::Stationary && already.insert(i),
            "activation stock",
        )?;
        stock[destination(i, p.home)] += 1;
    }
    need(stock.iter().all(|&v| v <= 2 * r), "destination capacity")?;
    if !on {
        return Ok(vec![]);
    }
    let mut new = vec![];
    for p in base {
        if p.mode != Mode::Stationary
            || already.contains(&p.id)
            || used[p.home] >= r
            || !eligible(access[p.home][0], access[p.home][1])
        {
            continue;
        }
        let d = destination(p.id, p.home);
        if stock[d] >= 2 * r {
            continue;
        }
        used[p.home] += 1;
        stock[d] += 1;
        new.push(p.id);
    }
    Ok(new)
}
fn day_input(base: &Plan, extra: &[usize], bypass: bool, day: usize) -> Result<Plan> {
    day_input_calendar(base, extra, bypass, day, false)
}
fn day_input_calendar(
    base: &Plan,
    extra: &[usize],
    bypass: bool,
    day: usize,
    weekend: bool,
) -> Result<Plan> {
    need(day <= 2, "registered epoch")?;
    let mut p = base.clone();
    let mut seen = BTreeSet::new();
    for &i in extra {
        let owner = p.residents.get_mut(i).ok_or("owner absent")?;
        need(
            owner.id == i && owner.mode == Mode::Stationary && seen.insert(i),
            "activation duplicate",
        )?;
        let h = owner.home;
        let d = destination(i, h);
        let (a, b) = person_times_for(i, Purpose::Service, weekend)?;
        owner.destination = Some(d);
        owner.mode = Mode::Car;
        owner.purpose = Purpose::Service;
        let j = push_pair(
            &mut p.road,
            format!("activated-car-{i:06}"),
            Class::Car,
            h,
            d,
            a,
            b,
            Q,
            0,
        );
        add_person(&mut p.road, owner, j, a, b, Class::Car);
    }
    if bypass {
        p.road.edges.push(Edge {
            id: "bypass-01".into(),
            from: 16,
            to: 17,
            length_m: 400,
            original_length_bits: None,
        });
        p.road.edges.push(Edge {
            id: "bypass-10".into(),
            from: 17,
            to: 16,
            length_m: 400,
            original_length_bits: None,
        });
        for r in &mut p.road.trips {
            if (r.vehicle / 16 + r.vehicle) % 2 == 0 {
                for e in &mut r.path {
                    if *e == 32 || *e == 33 {
                        *e += 2;
                    }
                }
            }
        }
    }
    p.road.name = format!(
        "{E3}:n{}:b{}:day{day}",
        base.residents.len(),
        u8::from(bypass)
    );
    let offset = day as u64 * DAY;
    p.road.absolute_start = offset;
    p.road.horizon = DAY;
    for r in &mut p.road.trips {
        r.depart += START;
    }
    for q in &mut p.road.people {
        for l in &mut q.legs {
            l.release += offset;
        }
    }
    for c in &mut p.road.cargo {
        c.ready += offset;
    }
    for c in &mut p.road.incidents {
        c.from += START;
        c.until += START;
    }
    p.topology_sha256 = sha(&(&p.road.stops, &p.road.edges))?;
    p.road.check()?;
    need(
        p.residents.len() == base.residents.len()
            && p.residents
                .iter()
                .zip(&base.residents)
                .all(|(a, b)| a.id == b.id && a.home == b.home),
        "master registry",
    )?;
    Ok(p)
}
fn idle_target(x: &Input, s: &State, cal: &[usize], sc: &Scratch) -> Option<u64> {
    if s.queues.iter().any(|q| !q.is_empty())
        || s.pending.iter().any(|q| !q.is_empty())
        || s.runs.iter().any(|r| r.status == RunStatus::Active)
    {
        return None;
    }
    let mut next = x.horizon;
    if let Some(&r) = cal.get(s.cursor) {
        next = next.min(x.trips[r].depart);
    }
    if let Some((&due, _)) = sc.manifest.as_ref()?.due.first_key_value() {
        next = next.min(due);
    }
    if next > s.tick && next % x.step == 0 && (next - s.tick) / x.step >= 8 {
        Some(next)
    } else {
        None
    }
}
fn run_road(x: &Input, jump: bool) -> Result<(State, u64, u64, Work, [f64; 3])> {
    let t0 = Instant::now();
    let s = State::new(x)?;
    let setup = t0.elapsed().as_secs_f64();
    let (s, e, k, w, mut times) = road_segment(x, jump, s, x.horizon)?;
    times[0] += setup;
    Ok((s, e, k, w, times))
}
fn road_segment(
    x: &Input,
    jump: bool,
    mut s: State,
    end: u64,
) -> Result<(State, u64, u64, Work, [f64; 3])> {
    let t0 = Instant::now();
    let start = s.tick;
    need(
        start <= end && end <= x.horizon && end % x.step == 0,
        "segment clock",
    )?;
    let cal = order(x);
    let mut sc = Scratch::new(x.edges.len());
    sc.manifest = Some(manifest_index::ManifestIndex::new(x, &s)?);
    sc.fused_budgets = true;
    let mut work = Work::default();
    let mut executed = 0;
    let mut skipped = 0;
    let setup = t0.elapsed().as_secs_f64();
    let t1 = std::time::Instant::now();
    while s.tick < end {
        if let Some(next) = if jump {
            idle_target(x, &s, &cal, &sc)
        } else {
            None
        } {
            let next = next.min(end);
            let n = (next - s.tick) / x.step;
            for d in &mut s.ds {
                d.advance_empty(n as usize)?;
            }
            s.tick = next;
            work.steps += n;
            skipped += n;
        } else {
            s.step(x, &cal, CalendarMode::Indexed, &mut sc, &mut work)?;
            executed += 1;
        }
    }
    let advance = t1.elapsed().as_secs_f64();
    let t2 = std::time::Instant::now();
    if end == x.horizon {
        s.settle_indexed(x, sc.manifest.as_mut().unwrap())?;
    }
    s.validate(x)?;
    need(
        executed + skipped == work.steps && work.steps == (end - start) / x.step,
        "daily work partition",
    )?;
    Ok((
        s,
        executed,
        skipped,
        work,
        [setup, advance, t2.elapsed().as_secs_f64()],
    ))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Boundary {
    all_people_returned: bool,
    all_vehicles_returned: bool,
    all_carriers_done: bool,
    all_cargo_delivered: bool,
    road_empty_mature: bool,
    quiescent: bool,
}
fn boundary(x: &Input, s: &State, people_returned: bool) -> Result<Boundary> {
    let mut home = vec![None; x.vehicle_ids.len()];
    for r in order(x) {
        let t = &x.trips[r];
        if home[t.vehicle].is_none() {
            home[t.vehicle] = Some(t.from);
        }
    }
    let v = s
        .vehicles
        .iter()
        .zip(home)
        .all(|(v, h)| v.at == h && v.active.is_none() && v.ready <= x.horizon);
    let all = s.runs.iter().all(|r| r.status == RunStatus::Done);
    let cargo = s
        .cargo
        .iter()
        .all(|c| matches!(c, CargoState::Delivered { .. }));
    let empty = s.queues.iter().all(|q| q.is_empty())
        && s.pending.iter().all(|q| q.is_empty())
        && s.ds.iter().all(|d| {
            d.occupied() == 0 && d.eligible().ok() == Some(0) && d.vacancy().ok() == Some(d.k)
        });
    Ok(Boundary {
        all_people_returned: people_returned,
        all_vehicles_returned: v,
        all_carriers_done: all,
        all_cargo_delivered: cargo,
        road_empty_mature: empty,
        quiescent: people_returned && v && all && cargo && empty,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Epoch {
    day: usize,
    absolute_start_tick: u64,
    observation_tick: u64,
    update_tick: u64,
    topology_sha256: String,
    input_sha256: String,
    physical_sha256: String,
    source_od_sha256: String,
    rows: Vec<Row>,
    metrics: Metrics,
    extra_before: Vec<usize>,
    activated_after: Vec<usize>,
    destination_spare_used: [usize; 16],
    boundary: Boundary,
    road_totals: Vec<[u64; 2]>,
    physical_runs: usize,
    physical_vehicles: usize,
    road_completed_runs: u64,
    road_cancelled_runs: u64,
    road_active_runs: u64,
    cargo_requested_g: u64,
    cargo_delivered_g: u64,
    executed_steps: u64,
    skipped_steps: u64,
}
// Shared owner-clock interpretation; E3 outputs remain unchanged.
fn owner_rows(p: &Plan, people: &[PersonState]) -> Result<Vec<Row>> {
    // Walking uses the original authored independent ground route. Its times
    // are relative to 06:00 in the K09 helper, not to the daily road clock.
    let walks = walking(&p)?;
    let wmap: BTreeMap<_, _> = walks.iter().map(|w| (w.resident, w)).collect();
    let mut rows = Vec::with_capacity(p.residents.len());
    for z in &p.residents {
        if z.mode == Mode::Stationary {
            rows.push(Row(z.id, z.home, z.mode, None, None, vec![]));
            continue;
        }
        let release = [
            z.depart.ok_or("out release")? + START,
            z.return_requested.ok_or("home release")? + START,
        ];
        let done = if z.mode == Mode::Walk {
            let w = wmap.get(&z.id).ok_or("walk identity")?;
            [w.outward_arrive + START, w.home_arrive + START]
                .into_iter()
                .take_while(|&t| t <= DAY)
                .collect()
        } else {
            let i = z.road_person.ok_or("road owner missing")?;
            need(
                p.road.people[i].id == format!("r{:06}", z.id) && p.road.people[i].q == Q,
                "road owner binding",
            )?;
            need(
                p.road.people[i]
                    .legs
                    .iter()
                    .zip(release)
                    .all(|(l, r)| l.release == p.road.absolute_start + r),
                "absolute release",
            )?;
            people
                .get(i)
                .ok_or("physical person missing")?
                .completed
                .clone()
        };
        rows.push(Row(
            z.id,
            z.home,
            z.mode,
            z.destination,
            Some(release),
            done,
        ));
    }
    Ok(rows)
}
/// The existing E3 1k bypass-present day0 context, without changing its source.
pub fn e4_context(raw: &[u8]) -> Result<Plan> {
    day_input(&build_base(raw, 1000)?, &[], true, 0)
}
pub fn e4_observables(p: &Plan, physical: &Physical) -> Result<Value> {
    need(physical.tick == p.road.horizon, "physical horizon")?;
    let rows = owner_rows(p, &physical.people)?;
    let m = metrics(&rows)?;
    let digest = sha(&rows
        .iter()
        .map(|r| (&r.0, &r.1, &r.2, &r.3, &r.4))
        .collect::<Vec<_>>())?;
    Ok(json!({"rows":rows,"metrics":m,"source_od_sha256":digest}))
}
fn epoch(base: &Plan, extra: &[usize], bypass: bool, feedback: bool, day: usize) -> Result<Epoch> {
    Ok(epoch_measured(base, extra, bypass, feedback, day, true, false)?.0)
}
fn epoch_measured(
    base: &Plan,
    extra: &[usize],
    bypass: bool,
    feedback: bool,
    day: usize,
    jump: bool,
    detail: bool,
) -> Result<(Epoch, Value)> {
    let t0 = std::time::Instant::now();
    let p = day_input(base, extra, bypass, day)?;
    let input_s = t0.elapsed().as_secs_f64();
    let (s, executed, skipped, work, road_times) = run_road(&p.road, jump)?;
    finish_epoch(
        base, extra, feedback, day, &p, s, executed, skipped, work, road_times, input_s, detail,
    )
}
fn finish_epoch(
    base: &Plan,
    extra: &[usize],
    feedback: bool,
    day: usize,
    p: &Plan,
    s: State,
    executed: u64,
    skipped: u64,
    work: Work,
    road_times: [f64; 3],
    input_s: f64,
    detail: bool,
) -> Result<(Epoch, Value)> {
    need(s.tick == p.road.horizon, "epoch incomplete")?;
    let t1 = std::time::Instant::now();
    let rows = owner_rows(&p, &s.people)?;
    let m = metrics(&rows)?;
    let bd = boundary(&p.road, &s, m.completed == m.requested)?;
    let owner_s = t1.elapsed().as_secs_f64();
    let t2 = std::time::Instant::now();
    let new = if bd.quiescent && day < 2 {
        activate(&base.residents, extra, &m.access, feedback)?
    } else {
        vec![]
    };
    let mut cap = [0usize; 16];
    for &i in extra.iter().chain(&new) {
        cap[destination(i, base.residents[i].home)] += 1;
    }
    let growth_s = t2.elapsed().as_secs_f64();
    let t3 = std::time::Instant::now();
    let digest = sha(&rows
        .iter()
        .map(|r| (&r.0, &r.1, &r.2, &r.3, &r.4))
        .collect::<Vec<_>>())?;
    let ph = physical(&p.road, &s)?;
    let ledger_s = t3.elapsed().as_secs_f64();
    let detail_json = if detail {
        let t4 = std::time::Instant::now();
        // Preserve raw source/terminal association without duplicating all State history.
        let runs = p
            .road
            .trips
            .iter()
            .zip(&s.runs)
            .map(|(r, v)| {
                json!([
                    r.class,
                    r.vehicle,
                    r.from,
                    r.to,
                    r.path,
                    r.depart,
                    r.seats_q,
                    r.cargo_g,
                    v.status,
                    v.delivered,
                    v.actual_depart,
                    v.actual_arrival,
                    v.boarded,
                    v.loaded
                ])
            })
            .collect::<Vec<_>>();
        let owners = p
            .road
            .people
            .iter()
            .map(|q| json!([q.id, q.class, q.q, q.legs]))
            .collect::<Vec<_>>();
        let freight = p
            .road
            .cargo
            .iter()
            .zip(&s.cargo)
            .map(|(q, v)| json!([q.id, q.grams, q.run, q.ready, v]))
            .collect::<Vec<_>>();
        let source = json!({"stops":p.road.stops,"edges":p.road.edges,"incidents":p.road.incidents,
            "run_rows":runs,"road_owners":owners,"freight":freight,"vehicles":s.vehicles,
            "car_ledger":ph.car,"bus_ledger":ph.bus,"road_cumulative":ph.road_totals,
            "event_count":s.events.len(),"pending":ph.pending,"queues":ph.queues});
        let evidence_s = t4.elapsed().as_secs_f64();
        json!({"source":source,"work":work,"phase_s":{"input_service_route_build":input_s,
            "road_setup":road_times[0],"road_advance":road_times[1],"road_settle_validate":road_times[2],
            "owner_walk_access_boundary":owner_s,"growth":growth_s,"physical_ledger_digest":ledger_s,
            "receipt_assembly":evidence_s}})
    } else {
        Value::Null
    };
    Ok((
        Epoch {
            day,
            absolute_start_tick: p.road.absolute_start,
            observation_tick: p.road.absolute_start + NOON,
            update_tick: p.road.absolute_start + DAY,
            topology_sha256: p.topology_sha256.clone(),
            input_sha256: ph.input_sha.clone(),
            physical_sha256: ph.state_sha.clone(),
            source_od_sha256: digest,
            rows,
            metrics: m,
            extra_before: extra.to_vec(),
            activated_after: new,
            destination_spare_used: cap,
            boundary: bd,
            road_totals: ph.road_totals,
            physical_runs: p.road.trips.len(),
            physical_vehicles: p.road.vehicle_ids.len(),
            road_completed_runs: ph.completed_runs,
            road_cancelled_runs: ph.cancelled_runs,
            road_active_runs: ph.active_runs,
            cargo_requested_g: ph.requested_cargo_g,
            cargo_delivered_g: ph.delivered_cargo_g,
            executed_steps: executed,
            skipped_steps: skipped,
        },
        detail_json,
    ))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Arm {
    schema: String,
    population: usize,
    bypass: bool,
    feedback: bool,
    source_sha256: String,
    initial_registry_sha256: String,
    status: String,
    epochs: Vec<Epoch>,
    release_accepted: bool,
}
fn build_base(raw: &[u8], n: usize) -> Result<Plan> {
    need(
        matches!(n, 1000 | 10000 | 30000 | 100000),
        "registered population",
    )?;
    build(
        Config {
            population: n,
            step: 4,
            stress: true,
        },
        raw,
    )
}
fn run(raw: &[u8], n: usize, bypass: bool, feedback: bool, first: Option<Epoch>) -> Result<Arm> {
    let base = build_base(raw, n)?;
    let mut epochs = vec![];
    let mut extra = vec![];
    if let Some(e) = first {
        need(e.day == 0 && e.boundary.quiescent, "invalid prefix")?;
        extra.extend(&e.activated_after);
        epochs.push(e);
    }
    for day in epochs.len()..3 {
        let e = epoch(&base, &extra, bypass, feedback, day)?;
        let proceed = e.boundary.quiescent;
        extra.extend(&e.activated_after);
        epochs.push(e);
        if !proceed {
            break;
        }
    }
    let done = epochs.len() == 3 && epochs.iter().all(|e| e.boundary.quiescent);
    Ok(Arm {
        schema: E3.into(),
        population: n,
        bypass,
        feedback,
        source_sha256: hash_bytes(raw),
        initial_registry_sha256: sha(&base.residents)?,
        status: if done {
            "COMPLETE_THREE_DAYS".into()
        } else {
            "BLOCKED_AT_DAY_BOUNDARY".into()
        },
        epochs,
        release_accepted: false,
    })
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: String,
    source_sha256: String,
    epoch_sha256: String,
    prefix: Epoch,
}
fn save_prefix(raw: &[u8], path: &Path) -> Result<Arm> {
    let base = build_base(raw, 1000)?;
    let e = epoch(&base, &[], true, true, 0)?;
    need(
        e.boundary.quiescent,
        "cannot checkpoint nonquiescent boundary",
    )?;
    let cp = Checkpoint {
        schema: E3.into(),
        source_sha256: hash_bytes(raw),
        epoch_sha256: sha(&e)?,
        prefix: e.clone(),
    };
    let bytes = serde_json::to_vec(&cp).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    run(raw, 1000, true, true, Some(e))
}
fn resume_prefix(raw: &[u8], path: &Path) -> Result<Arm> {
    need(
        fs::metadata(path).map_err(|e| e.to_string())?.len() <= 4 * 1024 * 1024,
        "checkpoint size",
    )?;
    let cp: Checkpoint = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    need(
        cp.schema == E3
            && cp.source_sha256 == hash_bytes(raw)
            && cp.epoch_sha256 == sha(&cp.prefix)?,
        "boundary checkpoint identity",
    )?;
    let base = build_base(raw, 1000)?;
    let e = epoch(&base, &[], true, true, 0)?;
    need(
        e == cp.prefix && e.boundary.quiescent,
        "boundary prefix replay mismatch",
    )?;
    run(raw, 1000, true, true, Some(cp.prefix))
}
fn flag(s: &str) -> Result<bool> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("flag 0/1".into()),
    }
}
pub fn command(a: &[String]) -> Result<Value> {
    let read = |p: &str| fs::read(p).map_err(|e| e.to_string());
    let arm = match a {
        [m, p, n, b, g] if m == "run" => run(
            &read(p)?,
            n.parse().map_err(|_| "population")?,
            flag(b)?,
            flag(g)?,
            None,
        )?,
        [m, p, c] if m == "checkpoint" => save_prefix(&read(p)?, Path::new(c))?,
        [m, p, c] if m == "resume" => resume_prefix(&read(p)?, Path::new(c))?,
        _ => {
            return Err(
                "usage run MANIFEST N B G | checkpoint MANIFEST PATH | resume MANIFEST PATH".into(),
            )
        }
    };
    serde_json::to_value(arm).map_err(|e| e.to_string())
}
/// E5 existing scale experiment. Same physical model; the only execution toggle
/// is the zero-event jump. Timings and work counters are not semantic identity.
pub fn scale_command(a: &[String]) -> Result<Value> {
    let [mode, path, n, policy] = a else {
        return Err("usage run MANIFEST N jump|full".into());
    };
    need(mode == "run", "scale command")?;
    let n = n.parse::<usize>().map_err(|_| "population")?;
    let jump = match policy.as_str() {
        "jump" => true,
        "full" => false,
        _ => return Err("scale work policy".into()),
    };
    let raw = fs::read(path).map_err(|e| e.to_string())?;
    let t0 = std::time::Instant::now();
    let base = build_base(&raw, n)?;
    let base_build_s = t0.elapsed().as_secs_f64();
    let mut epochs = vec![];
    let mut profiles = vec![];
    let mut extra = vec![];
    let mut semantic = vec![];
    for day in 0..3 {
        let (e, p) = epoch_measured(&base, &extra, true, true, day, jump, true)?;
        let mut norm = e.clone();
        norm.executed_steps = 0;
        norm.skipped_steps = 0;
        semantic.push(sha(&(&norm, &p["source"]))?);
        extra.extend(&e.activated_after);
        let proceed = e.boundary.quiescent;
        epochs.push(e);
        profiles.push(p);
        if !proceed {
            break;
        }
    }
    let done = epochs.len() == 3 && epochs.iter().all(|e| e.boundary.quiescent);
    let arm = Arm {
        schema: E3.into(),
        population: n,
        bypass: true,
        feedback: true,
        source_sha256: hash_bytes(&raw),
        initial_registry_sha256: sha(&base.residents)?,
        status: if done {
            "COMPLETE_THREE_DAYS".into()
        } else {
            "BLOCKED_AT_DAY_BOUNDARY".into()
        },
        epochs,
        release_accepted: false,
    };
    Ok(
        json!({"schema":"akm4-e5-connected-scale-v0","policy":policy,"arm":arm,
        "base_build_s":base_build_s,"semantic_epoch_sha256":semantic,"profiles":profiles}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn e5_registered_intermediate_populations() -> Result<()> {
        let manifest=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json");
        let raw = fs::read(manifest).map_err(|e| e.to_string())?;
        for n in [10000, 30000] {
            let p = build_base(&raw, n)?;
            assert_eq!(p.residents.len(), n);
            assert_eq!(p.road.edges.len(), 34);
        }
        assert!(build_base(&raw, 2000).is_err());
        Ok(())
    }
    #[test]
    fn no_source_is_not_accessible_and_half_qualifies() {
        assert!(!eligible(0, 0));
        assert!(!eligible(1, 3));
        assert!(eligible(2, 4));
        assert!(eligible(3, 5));
        assert!(!eligible(5, 4));
    }
    #[test]
    fn activation_preserves_master_and_capacity() {
        let base = (0..1000)
            .map(|id| Resident {
                id,
                home: id % 16,
                destination: None,
                mode: Mode::Stationary,
                purpose: Purpose::Stationary,
                road_person: None,
                depart: None,
                return_requested: None,
            })
            .collect::<Vec<_>>();
        let a = [[1, 2]; 16];
        let x = activate(&base, &[], &a, true).unwrap();
        assert!(!x.is_empty());
        assert!(x.len() <= 16);
        let y = activate(&base, &x, &a, true).unwrap();
        assert!(y.iter().all(|id| !x.contains(id)));
        assert!(activate(&base, &x, &a, false).unwrap().is_empty());
        let mut c = [0; 16];
        for &i in x.iter().chain(&y) {
            c[destination(i, base[i].home)] += 1;
        }
        assert!(c.iter().all(|&v| v <= 2));
    }
    #[test]
    fn future_outcomes_do_not_enter_noon_access() -> Result<()> {
        let a = Row(
            0,
            0,
            Mode::Car,
            Some(9),
            Some([NOON - 10, NOON + DWELL + HZ]),
            vec![NOON + 1, NOON + DWELL + 2 * HZ],
        );
        let mut b = a.clone();
        b.5[0] = NOON + 2;
        assert_eq!(metrics(&[a])?.access, metrics(&[b])?.access);
        Ok(())
    }
}

pub mod active_restart;

pub mod heldout;
