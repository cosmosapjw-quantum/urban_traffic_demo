//! K03: bounded research-only mandatory physical exit-stop gate.
//! This is a distinct frozen-entry characteristic, not dynamic G08 readiness.
use super::*;
use crate::akm3::velocity_transfer::{self as vt, Mode, Plan, LIMITS};

pub const ID: &str = "akm3-k03-frozen-entry-physical-stop-v0";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "event")]
pub enum Event {
    Admit {
        tick: u64,
        mark: Mark,
        mass: u64,
        p: f64,
        plan: Plan,
        due: u64,
    },
    Take {
        tick: u64,
        mark: Mark,
        mass: u64,
    },
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cost {
    pub requests: u64,
    pub hits: u64,
    pub solves: u64,
    pub probes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GateReceipt {
    pub length_m: u64,
    pub events: Vec<Event>,
    pub cost: Cost,
}
pub(super) struct GateCell {
    length: u64,
    cache_on: bool,
    // Four exact slots, fixed length, initial speed, limits and mode.
    cache: [Option<(u64, Plan)>; 4],
    events: Vec<Event>,
    cost: Cost,
}
impl GateCell {
    fn new(length: u64, cache_on: bool) -> Self {
        Self {
            length,
            cache_on,
            cache: [None; 4],
            events: vec![],
            cost: Cost::default(),
        }
    }
    fn plan(&mut self, m: Mark, p: f64) -> Result<Plan> {
        let i = match m.speed {
            5 => 0,
            7 => 1,
            13 => 2,
            15 => 3,
            _ => return Err("unregistered K03 speed".into()),
        };
        self.cost.requests += 1;
        if self.cache_on {
            if let Some((bits, plan)) = self.cache[i] {
                if bits == p.to_bits() {
                    self.cost.hits += 1;
                    return Ok(plan);
                }
            }
        }
        let plan = vt::passage(
            LIMITS,
            0.,
            m.speed as f64 * p,
            self.length as f64,
            Mode::Stop,
        )?
        .reached()?;
        self.cost.solves += 1;
        self.cost.probes += plan.probes;
        if self.cache_on {
            self.cache[i] = Some((p.to_bits(), plan));
        }
        Ok(plan)
    }
    pub(super) fn admit(
        &mut self,
        c: &mut Cell,
        rows: &[(Mark, u64)],
        t: u64,
        step: u64,
    ) -> Result<()> {
        if c.segments != 1 || c.length != self.length {
            return Err("gate only for physical unrefined links".into());
        }
        let p = c.clock.as_ref().ok_or("missing environment")?.probability();
        if !p.is_finite() || !(1. / 3. - 1e-12..=1. + 1e-12).contains(&p) {
            return Err("invalid entry activity".into());
        }
        let mut footprint = 0u64;
        let mut events = Vec::with_capacity(rows.len());
        for &(m, n) in rows {
            if n == 0 || m.birth > t {
                return Err("invalid gate admission".into());
            }
            footprint = footprint
                .checked_add(m.footprint()?.checked_mul(n).ok_or("footprint overflow")?)
                .ok_or("footprint overflow")?;
            let plan = self.plan(m, p)?;
            let ticks = (plan.arrival_s * TICKS as f64 / step as f64).ceil();
            if !(1. ..=1e9).contains(&ticks) {
                return Err("gate readiness outside scope".into());
            }
            let due = t
                .checked_add(
                    (ticks as u64)
                        .checked_mul(step)
                        .ok_or("gate tick overflow")?,
                )
                .ok_or("gate due overflow")?;
            // Eligible only at/after the analytic rest event, not completed by ETA.
            if ((due - t) as f64 / TICKS as f64) < plan.arrival_s {
                return Err("early gate event".into());
            }
            events.push(Event::Admit {
                tick: t,
                mark: m,
                mass: n,
                p,
                plan,
                due,
            });
        }
        if footprint > c.available {
            return Err("gate admission exceeds matured credit".into());
        }
        c.available -= footprint;
        c.occupied += footprint;
        for e in events {
            if let Event::Admit {
                mark, mass, due, ..
            } = e
            {
                *c.ready.entry((due, mark)).or_default() += mass;
                c.mass += mass;
                c.birth += mark.birth as u128 * mass as u128;
            }
            self.events.push(e);
        }
        c.check()
    }
    pub(super) fn record_take(&mut self, t: u64, rows: &[(Mark, u64)]) {
        self.events
            .extend(rows.iter().map(|&(mark, mass)| Event::Take {
                tick: t,
                mark,
                mass,
            }));
    }
    fn receipt(self) -> GateReceipt {
        GateReceipt {
            length_m: self.length,
            events: self.events,
            cost: self.cost,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Case {
    pub name: String,
    pub law: String,
    pub incident: bool,
    pub physical: Physical,
    pub clocks: Vec<g08::ClockReceipt>,
    pub gates: Vec<GateReceipt>,
}
pub fn run(
    geometry: Geometry,
    incident: bool,
    step: u64,
    gate: bool,
    cache_on: bool,
) -> Result<Case> {
    if !matches!(step, 1 | 2 | 4) {
        return Err("unregistered K03 step".into());
    }
    let name = match (geometry, incident) {
        (Geometry::Pulse, _) => "pulse",
        (Geometry::Merge, true) => "merge_incident",
        (Geometry::Merge, false) => "merge_clear",
    };
    if !gate {
        let c = k02::run(
            geometry,
            incident,
            step,
            k02::Law::P1Pre,
            k02::Promotion::Scan,
        )?;
        return Ok(Case {
            name: name.into(),
            law: "P1Pre".into(),
            incident,
            physical: c.physical,
            clocks: c.clocks,
            gates: vec![],
        });
    }
    let cfg = Config {
        geometry,
        step_ticks: step,
        segments: 1,
        model: SpeedModel::Exact,
    };
    let mut r = Run::new(cfg, Backend::Direct)?;
    r.incident_enabled = incident;
    r.gate = Some(
        r.cells
            .iter()
            .map(|c| GateCell::new(c.length, cache_on))
            .collect(),
    );
    for c in &mut r.cells {
        c.clock = Some(g08::Clock::new(g08::Arm::P1Eta8));
    }
    for t in (0..cfg.horizon()).step_by(step as usize) {
        r.step(t)?;
    }
    let gates = r
        .gate
        .take()
        .ok_or("missing gates")?
        .into_iter()
        .map(GateCell::receipt)
        .collect();
    let (physical, _, clocks) = r.finish_after_steps()?;
    Ok(Case {
        name: name.into(),
        law: "GateStop".into(),
        incident,
        physical,
        clocks,
        gates,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_cached_physical_stop_pulse() {
        let a = run(Geometry::Pulse, true, 1, true, false).unwrap();
        let b = run(Geometry::Pulse, true, 1, true, true).unwrap();
        assert_eq!(a.physical, b.physical);
        assert_eq!(a.gates[0].events, b.gates[0].events);
        assert_eq!(b.physical.completed, 160);
        assert!(b.gates[0]
            .events
            .iter()
            .any(|e| matches!(e,Event::Admit{plan,..} if plan.exit_v_mps==0. && plan.brake_s>0.)));
    }
}

use serde_json::{json, Value};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Matrix {
    pub schema: String,
    pub model_identity: String,
    pub scope: String,
    pub local: Vec<vt::Route>,
    pub limits: Vec<vt::LimitCase>,
    pub network: Vec<Case>,
    pub original_transport_ticks: u64,
    pub original_v03: String,
    pub release_accepted: bool,
}
pub fn matrix() -> Result<Matrix> {
    let (local, limits) = vt::local_matrix()?;
    let mut network = vec![];
    for (geo, inc) in [
        (Geometry::Pulse, true),
        (Geometry::Merge, true),
        (Geometry::Merge, false),
    ] {
        for step in [1, 2, 4] {
            for gate in [false, true] {
                network.push(run(geo, inc, step, gate, true)?);
            }
        }
    }
    Ok(Matrix{schema:"metroflow_akm3_k03_matrix_v0".into(),model_identity:ID.into(),
        scope:"free transfer local characteristics; physical mandatory stop gate at all real exits of unrefined G05 pulse/merge; frozen entry target; not general junction".into(),
        local,limits,network,original_transport_ticks:0,original_v03:"BLOCKED_UNCHANGED".into(),release_accepted:false})
}
fn mean(p: &Physical) -> Option<f64> {
    (p.completed > 0)
        .then(|| p.completed_age_tick_quanta as f64 / p.completed as f64 / TICKS as f64)
}
fn total_cost(r: &Case) -> Cost {
    let mut c = Cost::default();
    for g in &r.gates {
        c.requests += g.cost.requests;
        c.hits += g.cost.hits;
        c.solves += g.cost.solves;
        c.probes += g.cost.probes;
    }
    c
}
pub fn summary(m: &Matrix) -> Result<Value> {
    if m.schema != "metroflow_akm3_k03_matrix_v0"
        || m.model_identity != ID
        || m.local.len() != 76
        || m.limits.len() != 8
        || m.network.len() != 18
        || m.release_accepted
        || m.original_transport_ticks != 0
    {
        return Err("K03 matrix identity".into());
    }
    let mut split_time = 0f64;
    let mut split_speed = 0f64;
    let mut carry_jump = 0f64;
    let mut reset_jump = 0f64;
    let mut residual = 0f64;
    let mut reset_time = 0f64;
    let mut local_rows = vec![];
    let mut holds = 0;
    for r in &m.local {
        for l in &r.legs {
            residual = residual.max(l.plan.distance_residual_m.abs() / l.plan.length_m.max(1.));
            if r.reset {
                reset_jump = reset_jump.max(l.velocity_jump_mps)
            } else {
                carry_jump = carry_jump.max(l.velocity_jump_mps)
            }
        }
        if r.scenario == "homogeneous" && !r.reset {
            let a = m
                .local
                .iter()
                .find(|x| {
                    x.scenario == r.scenario
                        && x.owner == r.owner
                        && x.initial_v_mps == r.initial_v_mps
                        && x.split == 1
                        && !x.reset
                })
                .ok_or("missing unsplit")?;
            split_time = split_time.max((a.travel_s - r.travel_s).abs());
            split_speed = split_speed.max((a.exit_v_mps - r.exit_v_mps).abs());
        }
        if r.reset {
            let a = m
                .local
                .iter()
                .find(|x| {
                    x.scenario == r.scenario
                        && x.owner == r.owner
                        && x.initial_v_mps == r.initial_v_mps
                        && x.split == r.split
                        && !x.reset
                })
                .ok_or("missing carry")?;
            reset_time = reset_time.max((a.travel_s - r.travel_s).abs());
        }
        if r.scenario == "parent_stop_hold_restart" {
            if r.legs.len() != 2
                || r.legs[1].entry_s != r.legs[0].exit_s + 12.
                || r.legs[0].plan.exit_v_mps != 0.
                || r.legs[1].plan.initial_v_mps != 0.
                || r.legs[1].parent_leg != Some(0)
            {
                return Err("parent timing".into());
            }
            holds += 1;
        }
        if r.scenario != "homogeneous" || r.split == 8 {
            local_rows.push(json!({"scenario":r.scenario,"owner":r.owner,"preferred_mps":r.mark.speed,"initial_v_mps":r.initial_v_mps,
            "split":r.split,"reset":r.reset,"travel_s":r.travel_s,"exit_v_mps":r.exit_v_mps,"jump_mps":r.legs.iter().map(|l|l.velocity_jump_mps).fold(0.,f64::max)}));
        }
    }
    let mut rows = vec![];
    let mut comparisons = vec![];
    let mut drained = true;
    let mut admissions = 0u64;
    let mut min_p = 1f64;
    let mut gate_stop_v = 0f64;
    for name in ["pulse", "merge_incident", "merge_clear"] {
        let get = |law: &str, step| {
            m.network
                .iter()
                .find(|c| c.name == name && c.law == law && c.physical.config.step_ticks == step)
                .ok_or("missing arm")
        };
        let a = get("P1Pre", 1)?;
        let b = get("GateStop", 1)?;
        drained &= a.physical.released == a.physical.completed
            && b.physical.released == b.physical.completed;
        comparisons.push(
            json!({"name":name,"gate_vs_p1_marked_w1_s":marked_w1(&b.physical,&a.physical),
            "gate_vs_p1_arrival_w1_s":arrival_w1(&b.physical,&a.physical),
            "gate_adjacent_marked_w1_s":marked_w1(&b.physical,&get("GateStop",2)?.physical),
            "gate_coarse_marked_w1_s":marked_w1(&b.physical,&get("GateStop",4)?.physical)}),
        );
        for law in ["P1Pre", "GateStop"] {
            for step in [1, 2, 4] {
                let r = get(law, step)?;
                let p = &r.physical;
                let last = p.samples.last().ok_or("missing final sample")?;
                for g in &r.gates {
                    for e in &g.events {
                        if let Event::Admit { plan, p, .. } = e {
                            admissions += 1;
                            min_p = min_p.min(*p);
                            gate_stop_v = gate_stop_v
                                .max(plan.exit_v_mps.abs())
                                .max(plan.initial_v_mps.abs());
                            residual = residual
                                .max(plan.distance_residual_m.abs() / plan.length_m.max(1.));
                        }
                    }
                }
                rows.push(json!({"name":name,"law":law,"step_ticks":step,"released_veh":p.released as f64/Q as f64,
                "completed_veh":p.completed as f64/Q as f64,"pending_veh":last.pending as f64/Q as f64,
                "resident_veh":last.resident as f64/Q as f64,"drained":p.completed==p.released,
                "mean_completed_age_s":mean(p),"peak_rows":p.peak_rows,"cost":total_cost(r)}));
            }
        }
    }
    let limit_counts = m.limits.iter().fold([0u64; 3], |mut n, x| {
        match x.outcome {
            vt::Outcome::Reached { .. } => n[0] += 1,
            vt::Outcome::Unreachable { .. } => n[1] += 1,
            vt::Outcome::Infeasible { .. } => n[2] += 1,
        }
        n
    });
    let local_gate = split_time <= 1e-8
        && split_speed <= 1e-8
        && carry_jump == 0.
        && gate_stop_v == 0.
        && residual <= 1e-8
        && holds == 4
        && limit_counts == [3, 4, 1];
    Ok(
        json!({"schema":"metroflow_akm3_k03_summary_v0","status":if local_gate&&drained{"SCOPED_GATE_DISCRIMINATOR_PASSED"}else{"BOUNDED_P1_FALLBACK"},
        "model_identity":ID,"scope":m.scope,"local_runs":m.local.len(),"network_runs":m.network.len(),"local_gate":local_gate,
        "split_time_error_s":split_time,"split_speed_error_mps":split_speed,"carry_jump_mps":carry_jump,
        "reset_max_jump_mps":reset_jump,"reset_max_time_delta_s":reset_time,"max_relative_distance_residual":residual,
        "limit_counts_reached_unreachable_infeasible":limit_counts,"parent_holds":holds,
        "gate_admissions":admissions,"gate_min_entry_p":min_p,"gate_max_boundary_speed_mps":gate_stop_v,
        "all_fine_network_drained":drained,"candidate_selected":local_gate&&drained,
        "selected":if local_gate&&drained{ID}else{"akm2-p1-conditional-marked-clock-eta8-v0"},
        "general_network_baseline":"akm2-p1-conditional-marked-clock-eta8-v0","network_rows":rows,
        "network_comparisons":comparisons,"local_rows":local_rows,"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false}),
    )
}
fn physics_bytes(r: &Case) -> Result<Vec<u8>> {
    let mut v = serde_json::to_value(r).map_err(|e| e.to_string())?;
    for g in v["gates"].as_array_mut().ok_or("gate array")? {
        g.as_object_mut().ok_or("gate object")?.remove("cost");
    }
    serde_json::to_vec(&v).map_err(|e| e.to_string())
}
pub fn benchmark() -> Result<Value> {
    use sha2::{Digest, Sha256};
    use std::time::Instant;
    let mut rows = vec![];
    let mut digests = vec![];
    for i in 0..3 {
        for cache in if i % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        } {
            let start = Instant::now();
            let r = run(Geometry::Merge, true, 1, true, cache)?;
            let wall = start.elapsed().as_secs_f64();
            let bytes = physics_bytes(&r)?;
            let digest = format!("{:x}", Sha256::digest(&bytes));
            digests.push(digest.clone());
            rows.push(json!({"pair":i,"cache":cache,"wall_s":wall,"cost":total_cost(&r),"physical_sha256":digest,"completed":r.physical.completed,"peak_rows":r.physical.peak_rows,"serialized_bytes":bytes.len()}));
        }
    }
    let parity = digests.iter().all(|x| x == &digests[0]);
    if !parity {
        return Err("cache changed physics".into());
    }
    let median = |cache: bool| {
        let mut s: Vec<f64> = rows
            .iter()
            .filter(|r| r["cache"].as_bool() == Some(cache))
            .map(|r| r["wall_s"].as_f64().unwrap())
            .collect();
        s.sort_by(f64::total_cmp);
        s[1]
    };
    Ok(
        json!({"schema":"metroflow_akm3_k03_bench_v0","status":"EXACT_CACHE_PARITY","same_physics":parity,"scope":"actual fine mandatory-stop incident merge; run including journal/final ledgers, excludes digest serialization; three paired repetitions",
        "direct_median_s":median(false),"cached_median_s":median(true),"trials":rows,"release_accepted":false}),
    )
}
