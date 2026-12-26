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
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
#[derive(serde::Serialize, serde::Deserialize)]
struct AdaptiveWire {
    memory: InternalState,
    positions: BTreeMap<u32, DecisionPosition>,
    pending: std::collections::VecDeque<(f64, Vec<f64>)>,
    source: Option<f64>,
    delays: Vec<f64>,
    decisions: [u64; 5], // keep/switch/policy-no-path/footprint/clock-limit
    /// Causal released storage fields (empty & omitted from wire unless `route_spillback=causal`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    occ_ratio: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    free_storage_m: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    detour_load_m: Vec<f64>,
    #[serde(default, skip_serializing_if = "std::collections::VecDeque::is_empty")]
    pending_storage: std::collections::VecDeque<(f64, Vec<f64>, Vec<f64>)>,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    window_switches: u32,
}
const ADAPTIVE_PASSAGE_MEMO_LEN: usize = 65_536;

#[derive(Clone, Copy, Default)]
struct AdaptivePassageMemoSlot {
    road_ptr: usize,
    v_bits: u64,
    elapsed_bits: u64,
    exit_bits: u64,
    cell_plus1: u32,
    class: u8,
}

#[derive(Clone, Copy, Debug, Default)]
struct AdaptiveGateDiag {
    dep_skipped_disabled: u64,
    gate_a_closure_wait_low: u64,
    gate_a_no_active_closure: u64,
    gate_b_in_closure_trunk: u64,
    gate_b_origin_congested: u64,
    gate_b_target_congested: u64,
    gate_c_window_cap: u64,
    search_candidates_found: u64,
    search_no_path: u64,
    post_gain_or_admissible_rejected: u64,
    turn_or_closure_safety_rejected: u64,
    safety_storage_rejected: u64,
    actual_switches_departure: u64,
    actual_switches_enroute: u64,
}

impl AdaptiveGateDiag {
    fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "dep_skipped_disabled": self.dep_skipped_disabled,
            "gate_a_closure_wait_low": self.gate_a_closure_wait_low,
            "gate_a_no_active_closure": self.gate_a_no_active_closure,
            "gate_b_in_closure_trunk": self.gate_b_in_closure_trunk,
            "gate_b_origin_congested": self.gate_b_origin_congested,
            "gate_b_target_congested": self.gate_b_target_congested,
            "gate_c_window_cap": self.gate_c_window_cap,
            "search_candidates_found": self.search_candidates_found,
            "search_no_path": self.search_no_path,
            "post_gain_or_admissible_rejected": self.post_gain_or_admissible_rejected,
            "turn_or_closure_safety_rejected": self.turn_or_closure_safety_rejected,
            "safety_storage_rejected": self.safety_storage_rejected,
            "actual_switches_departure": self.actual_switches_departure,
            "actual_switches_enroute": self.actual_switches_enroute,
        })
    }
}

pub(crate) struct AdaptiveRouter {
    wire: AdaptiveWire,
    turns: Vec<Vec<usize>>,
    support: Vec<Vec<usize>>,
    scratch: SearchScratch,
    td_scratch: QimSearchScratch,
    spillback: bool,
    gate_diag: AdaptiveGateDiag,
    trunk_key: Vec<usize>,
    closure_trunk: Vec<bool>,
    cells_by_head: Vec<Vec<usize>>,
    cells_head_unmapped: Vec<usize>,
    costs_buf: Vec<f64>,
    forbidden_buf: Vec<bool>,
    passage_memo: Vec<AdaptivePassageMemoSlot>,
    #[cfg(test)]
    overrides: BTreeMap<u64, Vec<f64>>,
}
fn active_closure_cells(router: &QimRouter, t: f64) -> Vec<usize> {
    let mut out = Vec::new();
    for c in 0..router.cells() {
        if router.windows[c]
            .iter()
            .any(|&(w0, w1, f)| f <= 0.0 && w0 <= t && t < w1 + 1800.0)
        {
            out.push(c);
        }
    }
    out
}
fn splitmix_unit(mut z: u64) -> f64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 11) as f64 / ((1u64 << 53) as f64)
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
    fn new(router: &QimRouter, cfg: MemoryConfig, spillback: bool) -> CoreResult<Self> {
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
        let n = turns.len();
        let (occ_ratio, free_storage_m, detour_load_m) = if spillback {
            (vec![0.; n], router.storage.clone(), vec![0.; n])
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        let num_head_nodes = router
            .head
            .iter()
            .chain(&router.tail)
            .filter(|&&x| x != u32::MAX)
            .copied()
            .max()
            .map_or(0, |m| m as usize + 1);
        let mut cells_by_head = vec![Vec::new(); num_head_nodes];
        let mut cells_head_unmapped = Vec::new();
        for (v, &head) in router.head.iter().enumerate() {
            if head == u32::MAX {
                cells_head_unmapped.push(v);
            } else {
                cells_by_head[head as usize].push(v);
            }
        }
        Ok(Self {
            wire: AdaptiveWire {
                memory: InternalState::new(cfg).map_err(bad)?,
                positions: BTreeMap::new(),
                pending: Default::default(),
                source: None,
                delays: vec![0.; n],
                decisions: [0; 5],
                occ_ratio,
                free_storage_m,
                detour_load_m,
                pending_storage: Default::default(),
                window_switches: 0,
            },
            turns,
            support,
            scratch: Default::default(),
            td_scratch: router.new_scratch(),
            spillback,
            gate_diag: AdaptiveGateDiag::default(),
            trunk_key: Vec::new(),
            closure_trunk: vec![false; n],
            cells_by_head,
            cells_head_unmapped,
            costs_buf: Vec::with_capacity(n),
            forbidden_buf: Vec::with_capacity(n),
            passage_memo: Vec::new(),
            #[cfg(test)]
            overrides: BTreeMap::new(),
        })
    }
    /// Lazily build causal static-catalog closure feeder/discharge trunk (2,800 m upstream
    /// + 350 m downstream along every static baseline route crossing any active closed cell).
    fn ensure_closure_trunk(&mut self, road: &V1Road, router: &QimRouter, active: &[usize]) {
        if self.trunk_key == active {
            return;
        }
        let n = router.cells();
        self.closure_trunk.clear();
        self.closure_trunk.resize(n, false);
        for &c in active {
            if c < n {
                self.closure_trunk[c] = true;
            }
        }
        if !active.is_empty() {
            let n_static = road.qim_route_count();
            for tag in 0..n_static {
                let p = road.qim_path_ext(&[], tag as u32);
                for (idx, &cell) in p.iter().enumerate() {
                    if active.binary_search(&cell).is_ok() {
                        self.closure_trunk[cell] = true;
                        let mut up_m = 0.0;
                        let mut j = idx;
                        while j > 0 {
                            j -= 1;
                            let pc = p[j];
                            self.closure_trunk[pc] = true;
                            up_m += router.length[pc];
                            if up_m > 2800.0 {
                                break;
                            }
                        }
                        let mut dn_m = 0.0;
                        for &nc in &p[(idx + 1)..] {
                            self.closure_trunk[nc] = true;
                            dn_m += router.length[nc];
                            if dn_m > 350.0 {
                                break;
                            }
                        }
                    }
                }
            }
        }
        self.trunk_key.clear();
        self.trunk_key.extend_from_slice(active);
    }
    fn local_delay(&self, origin: usize, cell: usize) -> f64 {
        if self.spillback || self.support[origin].binary_search(&cell).is_ok() {
            self.wire.delays[cell]
        } else {
            0.
        }
    }
    #[inline]
    fn cached_free_passage(
        &mut self,
        road: &V1Road,
        c: usize,
        k: usize,
        v: f64,
    ) -> CoreResult<(f64, f64)> {
        let Ok(c32) = u32::try_from(c) else {
            let p = road.qim_free_passage(c, k, v)?;
            return Ok((p.elapsed_s, p.exit_speed_m_s));
        };
        if c32 == u32::MAX || k > u8::MAX as usize {
            let p = road.qim_free_passage(c, k, v)?;
            return Ok((p.elapsed_s, p.exit_speed_m_s));
        }
        let road_ptr = road as *const V1Road as usize;
        let cell_plus1 = c32 + 1;
        let class_u8 = k as u8;
        let v_bits = v.to_bits();
        if self.passage_memo.len() != ADAPTIVE_PASSAGE_MEMO_LEN {
            self.passage_memo
                .resize(ADAPTIVE_PASSAGE_MEMO_LEN, AdaptivePassageMemoSlot::default());
        }
        let mut h = v_bits
            ^ ((cell_plus1 as u64) << 32)
            ^ (class_u8 as u64)
            ^ (road_ptr as u64).rotate_left(17);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let idx = ((h ^ (h >> 31)) as usize) & (ADAPTIVE_PASSAGE_MEMO_LEN - 1);
        let slot = self.passage_memo[idx];
        if slot.cell_plus1 == cell_plus1
            && slot.class == class_u8
            && slot.v_bits == v_bits
            && slot.road_ptr == road_ptr
        {
            return Ok((
                f64::from_bits(slot.elapsed_bits),
                f64::from_bits(slot.exit_bits),
            ));
        }
        let p = road.qim_free_passage(c, k, v)?;
        self.passage_memo[idx] = AdaptivePassageMemoSlot {
            road_ptr,
            v_bits,
            elapsed_bits: p.elapsed_s.to_bits(),
            exit_bits: p.exit_speed_m_s.to_bits(),
            cell_plus1,
            class: class_u8,
        };
        Ok((p.elapsed_s, p.exit_speed_m_s))
    }
    /// Free characteristic advances to the downstream boundary; a released delay
    /// and any announced closure wait are applied once, followed by the same stop-line projection.
    fn predict_detailed(
        &mut self,
        road: &V1Road,
        router: &QimRouter,
        path: &[usize],
        k: usize,
        speed: f64,
        t: f64,
    ) -> CoreResult<(f64, f64, f64)> {
        let (mut at, mut v, mut free, mut vf, mut closure_wait) = (t, speed, 0., speed, 0.);
        for (offset, &c) in path.iter().enumerate() {
            let (pp_elapsed, pp_exit) = self.cached_free_passage(road, c, k, v)?;
            let (pf_elapsed, pf_exit) = if v.to_bits() == vf.to_bits() {
                (pp_elapsed, pp_exit)
            } else {
                self.cached_free_passage(road, c, k, vf)?
            };
            free += pf_elapsed;
            vf = pf_exit;
            at += pp_elapsed;
            let receiving = path.get(offset + 1)
                .map_or(&[][..], |&next| router.windows[next].as_slice());
            let observed_wait = self.local_delay(path[0], c);
            let earliest = at + observed_wait;
            let crossing = adaptive_movement_open(earliest, &router.windows[c], receiving);
            let cw = crossing - earliest;
            closure_wait += cw;
            v = road.qim_boundary_speed(k, pp_exit, observed_wait + cw);
            at = crossing;
        }
        Ok((at - t, free, closure_wait))
    }
    fn predict(
        &mut self,
        road: &V1Road,
        router: &QimRouter,
        path: &[usize],
        k: usize,
        speed: f64,
        t: f64,
    ) -> CoreResult<(f64, f64)> {
        let (tot, free, _) = self.predict_detailed(road, router, path, k, speed, t)?;
        Ok((tot, free))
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
            if a.spillback {
                let n = router.cells();
                let scale = self.road_state.scale;
                let mut occ = Vec::with_capacity(n);
                let mut free_m = Vec::with_capacity(n);
                for c in 0..n {
                    let cap_m = router.storage[c] * scale;
                    let used_m = self.road.qim_cell_used_storage_m(&self.road_state, c);
                    occ.push(if cap_m > 0. { (used_m / cap_m).clamp(0., 1.) } else { 0. });
                    free_m.push((cap_m - used_m).max(0.));
                }
                a.wire.pending_storage.push_back((t, occ, free_m));
            }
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
            if a.spillback {
                if let Some((st_src, occ, free_m)) = a.wire.pending_storage.pop_front() {
                    if st_src != source {
                        return Err(bad("adaptive storage release misaligned with delay release"));
                    }
                    a.wire.occ_ratio = occ;
                    a.wire.free_storage_m = free_m;
                    a.wire.detour_load_m.fill(0.0);
                    a.wire.window_switches = 0;
                }
            }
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
        if departure && !r.spec.dep_route {
            a.gate_diag.dep_skipped_disabled += 1;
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
        let activity = if r.spec.enroute_hyst {
            a.wire.memory.activity_at(id, t).map_err(bad)?
        } else {
            1.0
        };
        let cfg = r.spec.adaptive.unwrap();
        let (old, free, closure_wait_s) =
            a.predict_detailed(self.road, router, &path[k..], class, speed, t)?;
        let fp = router.footprint.get(class).copied().unwrap_or(5.0).max(1.0);
        let (eff_abs, eff_rel) = if a.spillback && r.spec.enroute_hyst {
            // Deterministic driver-cohort dispersion to prevent synchronous herd switching.
            let u = splitmix_unit(
                u64::from(id)
                    ^ t.to_bits().wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    ^ cfg.seed.wrapping_mul(0xbf58_476d_1ce4_e5b9),
            );
            let scale_d = 1.0 + 1.5 * u;
            (r.spec.abs_gain * scale_d, r.spec.rel_gain * scale_d)
        } else {
            (r.spec.abs_gain, r.spec.rel_gain)
        };
        let target_cell = *path.last().unwrap();
        let mut active_closed = Vec::new();
        if a.spillback {
            active_closed = active_closure_cells(router, t);
            let delay_trigger = r.spec.spillback_upstream
                && !departure
                && !active_closed.is_empty()
                && (old - free) >= 3.0 * eff_abs;
            // Gate A: announced-closure exposure only (or severe spillback delay in opt-in causal_upstream).
            if closure_wait_s < eff_abs && !delay_trigger {
                a.gate_diag.gate_a_closure_wait_low += 1;
                a.wire.decisions[0] += 1;
                return Ok(());
            }
            if active_closed.is_empty() {
                a.gate_diag.gate_a_no_active_closure += 1;
                a.wire.decisions[0] += 1;
                return Ok(());
            }
            a.ensure_closure_trunk(self.road, router, &active_closed);
            // Gate B: no cross-switching inside single-FIFO trunk or congested endpoints.
            let j_occ = a.wire.occ_ratio.get(j).copied().unwrap_or(0.0);
            let t_occ = a.wire.occ_ratio.get(target_cell).copied().unwrap_or(0.0);
            let (j_occ_cap, j_del_cap, t_occ_cap, t_del_cap) = if r.spec.spillback_upstream {
                (0.55, 60.0, 0.70, 120.0)
            } else {
                (0.25, 10.0, 0.35, 20.0)
            };
            if !r.spec.spillback_upstream && !departure && a.closure_trunk[j] {
                a.gate_diag.gate_b_in_closure_trunk += 1;
                a.wire.decisions[0] += 1;
                return Ok(());
            }
            if j_occ > j_occ_cap || a.wire.delays[j] > j_del_cap {
                a.gate_diag.gate_b_origin_congested += 1;
                a.wire.decisions[0] += 1;
                return Ok(());
            }
            if t_occ > t_occ_cap || a.wire.delays[target_cell] > t_del_cap {
                a.gate_diag.gate_b_target_congested += 1;
                a.wire.decisions[0] += 1;
                return Ok(());
            }
            // Gate C: per-window global cohort rate cap across active closures.
            if r.spec.enroute_cap {
                let mult = if r.spec.spillback_upstream { 16 } else { 3 };
                let max_win_switches = (mult * active_closed.len()) as u32;
                if a.wire.window_switches >= max_win_switches {
                    a.gate_diag.gate_c_window_cap += 1;
                    a.wire.decisions[0] += 1;
                    return Ok(());
                }
            }
        }
        let need = (eff_abs.max(eff_rel * old)) * (1. + cfg.kappa * (1. - activity));
        let mut on_old = Vec::new();
        let mut admissible = Vec::new();
        let best = if a.spillback {
            let n = router.cells();
            on_old.resize(n, false);
            for &c in &path[k..] {
                on_old[c] = true;
            }
            admissible.resize(n, true);
            let mut costs = Vec::with_capacity(n);
            let scale = self.road_state.scale;
            let win_s = r.spec.update_s;
            for c in 0..n {
                let base_free = router.free_time(c, class);
                let delay_rel = a.wire.delays[c];
                if c == j || c == target_cell {
                    costs.push(base_free + delay_rel);
                    continue;
                }
                // Dedicated bus-only ROW cells (>= bus_only_from) are strictly inadmissible to general traffic.
                if router.bus_only_from.is_some_and(|n0| c >= n0) {
                    admissible[c] = false;
                    costs.push(1.0e9);
                    continue;
                }
                // Every interior cell MUST stay outside active closures (and outside the 2.8 km trunk in default causal mode).
                if active_closed.binary_search(&c).is_ok()
                    || (!r.spec.spillback_upstream && a.closure_trunk[c])
                {
                    admissible[c] = false;
                    costs.push(1.0e9);
                    continue;
                }
                if on_old[c] {
                    costs.push(base_free + delay_rel);
                    continue;
                }
                let cap_m = (router.storage[c] * scale).max(fp);
                let rho_rel = a.wire.occ_ratio.get(c).copied().unwrap_or(0.0);
                let free_m = a.wire.free_storage_m.get(c).copied().unwrap_or(cap_m);
                let load_m = a.wire.detour_load_m.get(c).copied().unwrap_or(0.0);
                let mu_eff = router
                    .mu(c, t, scale)
                    .min(router.receive_rate(c, t, scale));
                let flow_budget_m = (0.10 * mu_eff * win_s * fp).max(fp);
                let reserve_m = (0.40 * cap_m).min((cap_m - fp).max(0.0));
                let storage_ok = (free_m - (load_m + fp)) >= reserve_m;
                let ok = rho_rel <= 0.25
                    && delay_rel <= 10.0
                    && storage_ok
                    && (load_m + fp) <= flow_budget_m;
                admissible[c] = ok;
                if !ok {
                    costs.push(1.0e9);
                } else {
                    let disp = (load_m / flow_budget_m) * base_free.max(10.0) * 3.0;
                    costs.push(base_free + delay_rel + disp);
                }
            }
            let banned: Vec<u32> = path[..=k].iter().map(|&c| router.tail[c]).collect();
            let bound = (old - need + 1e-9).max(0.0);
            let (found, settled) = router.td_path_with_scratch(
                &mut a.td_scratch,
                &costs,
                j,
                target_cell,
                t,
                &banned,
                bound,
            );
            r.counters[5] += settled as u64;
            found
        } else {
            a.costs_buf.clear();
            a.costs_buf.extend_from_slice(&router.free);
            for &c in &a.support[j] {
                a.costs_buf[c] += a.wire.delays[c];
            }
            let n_cells = router.cells();
            a.forbidden_buf.clear();
            a.forbidden_buf.resize(n_cells, false);
            if let Some(n0) = router.bus_only_from {
                for slot in a.forbidden_buf.iter_mut().skip(n0) {
                    *slot = true;
                }
            }
            for &past in &path[..=k] {
                let tail_node = router.tail[past];
                if tail_node == u32::MAX {
                    for &v in &a.cells_head_unmapped {
                        a.forbidden_buf[v] = true;
                    }
                } else if let Some(entering) = a.cells_by_head.get(tail_node as usize) {
                    for &v in entering {
                        a.forbidden_buf[v] = true;
                    }
                }
            }
            let found = frozen_suffix(
                &a.turns,
                &a.costs_buf,
                j,
                target_cell,
                &a.forbidden_buf,
                &mut a.scratch,
            );
            r.counters[5] += a.scratch.last_search_work().0;
            found
        };
        let Some((_, new_path)) = best else {
            a.gate_diag.search_no_path += 1;
            a.wire.decisions[2] += 1;
            return Ok(());
        };
        a.gate_diag.search_candidates_found += 1;
        let (new, _) = a.predict(self.road, router, &new_path, class, speed, t)?;
        let information_t = a.wire.source.unwrap_or(0.);
        let mut accepted = new_path != path[k..]
            && gain_margin(old, new, activity, cfg.kappa, eff_abs, eff_rel) >= 0.;
        let mut safety_turn_or_closure_fail = false;
        if accepted {
            let turns_ok = (k == 0 || a.turns[path[k - 1]].contains(&new_path[0]))
                && new_path.windows(2).all(|w| a.turns[w[0]].contains(&w[1]));
            if !turns_ok || new_path.last() != Some(&target_cell) {
                accepted = false;
                safety_turn_or_closure_fail = true;
            }
        }
        if accepted && a.spillback {
            // Post-search full-path check: zero closed cells, every interior cell admissible.
            if new_path.iter().any(|&c| active_closed.binary_search(&c).is_ok()) {
                accepted = false;
                safety_turn_or_closure_fail = true;
            } else if new_path.len() > 2 {
                for &c in &new_path[1..(new_path.len() - 1)] {
                    if !admissible[c] {
                        accepted = false;
                        break;
                    }
                }
            }
        }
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
            let mut full = Vec::with_capacity(k + new_path.len());
            full.extend_from_slice(&path[..k]);
            full.extend_from_slice(&new_path);
            drop(ext);
            selected = self.route_intern(full, class, orig);
            let r = self.route.as_mut().unwrap();
            let a = r.adaptive.as_mut().unwrap();
            if a.spillback {
                a.wire.window_switches = a.wire.window_switches.saturating_add(1);
                for &c in new_path.iter().skip(1) {
                    if !on_old[c] {
                        if let Some(slot_m) = a.wire.detour_load_m.get_mut(c) {
                            *slot_m += fp;
                        }
                    }
                }
            }
            let tr = r.trips.entry(id).or_insert(TripRoute {
                orig_tag: orig,
                departure: false,
                enroute: 0,
                last_switch: f64::NAN,
            });
            if departure {
                tr.departure = true;
                r.counters[2] += 1;
                a.gate_diag.actual_switches_departure += 1;
            } else {
                a.wire.memory.propose(id, t, selected).map_err(bad)?;
                a.wire.memory.accept_switch(id, t, selected).map_err(bad)?;
                tr.enroute += 1;
                r.counters[4] += 1;
                a.gate_diag.actual_switches_enroute += 1;
                let q_slot = slot.unwrap();
                let old_atom = self.road_state.cells[j].queue[q_slot];
                self.road_state.cells[j].queue[q_slot].tag = selected;
                self.step_scratch.cg_scratch.on_in_place_tag_switch(
                    self.road,
                    &mut self.road_state,
                    j,
                    &old_atom,
                    selected,
                );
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
                a.gate_diag.safety_storage_rejected += 1;
                a.wire.decisions[3] += 1;
                r.counters[10] += 1;
            } else {
                if safety_turn_or_closure_fail {
                    a.gate_diag.turn_or_closure_safety_rejected += 1;
                } else {
                    a.gate_diag.post_gain_or_admissible_rejected += 1;
                }
                a.wire.decisions[0] += 1;
            }
        }
        if self
            .route
            .as_ref()
            .and_then(|r| r.probes.as_ref())
            .is_some_and(|p| p.wants(t, reason == "switched"))
        {
            let planned_owned = self.road.qim_path_ext(&self.road_state.extra_routes, tag)[k..].to_vec();
            let slot = self.route.as_ref().unwrap().probes.as_ref().unwrap().records.len();
            let metadata = serde_json::json!({"phase":if departure{"offer"}else{"link_entry"},"current_cell":j,
                "current_offset":k,"entry_speed_m_s":speed,"activity":activity,"released_at_s":self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.source.map(|s|s+cfg.latency_s),"prepared_source_s":self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.source,
                "source_kind":if self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.source.is_some() {"released"}else{"static_prior"},
                "available_delay_s":self.route.as_ref().unwrap().adaptive.as_ref().unwrap().wire.delays[j],"current_tag":tag});
            self.record_route_probe(RouteProbeEvent {
                id,
                t,
                information_t,
                planned_tag: tag,
                selected_tag: selected,
                planned: &planned_owned,
                planned_cost: old,
                planned_delay: (old - free).max(0.),
                candidate: Some((new, &new_path)),
                need,
                decision: reason,
            });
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
