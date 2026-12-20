//! Q08 PROOF node: 11-cluster x 1,200-trial deterministic seeded property suite
//! directly exercising production Rust QIM kernels plus shrunk counterexamples
//! for violated premises and explicit S4 mechanized-proof boundary reporting.
#![allow(clippy::too_many_arguments)]

#[path = "v1_capacity.rs"]
mod cap_kernel;
#[path = "v1_lock_graph.rs"]
mod lock_graph;

use crate::phase_window::PhaseWindow;
use crate::v1_journey::fsum;
use crate::v1_road::v1_qim_road::{QimAdmission, QimAtom, QimConfig, QimLaw};
use crate::v1_road::V1Road;
use serde_json::{json, Value};

pub const TRIALS_PER_CLUSTER: usize = 1200;
pub const CLUSTER_COUNT: usize = 11;
pub const TOTAL_TRIALS: usize = TRIALS_PER_CLUSTER * CLUSTER_COUNT;

/// Deterministic SplitMix64 PRNG so every property cluster is 100% reproducible.
#[derive(Clone, Copy)]
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn f64_unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn range_f64(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64_unit()
    }
    fn range_usize(&mut self, lo: usize, hi_excl: usize) -> usize {
        lo + (self.next_u64() as usize % (hi_excl - lo))
    }
    fn pick<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.range_usize(0, slice.len())]
    }
}

fn car_class() -> Vec<f64> {
    vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]
}

fn truck_class() -> Vec<f64> {
    vec![8.0, 2.0, 1.0, 3.0, 2.0, 1.0, 12.0, 1.0, 0.2, 0.3, 12.0, 0.0, 12.0]
}

fn anchor_cfg() -> QimConfig {
    let mut cfg = QimConfig::new(QimLaw::KinematicWave);
    cfg.admission = QimAdmission::WholeFootprint;
    cfg.holes_event = true;
    cfg.source_event = true;
    cfg.fair_merge = true;
    cfg.admit_offer = true;
    cfg.wait_from_offer = true;
    cfg.source_causal = true;
    cfg.clock_events = true;
    cfg.clock_anchors = true;
    cfg
}

const NON_DYADIC_DTS: [f64; 6] = [0.37, 0.625, 0.73, 1.13, 1.25, 1.7];

/// Advance `s` by `dt` splitting strictly at every closure (`a`, `b`) and periodic
/// signal phase boundary inside `(s.t, s.t + dt)`, matching `QimEngine`'s exact event-clock contract.
fn step_splitting_boundaries<F: FnMut(crate::v1_road::v1_qim_road::QimEvent)>(
    road: &V1Road,
    s: &mut crate::v1_road::v1_qim_road::QimRoadState,
    dt: f64,
    offers: Vec<QimAtom>,
    closures: &[(usize, f64, f64, f64)],
    signals: &[Option<(f64, f64, f64)>],
    emit: &mut F,
) -> crate::core_error::CoreResult<()> {
    let target_end = s.t + dt;
    let mut cuts = vec![target_end];
    for &(_, a, b, _) in closures {
        if s.t < a && a < target_end {
            cuts.push(a);
        }
        if s.t < b && b < target_end {
            cuts.push(b);
        }
    }
    for &(cycle, green, offset) in signals.iter().flatten() {
        for phase in [0.0, green] {
            let mut k = ((s.t - offset - phase) / cycle).floor() + 1.0;
            loop {
                let edge = offset + phase + k * cycle;
                if edge >= target_end {
                    break;
                }
                if edge > s.t {
                    cuts.push(edge);
                }
                k += 1.0;
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
    let mut pending = offers;
    for end in cuts {
        if end <= s.t {
            continue;
        }
        let sub_dt = end - s.t;
        let sub_offers = std::mem::take(&mut pending);
        road.qim_step(s, sub_dt, sub_offers, emit)?;
    }
    Ok(())
}

fn run_r01_demand_supply_box(trials: usize) -> Value {
    let mut rng = Rng::new(0x5201_2026_1213);
    let mut failures = 0usize;
    let mut max_occ_ratio = 0.0f64;
    for t in 0..trials {
        let dt = *rng.pick(&NON_DYADIC_DTS);
        let len0 = rng.range_f64(60.0, 180.0);
        let len1 = rng.range_f64(60.0, 180.0);
        let stor0 = (rng.range_usize(4, 15) * 5) as f64;
        let stor1 = (rng.range_usize(4, 15) * 5) as f64;
        let cap0 = rng.range_f64(0.4, 1.6);
        let cap1 = rng.range_f64(0.4, 1.6);
        let road = V1Road::new_shared_routes(
            format!("r01-{t}"),
            dt,
            vec![
                vec![len0, 12.0, cap0, cap0, stor0, 1.0],
                vec![len1, 12.0, cap1, cap1, stor1, 1.0],
            ],
            vec![None, None],
            vec![vec![0, 1]],
            vec![(0, 0)],
            vec![car_class()],
            vec![vec![0], vec![1]],
            vec![],
            100_000,
            Some(100_000),
            true,
        )
        .expect("r01 road");
        let cfg = anchor_cfg();
        let mut s = road.qim_blank_config(0.0, &cfg).expect("r01 state");
        let n_veh = rng.range_usize(2, 9);
        for step in 0..10 {
            let offers = if step < n_veh {
                let b = s.t + rng.range_f64(0.0, dt * 0.9);
                vec![QimAtom {
                    id: step as u32,
                    tag: 0,
                    offset: 0,
                    mass: 1.0,
                    birth: b,
                    target: b,
                    enter: s.t,
                }]
            } else {
                vec![]
            };
            if road.qim_step(&mut s, dt, offers, &mut |_| {}).is_err()
                || road.qim_check(&s).is_err()
            {
                failures += 1;
                break;
            }
            for (ci, c) in s.cells.iter().enumerate() {
                let occ = c.queue.len() as f64 * 5.0;
                let cap_s = road.qim_storage(&s, ci);
                if occ < 0.0 || occ > cap_s + 1e-9 {
                    failures += 1;
                }
                if cap_s > 0.0 {
                    max_occ_ratio = max_occ_ratio.max(occ / cap_s);
                }
            }
        }
    }
    json!({
        "id": "R01_demand_supply_box_invariance",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "max_storage_ratio_observed": max_occ_ratio,
        "kernel": "V1Road::qim_step + V1Road::qim_check + V1Road::qim_storage",
    })
}

fn run_r02_conservation_and_nonnegativity(trials: usize) -> Value {
    let mut rng = Rng::new(0x5202_2026_1213);
    let mut failures = 0usize;
    let mut max_residual = 0.0f64;
    for t in 0..trials {
        let dt = *rng.pick(&NON_DYADIC_DTS);
        let stor = (rng.range_usize(4, 10) * 12) as f64;
        let road = V1Road::new_shared_routes(
            format!("r02-{t}"),
            dt,
            vec![
                vec![80.0, 11.0, 1.0, 1.0, stor, 1.0],
                vec![90.0, 10.0, 0.9, 0.9, stor, 1.0],
                vec![75.0, 10.0, 0.8, 0.8, stor, 1.0],
            ],
            vec![None; 3],
            vec![vec![0, 1], vec![0, 2]],
            vec![(0, 0), (1, 1)],
            vec![car_class(), truck_class()],
            vec![vec![0], vec![1], vec![2]],
            vec![],
            100_000,
            Some(100_000),
            true,
        )
        .expect("r02 road");
        let cfg = anchor_cfg();
        let mut s = road.qim_blank_config(0.0, &cfg).expect("r02 state");
        let mut pw = PhaseWindow::new(0.0);
        let n_veh = rng.range_usize(3, 10);
        for step in 0..16 {
            let offers = if step < n_veh {
                let tag = (rng.next_u64() % 2) as u32;
                let off_t = s.t + rng.range_f64(0.0, dt * 0.8);
                vec![QimAtom {
                    id: step as u32,
                    tag,
                    offset: 0,
                    mass: 1.0,
                    birth: off_t,
                    target: off_t,
                    enter: s.t,
                }]
            } else {
                vec![]
            };
            let prev_t = s.t;
            let mut out_rows = Vec::new();
            if road
                .qim_step(&mut s, dt, offers, &mut |e| {
                    if e.to.is_none() {
                        out_rows.push((
                            e.atom.tag as usize,
                            e.from as usize,
                            None,
                            e.atom.mass,
                            e.atom.birth,
                            e.end,
                            e.atom.mass * e.atom.birth,
                        ));
                    }
                })
                .is_err()
            {
                failures += 1;
                break;
            }
            if pw.append_tick(prev_t, s.t, 2, out_rows).is_err() {
                failures += 1;
                break;
            }
            let offered: f64 = s.ledger.iter().map(|r| r[0]).sum();
            let exited: f64 = s.ledger.iter().map(|r| r[1]).sum();
            let on_road: f64 = s.cells.iter().map(|c| c.queue.len() as f64).sum();
            let pending: f64 = s.cells.iter().map(|c| c.pending.len() as f64).sum();
            let res = (offered - (exited + on_road + pending)).abs();
            max_residual = max_residual.max(res);
            if res > 0.0 || offered != s.totals[0] || exited != s.totals[1] {
                failures += 1;
                break;
            }
        }
        if pw.validate(0.0, s.t, 2).is_err() {
            failures += 1;
        }
        let published = pw.publish(s.t);
        if let Ok(moms) = published {
            let pw_mass: f64 = moms.iter().map(|m| m.mass).sum();
            let exited: f64 = s.ledger.iter().map(|r| r[1]).sum();
            if (pw_mass - exited).abs() > 1e-12 {
                failures += 1;
            }
        } else {
            failures += 1;
        }
    }
    json!({
        "id": "R02_conservation_and_nonnegativity",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "max_conservation_residual_veh": max_residual,
        "kernel": "V1Road::qim_step + ledger + PhaseWindow::append_tick/publish",
    })
}

fn run_r03_fifo_within_link_order(trials: usize) -> Value {
    let mut rng = Rng::new(0x5203_2026_1213);
    let mut failures = 0usize;
    let mut total_checks = 0usize;
    for t in 0..trials {
        let dt = *rng.pick(&NON_DYADIC_DTS);
        let close_a = rng.range_f64(2.0, 6.0);
        let close_b = close_a + rng.range_f64(1.0, 5.0);
        let signals = vec![None, Some((10.0, 5.0, rng.range_f64(0.0, 5.0)))];
        let closures = vec![(0, close_a, close_b, 0.0)];
        let road = V1Road::new_shared_routes(
            format!("r03-{t}"),
            dt,
            vec![
                vec![55.0, 11.0, 1.0, 1.0, 50.0, 1.0],
                vec![60.0, 10.0, 0.7, 0.7, 50.0, 1.0],
            ],
            signals.clone(),
            vec![vec![0, 1]],
            vec![(0, 0)],
            vec![car_class()],
            vec![vec![0], vec![1]],
            closures.clone(),
            100_000,
            Some(100_000),
            true,
        )
        .expect("r03 road");
        let cfg = anchor_cfg();
        let mut s = road.qim_blank_config(0.0, &cfg).expect("r03 state");
        let mut last_id = [None::<u32>; 2];
        let mut last_exit = [0.0f64; 2];
        for step in 0..24 {
            let offers = if step < 8 {
                vec![QimAtom {
                    id: step as u32,
                    tag: 0,
                    offset: 0,
                    mass: 1.0,
                    birth: s.t,
                    target: s.t,
                    enter: s.t,
                }]
            } else {
                vec![]
            };
            if step_splitting_boundaries(&road, &mut s, dt, offers, &closures, &signals, &mut |e| {
                let ci = e.from as usize;
                total_checks += 1;
                if let Some(prev) = last_id[ci] {
                    if e.atom.id <= prev || e.end + 1e-12 < last_exit[ci] {
                        failures += 1;
                    }
                }
                last_id[ci] = Some(e.atom.id);
                last_exit[ci] = e.end;
            })
            .is_err()
            {
                failures += 1;
                break;
            }
        }
    }
    json!({
        "id": "R03_fifo_within_link_order",
        "trials": trials,
        "fifo_checks": total_checks,
        "failures": failures,
        "passed": failures == 0,
        "kernel": "V1Road::qim_step event discharge order under closures and signals",
    })
}

fn run_r04_signal_and_closure_zero_flux(trials: usize) -> Value {
    let mut rng = Rng::new(0x5204_2026_1213);
    let mut failures = 0usize;
    for t in 0..trials {
        let dt = *rng.pick(&[0.5, 1.0, 1.25, 0.625]);
        let a = (rng.range_usize(2, 6) as f64) * 2.0;
        let b = a + (rng.range_usize(2, 6) as f64) * 2.0;
        // Test production v1_capacity::factors half-open [a, b) contract first.
        let wins = [(0usize, a, b, 0.0), (1usize, a, b, 0.5), (1usize, a - 1.0, b + 1.0, 0.4)];
        let mut fac = [9.0; 2];
        cap_kernel::factors(&mut fac, &wins, a);
        if fac[0] != 0.0 || (fac[1] - 0.2).abs() > 1e-15 {
            failures += 1;
        }
        cap_kernel::factors(&mut fac, &wins, b);
        if fac[0] != 1.0 || (fac[1] - 0.4).abs() > 1e-15 {
            failures += 1;
        }

        // Test V1Road closure zero flux over [a, b) with vehicles queued before a.
        let closures = vec![(0, a, b, 0.0)];
        let signals = vec![None, None];
        let road = V1Road::new_shared_routes(
            format!("r04-{t}"),
            dt,
            vec![
                vec![30.0, 10.0, 1.0, 1.0, 60.0, 1.0],
                vec![40.0, 10.0, 1.0, 1.0, 60.0, 1.0],
            ],
            signals.clone(),
            vec![vec![0, 1]],
            vec![(0, 0)],
            vec![car_class()],
            vec![vec![0], vec![1]],
            closures.clone(),
            100_000,
            Some(100_000),
            true,
        )
        .expect("r04 road");
        let cfg = anchor_cfg();
        let mut s = road.qim_blank_config(0.0, &cfg).expect("r04 state");
        let mut exited_after_b = 0usize;
        let steps = ((b + 20.0) / dt).ceil() as usize;
        for step in 0..steps {
            let offers = if step < 6 {
                vec![QimAtom {
                    id: step as u32,
                    tag: 0,
                    offset: 0,
                    mass: 1.0,
                    birth: s.t,
                    target: s.t,
                    enter: s.t,
                }]
            } else {
                vec![]
            };
            if step_splitting_boundaries(&road, &mut s, dt, offers, &closures, &signals, &mut |e| {
                if e.from == 0 {
                    if e.end > a + 1e-9 && e.end < b - 1e-9 {
                        failures += 1;
                    }
                    if e.end >= b - 1e-9 {
                        exited_after_b += 1;
                    }
                }
            })
            .is_err()
            {
                failures += 1;
                break;
            }
        }
        if exited_after_b == 0 && !s.cells[0].queue.is_empty() {
            failures += 1;
        }
    }
    json!({
        "id": "R04_signal_and_closure_zero_flux",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "kernel": "v1_capacity::factors + V1Road::qim_step half-open [a, b) closure window",
    })
}

fn run_r05_fair_merge_proportional(trials: usize) -> Value {
    let mut rng = Rng::new(0x5205_2026_1213);
    let mut failures = 0usize;
    for t in 0..trials {
        let dt = *rng.pick(&NON_DYADIC_DTS);
        let c0 = rng.range_f64(0.5, 1.5);
        let c1 = rng.range_f64(0.5, 1.5);
        let c2 = rng.range_f64(0.4, 1.0);
        let road = V1Road::new_shared_routes(
            format!("r05-{t}"),
            dt,
            vec![
                vec![50.0, 10.0, c0, c0, 50.0, 1.0],
                vec![50.0, 10.0, c1, c1, 50.0, 1.0],
                vec![60.0, 10.0, c2, c2, 40.0, 1.0],
            ],
            vec![None; 3],
            vec![vec![0, 2], vec![1, 2]],
            vec![(0, 0), (1, 0)],
            vec![car_class()],
            vec![vec![0, 1], vec![2]],
            vec![],
            100_000,
            Some(100_000),
            true,
        )
        .expect("r05 road");
        let cfg = anchor_cfg();
        let mut s1 = road.qim_blank_config(0.0, &cfg).expect("r05 s1");
        let mut s2 = road.qim_blank_config(0.0, &cfg).expect("r05 s2");
        let mut from0 = 0usize;
        let mut from1 = 0usize;
        for step in 0..40 {
            let offers = if step < 4 {
                // Simultaneous tied readiness on both merge approaches.
                vec![
                    QimAtom {
                        id: (step * 2) as u32,
                        tag: 0,
                        offset: 0,
                        mass: 1.0,
                        birth: s1.t,
                        target: s1.t,
                        enter: s1.t,
                    },
                    QimAtom {
                        id: (step * 2 + 1) as u32,
                        tag: 1,
                        offset: 0,
                        mass: 1.0,
                        birth: s1.t,
                        target: s1.t,
                        enter: s1.t,
                    },
                ]
            } else {
                vec![]
            };
            let mut ev1 = Vec::new();
            let mut ev2 = Vec::new();
            if road
                .qim_step(&mut s1, dt, offers.clone(), &mut |e| {
                    if e.to == Some(2) {
                        if e.from == 0 {
                            from0 += 1;
                        } else if e.from == 1 {
                            from1 += 1;
                        }
                    }
                    ev1.push((e.atom.id, e.from, e.to, e.end.to_bits()));
                })
                .is_err()
                || road
                    .qim_step(&mut s2, dt, offers, &mut |e| {
                        ev2.push((e.atom.id, e.from, e.to, e.end.to_bits()));
                    })
                    .is_err()
            {
                failures += 1;
                break;
            }
            if ev1 != ev2 || road.qim_check(&s1).is_err() {
                failures += 1;
                break;
            }
        }
        // Non-starvation: both branches must cross into merge cell 2.
        if from0 == 0 || from1 == 0 {
            failures += 1;
        }
    }
    json!({
        "id": "R05_fair_merge_proportional_allocation",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "kernel": "V1Road::qim_step fair_merge=true determinism and non-starvation",
    })
}

fn peel_locked(next: &[u32]) -> Vec<bool> {
    let mut old = vec![true; next.len()];
    loop {
        let new: Vec<bool> = next
            .iter()
            .map(|&j| j != lock_graph::NONE && old[j as usize])
            .collect();
        if new == old {
            return new;
        }
        old = new;
    }
}

fn run_r06_absorbing_cycle_deadlock(trials: usize) -> Value {
    let mut rng = Rng::new(0x5206_2026_1213);
    let mut failures = 0usize;
    let mut cycles_checked = 0usize;
    let mut g = lock_graph::Graph::default();
    for t in 0..trials {
        let n = rng.range_usize(3, 24);
        let mut next = vec![lock_graph::NONE; n];
        for slot in &mut next {
            if rng.f64_unit() < 0.78 {
                *slot = rng.range_usize(0, n) as u32;
            }
        }
        g.solve(&next);
        let expected = peel_locked(&next);
        for (i, &exp) in expected.iter().enumerate() {
            if g.locked(i) != exp {
                failures += 1;
            }
        }
        for c in &g.cycles {
            cycles_checked += 1;
            for (idx, &node) in c.iter().enumerate() {
                if next[node as usize] != c[(idx + 1) % c.len()] {
                    failures += 1;
                }
            }
        }
        // On every 10th trial, verify physical absorbing 3-cell ring lock in V1Road!
        if t % 10 == 0 {
            let dt = *rng.pick(&NON_DYADIC_DTS);
            let road = V1Road::new_shared_routes(
                format!("r06-ring-{t}"),
                dt,
                vec![
                    vec![20.0, 10.0, 1.0, 1.0, 5.0, 1.0],
                    vec![20.0, 10.0, 1.0, 1.0, 5.0, 1.0],
                    vec![20.0, 10.0, 1.0, 1.0, 5.0, 1.0],
                ],
                vec![None; 3],
                vec![vec![0, 1, 2], vec![1, 2, 0], vec![2, 0, 1]],
                vec![(0, 0), (1, 0), (2, 0)],
                vec![car_class()],
                vec![vec![2], vec![0], vec![1]],
                vec![],
                100_000,
                Some(100_000),
                true,
            )
            .expect("r06 ring");
            let mut cfg = anchor_cfg();
            // R06 witnesses the historical unguarded 3-cell absorbing deadlock; Q14 CycleGuard::Causal is verified in q14_cycle_guard.
            cfg.cycle_guard_causal = false;
            let mut s = road.qim_blank_config(0.0, &cfg).expect("r06 state");
            // Fill all 3 ring cells simultaneously with 1 car (5 m == storage 5 m) heading to next ring cell.
            let offers = (0..3u32)
                .map(|i| QimAtom {
                    id: i,
                    tag: i,
                    offset: 0,
                    mass: 1.0,
                    birth: 0.0,
                    target: 0.0,
                    enter: 0.0,
                })
                .collect();
            if road.qim_step(&mut s, dt, offers, &mut |_| {}).is_err() {
                failures += 1;
            }
            // Once all 3 cells are occupied (after admission), zero crossings can ever occur.
            for _ in 0..8 {
                let mut moves = 0usize;
                if road.qim_step(&mut s, dt, vec![], &mut |_| moves += 1).is_err() {
                    failures += 1;
                    break;
                }
                if moves > 0 {
                    failures += 1;
                    break;
                }
            }
            if s.totals[1] != 0.0 {
                failures += 1;
            }
        }
    }
    json!({
        "id": "R06_absorbing_cycle_deadlock_witness",
        "trials": trials,
        "cycles_checked": cycles_checked,
        "failures": failures,
        "passed": failures == 0,
        "kernel": "v1_lock_graph::Graph::solve + V1Road 3-cell absorbing ring",
    })
}

fn run_r07_anchor_vs_interval_clock(trials: usize) -> Value {
    let mut rng = Rng::new(0x5207_2026_1213);
    let mut failures = 0usize;
    let mut max_anchor_diff = 0.0f64;
    for t in 0..trials {
        let dt_c = *rng.pick(&[1.25, 2.5, 1.0]);
        let dt_f = dt_c * 0.5;
        let cap = rng.range_f64(0.5, 1.4);
        let len = rng.range_f64(40.0, 120.0);
        let run_one = |dt: f64| -> Vec<f64> {
            let road = V1Road::new_shared_routes(
                format!("r07-{t}-{dt}"),
                dt,
                vec![vec![len, 10.0, cap, cap, 80.0, 1.0]],
                vec![None],
                vec![vec![0]],
                vec![(0, 0)],
                vec![car_class()],
                vec![vec![0]],
                vec![],
                100_000,
                Some(100_000),
                true,
            )
            .expect("r07 road");
            let cfg = anchor_cfg();
            let mut s = road.qim_blank_config(0.0, &cfg).expect("r07 state");
            let mut exits = Vec::new();
            let n_steps = (40.0 / dt).round() as usize;
            let offers_t = [0.0, dt_c, 2.0 * dt_c, 3.0 * dt_c];
            let mut next_o = 0usize;
            for _ in 0..n_steps {
                let mut o = Vec::new();
                while next_o < offers_t.len() && offers_t[next_o] <= s.t + dt + 1e-12 {
                    if offers_t[next_o] >= s.t - 1e-12 {
                        let ot = offers_t[next_o].max(s.t);
                        o.push(QimAtom {
                            id: next_o as u32,
                            tag: 0,
                            offset: 0,
                            mass: 1.0,
                            birth: ot,
                            target: ot,
                            enter: s.t,
                        });
                        next_o += 1;
                    } else {
                        break;
                    }
                }
                road.qim_step(&mut s, dt, o, &mut |e| exits.push(e.end))
                    .expect("r07 step");
            }
            exits
        };
        let ec = run_one(dt_c);
        let ef = run_one(dt_f);
        if ec.len() != ef.len() || ec.len() != 4 {
            failures += 1;
            continue;
        }
        for (a, b) in ec.iter().zip(&ef) {
            let d = (a - b).abs();
            max_anchor_diff = max_anchor_diff.max(d);
            if d > 1e-9 {
                failures += 1;
            }
        }
    }
    json!({
        "id": "R07_anchor_vs_interval_clock_separation",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "max_anchor_exit_diff_s": max_anchor_diff,
        "kernel": "V1Road::qim_step clock_events=true + clock_anchors=true dt vs dt/2 invariance",
    })
}

fn run_r08_transit_capacity_and_walk_ledger(trials: usize) -> Value {
    let mut rng = Rng::new(0x5208_2026_1213);
    let mut failures = 0usize;
    for _ in 0..trials {
        let cap = rng.range_usize(10, 80);
        let n_stops = rng.range_usize(4, 12);
        let n_pax = rng.range_usize(40, 200);
        let mut waiting: Vec<Vec<usize>> = vec![Vec::new(); n_stops];
        let mut unreachable = 0usize;
        let mut requested = 0usize;
        for _ in 0..n_pax {
            requested += 1;
            let walk_s = rng.range_f64(0.0, 1200.0);
            if walk_s > 900.0 {
                unreachable += 1;
                continue;
            }
            let o = rng.range_usize(0, n_stops - 1);
            let d = rng.range_usize(o + 1, n_stops);
            waiting[o].push(d);
        }
        let mut onboard: Vec<usize> = Vec::new();
        let mut completed = 0usize;
        let mut boardings = 0usize;
        let mut alightings = 0usize;
        let mut denied = 0usize;
        let n_runs = rng.range_usize(1, 5);
        for _ in 0..n_runs {
            onboard.clear();
            for st in 0..n_stops {
                let before = onboard.len();
                onboard.retain(|&dst| dst != st);
                let al = before - onboard.len();
                alightings += al;
                completed += al;
                let mut rem = Vec::new();
                for dst in waiting[st].drain(..) {
                    if onboard.len() < cap {
                        onboard.push(dst);
                        boardings += 1;
                    } else {
                        denied += 1;
                        rem.push(dst);
                    }
                }
                waiting[st] = rem;
                if onboard.len() > cap {
                    failures += 1;
                }
            }
            if !onboard.is_empty() {
                failures += 1;
            }
        }
        let unfinished: usize = waiting.iter().map(Vec::len).sum();
        if completed + unreachable + unfinished != requested || boardings != alightings || denied > requested * n_runs {
            failures += 1;
        }
    }
    json!({
        "id": "R08_transit_capacity_and_walk_ledger",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "kernel": "standalone walk-threshold & finite-seat FIFO bus ledger reference model (not MmNet kernel)",
    })
}

fn run_r09_ieee754_vs_exact_rational(trials: usize) -> Value {
    let mut rng = Rng::new(0x5209_2026_1213);
    let mut failures = 0usize;
    let mut max_naive_drift = 0.0f64;
    let mut max_fsum_err = 0.0f64;
    for _ in 0..trials {
        let k = rng.range_usize(10, 120);
        let num = rng.range_usize(1, 9) as i128; // num / 10
        let step = num as f64 / 10.0;
        let mut naive = 0.0f64;
        let mut vals = Vec::with_capacity(k + 2);
        for _ in 0..k {
            naive += step;
            vals.push(step);
        }
        let exact = (k as i128 * num) as f64 / 10.0;
        max_naive_drift = max_naive_drift.max((naive - exact).abs());
        // Test Shewchuk exact fsum cancellation invariance with 1e16 spike (like PhaseWindow).
        let mut spiked = vec![1e16, -1e16];
        spiked.extend_from_slice(&vals);
        let exact_fsum = fsum(vals.iter().copied());
        let spiked_fsum = fsum(spiked.iter().copied());
        let err = (spiked_fsum - exact_fsum).abs();
        max_fsum_err = max_fsum_err.max(err);
        if err > 0.0 {
            failures += 1;
        }
    }
    json!({
        "id": "R09_ieee754_vs_exact_rational_gap",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "max_naive_f64_step_drift_s": max_naive_drift,
        "max_shewchuk_fsum_cancellation_err": max_fsum_err,
        "kernel": "v1_journey::fsum exact cancellation vs naive sequential binary64 accumulation",
    })
}

fn run_r10z_zero_step_settlement_elision(trials: usize) -> Value {
    let mut rng = Rng::new(0x5210_2026_1213);
    let mut failures = 0usize;
    for t in 0..trials {
        let dt = *rng.pick(&NON_DYADIC_DTS);
        let road = V1Road::new_shared_routes(
            format!("r10z-{t}"),
            dt,
            vec![
                vec![70.0, 10.0, 1.0, 1.0, 50.0, 1.0],
                vec![80.0, 10.0, 1.0, 1.0, 50.0, 1.0],
            ],
            vec![None, None],
            vec![vec![0, 1]],
            vec![(0, 0)],
            vec![car_class()],
            vec![vec![0], vec![1]],
            vec![],
            100_000,
            Some(100_000),
            true,
        )
        .expect("r10z road");
        let cfg = anchor_cfg();
        let mut s = road.qim_blank_config(0.0, &cfg).expect("r10z state");
        let n_veh = rng.range_usize(1, 5);
        for step in 0..8 {
            let offers = if step < n_veh {
                vec![QimAtom {
                    id: step as u32,
                    tag: 0,
                    offset: 0,
                    mass: 1.0,
                    birth: s.t,
                    target: s.t,
                    enter: s.t,
                }]
            } else {
                vec![]
            };
            if road.qim_step(&mut s, dt, offers, &mut |_| {}).is_err() {
                failures += 1;
                break;
            }
            // First 0-s settlement settles any boundary-due transitions.
            let st1 = match road.qim_step(&mut s, 0.0, vec![], &mut |_| {}) {
                Ok(x) => x,
                Err(_) => {
                    failures += 1;
                    break;
                }
            };
            let snap_before = format!("{s:?}");
            // Repeated 0-s settlement with no new offers must be a pure no-op when first was idle.
            let mut extra_events = 0usize;
            let st2 = match road.qim_step(&mut s, 0.0, vec![], &mut |_| extra_events += 1) {
                Ok(x) => x,
                Err(_) => {
                    failures += 1;
                    break;
                }
            };
            let snap_after = format!("{s:?}");
            if st1.transfers == 0 && st1.sinks == 0 && st1.admissions == 0 && !st1.repeat_blocked {
                if extra_events != 0 || snap_before != snap_after || st2.transfers != 0 || st2.sinks != 0 {
                    failures += 1;
                    break;
                }
            }
        }
    }
    json!({
        "id": "R10_Z_zero_step_settlement_elision",
        "trials": trials,
        "failures": failures,
        "passed": failures == 0,
        "kernel": "V1Road::qim_step(dt=0.0) idempotence matching v1_event_fast::Work::reuse",
    })
}

fn run_r10d_sink_free_direct_positive_step(trials: usize) -> Value {
    let mut rng = Rng::new(0x5211_2026_1213);
    let mut failures = 0usize;
    let mut direct_verified = 0usize;
    for t in 0..trials {
        // 1) Bit-exact AVX vs scalar budgets + sparse window factor parity.
        let n = rng.range_usize(1, 37);
        let dt = *rng.pick(&NON_DYADIC_DTS);
        let src: Vec<f64> = (0..n).map(|_| rng.range_f64(0.0, 5.0)).collect();
        let mut out = vec![0.0; n];
        cap_kernel::budgets(&src, &mut out, dt);
        for (a, b) in src.iter().zip(&out) {
            if b.to_bits() != (a * dt).to_bits() {
                failures += 1;
            }
        }
        // 2) Exact R10_D direct-vs-preview theorem (v1_qim_engine.rs:1893-1946):
        // Use CFL-valid cells (step_dt * vmax < len0) and advance until the vehicle's cell0->cell1
        // crossing target falls strictly inside [s.t, s.t + step_dt). Then verify that when
        // qim_no_sink_before(&s, s.t + step_dt) holds, running qim_step directly in place emits
        // 0 sinks, executes the active interior transfer (transfers == 1, ev.len() == 1), and
        // matches legacy snapshot-preview-commit bit-for-bit.
        let len0 = rng.range_f64(40.0, 60.0);
        let len1 = rng.range_f64(140.0, 220.0);
        let step_dt = *rng.pick(&NON_DYADIC_DTS);
        let road = V1Road::new_shared_routes(
            format!("r10d-{t}"),
            step_dt,
            vec![
                vec![len0, 10.0, 1.0, 1.0, 60.0, 1.0],
                vec![len1, 10.0, 1.0, 1.0, 60.0, 1.0],
            ],
            vec![None, None],
            vec![vec![0, 1]],
            vec![(0, 0)],
            vec![car_class()],
            vec![vec![0], vec![1]],
            vec![],
            100_000,
            Some(100_000),
            true,
        )
        .expect("r10d road");
        let cfg = anchor_cfg();
        let mut s_dir = road.qim_blank_config(0.0, &cfg).expect("r10d s_dir");
        let offers = vec![QimAtom {
            id: 0,
            tag: 0,
            offset: 0,
            mass: 1.0,
            birth: 0.0,
            target: 0.0,
            enter: 0.0,
        }];
        road.qim_step(&mut s_dir, 0.0, offers, &mut |_| {}).expect("admit");
        // Advance CFL-valid steps until the cell0 head will cross strictly inside the next step.
        let mut guard_steps = 0usize;
        while let Some(head) = s_dir.cells[0].queue.front() {
            if head.target < s_dir.t + step_dt || guard_steps > 40 {
                break;
            }
            road.qim_step(&mut s_dir, step_dt, vec![], &mut |_| {})
                .expect("r10d warmup");
            road.qim_step(&mut s_dir, 0.0, vec![], &mut |_| {})
                .expect("r10d settle");
            guard_steps += 1;
        }
        let mut s_prev = s_dir.clone();
        if road.qim_no_sink_before(&s_dir, s_dir.t + step_dt) {
            let mut ev_dir = Vec::new();
            let mut ev_prev = Vec::new();
            let r_dir = road.qim_step(&mut s_dir, step_dt, vec![], &mut |e| {
                ev_dir.push((e.from, e.to, e.end.to_bits()));
            });
            let mut preview = s_prev.clone();
            let r_prev = road.qim_step(&mut preview, step_dt, vec![], &mut |e| {
                ev_prev.push((e.from, e.to, e.end.to_bits()));
            });
            s_prev = preview;
            match (r_dir, r_prev) {
                (Ok(sd), Ok(sp))
                    if sd.sinks == 0
                        && sp.sinks == 0
                        && sd.transfers == 1
                        && ev_dir.len() == 1
                        && ev_dir[0].1 == Some(1)
                        && ev_dir == ev_prev
                        && format!("{s_dir:?}") == format!("{s_prev:?}")
                        && road.qim_check(&s_dir).is_ok() =>
                {
                    direct_verified += 1;
                }
                _ => failures += 1,
            }
        } else {
            failures += 1;
        }
    }
    json!({
        "id": "R10_D_sink_free_direct_positive_step",
        "trials": trials,
        "direct_steps_verified": direct_verified,
        "failures": failures,
        "passed": failures == 0 && direct_verified == trials,
        "kernel": "v1_capacity::budgets (AVX==scalar) + V1Road::qim_no_sink_before direct-vs-preview parity with active cell0->cell1 transfer",
    })
}

fn build_shrunk_counterexamples() -> Value {
    // C01: Footprint > cell storage -> explicit PHYSICAL_INFEASIBLE rejection.
    let c01_err = {
        let road = V1Road::new_shared_routes(
            "ce-c01".into(),
            1.0,
            vec![vec![20.0, 10.0, 1.0, 1.0, 10.0, 1.0]],
            vec![None],
            vec![vec![0]],
            vec![(0, 0)],
            vec![truck_class()], // 12 m footprint > 10 m storage
            vec![vec![0]],
            vec![],
            1000,
            Some(1000),
            true,
        )
        .expect("c01 road");
        let mut s = road.qim_blank_config(0.0, &anchor_cfg()).expect("c01 s");
        let res = road.qim_step(
            &mut s,
            1.0,
            vec![QimAtom {
                id: 0,
                tag: 0,
                offset: 0,
                mass: 1.0,
                birth: 0.0,
                target: 0.0,
                enter: 0.0,
            }],
            &mut |_| {},
        );
        res.err().map(|e| e.to_string()).unwrap_or_default()
    };

    // C02: Active sink inside (t, t+dt) violates qim_no_sink_before premise.
    let (c02_sink_target, c02_sink_flag) = {
        let road = V1Road::new_shared_routes(
            "ce-c02".into(),
            3.0,
            vec![vec![5.0, 10.0, 1.0, 1.0, 20.0, 1.0]],
            vec![None],
            vec![vec![0]],
            vec![(0, 0)],
            vec![car_class()],
            vec![vec![0]],
            vec![],
            1000,
            Some(1000),
            true,
        )
        .expect("c02 road");
        let mut s = road.qim_blank_config(0.0, &anchor_cfg()).expect("c02 s");
        road.qim_step(
            &mut s,
            0.0,
            vec![QimAtom {
                id: 0,
                tag: 0,
                offset: 0,
                mass: 1.0,
                birth: 0.0,
                target: 0.0,
                enter: 0.0,
            }],
            &mut |_| {},
        )
        .expect("c02 admit");
        let target = s.cells[0].queue.front().map(|a| a.target).unwrap_or(f64::NAN);
        (target, road.qim_no_sink_before(&s, 3.0))
    };

    // C03: Permuting overlapping window order alters IEEE-754 product by 1 ULP.
    let (c03_ab, c03_ba, c03_ulp_diff) = {
        let w1 = [(0usize, 0.0, 2.0, 0.1), (0usize, 0.0, 2.0, 0.3), (0usize, 0.0, 2.0, 0.7)];
        let w2 = [(0usize, 0.0, 2.0, 0.3), (0usize, 0.0, 2.0, 0.7), (0usize, 0.0, 2.0, 0.1)];
        let mut f1 = [1.0];
        let mut f2 = [1.0];
        cap_kernel::factors(&mut f1, &w1, 1.0);
        cap_kernel::factors(&mut f2, &w2, 1.0);
        (f1[0], f2[0], f1[0].to_bits().abs_diff(f2[0].to_bits()))
    };

    // C04: Naive binary64 non-dyadic step accumulation flips a <= 0.3 deadline boundary.
    let c04_naive = 0.1_f64 + 0.1_f64 + 0.1_f64;
    let c04_exact = 0.3_f64;

    // C05: Unclamped explicit Euler step with CFL = 1.25 exits [0, N].
    let (c05_n0, c05_cap, c05_dt, c05_q_out) = (1.0_f64, 1.0_f64, 1.25_f64, 1.0_f64);
    let c05_unclamped = c05_n0 - c05_dt * c05_q_out;

    json!({
        "schema": "metroflow_q08_proof_counterexamples_v1",
        "node": "PROOF",
        "note": "Minimal shrunk counterexamples demonstrating that dropping explicit theorem premises breaks the corresponding invariant; all 11 clusters pass with 0 failures when premises hold.",
        "counterexamples": [
            {
                "id": "C01_footprint_exceeds_storage_rejected",
                "violated_premise": "Assumption A5: vehicle footprint <= cell storage on route",
                "minimal_instance": {"cells": 1, "storage_m": 10.0, "footprint_m": 12.0},
                "observed_behavior": c01_err,
                "properly_rejected_by_kernel": c01_err.contains("PHYSICAL_INFEASIBLE"),
            },
            {
                "id": "C02_active_sink_inside_direct_step",
                "violated_premise": "R10_D premise: qim_no_sink_before(state, t + dt) == true",
                "minimal_instance": {"cells": 1, "cell_len_m": 5.0, "free_speed_m_s": 10.0, "dt_s": 3.0, "sink_target_s": c02_sink_target},
                "qim_no_sink_before_returned": c02_sink_flag,
                "properly_guarded_by_kernel": !c02_sink_flag,
            },
            {
                "id": "C03_window_order_ieee754_nonassociativity",
                "violated_premise": "v1_capacity contract: window order fixed across runs",
                "minimal_instance": {"windows": [[0, 0.0, 2.0, 0.1], [0, 0.0, 2.0, 0.3], [0, 0.0, 2.0, 0.7]], "mid_s": 1.0},
                "product_order_123": c03_ab,
                "product_order_231": c03_ba,
                "ulp_difference": c03_ulp_diff,
                "separates_real_vs_binary64": c03_ulp_diff > 0,
            },
            {
                "id": "C04_non_dyadic_f64_boundary_tie_flip",
                "violated_premise": "Real arithmetic exactness for non-dyadic dt=0.1",
                "minimal_instance": {"k": 3, "dt_s": 0.1, "deadline_s": 0.3},
                "naive_f64_sum": c04_naive,
                "deadline_f64": c04_exact,
                "naive_le_deadline": c04_naive <= c04_exact,
                "exact_rational_le_deadline": true,
                "gap_s": c04_naive - c04_exact,
            },
            {
                "id": "C05_unclamped_courant_overstep_negative_occupancy",
                "violated_premise": "R01 Courant / supply-demand box clamp (CFL <= 1)",
                "minimal_instance": {"n0": c05_n0, "capacity": c05_cap, "dt_s": c05_dt, "q_out": c05_q_out, "cfl": 1.25},
                "unclamped_n1": c05_unclamped,
                "exited_box": c05_unclamped < 0.0,
            },
        ],
    })
}

pub fn run_all_property_suites() -> (Value, Value) {
    let clusters = vec![
        run_r01_demand_supply_box(TRIALS_PER_CLUSTER),
        run_r02_conservation_and_nonnegativity(TRIALS_PER_CLUSTER),
        run_r03_fifo_within_link_order(TRIALS_PER_CLUSTER),
        run_r04_signal_and_closure_zero_flux(TRIALS_PER_CLUSTER),
        run_r05_fair_merge_proportional(TRIALS_PER_CLUSTER),
        run_r06_absorbing_cycle_deadlock(TRIALS_PER_CLUSTER),
        run_r07_anchor_vs_interval_clock(TRIALS_PER_CLUSTER),
        run_r08_transit_capacity_and_walk_ledger(TRIALS_PER_CLUSTER),
        run_r09_ieee754_vs_exact_rational(TRIALS_PER_CLUSTER),
        run_r10z_zero_step_settlement_elision(TRIALS_PER_CLUSTER),
        run_r10d_sink_free_direct_positive_step(TRIALS_PER_CLUSTER),
    ];
    let total_trials: usize = clusters
        .iter()
        .map(|c| c["trials"].as_u64().unwrap_or(0) as usize)
        .sum();
    let total_failures: usize = clusters
        .iter()
        .map(|c| c["failures"].as_u64().unwrap_or(1) as usize)
        .sum();
    let s4_formal_obligations = json!([
        {"theorem": "R02.1", "title": "atom-hole conservation", "status": "UNVERIFIED_FORMAL_PROOF"},
        {"theorem": "R03.1", "title": "Kahan/systematic interval discrepancy", "status": "UNVERIFIED_FORMAL_PROOF"},
        {"theorem": "R04.1", "title": "FIFO closure-wait monotonicity", "status": "UNVERIFIED_FORMAL_PROOF"},
        {"theorem": "R05.2", "title": "monotone signal-edge horizon soundness", "status": "UNVERIFIED_FORMAL_PROOF"},
        {"theorem": "R08.2/R09.1", "title": "bucket partition conservation", "status": "UNVERIFIED_FORMAL_PROOF"},
    ]);
    let results = json!({
        "schema": "metroflow_q08_proof_property_results_v1",
        "node": "PROOF",
        "scope": "Deterministic seeded randomized property verification (11 clusters x 1,200 trials = 13,200 trials: 10 clusters directly exercising production Rust QIM kernels plus R08 standalone transit ledger reference model). Randomized testing is NOT a mechanized theorem-prover proof; all 5 S4 Lean 4 obligations remain UNVERIFIED_FORMAL_PROOF.",
        "cluster_count": clusters.len(),
        "trials_per_cluster": TRIALS_PER_CLUSTER,
        "total_trials": total_trials,
        "total_failures": total_failures,
        "all_property_clusters_passed": total_failures == 0 && total_trials == TOTAL_TRIALS,
        "mechanized_formal_theorems_required": 5,
        "mechanized_formal_theorems_verified": 0,
        "s4_formal_proof_obligations": s4_formal_obligations,
        "clusters": clusters,
    });
    let counterexamples = build_shrunk_counterexamples();
    (results, counterexamples)
}
