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
