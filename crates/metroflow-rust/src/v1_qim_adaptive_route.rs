// Adaptive branch of the native QIM router. Included in v1_qim_route.
use crate::adaptive_policy::{frozen_suffix, gain_margin, SearchScratch};
use crate::v1_qim_adaptive_information::{
    Config as MemoryConfig, InternalState, Mode as MemoryMode,
};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct DecisionPosition {
    tag: u32,
    offset: usize,
    speed: f64,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct AdaptiveWire {
    memory: InternalState,
    positions: BTreeMap<u32, DecisionPosition>,
    pending: std::collections::VecDeque<(f64, Vec<f64>)>,
    source: Option<f64>,
    delays: Vec<f64>,
    decisions: [u64; 5], // keep/switch/policy-no-path/footprint/clock-limit
}
pub(crate) struct AdaptiveRouter {
    wire: AdaptiveWire,
    turns: Vec<Vec<usize>>,
    support: Vec<Vec<usize>>,
    scratch: SearchScratch,
    #[cfg(test)]
    overrides: BTreeMap<u64, Vec<f64>>,
}
/// Earliest announced opening of a sending/receiving movement at or after
/// readiness. The intervals are half-open. Every advance reaches a strictly
/// later closure endpoint, so even overlapping schedules terminate.
fn adaptive_movement_open(mut at: f64, sending: &[(f64,f64,f64)], receiving: &[(f64,f64,f64)]) -> f64 {
    loop {
        let opening = sending.iter().chain(receiving)
            .filter(|&&(start,end,factor)| factor <= 0. && start <= at && at < end)
            .map(|&(_,end,_)| end).fold(at,f64::max);
        if opening == at { return at; }
        at = opening;
    }
}

#[test]
fn adaptive_announced_receiving_and_sending_gate() {
    // Free exit is at t=10, but receiving is closed until 15. Sending then
    // closes at 14 until 20, followed by an overlapping receiving interval.
    let send = [(14.,20.,0.)];
    let recv = [(8.,15.,0.),(18.,23.,0.)];
    assert_eq!(adaptive_movement_open(10., &send, &recv),23.);
    assert_eq!(adaptive_movement_open(23., &send, &recv),23.);
    assert_eq!(adaptive_movement_open(8., &[], &recv),15.);
    assert_eq!(adaptive_movement_open(15., &[], &recv),15.);
    assert_eq!(adaptive_movement_open(10., &[], &[]),10.);
}
impl AdaptiveRouter {
    fn new(router: &QimRouter, cfg: MemoryConfig) -> CoreResult<Self> {
        let turns: Vec<Vec<_>> = router
            .succ
            .iter()
            .map(|r| r.iter().map(|&v| v as usize).collect())
            .collect();
        let support = turns
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let mut s = vec![i];
                s.extend(row);
                for &v in row {
                    s.extend(&turns[v]);
                }
                s.sort_unstable();
                s.dedup();
                s
            })
            .collect();
        Ok(Self {
            wire: AdaptiveWire {
                memory: InternalState::new(cfg).map_err(bad)?,
                positions: BTreeMap::new(),
                pending: Default::default(),
                source: None,
                delays: vec![0.; turns.len()],
                decisions: [0; 5],
            },
            turns,
            support,
            scratch: Default::default(),
            #[cfg(test)]
            overrides: BTreeMap::new(),
        })
    }
    fn local_delay(&self, origin: usize, cell: usize) -> f64 {
        if self.support[origin].binary_search(&cell).is_ok() {
            self.wire.delays[cell]
        } else {
            0.
        }
    }
    /// Free characteristic advances to the downstream boundary; a released delay
    /// and any announced closure wait are applied once, followed by the same stop-line projection.
    fn predict(
        &self,
        road: &V1Road,
        router: &QimRouter,
        path: &[usize],
        k: usize,
        speed: f64,
        t: f64,
    ) -> CoreResult<(f64, f64)> {
        let (mut at, mut v, mut free, mut vf) = (t, speed, 0., speed);
        for (offset, &c) in path.iter().enumerate() {
            let pp = road.qim_free_passage(c, k, v)?;
            let pf = road.qim_free_passage(c, k, vf)?;
            free += pf.elapsed_s;
            vf = pf.exit_speed_m_s;
            at += pp.elapsed_s;
            let receiving = path.get(offset + 1)
                .map_or(&[][..], |&next| router.windows[next].as_slice());
            let observed_wait = self.local_delay(path[0], c);
            let earliest = at + observed_wait;
            let crossing = adaptive_movement_open(earliest, &router.windows[c], receiving);
            v = road.qim_boundary_speed(k, pp.exit_speed_m_s, observed_wait + (crossing - earliest));
            at = crossing;
        }
        Ok((at - t, free))
    }
    fn update_driver(
        &mut self,
        id: u32,
        t: f64,
        p: DecisionPosition,
        road: &V1Road,
        router: &QimRouter,
        ext: &[(Vec<usize>, usize)],
    ) -> CoreResult<()> {
        let path = &road.qim_path_ext(ext, p.tag)[p.offset..];
        let (known, free) = self.predict(
            road,
            router,
            path,
            road.qim_class_ext(ext, p.tag),
            p.speed,
            t,
        )?;
        self.wire
            .memory
            .on_context(id, t, p.tag, known, free)
            .map_err(bad)
    }
}
impl<'a> QimEngine<'a> {
    #[cfg(test)]
    pub(super) fn adaptive_test_observation(&mut self, t: f64, delays: Vec<f64>) {
        let a = self.route.as_mut().unwrap().adaptive.as_mut().unwrap();
        assert_eq!(delays.len(), a.turns.len());
        assert!(
            t.is_finite()
                && t >= self.road_state.t
                && delays.iter().all(|x| x.is_finite() && *x >= 0.)
        );
        a.overrides.insert(t.to_bits(), delays);
    }
    fn adaptive_release(&mut self, t: f64) -> CoreResult<()> {
        let (Some(r), Some(router)) = (&mut self.route, &self.router) else {
            return Ok(());
        };
        let Some(a) = &mut r.adaptive else {
            return Ok(());
        };
        let cfg = r.spec.adaptive.unwrap();
        if r.last_update == t
            && a.wire.source != Some(t)
            && a.wire.pending.back().is_none_or(|(s, _)| *s != t)
        {
            #[cfg(test)]
            let sample = a
                .overrides
                .remove(&t.to_bits())
                .unwrap_or_else(|| r.delay.clone());
            #[cfg(not(test))]
            let sample = r.delay.clone();
            a.wire.pending.push_back((t, sample));
        }
        while a
            .wire
            .pending
            .front()
            .is_some_and(|(s, _)| s + cfg.latency_s <= t)
        {
            let (source, delays) = a.wire.pending.pop_front().unwrap();
            if source + cfg.latency_s != t {
                return Err(bad("missed adaptive report release"));
            }
            a.wire.source = Some(source);
            a.wire.delays = delays;
            let positions = std::mem::take(&mut a.wire.positions);
            for (&id, &p) in &positions {
                a.update_driver(id, t, p, self.road, router, &self.road_state.extra_routes)?;
            }
            a.wire.positions = positions;
        }
        Ok(())
    }
    pub(super) fn adaptive_begin(&mut self, id: u32, t: f64) -> CoreResult<()> {
        let r = self.route.as_mut().unwrap();
        let a = r.adaptive.as_mut().unwrap();
        let tag = self.vtrips[id as usize].tag;
        let k = self.road.qim_class_ext(&self.road_state.extra_routes, tag);
        let p = DecisionPosition {
            tag,
            offset: 0,
            speed: self.road.qim_entry_speed(k),
        };
        a.wire.memory.begin_trip(id, t, 0, tag).map_err(bad)?;
        a.wire.positions.insert(id, p);
        a.update_driver(
            id,
            t,
            p,
            self.road,
            self.router.as_ref().unwrap(),
            &self.road_state.extra_routes,
        )?;
        Ok(())
    }
    pub(super) fn adaptive_entry(
        &mut self,
        id: u32,
        j: usize,
        t: f64,
        departure: bool,
    ) -> CoreResult<()> {
        if self.vtrips[id as usize].mode != 0 {
            return Ok(());
        }
        let ext = self.road_state.extra_routes.clone();
        let (tag, k, speed, slot) = if departure {
            let tag = self.vtrips[id as usize].tag;
            let class = self.road.qim_class_ext(&ext, tag);
            (tag, 0, self.road.qim_entry_speed(class), None)
        } else {
            let cell = &self.road_state.cells[j];
            let slot = cell
                .queue
                .iter()
                .rposition(|a| a.id == id)
                .ok_or_else(|| bad("adaptive entry missing resident atom"))?;
            let atom = cell.queue[slot];
            if atom.enter != t || (slot == 0 && cell.head_claim) {
                return Err(bad(
                    "adaptive route update has stale entry or an outstanding footprint claim",
                ));
            }
            let speed = self
                .road_state
                .adaptive_free
                .as_ref()
                .and_then(|m| m.get(&id))
                .ok_or_else(|| bad("adaptive entry lacks speed mark"))?[0];
            (atom.tag, atom.offset as usize, speed, Some(slot))
        };
        let class = self.road.qim_class_ext(&ext, tag);
        let path = self.road.qim_path_ext(&ext, tag);
        if path.get(k) != Some(&j) || self.vtrips[id as usize].tag != tag {
            return Err(bad("adaptive entry route mismatch"));
        }
        let router = self.router.as_ref().unwrap();
        let r = self.route.as_mut().unwrap();
        let a = r.adaptive.as_mut().unwrap();
        let p = DecisionPosition {
            tag,
            offset: k,
            speed,
        };
        a.update_driver(id, t, p, self.road, router, &ext)?;
        a.wire.positions.insert(id, p);
        if k + 1 >= path.len() || (!departure && !r.spec.enroute) {
            return Ok(());
        }
        if !departure && !a.wire.memory.attempt(id, t).map_err(bad)? {
            r.counters[7] += 1;
            a.wire.decisions[4] += 1;
            return Ok(());
        }
        if departure {
            r.counters[9] += 1;
            r.counters[1] += 1;
        } else {
            r.counters[3] += 1;
        }
        let activity = a.wire.memory.activity_at(id, t).map_err(bad)?;
        let cfg = r.spec.adaptive.unwrap();
        let (old, free) = a.predict(self.road, router, &path[k..], class, speed, t)?;
        let mut costs = router.free.clone();
        for &c in &a.support[j] {
            costs[c] += a.wire.delays[c];
        }
        let mut forbidden = vec![false; router.cells()];
        for &past in &path[..=k] {
            for (v, &head) in router.head.iter().enumerate() {
                if head == router.tail[past] {
                    forbidden[v] = true;
                }
            }
        }
        let best = frozen_suffix(
            &a.turns,
            &costs,
            j,
            *path.last().unwrap(),
            &forbidden,
            &mut a.scratch,
        );
        r.counters[5] += a.scratch.last_search_work().0;
        let Some((_, new_path)) = best else {
            a.wire.decisions[2] += 1;
            return Ok(());
        };
        let (new, _) = a.predict(self.road, router, &new_path, class, speed, t)?;
        let need =
            (r.spec.abs_gain.max(r.spec.rel_gain * old)) * (1. + cfg.kappa * (1. - activity));
        let information_t = a.wire.source.unwrap_or(0.);
        let accepted = new_path != path[k..]
            && gain_margin(
                old,
                new,
                activity,
                cfg.kappa,
                r.spec.abs_gain,
                r.spec.rel_gain,
            ) >= 0.;
        let fits = self.route_fits(&new_path, class);
        let reason = if !accepted {
            "kept_guard_or_same"
        } else if !fits {
            "kept_storage"
        } else {
            "switched"
        };
        let orig = self
            .route
            .as_ref()
            .unwrap()
            .trips
            .get(&id)
            .map_or(tag, |x| x.orig_tag);
        let mut selected = tag;
        if accepted && fits {
            let mut full = path[..k].to_vec();
            full.extend_from_slice(&new_path);
            selected = self.route_intern(full, class, orig);
            let r = self.route.as_mut().unwrap();
            let a = r.adaptive.as_mut().unwrap();
            let tr = r.trips.entry(id).or_insert(TripRoute {
                orig_tag: orig,
                departure: false,
                enroute: 0,
                last_switch: f64::NAN,
            });
            if departure {
                tr.departure = true;
                r.counters[2] += 1;
            } else {
                a.wire.memory.propose(id, t, selected).map_err(bad)?;
                a.wire.memory.accept_switch(id, t, selected).map_err(bad)?;
                tr.enroute += 1;
                r.counters[4] += 1;
                self.road_state.cells[j].queue[slot.unwrap()].tag = selected;
            }
            tr.last_switch = t;
            self.vtrips[id as usize].tag = selected;
            let p = DecisionPosition {
                tag: selected,
                offset: k,
                speed,
            };
            a.wire.positions.insert(id, p);
            a.update_driver(
                id,
                t,
                p,
                self.road,
                self.router.as_ref().unwrap(),
                &self.road_state.extra_routes,
            )?;
            a.wire.decisions[1] += 1;
        } else {
            let r = self.route.as_mut().unwrap();
            let a = r.adaptive.as_mut().unwrap();
            if !fits && accepted {
                a.wire.decisions[3] += 1;
                r.counters[10] += 1;
            } else {
                a.wire.decisions[0] += 1;
            }
        }
        let mut meta = None;
        if let Some(probe) = self
            .route
            .as_ref()
            .unwrap()
            .probes
            .as_ref()
            .filter(|p| p.wants(t, reason == "switched"))
        {
            meta = Some((
                probe.records.len(),
                serde_json::json!({"phase":if departure{"offer"}else{"link_entry"},"current_cell":j,
                "current_offset":k,"entry_speed_m_s":speed,"activity":activity,"released_at_s":self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.source.map(|s|s+cfg.latency_s),"prepared_source_s":self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.source,
                "source_kind":if self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.source.is_some() {"released"}else{"static_prior"},
                "available_delay_s":self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.delays[j],"current_tag":tag}),
            ));
        }
        self.record_route_probe(RouteProbeEvent {
            id,
            t,
            information_t,
            planned_tag: tag,
            selected_tag: selected,
            planned: &path[k..],
            planned_cost: old,
            planned_delay: (old - free).max(0.),
            candidate: Some((new, &new_path)),
            need,
            decision: reason,
        });
        if let Some((slot, metadata)) = meta {
            if let Some(record) = self
                .route
                .as_mut()
                .unwrap()
                .probes
                .as_mut()
                .and_then(|p| p.records.get_mut(slot))
            {
                record.adaptive_context = Some(metadata);
            }
        }
        Ok(())
    }
    fn adaptive_moves(&mut self, moves: &[QimEvent]) -> CoreResult<()> {
        let mut rows: Vec<_> = moves.iter().map(|e| (e.end, e.atom.id, e.to)).collect();
        rows.extend(
            self.road_state
                .adaptive_entries
                .iter()
                .map(|&(id, c, t)| (t, id, Some(c))),
        );
        rows.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (t, id, to) in rows {
            if self.vtrips[id as usize].mode != 0 {
                continue;
            }
            if let Some(j) = to {
                self.adaptive_entry(id, j as usize, t, false)?;
            } else {
                let a = self.route.as_mut().unwrap().adaptive.as_mut().unwrap();
                a.wire.memory.absorb(id, t).map_err(bad)?;
                a.wire.positions.remove(&id);
            }
        }
        Ok(())
    }
}

impl QimEngine<'_> {
    /// Passive readout of the committed left trace at a reporting boundary.
    pub(super) fn adaptive_frame(&self) -> Option<serde_json::Value> {
        let r=self.route.as_ref()?;
        let a=r.adaptive.as_ref()?;
        let mut bins=[0u64;10];
        let (mut sum,mut lo,mut hi)=(0.,1.0f64,0.0f64);
        let mut observed=0u64;
        for &id in a.wire.positions.keys() {
            if let Some(x)=a.wire.memory.activity_snapshot(id,self.road_state.t) {
                bins[((x*10.) as usize).min(9)]+=1;
                observed+=1;
                sum+=x; lo=lo.min(x); hi=hi.max(x);
            }
        }
        Some(serde_json::json!({"active_count":a.wire.positions.len(),"observed_count":observed,
            "activity_mean":(observed>0).then(||sum/observed as f64),
            "activity_min":(observed>0).then_some(lo),"activity_max":(observed>0).then_some(hi),
            "activity_histogram":bins,"histogram_bin_width":0.1,
            "source_time_s":a.wire.source,"enroute_evaluations":r.counters[3],
            "enroute_switches":r.counters[4],"settled_labels":r.counters[5],
            "keep_switch_policy_no_path_storage_clock":a.wire.decisions}))
    }
}
