//! Finite-day obligation partition, independent of the transition law.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LegBin {
    Completed,
    ActiveOnboard,
    ActiveEgress,
    PendingFirst,
    PendingTransfer,
    UnreleasedFuture,
    UnreleasedParent,
    UnreleasedAccess,
}
fn classify(p: &Person, z: &PersonState, j: usize, tick: u64) -> Result<LegBin> {
    let l = p.legs.get(j).ok_or("terminal leg index")?;
    if z.completed.len() != z.leg
        || z.leg > p.legs.len()
        || matches!(z.phase, Phase::Done) != (z.leg == p.legs.len())
    {
        return Err("terminal owner phase".into());
    }
    if j < z.leg {
        return Ok(LegBin::Completed);
    }
    if j > z.leg {
        return Ok(if l.release >= tick {
            LegBin::UnreleasedFuture
        } else {
            LegBin::UnreleasedParent
        });
    }
    Ok(match z.phase {
        Phase::On { .. } => LegBin::ActiveOnboard,
        Phase::Egress { .. } => LegBin::ActiveEgress,
        Phase::Waiting { .. } if z.ride > 0 => LegBin::PendingTransfer,
        Phase::Waiting { .. } if l.release >= tick => LegBin::UnreleasedFuture,
        Phase::Waiting { ready } if ready > tick => LegBin::UnreleasedAccess,
        Phase::Waiting { .. } => LegBin::PendingFirst,
        Phase::Done => return Err("terminal done with remaining leg".into()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn person() -> Person {
        Person {
            id: "owner".into(),
            class: Class::Car,
            q: 11,
            legs: vec![
                Leg {
                    rides: vec![0, 1],
                    release: 10,
                    access_in: 0,
                    access_out: 0,
                    dwell_before: 0,
                },
                Leg {
                    rides: vec![2],
                    release: 30,
                    access_in: 0,
                    access_out: 0,
                    dwell_before: 5,
                },
            ],
        }
    }
    #[test]
    fn waiting_is_not_completion_and_parent_is_not_released() {
        let p = person();
        let mut z = PersonState {
            leg: 0,
            ride: 0,
            phase: Phase::Waiting { ready: 12 },
            completed: vec![],
        };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::PendingFirst);
        assert_eq!(classify(&p, &z, 1, 100).unwrap(), LegBin::UnreleasedParent);
        assert_eq!(classify(&p, &z, 1, 20).unwrap(), LegBin::UnreleasedFuture);
        assert_eq!(classify(&p, &z, 0, 11).unwrap(), LegBin::UnreleasedAccess);
        assert_eq!(classify(&p, &z, 0, 10).unwrap(), LegBin::UnreleasedFuture);
        z.ride = 1;
        z.phase = Phase::Waiting { ready: 110 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::PendingTransfer);
        z.phase = Phase::On { run: 1 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::ActiveOnboard);
        z.phase = Phase::Egress { due: 110 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::ActiveEgress);
        z.leg = 1;
        z.ride = 0;
        z.completed = vec![50];
        z.phase = Phase::Waiting { ready: 55 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::Completed);
        assert_eq!(classify(&p, &z, 1, 100).unwrap(), LegBin::PendingFirst);
        assert!(classify(&p, &z, 2, 100).is_err());
        z.phase = Phase::Done;
        assert!(classify(&p, &z, 1, 100).is_err());
    }
}

const LEG_KEYS: [&str; 8] = [
    "completed",
    "active_onboard",
    "active_egress",
    "pending_first",
    "pending_transfer",
    "unreleased_future",
    "unreleased_parent",
    "unreleased_access_dwell",
];
const RUN_KEYS: [&str; 5] = ["planned", "active", "done", "cancelled", "disabled"];
fn leg_idx(b: LegBin) -> usize {
    match b {
        LegBin::Completed => 0,
        LegBin::ActiveOnboard => 1,
        LegBin::ActiveEgress => 2,
        LegBin::PendingFirst => 3,
        LegBin::PendingTransfer => 4,
        LegBin::UnreleasedFuture => 5,
        LegBin::UnreleasedParent => 6,
        LegBin::UnreleasedAccess => 7,
    }
}
fn class_idx(c: Class) -> usize {
    match c {
        Class::Car => 0,
        Class::Bus => 1,
        Class::Truck => 2,
    }
}
fn run_idx(r: RunStatus) -> usize {
    match r {
        RunStatus::Planned => 0,
        RunStatus::Active => 1,
        RunStatus::Done => 2,
        RunStatus::Cancelled => 3,
        RunStatus::Disabled => 4,
    }
}
fn add(v: &mut u64, q: u64) -> Result<()> {
    *v = v.checked_add(q).ok_or("terminal sum overflow")?;
    Ok(())
}
fn named<const N: usize>(keys: [&str; N], v: [u64; N]) -> Value {
    Value::Object(
        keys.into_iter()
            .zip(v)
            .map(|(k, v)| (k.into(), json!(v)))
            .collect(),
    )
}
/// All source obligations retained; count, person q, cargo grams and rank
/// never share a denominator. Call only after state validation.
pub(super) fn ledger(p: &PreflightPlan, s: &State) -> Result<Value> {
    let x = &p.road;
    let c = &p.census;
    if x.absolute_start != 0 || x.horizon != DAY || s.tick != DAY {
        return Err("terminal ledger requires actual full day".into());
    }
    let mut mass = [[0u64; 8]; 2];
    let mut records = [[0u64; 8]; 2];
    let mut owner_mass = [0u64; 2];
    let mut chains = [0u64; 2];
    for (o, z) in x.people.iter().zip(&s.people) {
        let i = class_idx(o.class);
        if i >= 2 {
            return Err("unexpected person class".into());
        }
        add(&mut owner_mass[i], o.q)?;
        if z.completed.len() == o.legs.len() {
            add(&mut chains[i], o.q)?;
        }
        for j in 0..o.legs.len() {
            let b = leg_idx(classify(o, z, j, s.tick)?);
            add(&mut mass[i][b], o.q)?;
            add(&mut records[i][b], 1)?;
        }
    }
    let source = [c.source_car_q, c.source_bus_q, c.source_noncar_q];
    let unsupported = [
        c.car_unassessed_q,
        c.bus_unassessed_q,
        c.noncar_unassessed_q,
    ];
    let supported = [c.car_supported_q, c.bus_supported_q, 0];
    let mut mode = serde_json::Map::new();
    let mut total = [0u64; 8];
    for (i, name) in ["car", "bus", "noncar"].into_iter().enumerate() {
        let m = mass.get(i).copied().unwrap_or([0; 8]);
        let r = records.get(i).copied().unwrap_or([0; 8]);
        if sum(m)? != supported[i] || supported[i].checked_add(unsupported[i]) != Some(source[i]) {
            return Err("terminal source person partition".into());
        }
        let a = sum([m[1], m[2]])?;
        let pend = sum([m[3], m[4]])?;
        let f = sum([m[5], m[6], m[7]])?;
        for (j, q) in m.into_iter().enumerate() {
            add(&mut total[j], q)?;
        }
        mode.insert(name.into(),json!({"source_q":source[i],"supported_q":supported[i],"unsupported_q":unsupported[i],"completed_q":m[0],"active_q":a,"pending_q":pend,"unreleased_q":f,
            "reason_q":named(LEG_KEYS,m),"supported_leg_records":named(LEG_KEYS,r),"owner_q":owner_mass.get(i).copied().unwrap_or(0),"completed_chain_q":chains.get(i).copied().unwrap_or(0)}));
    }
    let source_total = sum(source)?;
    let unsupported_total = sum(unsupported)?;
    if sum(total)?.checked_add(unsupported_total) != Some(source_total) {
        return Err("terminal total person partition".into());
    }
    let mut cargo = [0u64; 4];
    let mut cargo_rows = [0u64; 4];
    for (o, z) in x.cargo.iter().zip(&s.cargo) {
        let j = match z {
            CargoState::Delivered { .. } => 0,
            CargoState::On { .. } => 1,
            CargoState::Waiting if o.ready > s.tick => 3,
            CargoState::Waiting => 2,
        };
        add(&mut cargo[j], o.grams)?;
        add(&mut cargo_rows[j], 1)?;
    }
    if sum(cargo)? != c.cargo_supported_g
        || c.cargo_supported_g.checked_add(c.cargo_unassessed_g) != Some(c.source_cargo_g)
    {
        return Err("terminal cargo partition".into());
    }
    let mut runs = [[0u64; 5]; 3];
    let mut ranks = [[0u64; 5]; 3];
    let mut delivered = [0u64; 3];
    let mut buses = [[0u64; 5]; 2];
    for (i, (t, r)) in x.trips.iter().zip(&s.runs).enumerate() {
        let k = class_idx(t.class);
        let j = run_idx(r.status);
        add(&mut runs[k][j], 1)?;
        add(&mut ranks[k][j], x.rank(i))?;
        add(&mut delivered[k], r.delivered)?;
        if t.class == Class::Bus {
            add(
                &mut buses[usize::from(!t.id.starts_with("fixed-ring:"))][j],
                1,
            )?;
        }
    }
    let mut carrier = serde_json::Map::new();
    for (i, name) in ["car", "bus", "truck"].into_iter().enumerate() {
        if runs[i][0] != 0 {
            return Err("terminal planned carrier with pre-day departure".into());
        }
        carrier.insert(name.into(),json!({"run_counts":named(RUN_KEYS,runs[i]),"declared_run_rank_by_status":named(RUN_KEYS,ranks[i]),
            "dispatched_rank":sum([ranks[i][1],ranks[i][2]])?,"delivered_rank":delivered[i],
            "vehicle_equivalent_denominator_rank":([5*Q,12*Q,10*Q][i])}));
    }
    let live = sum(s.ds.iter().map(Delay::occupied))?;
    let pending = sum(s.pending.iter().flat_map(|v| v.iter()).map(|v| v.len()))?;
    let dispatched = sum(ranks.iter().flat_map(|v| [v[1], v[2]]))?;
    let delivered = sum(delivered)?;
    if sum([live, pending, delivered])? != dispatched {
        return Err("terminal carrier rank partition".into());
    }
    let active_vehicles = s.vehicles.iter().filter(|v| v.active.is_some()).count();
    if active_vehicles as u64 != sum(runs.iter().map(|v| v[1]))? {
        return Err("terminal vehicle partition".into());
    }
    let keys = ["completed", "active", "pending", "unreleased"];
    Ok(
        json!({"schema":"metroflow_akm3_k12_terminal_ledger_v0","horizon_s":86400,"quanta_per_person":Q,"rank_per_m":Q,
     "person_by_mode":mode,"person_total":{"source_q":source_total,"supported_q":sum(supported)?,"unsupported_q":unsupported_total,
     "completed_q":total[0],"active_q":sum([total[1],total[2]])?,"pending_q":sum([total[3],total[4]])?,"unreleased_q":sum([total[5],total[6],total[7]])?,"reason_q":named(LEG_KEYS,total)},
     "cargo":{"source_g":c.source_cargo_g,"supported_g":c.cargo_supported_g,"unsupported_g":c.cargo_unassessed_g,"mass_g":named(keys,cargo),"supported_rows":named(keys,cargo_rows)},
     "carrier_by_class":carrier,"original_bus_run_counts":named(RUN_KEYS,buses[0]),"alternative_bus_run_counts":named(RUN_KEYS,buses[1]),
     "rank":{"dispatched":dispatched,"delivered":delivered,"live":live,"pending":pending},
     "vehicle_groups":{"total":s.vehicles.len(),"active":active_vehicles,"parked":s.vehicles.len()-active_vehicles},
     "source_population":c.source_population,"source_calendar_legs":c.source_calendar_legs,
     "scope":"person-leg q and vehicle-equivalent run rank are distinct; original unsupported demand is not simulated; source population is not unique simulated owner count"}),
    )
}
