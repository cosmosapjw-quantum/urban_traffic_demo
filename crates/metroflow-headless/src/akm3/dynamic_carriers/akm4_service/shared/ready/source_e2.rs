//! Existing E2 original source service. Ground is declared intrazonal only.
use super::*;
const E2: &str = "akm4-e2-original-intra-and-residual-ready-v0";
fn uniform(t: f64, a: [f64; 2]) -> f64 {
    ((t - a[0]) / (a[1] - a[0])).clamp(0., 1.)
}
fn expected_max(a: [f64; 2], b: [f64; 2]) -> f64 {
    let mut k = [a[0], a[1], b[0], b[1]];
    k.sort_by(f64::total_cmp);
    let f = |t: f64| 1. - uniform(t, a) * uniform(t, b);
    k[0] + k
        .windows(2)
        .map(|z| {
            let (l, r) = (z[0], z[1]);
            (r - l) * (f(l) + 4. * f((l + r) / 2.) + f(r)) / 6.
        })
        .sum::<f64>()
}
#[derive(Debug, Serialize)]
struct GroundRow {
    id: u64,
    law: String,
    car_q: u64,
    noncar_q: u64,
    outward: [u64; 2],
    home: [u64; 2],
    atoms: usize,
    max_arrival_s: f64,
    mean_out_s: f64,
    mean_home_s: f64,
    fast_out_fraction: f64,
}
fn ground(m: &Value, s: &src::Source) -> Result<Value> {
    let st = &m["static"];
    let c = &m["calendar"];
    let labels = arr(&c["labels"])?;
    let mut laws = BTreeMap::new();
    for r in arr(&st["intrazonal_laws"])? {
        need(
            laws.insert(vstr(&r[0])?, arr(&r[1])?).is_none(),
            "duplicate static law",
        )?;
    }
    let acts = arr(&st["activities"])?
        .iter()
        .map(|r| Ok((vstr(&r[0])?, vstr(&r[1])?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut binding = BTreeMap::new();
    for r in arr(&c["laws"])? {
        let h = vstr(&labels[vu(&r[0])? as usize])?;
        let d = vstr(&labels[vu(&r[1])? as usize])?;
        let p = vstr(&labels[vu(&r[2])? as usize])?;
        let l = vstr(&labels[vu(&r[3])? as usize])?;
        let block = acts[h];
        need(
            block == acts[d] && laws.contains_key(l),
            "internal law binding",
        )?;
        need(
            binding.insert((block, p), l).is_none(),
            "duplicate internal binding",
        )?;
    }
    let mut rows = vec![];
    let mut q = [0u64; 2];
    let mut elapsed = [0.; 2];
    let mut fast = [0.; 2];
    let mut cdf = vec![[0.; 2]; 97];
    let mut max_arrival = 0f64;
    let mut max_norm = 0f64;
    let mut atoms = 0usize;
    for o in s.cohorts.iter().filter(|o| o.intrazonal) {
        need(o.origin == o.destination, "internal block")?;
        let key = *binding
            .get(&(o.origin.as_str(), o.purpose.as_str()))
            .ok_or("missing actual internal law")?;
        let law = laws[key];
        let w = s.dwell_s as f64;
        let a = o.outward.map(|t| t as f64);
        let b = o.home.map(|t| t as f64);
        let vals = law
            .iter()
            .map(|v| {
                let d = v[0].as_f64().ok_or("ground delay")?;
                let p = v[1].as_f64().ok_or("ground probability")?;
                need(
                    d.is_finite() && d >= 0. && p.is_finite() && p >= 0.,
                    "ground atom domain",
                )?;
                Ok((d, p))
            })
            .collect::<Result<Vec<_>>>()?;
        let norm = vals.iter().map(|(_, p)| p).sum::<f64>();
        need(
            norm > 0. && (norm - 1.).abs() <= 1e-12,
            "ground law normalization",
        )?;
        max_norm = max_norm.max((norm - 1.).abs());
        atoms += vals.len();
        let mut out = 0.;
        let mut home = 0.;
        let mut mf = 0.;
        let mut last = 0f64;
        let mass = [o.mass_q * 12 / 5, o.mass_q * 3 / 5];
        need(
            o.mass_q * 12 % 5 == 0 && o.mass_q * 3 % 5 == 0,
            "ground mass lattice",
        )?;
        for &(d, p) in &vals {
            let p = p / norm;
            let end = b[1].max(a[1] + d + w) + d;
            need(end <= DAY as f64, "ground horizon support")?;
            last = last.max(end);
            out += p * d;
            home += p * (expected_max(b, [a[0] + d + w, a[1] + d + w]) - (b[0] + b[1]) / 2. + d);
            if d <= 120. {
                mf += p * uniform(43200. - d, a);
            }
            for (i, z) in cdf.iter_mut().enumerate() {
                let t = i as f64 * 900.;
                let f = uniform(t - d, a) + uniform(t - d, b) * uniform(t - 2. * d - w, a);
                for j in 0..2 {
                    z[j] += p * f * mass[j] as f64 / Q as f64;
                }
            }
        }
        max_arrival = max_arrival.max(last);
        for j in 0..2 {
            add(&mut q[j], 2 * mass[j])?;
            elapsed[j] += (out + home) * mass[j] as f64 / Q as f64;
            fast[j] += mf * mass[j] as f64 / Q as f64;
        }
        rows.push(GroundRow {
            id: o.id,
            law: key.to_owned(),
            car_q: mass[0],
            noncar_q: mass[1],
            outward: o.outward,
            home: o.home,
            atoms: vals.len(),
            max_arrival_s: last,
            mean_out_s: out,
            mean_home_s: home,
            fast_out_fraction: mf,
        });
    }
    for j in 0..2 {
        need(
            (cdf[96][j] - q[j] as f64 / Q as f64).abs() <= 1e-7,
            "ground terminal CDF",
        )?;
    }
    Ok(
        json!({"law":"original declared polygon internal atoms, shared reverse duration and conditional independent release windows","mode_order":["car","noncar"],"completed_leg_q":q,"completed_chain_q":q.map(|v|v/2),"rows":rows,"atom_occurrences":atoms,"max_arrival_s":max_arrival,"max_probability_sum_error":max_norm,"person_leg_elapsed_s":elapsed,"fast_out_person_equiv":fast,"cdf_sample_period_s":900,"cdf_completed_person_leg_equiv":cdf}),
    )
}
#[derive(Clone, Debug, Serialize)]
struct Reservation {
    id: u64,
    run: String,
    mass_q: u64,
    q: u64,
    release_s: u64,
    ready_s: u64,
    egress_s: u64,
}
#[derive(Clone, Debug)]
struct Alloc {
    r: Vec<Reservation>,
    by_id: BTreeMap<u64, u64>,
    slots: BTreeMap<src::Od, Vec<src::OriginalRun>>,
}
fn fixed(s: &src::Source) -> Result<Alloc> {
    let mut slots = BTreeMap::<src::Od, Vec<src::OriginalRun>>::new();
    let mut left = BTreeMap::new();
    for r in &s.runs {
        slots.entry(r.od.clone()).or_default().push(r.clone());
        left.insert(r.slot.id.clone(), r.slot.capacity_q);
    }
    need(
        slots
            .keys()
            .all(|(a, b)| !slots.contains_key(&(b.clone(), a.clone()))),
        "original reverse service not absent",
    )?;
    for v in slots.values_mut() {
        v.sort_by_key(|r| r.slot.departure_s);
    }
    let mut r = vec![];
    let mut by_id = BTreeMap::new();
    for o in &s.cohorts {
        let ready = o.outward[1]
            .checked_add(o.origin_access_s)
            .ok_or("original ready overflow")?;
        if let Some(k) = slots
            .get(&(o.origin.clone(), o.destination.clone()))
            .and_then(|v| v.iter().find(|k| k.slot.departure_s >= ready))
        {
            let n = left.get_mut(&k.slot.id).ok_or("original slot")?;
            let q = o.mass_q.min(*n);
            *n -= q;
            if q > 0 {
                need(by_id.insert(o.id, q).is_none(), "duplicate original owner")?;
                r.push(Reservation {
                    id: o.id,
                    run: k.slot.id.clone(),
                    mass_q: o.mass_q,
                    q,
                    release_s: o.outward[1],
                    ready_s: ready,
                    egress_s: o.destination_access_s,
                });
            }
        }
    }
    Ok(Alloc { r, by_id, slots })
}
fn bus_residual(s: &src::Source, al: &Alloc, added: &BTreeMap<u64, u64>) -> Result<Value> {
    let mut reason = [0u64; 3];
    let (mut b, mut a) = (0u64, 0u64);
    let mut orig_all = 0u64;
    for o in &s.cohorts {
        let q = al.by_id.get(&o.id).copied().unwrap_or(0);
        let r = added.get(&o.id).copied().unwrap_or(0);
        need(q <= o.mass_q && r <= o.mass_q - q, "bus overlapping source")?;
        add(&mut b, q)?;
        add(&mut a, r)?;
        add(&mut orig_all, o.mass_q)?;
        let z = if let Some(v) = al.slots.get(&(o.origin.clone(), o.destination.clone())) {
            if v.iter()
                .any(|k| k.slot.departure_s >= o.outward[1] + o.origin_access_s)
            {
                2
            } else {
                1
            }
        } else {
            0
        };
        add(&mut reason[z], o.mass_q - q - r)?;
    }
    let u = sum(reason)?;
    need(2 * orig_all == b + 2 * a + b + 2 * u, "bus partition")?;
    Ok(
        json!({"source_q":2*orig_all,"original_outward_reserved_q":b,"added_pair_owner_q":a,"supported_leg_q":b+2*a,
 "unallocated_outward":{"no_direct_service_od_q":reason[0],"no_ready_fixed_departure_q":reason[1],"fixed_capacity_or_unselected_q":reason[2]},
 "return_without_reverse_service_q":b,"return_without_parent_support_q":u,"unsupported_leg_q":b+2*u}),
    )
}
fn original_observer(x: &Input, p: &Physical, al: &Alloc) -> Result<Value> {
    let ids = x
        .trips
        .iter()
        .enumerate()
        .filter(|(_, r)| r.class == Class::Bus && r.id.starts_with("fixed-ring:"))
        .map(|(i, r)| (r.id.as_str(), i))
        .collect::<BTreeMap<_, _>>();
    need(ids.len() == 24, "actual original runs")?;
    let mut load = BTreeMap::<&str, u64>::new();
    let mut completed = 0;
    let mut boarded = 0;
    let mut rows = vec![];
    for r in &al.r {
        let i = *ids
            .get(r.run.as_str())
            .ok_or("original reservation run absent")?;
        let t = &x.trips[i];
        let v = &p.runs[i];
        let n = load.entry(r.run.as_str()).or_default();
        add(n, r.q)?;
        need(
            *n <= t.seats_q && r.ready_s * HZ <= t.depart && v.boarded.is_empty(),
            "passive reserved seat or ready",
        )?;
        let board = v.actual_depart.filter(|&d| d >= r.ready_s * HZ);
        if let Some(d) = board {
            need(d == t.depart, "fixed actual departure")?;
            add(&mut boarded, r.q)?;
        }
        let end = board
            .and_then(|_| v.actual_arrival)
            .and_then(|z| z.checked_add(r.egress_s * HZ))
            .filter(|&z| z <= x.horizon);
        if end.is_some() {
            add(&mut completed, r.q)?;
        }
        rows.push(json!({"reservation":r,"actual_board_tick":board,"carrier_arrival_tick":v.actual_arrival,"completed_tick":end}));
    }
    let runs=ids.iter().map(|(&id,&i)|{
  let r=&x.trips[i];let v=&p.runs[i];
  json!({"id":id,"departure_tick":r.depart,"seats_q":r.seats_q,"reserved_q":load.get(id).copied().unwrap_or(0),"rank":x.rank(i),"status":v.status,
   "actual_depart":v.actual_depart,"actual_arrival":v.actual_arrival,"path":r.path.iter().map(|&i|&x.edges[i].id).collect::<Vec<_>>()})
 }).collect::<Vec<_>>();
    Ok(
        json!({"scope":"passive fixed carrier endpoint observer; not K07 one-leg Person","reserved_q":sum(al.r.iter().map(|r|r.q))?,"boarded_q":boarded,"completed_outward_q":completed,"completed_return_q":0,"completed_chain_q":0,"rows":rows,"runs":runs}),
    )
}
fn run_e2(root: &Path, case: &str, arm: &str) -> Result<Value> {
    need(
        CASES.contains(&case) && ["original", "residual"].contains(&arm),
        "registered E2 arm",
    )?;
    let (raw, m, s) = manifest(root, case)?;
    let source_sha = hash_bytes(&raw);
    let g = ground(&m, &s)?;
    let al = fixed(&s)?;
    let proof = src::original_certificate(&s)?;
    let fixed_q = sum(al.r.iter().map(|r| r.q))?;
    need(
        fixed_q <= proof.parent_aware_fixed_ceiling_q && proof.reverse_od_count == 0,
        "fixed parent-aware upper bound",
    )?;
    let mut added = BTreeMap::new();
    let mut reg_info = Value::Null;
    let (base, census) = mixed_base_case(root, case)?;
    let nr = base.trips.len();
    let bg = sha(&base)?;
    let x = if arm == "residual" {
        let (reg, _, mut b) = prep(root, case, false)?;
        let pre = reg.selected_q;
        let mut overlap = 0;
        for p in &mut b.people {
            let id =
                p.id.strip_prefix('c')
                    .ok_or("added owner id")?
                    .parse::<u64>()
                    .map_err(|_| "added owner id")?;
            let q = al.by_id.get(&id).copied().unwrap_or(0);
            need(q <= p.q, "original allocation exceeds same cohort mass")?;
            p.q -= q;
            add(&mut overlap, q)?;
            if p.q > 0 {
                need(added.insert(id, p.q).is_none(), "duplicate added cohort")?;
            }
        }
        b.people.retain(|p| p.q > 0);
        let now = sum(added.values().copied())?;
        need(pre == now + overlap, "residual selected mass")?;
        b.original_bus_unassessed_trip_q = reg.source_bus_q - 2 * now;
        b.check()?;
        reg_info = json!({"rule":"existing akm4-ready-dispatch-v0, residual after original reservation","prior_registry":reg,"prior_selected_q":pre,"overlap_removed_q":overlap,"actual_added_owner_q":now});
        append_service(base, &b)?
    } else {
        base
    };
    let residual = bus_residual(&s, &al, &added)?;
    let mut same_portal = 0u64;
    for p in s.cohorts.iter().filter(|p| !p.intrazonal) {
        if s.service_nodes[&p.origin] == s.service_nodes[&p.destination] {
            add(&mut same_portal, 2 * p.mass_q * 12 / 5)?;
        }
    }
    need(same_portal <= census.car_no_route_q, "co-located census")?;
    let ground_q = [vu(&g["completed_leg_q"][0])?, vu(&g["completed_leg_q"][1])?];
    need(
        ground_q[0] == census.car_intrazonal_q && ground_q[1] <= census.source_noncar_q,
        "ground census",
    )?;
    let noncar_unsupported = census.source_noncar_q - ground_q[1];
    // Large source tables not needed while running the road dynamics.
    drop(s);
    drop(m);
    drop(raw);
    let y = if arm == "residual" {
        execute7(&x, nr, None, None, true)?
    } else {
        execute5(&x, None, None)?
    };
    let p = &y.physical;
    let original = original_observer(&x, p, &al)?;
    let added_requested = p.bus.requested_leg_q;
    let added_completed = p.bus.completed_leg_q;
    need(
        added_requested == 2 * sum(added.values().copied())?,
        "added source ledger",
    )?;
    let mut added_owners = vec![];
    let mut added_runs = vec![];
    for (i, o) in x
        .people
        .iter()
        .enumerate()
        .filter(|(_, o)| o.class == Class::Bus)
    {
        let z = &p.people[i];
        let id =
            o.id.strip_prefix('c')
                .unwrap()
                .parse::<u64>()
                .map_err(|_| "added ID")?;
        need(added.get(&id) == Some(&o.q), "added owner q")?;
        added_owners
            .push(json!({"id":id,"q":o.q,"legs":o.legs,"completed":z.completed,"phase":z.phase}));
    }
    for (j, t) in x.trips.iter().enumerate().skip(nr) {
        let z = &p.runs[j];
        let reserved = sum(x
            .people
            .iter()
            .filter(|o| o.class == Class::Bus && o.legs.iter().any(|l| l.rides.contains(&j)))
            .map(|o| o.q))?;
        let boarded = sum(z.boarded.iter().map(|&i| x.people[i].q))?;
        need(
            boarded <= reserved && reserved <= t.seats_q,
            "added actual seats",
        )?;
        added_runs.push(json!({"index":j,"id":t.id,"vehicle":t.vehicle,"from":x.stops[t.from],"to":x.stops[t.to],"path":t.path.iter().map(|&i|&x.edges[i].id).collect::<Vec<_>>(),
   "planned_depart":t.depart,"actual_depart":z.actual_depart,"actual_arrival":z.actual_arrival,"status":z.status,"seats_q":t.seats_q,"reserved_q":reserved,"boarded_q":boarded,"rank":x.rank(j),"delivered":z.delivered}));
    }
    let ob = vu(&original["completed_outward_q"])?;
    let car_complete = p.car.completed_leg_q + ground_q[0];
    let bus_complete = ob + added_completed;
    let car_supported = p.car.requested_leg_q + ground_q[0];
    let bus_supported = fixed_q + added_requested;
    let car_u = census.car_no_route_q;
    let bus_u = vu(&residual["unsupported_leg_q"])?;
    need(
        car_supported + car_u == census.source_car_q
            && bus_supported + bus_u == census.source_bus_q
            && ground_q[1] + noncar_unsupported == census.source_noncar_q,
        "mode source partition",
    )?;
    let ledger = |source: u64, supported: u64, complete: u64, unsupported: u64| json!({"source_q":source,"supported_q":supported,"completed_q":complete,"supported_incomplete_q":supported-complete,"unsupported_q":unsupported,"source_incomplete_q":source-complete});
    need(
        car_complete <= car_supported && bus_complete <= bus_supported,
        "completion cap",
    )?;
    need(
        p.requested_cargo_g + x.original_cargo_unassessed_g == census.source_cargo_g,
        "cargo source partition",
    )?;
    let cargo=x.cargo.iter().zip(&p.cargo).map(|(o,z)|json!({"id":o.id,"grams":o.grams,"run":o.run,"ready":o.ready,"state":z,"arrival":p.runs[o.run].actual_arrival})).collect::<Vec<_>>();
    Ok(
        json!({"schema":E2,"case":case,"arm":arm,"source_sha256":source_sha,"source_census":census,"background_sha":bg,"background_runs":nr,"actual_input_sha":p.input_sha,"actual_state_sha":p.state_sha,
 "links":x.edges.len(),"road_car":p.car,"road_added_bus":p.bus,"road_totals":p.road_totals,"road_run_counts":{"completed":p.completed_runs,"active":p.active_runs,"cancelled":p.cancelled_runs,"disabled":p.disabled_runs,"source":x.trips.len()},
 "original_fixed_proof":proof,"original":original,"ground":g,"bus_residual":residual,"registry":reg_info,"added_owners":added_owners,"added_runs":added_runs,
 "modes":{"car":ledger(census.source_car_q,car_supported,car_complete,car_u),"bus":ledger(census.source_bus_q,bus_supported,bus_complete,bus_u),"noncar":ledger(census.source_noncar_q,ground_q[1],ground_q[1],noncar_unsupported)},
 "car_unsupported":{"same_service_access_model_unimplemented_q":same_portal,"other_missing_legal_roundtrip_q":car_u-same_portal},
 "noncar_unsupported":{"interzonal_no_declared_ground_graph_q":noncar_unsupported},
 "cargo":{"source_g":census.source_cargo_g,"supported_g":p.requested_cargo_g,"delivered_g":p.delivered_cargo_g,"unsupported_g":x.original_cargo_unassessed_g,"supported_incomplete_g":p.requested_cargo_g-p.delivered_cargo_g,"rows":cargo},
 "logical_steps":y.logical_steps,"executed_steps":y.executed_steps,"skipped_steps":y.skipped_steps,"release_accepted":false,
 "scope":"original-source weighted first-order road, source internal ground closure, conservative fixed one-way passive observer and bounded residual causal added service; no full interzonal pedestrian support or final common-law integration"}),
    )
}
pub fn command(a: &[String]) -> Result<Value> {
    match a {
        [m, root, case] if m == "ground" => {
            let (_, m, s) = manifest(Path::new(root), case)?;
            ground(&m, &s)
        }
        [m, root, case, arm] if m == "run" => run_e2(Path::new(root), case, arm),
        _ => Err("usage ground ROOT CASE | run ROOT CASE original|residual".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn causal_return_max_uses_two_windows() {
        assert!((expected_max([0., 1.], [0., 1.]) - 2. / 3.).abs() < 1e-14);
        assert_eq!(expected_max([0., 1.], [2., 4.]), 3.);
    }
    #[test]
    fn actual_ground_and_original_reservation_source() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (_, m, s) = manifest(&root, CASES[0])?;
        let g = ground(&m, &s)?;
        assert!(vu(&g["completed_leg_q"][1])? > 0);
        let a = fixed(&s)?;
        let r = bus_residual(&s, &a, &BTreeMap::new())?;
        assert_eq!(vu(&r["source_q"])?, 30000 * Q);
        assert_eq!(
            vu(&r["source_q"])?,
            vu(&r["supported_leg_q"])? + vu(&r["unsupported_leg_q"])?
        );
        assert_eq!(
            vu(&r["supported_leg_q"])?,
            vu(&r["return_without_reverse_service_q"])?
        );
        Ok(())
    }
}
