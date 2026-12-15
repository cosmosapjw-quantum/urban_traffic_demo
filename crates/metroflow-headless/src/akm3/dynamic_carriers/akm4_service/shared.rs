//! AKM4 cycle06: bounded shared-stop service on the same immutable seed paths.
//! Actual K07 segment carriers and person manifests, not a synthetic arrival model.
use super::*;
use std::cmp::Ordering;
const ID6: &str = "akm4-shared-stop-paired-v0";
const RUN_CAP: usize = 24;
type W = (usize, usize, u64, u64, u64, u64);
fn fit(load: &[u64], i: usize, j: usize, q: u64, cap: u64) -> bool {
    i < j && j <= load.len() && q > 0 && load[i..j].iter().all(|&x| x <= cap && q <= cap - x)
}
// Bounded original-source seconds converted to i128 to avoid unsigned subtraction.
fn times(m: usize, ws: &[W], dwell: u64) -> Option<(u64, u64)> {
    if !matches!(m, 1 | 2) || ws.is_empty() || dwell == 0 {
        return None;
    }
    let mm = m as i128;
    let r = (R as i128) / mm;
    let t = r + 5;
    let h = DAY as i128;
    let mut d = 0i128;
    for &(i, j, o, _, a, _) in ws {
        if !(i < j && j <= m) {
            return None;
        }
        d = d.max(o as i128 + a as i128 - i as i128 * t);
    }
    let mut e = d + mm * t;
    let mut l = h - (mm - 1) * t - r;
    for &(i, j, _, home, a, b) in ws {
        let i = i as i128;
        let j = j as i128;
        let b = b as i128;
        e = e.max((home as i128).max(d + (j - 1) * t + r + b + dwell as i128) + b - (mm - j) * t);
        l = l.min(h - (mm - i - 1) * t - r - a as i128);
    }
    if e > l {
        return None;
    }
    Some((u64::try_from(d).ok()?, u64::try_from(e).ok()?))
}
#[derive(Clone, Debug, Serialize)]
struct Rider {
    cohort: src::Cohort,
    i: usize,
    j: usize,
}
impl Rider {
    fn w(&self) -> W {
        let p = &self.cohort;
        (
            self.i,
            self.j,
            p.outward[1],
            p.home[1],
            p.origin_access_s,
            p.destination_access_s,
        )
    }
}
#[derive(Clone, Debug, Serialize)]
struct Route {
    seed: usize,
    stops: Vec<String>,
    out: Vec<Vec<String>>,
    back: Vec<Vec<String>>,
    costs_s: Vec<f64>,
}
impl Route {
    fn m(&self) -> usize {
        self.out.len()
    }
    fn stride(&self) -> u64 {
        R / self.m() as u64 + 5
    }
}
#[derive(Clone, Debug, Serialize)]
struct Line {
    route: Route,
    owners: Vec<Rider>,
    load_q: Vec<u64>,
    selected_q: u64,
    d: u64,
    e: u64,
}
#[derive(Clone, Debug, Serialize)]
struct Registry {
    rule: String,
    case: String,
    source_sha256: String,
    source_bus_q: u64,
    source_cohorts: usize,
    candidate_options: usize,
    split_options: usize,
    eligible_pool_owner_occurrences: u64,
    lines: Vec<Line>,
    selected_q: u64,
    added_runs: usize,
    added_vehicles: usize,
    split_lines: usize,
}
fn nodes_of(arcs: &BTreeMap<&str, (&str, &str)>, p: &[String]) -> Result<Vec<String>> {
    need(!p.is_empty(), "empty path")?;
    let a = arcs.get(p[0].as_str()).ok_or("unknown arc")?;
    let mut nodes = vec![a.0.to_owned(), a.1.to_owned()];
    for id in &p[1..] {
        let (a, b) = arcs.get(id.as_str()).ok_or("unknown arc")?;
        need(
            nodes.last().map(String::as_str) == Some(*a),
            "discontinuous path",
        )?;
        nodes.push((*b).to_owned());
    }
    Ok(nodes)
}
fn options(s: &src::Source, sel: &Selection, manifest: &Value) -> Result<Vec<Route>> {
    let service: BTreeSet<_> = s.service_nodes.values().collect();
    let arcs = arr(&manifest["static"]["route_arcs"])?
        .iter()
        .map(|v| Ok((vstr(&v[0])?, (vstr(&v[1])?, vstr(&v[2])?))))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let costs = arr(&manifest["static"]["route_costs"])?
        .iter()
        .map(|v| Ok((vstr(&v[0])?, v[1].as_f64().ok_or("arc cost number")?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut out = vec![];
    for (seed, p) in sel.pairs.iter().enumerate() {
        let a = nodes_of(&arcs, &p.outward)?;
        let b = nodes_of(&arcs, &p.home)?;
        need(
            a.first() == b.last() && a.last() == b.first(),
            "seed endpoints",
        )?;
        out.push(Route {
            seed,
            stops: vec![a[0].clone(), a.last().unwrap().clone()],
            out: vec![p.outward.clone()],
            back: vec![p.home.clone()],
            costs_s: p.nominal_cost_s.to_vec(),
        });
        let mut mids: Vec<_> = a[1..a.len() - 1]
            .iter()
            .filter(|n| {
                service.contains(n)
                    && a.iter().filter(|x| *x == *n).count() == 1
                    && b.iter().filter(|x| *x == *n).count() == 1
            })
            .cloned()
            .collect();
        mids.sort();
        mids.dedup();
        for mid in mids {
            let i = a.iter().position(|x| x == &mid).unwrap();
            let j = b.iter().position(|x| x == &mid).unwrap();
            if j == 0 || j + 1 == b.len() {
                continue;
            }
            let f = vec![p.outward[..i].to_vec(), p.outward[i..].to_vec()];
            let h = vec![p.home[..j].to_vec(), p.home[j..].to_vec()];
            let segment_costs = f
                .iter()
                .chain(&h)
                .map(|p| {
                    p.iter().try_fold(0., |c, x| {
                        Ok::<_, String>(c + costs.get(x.as_str()).ok_or("arc cost")?)
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            if segment_costs
                .iter()
                .any(|&c| !c.is_finite() || c > R as f64 / 2.)
            {
                continue;
            }
            out.push(Route {
                seed,
                stops: vec![a[0].clone(), mid, a.last().unwrap().clone()],
                out: f,
                back: h,
                costs_s: segment_costs,
            });
        }
    }
    Ok(out)
}
fn pack(route: &Route, pool: &[Rider], used: &BTreeSet<u64>, dwell: u64) -> Result<Option<Line>> {
    let m = route.m();
    let mut load = vec![0; m];
    let mut selected = vec![];
    let mut ws = vec![];
    let mut mass = 0;
    let mut de = None;
    for p in pool {
        if used.contains(&p.cohort.id) || !fit(&load, p.i, p.j, p.cohort.mass_q, SEATS) {
            continue;
        }
        ws.push(p.w());
        if let Some(t) = times(m, &ws, dwell) {
            for v in &mut load[p.i..p.j] {
                *v += p.cohort.mass_q;
            }
            add(&mut mass, p.cohort.mass_q)?;
            selected.push(p.clone());
            de = Some(t);
        } else {
            ws.pop();
        }
    }
    Ok(de.map(|(d, e)| Line {
        route: route.clone(),
        owners: selected,
        load_q: load,
        selected_q: mass,
        d,
        e,
    }))
}
fn choose_shared(s: &src::Source, sel: &Selection, manifest: &Value) -> Result<Registry> {
    let opts = options(s, sel, manifest)?;
    let mut wanted = BTreeSet::new();
    for r in &opts {
        for i in 0..r.stops.len() {
            for j in i + 1..r.stops.len() {
                wanted.insert((r.stops[i].as_str(), r.stops[j].as_str()));
            }
        }
    }
    let mut index = BTreeMap::<(&str, &str), Vec<&src::Cohort>>::new();
    for p in &s.cohorts {
        if p.intrazonal {
            continue;
        }
        let a = s
            .service_nodes
            .get(&p.origin)
            .ok_or("source origin")?
            .as_str();
        let b = s
            .service_nodes
            .get(&p.destination)
            .ok_or("source dest")?
            .as_str();
        if wanted.contains(&(a, b)) {
            index.entry((a, b)).or_default().push(p);
        }
    }
    let mut pools = vec![];
    let mut occurrences = 0u64;
    for r in &opts {
        let mut pool = vec![];
        for i in 0..r.m() {
            for j in i + 1..=r.m() {
                if let Some(ps) = index.get(&(r.stops[i].as_str(), r.stops[j].as_str())) {
                    for &p in ps {
                        pool.push(Rider {
                            cohort: p.clone(),
                            i,
                            j,
                        });
                    }
                }
            }
        }
        pool.sort_by(|a, b| {
            b.cohort
                .mass_q
                .cmp(&a.cohort.mass_q)
                .then(a.cohort.id.cmp(&b.cohort.id))
        });
        occurrences += pool.len() as u64;
        pools.push(pool);
    }
    let mut used = BTreeSet::new();
    let mut seeds = BTreeSet::new();
    let mut lines = vec![];
    let mut runs = 0;
    let mut sq = 0;
    loop {
        let mut best: Option<(usize, Line)> = None;
        for (k, r) in opts.iter().enumerate() {
            if seeds.contains(&r.seed) || runs + 2 * r.m() > RUN_CAP {
                continue;
            }
            if let Some(line) = pack(r, &pools[k], &used, sel.dwell_s)? {
                if best.as_ref().is_none_or(|(i, z)| {
                    let ord = (line.selected_q as u128 * z.route.m() as u128)
                        .cmp(&(z.selected_q as u128 * line.route.m() as u128));
                    ord == Ordering::Greater || (ord == Ordering::Equal && k < *i)
                }) {
                    best = Some((k, line));
                }
            }
        }
        let Some((_, line)) = best else { break };
        need(seeds.insert(line.route.seed), "seed reused")?;
        for p in &line.owners {
            need(used.insert(p.cohort.id), "owner reused")?;
        }
        runs += 2 * line.route.m();
        add(&mut sq, line.selected_q)?;
        lines.push(line);
    }
    let added_vehicles = lines.len();
    let split_lines = lines.iter().filter(|l| l.route.m() == 2).count();
    need(
        runs <= RUN_CAP
            && added_vehicles <= MAX_PAIRS
            && 2 * sq <= sel.source_bus_q
            && 2 * sq <= RUN_CAP as u64 * SEATS,
        "resource/source cap",
    )?;
    Ok(Registry {
        rule: ID6.into(),
        case: sel.case.clone(),
        source_sha256: sel.source_sha256.clone(),
        source_bus_q: sel.source_bus_q,
        source_cohorts: sel.source_cohorts,
        candidate_options: opts.len(),
        split_options: opts.iter().filter(|r| r.m() == 2).count(),
        eligible_pool_owner_occurrences: occurrences,
        lines,
        selected_q: sq,
        added_runs: runs,
        added_vehicles,
        split_lines,
    })
}
fn shared_input(sel: &Selection, reg: &Registry, g: &Graph, direct: &Input) -> Result<Input> {
    let mut x = direct.clone();
    x.name = format!("{ID6}:{}", sel.case);
    x.original_registry_sha256 = Some(sha(reg)?);
    x.original_bus_unassessed_trip_q = sel.source_bus_q - 2 * reg.selected_q;
    x.trips.truncate(24);
    x.vehicle_ids.truncate(24);
    x.people.clear();
    x.weighted.as_mut().unwrap().run_ranks.truncate(24);
    for (k, l) in reg.lines.iter().enumerate() {
        let m = l.route.m();
        let stride = l.route.stride();
        let v = x.vehicle_ids.len();
        x.vehicle_ids.push(format!("shared-{k}"));
        let mut out = vec![];
        let mut back = vec![];
        for i in 0..m {
            out.push(add_trip(
                &mut x,
                g,
                format!("shared-{k}-out-{i}"),
                v,
                &l.route.out[i],
                l.d + i as u64 * stride,
                SEATS,
            )?);
            back.push(add_trip(
                &mut x,
                g,
                format!("shared-{k}-home-{i}"),
                v,
                &l.route.back[i],
                l.e + i as u64 * stride,
                SEATS,
            )?);
        }
        for p in &l.owners {
            let z = &p.cohort;
            x.people.push(Person {
                id: format!("c{}", z.id),
                class: Class::Bus,
                q: z.mass_q,
                legs: vec![
                    Leg {
                        rides: out[p.i..p.j].to_vec(),
                        release: z.outward[1] * HZ,
                        access_in: z.origin_access_s * HZ,
                        access_out: z.destination_access_s * HZ,
                        dwell_before: 0,
                    },
                    Leg {
                        rides: back[m - p.j..m - p.i].to_vec(),
                        release: z.home[1] * HZ,
                        access_in: z.destination_access_s * HZ,
                        access_out: z.origin_access_s * HZ,
                        dwell_before: sel.dwell_s * HZ,
                    },
                ],
            });
        }
    }
    x.check()?;
    need(
        x.trips.len() == 24 + reg.added_runs
            && x.vehicle_ids.len() == 24 + reg.added_vehicles
            && sum(x.people.iter().map(|p| p.q))? == reg.selected_q,
        "shared shape",
    )?;
    Ok(x)
}
fn setup6(root: &Path, case: &str) -> Result<(Selection, Registry, Input, Input)> {
    let (raw, m, s) = manifest(root, case)?;
    let sel = choose(case, &raw, &s)?;
    let graph = Graph::new(&m, &sel)?;
    let direct = build_input(&sel, &graph, true)?;
    let reg = choose_shared(&s, &sel, &m)?;
    let shared = shared_input(&sel, &reg, &graph, &direct)?;
    need(
        direct.edges == shared.edges
            && direct.weighted.as_ref().unwrap().link_laws
                == shared.weighted.as_ref().unwrap().link_laws
            && direct.trips[..24] == shared.trips[..24],
        "common graph/background",
    )?;
    Ok((sel, reg, direct, shared))
}
fn terminal_summary(x: &Input, y: &Outcome5, source: u64, background_runs: usize) -> Result<Value> {
    let p = &y.physical;
    let requested = p.bus.requested_leg_q;
    let complete = p.bus.completed_leg_q;
    need(
        requested + x.original_bus_unassessed_trip_q == source
            && complete <= requested
            && p.bus.completed_chain_q <= complete / 2,
        "bus source conservation",
    )?;
    let mut reserved = vec![0u64; x.trips.len() - background_runs];
    for owner in &x.people {
        if owner.class != Class::Bus {
            continue;
        }
        for l in &owner.legs {
            for &r in &l.rides {
                need(
                    r >= background_runs,
                    "candidate rider assigned to background",
                )?;
                add(&mut reserved[r - background_runs], owner.q)?;
            }
        }
    }
    let mut rows = vec![];
    let mut missed = 0;
    let mut late = 0;
    let mut max_ride = 0;
    let mut added_dist = 0.;
    let mut actual_exit_rank_m = 0.;
    for (i, e) in x.edges.iter().enumerate() {
        actual_exit_rank_m +=
            p.road_totals[i][1] as f64 * f64::from_bits(e.original_length_bits.unwrap());
    }
    for (j, r) in x.trips[background_runs..].iter().enumerate() {
        let z = &p.runs[background_runs + j];
        let rank = x.rank(background_runs + j);
        let q = sum(z.boarded.iter().map(|&i| x.people[i].q))?;
        need(
            q <= reserved[j] && reserved[j] <= r.seats_q,
            "seat reservation/actual",
        )?;
        let duration = z.actual_depart.zip(z.actual_arrival).map(|(d, e)| e - d);
        // A two-segment line is identifiable by 4 added runs on its vehicle.
        let allowance = R * HZ
            / (x.trips[background_runs..]
                .iter()
                .filter(|t| t.vehicle == r.vehicle)
                .count() as u64
                / 2);
        if let Some(t) = duration {
            max_ride = max_ride.max(t);
            if t > allowance {
                late += 1
            }
        }
        if z.status != RunStatus::Done {
            missed += 1;
        }
        let dist = r
            .path
            .iter()
            .map(|&k| f64::from_bits(x.edges[k].original_length_bits.unwrap()))
            .sum::<f64>();
        added_dist += dist;
        rows.push(json!({"id":r.id,"vehicle":r.vehicle,"planned_depart":r.depart,"actual_depart":z.actual_depart,"actual_arrival":z.actual_arrival,"status":z.status,"reserved_q":reserved[j],"boarded_q":q,"rank":rank,"delivered_rank":z.delivered,"path_m":dist}));
    }
    Ok(
        json!({"source_bus_q":source,"selected_leg_q":requested,"unselected_leg_q":x.original_bus_unassessed_trip_q,
 "completed_leg_q":complete,"source_incomplete_leg_q":source-complete,"selected_incomplete_leg_q":requested-complete,
 "bus":p.bus,"car":p.car,"cargo_g":{"requested":p.requested_cargo_g,"delivered":p.delivered_cargo_g,"loaded":p.loaded_cargo_g,"waiting":p.waiting_cargo_g},
 "added_runs":rows.len(),"added_not_done":missed,"allowance_exceeded":late,"max_added_ride_s":max_ride as f64/HZ as f64,
 "planned_added_run_distance_m":added_dist,"actual_all_link_exit_rank_m":actual_exit_rank_m,"added":rows,
 "physical_sha":p.state_sha,"all_completed_runs":p.completed_runs,"all_cancelled_runs":p.cancelled_runs,"all_active_runs":p.active_runs,
 "logical_steps":y.logical_steps,"executed_steps":y.executed_steps,"skipped_steps":y.skipped_steps}),
    )
}
fn bus_arm(
    x: &Input,
    source: u64,
    cut: Option<(&Path, u64)>,
    resume: Option<&Path>,
) -> Result<Value> {
    let y = execute5(x, cut, resume)?;
    let s = terminal_summary(x, &y, source, 24)?;
    Ok(json!({"input":x,"outcome":y,"summary":s}))
}
fn matrix6(root: &Path) -> Result<Value> {
    let mut rows = vec![];
    for case in CASES {
        let (sel, reg, a, b) = setup6(root, case)?;
        eprintln!(
            "{case}: candidates {}, split {}, selected {} lines ({} split), {} runs",
            reg.candidate_options,
            reg.split_options,
            reg.added_vehicles,
            reg.split_lines,
            reg.added_runs
        );
        rows.push(json!({"case":case,"reference_selection":sel,"registry":reg,"direct":bus_arm(&a,sel.source_bus_q,None,None)?,"shared":bus_arm(&b,sel.source_bus_q,None,None)?}));
    }
    Ok(
        json!({"schema":"akm4_cycle06_shared_bus_matrix_v0","scope":"same source and seed arc graph, bus-only, resource-bound policy comparison, not equal selected set","cases":rows,"rule":ID6,"release_accepted":false}),
    )
}
// Keep original K11 car, freight and 24 empty original buses; remove only its prior
// alternative service and compact indices preserving relative ordering.
fn mixed_base(root: &Path) -> Result<(Input, original_preflight::Census)> {
    mixed_base_case(root, CASES[0])
}
fn mixed_base_case(root: &Path, case: &str) -> Result<(Input, original_preflight::Census)> {
    let (raw, _, _) = manifest(root, case)?;
    let k06 = super::raw(&root.join("artifacts/akm3_k06_timetable_20261129/C07_matrix.json"))?;
    let k10 =
        super::raw(&root.join("artifacts/akm3_k10_matched_economy_20261129/C10_DISPOSITION.json"))?;
    let p = if case == CASES[0] {
        original_preflight::build(&raw, &k06, &k10, STEP)?
    } else {
        original_preflight::build_heldout(&raw, &k06, &k10, STEP)?
    };
    let mut x = p.road;
    let keep: Vec<_> = x
        .trips
        .iter()
        .map(|r| r.class != Class::Bus || r.id.starts_with("fixed-ring:"))
        .collect();
    need(
        x.trips
            .iter()
            .zip(&keep)
            .filter(|(r, k)| r.class == Class::Bus && **k)
            .count()
            == 24,
        "background original bus identity",
    )?;
    let old_ranks = std::mem::take(&mut x.weighted.as_mut().unwrap().run_ranks);
    let mut vkeep = vec![false; x.vehicle_ids.len()];
    for (r, k) in x.trips.iter().zip(&keep) {
        if *k {
            vkeep[r.vehicle] = true
        }
    }
    let mut vm = vec![usize::MAX; vkeep.len()];
    let mut vs = vec![];
    for (i, v) in std::mem::take(&mut x.vehicle_ids).into_iter().enumerate() {
        if vkeep[i] {
            vm[i] = vs.len();
            vs.push(v)
        }
    }
    let mut rm = vec![usize::MAX; keep.len()];
    let mut trips = vec![];
    let mut ranks = vec![];
    for (i, mut r) in std::mem::take(&mut x.trips).into_iter().enumerate() {
        if keep[i] {
            rm[i] = trips.len();
            r.vehicle = vm[r.vehicle];
            trips.push(r);
            ranks.push(old_ranks[i]);
        }
    }
    x.vehicle_ids = vs;
    x.trips = trips;
    x.weighted.as_mut().unwrap().run_ranks = ranks;
    x.people.retain(|p| p.class == Class::Car);
    for p in &mut x.people {
        for l in &mut p.legs {
            for r in &mut l.rides {
                *r = rm[*r];
                need(*r != usize::MAX, "lost car run")?;
            }
        }
    }
    for c in &mut x.cargo {
        c.run = rm[c.run];
        need(c.run != usize::MAX, "lost freight run")?;
    }
    x.name = if case == CASES[0] {
        "akm4-cycle06-valley-common-background".into()
    } else {
        format!("akm4-cycle07-{case}-common-background")
    };
    x.original_registry_sha256 = None;
    x.original_bus_unassessed_trip_q = p.census.source_bus_q;
    x.check()?;
    need(
        sum(x.people.iter().map(|p| p.q * 2))? == p.census.car_supported_q
            && sum(x.cargo.iter().map(|c| c.grams))? == p.census.cargo_supported_g,
        "background source mass",
    )?;
    Ok((x, p.census))
}
fn append_service(mut base: Input, bus: &Input) -> Result<Input> {
    let ei: BTreeMap<_, _> = base
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();
    let v0 = base.vehicle_ids.len();
    let r0 = base.trips.len();
    for v in &bus.vehicle_ids[24..] {
        base.vehicle_ids.push(v.clone());
    }
    for (j, r) in bus.trips[24..].iter().enumerate() {
        let mut r = r.clone();
        need(r.vehicle >= 24, "added vehicle binding")?;
        r.vehicle = v0 + r.vehicle - 24;
        r.path = r
            .path
            .iter()
            .map(|&e| {
                ei.get(&bus.edges[e].id)
                    .copied()
                    .ok_or("service arc missing full graph".into())
            })
            .collect::<Result<Vec<_>>>()?;
        r.from = base.edges[r.path[0]].from;
        r.to = base.edges[*r.path.last().unwrap()].to;
        base.trips.push(r);
        base.weighted
            .as_mut()
            .unwrap()
            .run_ranks
            .push(bus.rank(24 + j));
    }
    for p in &bus.people {
        let mut p = p.clone();
        for l in &mut p.legs {
            for r in &mut l.rides {
                need(*r >= 24, "added person ride")?;
                *r = r0 + *r - 24;
            }
        }
        base.people.push(p);
    }
    base.name = format!("mixed:{}", bus.name);
    base.original_registry_sha256 = bus.original_registry_sha256.clone();
    base.original_bus_unassessed_trip_q = bus.original_bus_unassessed_trip_q;
    base.check()?;
    Ok(base)
}
fn mixed(root: &Path, which: &str) -> Result<Value> {
    let (s, reg, a, b) = setup6(root, CASES[0])?;
    let (base, census) = mixed_base(root)?;
    let bg = sha(&base)?;
    let nr = base.trips.len();
    let nv = base.vehicle_ids.len();
    let np = base.people.len();
    let bus = match which {
        "direct" => &a,
        "shared" => &b,
        _ => return Err("unknown mixed arm".into()),
    };
    let x = append_service(base, bus)?;
    eprintln!(
        "mixed {which} background runs {nr}, car cohorts {np}, links {}",
        x.edges.len()
    );
    let y = execute5(&x, None, None)?;
    let z = terminal_summary(&x, &y, s.source_bus_q, nr)?;
    Ok(
        json!({"schema":"akm4_cycle06_valley_mixed_v0","scope":"full supported original K11 weighted car/freight and 24 empty bus background; noncar unassessed; no land-use","arm":which,"background_sha":bg,"background_runs":nr,"background_vehicles":nv,"background_car_cohorts":np,"census":census,"registry":if which=="shared"{serde_json::to_value(reg).map_err(|e|e.to_string())?}else{serde_json::to_value(s).map_err(|e|e.to_string())?},"summary":z,"release_accepted":false}),
    )
}
pub fn command(a: &[String]) -> Result<Value> {
    match a{
 [c,root] if c=="matrix"=>matrix6(Path::new(root)),
 [c,root,case] if c=="plan"=>{let (s,r,a,b)=setup6(Path::new(root),case)?;Ok(json!({"reference_selection":s,"registry":r,"direct":a,"shared":b}))},
 [c,root,which] if c=="mixed"=>mixed(Path::new(root),which),
 [c,root,case,which,cut,path] if c=="checkpoint"=>{
  let(s,_,a,b)=setup6(Path::new(root),case)?;let x=match which.as_str(){"direct"=>&a,"shared"=>&b,_=>return Err("unknown arm".into())};
  let t=cut.parse::<u64>().map_err(|_|"invalid time")?.checked_mul(HZ).ok_or("clock overflow")?;
  bus_arm(x,s.source_bus_q,Some((Path::new(path),t)),None)
 },
 [c,root,case,which,path] if c=="resume"=>{
  let(s,_,a,b)=setup6(Path::new(root),case)?;let x=match which.as_str(){"direct"=>&a,"shared"=>&b,_=>return Err("unknown arm".into())};
  bus_arm(x,s.source_bus_q,None,Some(Path::new(path)))
 },
 _=>Err("usage matrix ROOT | plan ROOT CASE | mixed ROOT direct|shared | checkpoint ROOT CASE ARM SECONDS PATH | resume ROOT CASE ARM PATH".into())
 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seats_are_reused_on_disjoint_intervals() {
        assert!(fit(&[40, 0], 1, 2, 40, 40));
        assert!(!fit(&[40, 0], 0, 2, 1, 40));
        assert!(!fit(&[40, 0], 2, 2, 1, 40));
    }
    #[test]
    fn one_segment_reduces_to_prior() {
        let w = [(0, 1, 100, 10000, 50, 40)];
        assert_eq!(
            times(1, &w, 3600),
            earliest(&[(100, 10000, 50, 40)], 3600, R, DAY)
        );
    }
    #[test]
    fn source_plan_exact_caps() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (s, r, a, b) = setup6(&root, CASES[2]).unwrap();
        assert_eq!(s.source_bus_q, r.source_bus_q);
        assert!(r.added_runs <= 24 && r.added_vehicles <= 12);
        assert_eq!(a.edges, b.edges);
        assert!(r.split_options > 0);
        assert!(r.lines.iter().all(|l| l.load_q.iter().all(|&q| q <= SEATS)));
    }
}

pub mod ready;
