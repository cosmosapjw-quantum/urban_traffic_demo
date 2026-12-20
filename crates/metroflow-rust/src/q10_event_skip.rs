//! C04 Strict Event-Skip Unification & Observer Verification Suite.
//!
//! Pairs with `V1Road::qim_strict_elision_eligible` and `V1Road::qim_no_sink_decision_dt`
//! in `v1_qim_road.rs` and `v1_qim_engine.rs`, verifying:
//! 1. Positive branch (`strict_extra_elisions > 0`, `missed_sink_events == 0`) with genuine
//!    queued non-sink lead + trailing sink atoms, active service debt, signals, windows,
//!    and downstream storage blocking.
//! 2. Negative premise rejections (R06 premise failure forbids elision): `!clock_events`
//!    at closed right endpoint `target == end`, `!clock_anchors`, `dt <= 0`, sub-ULP `dt`,
//!    `QimLaw::V03Bulk`, `QimAdmission::FractionalV2`, and 1-ULP upward rounding at `t = 86_000`.
//! 3. Observer fault-injection confirmation that an unsound predicate triggers
//!    `missed_sink_events > 0`.

use crate::v1_road::v1_qim_road::{
    QimAdmission, QimAtom, QimConfig, QimLaw, QimServiceEpoch, QimStrictDecision,
};
use crate::v1_road::V1Road;
use serde_json::{json, Value};
use std::sync::Arc;

struct SplitMix64(u64);
impl SplitMix64 {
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
}

fn car_class() -> Vec<f64> {
    vec![10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0]
}

fn anchor_cfg() -> QimConfig {
    QimConfig {
        law: QimLaw::KinematicWave,
        admission: QimAdmission::WholeFootprint,
        wave_speed: 5.0,
        scale: 1.0,
        extra_routes: Arc::new(Vec::new()),
        holes_event: true,
        source_event: true,
        fair_merge: true,
        admit_offer: true,
        wait_from_offer: true,
        source_weighted: false,
        source_causal: true,
        clock_events: true,
        clock_anchors: true,
        cycle_guard_causal: true,
    }
}

/// Positive-branch property suite exercising genuinely queued mixed transfer + sink FIFO
/// chains so `strict_extra_elisions > 0` is actually tested (unlike Q09 R12 where pending
/// sources prevented sink vehicles from entering `cells[0].queue`).
pub fn run_q10_strict_positive_suite(trials: usize) -> Value {
    let mut rng = SplitMix64::new(0xC040_2026_1214_0001);
    let mut strict_candidates = 0u64;
    let mut eligible_count = 0u64;
    let mut basic_holds = 0u64;
    let mut strict_holds = 0u64;
    let mut strict_extra_elisions = 0u64;
    let mut missed_sink_events = 0u64;
    let mut basic_implies_strict_violations = 0u64;
    let mut qim_check_failures = 0u64;

    for trial in 0..trials {
        let cap = 0.25 + ((rng.next_u64() % 16) as f64) * 0.125;
        let s1 = 10.0 + ((rng.next_u64() % 4) as f64) * 5.0;
        let red = (rng.next_u64() % 4) == 0;
        let closed_down = (rng.next_u64() % 5) == 0;
        let windows = if closed_down {
            vec![(1, 0.0, 100.0, 0.0)]
        } else {
            vec![]
        };
        let signals = if red {
            vec![Some((10.0, 5.0, 0.0)), None]
        } else {
            vec![None, None]
        };
        let road = V1Road::new_shared_routes(
            format!("q10-c04-pos-{trial}"),
            1.0,
            vec![
                vec![50.0, 10.0, cap, cap, 200.0, 1.0],
                vec![50.0, 10.0, cap, cap, s1, 1.0],
            ],
            signals,
            vec![vec![0, 1], vec![0], vec![1]],
            vec![(0, 0), (1, 0), (2, 0)],
            vec![car_class()],
            vec![vec![0], vec![1]],
            windows,
            10_000_000,
            Some(10_000_000),
            true,
        )
        .expect("c04 positive road");

        let t = if red { 6.0 } else { 1.0 };
        let dt = 0.25 + ((rng.next_u64() % 8) as f64) * 0.25;
        let end = t + dt;
        let mut s = road.qim_blank_config(t, &anchor_cfg()).expect("c04 state");

        let cap_n = (s1 / 5.0) as usize;
        let occ_n = (rng.next_u64() as usize) % (cap_n + 1);
        for k in 0..occ_n {
            s.cells[1].queue.push_back(QimAtom {
                id: 100 + k as u32,
                tag: 2,
                offset: 0,
                mass: 1.0,
                birth: 0.0,
                target: end + 2.0 + k as f64,
                enter: 0.0,
            });
            s.totals[0] += 1.0;
            s.ledger[0][0] += 1.0;
        }

        let q0_len = 1 + ((rng.next_u64() as usize) % 4);
        let mut tgt = t - 0.5 + ((rng.next_u64() % 10) as f64) * 0.15;
        for k in 0..q0_len {
            if k > 0 {
                tgt += ((rng.next_u64() % 6) as f64) * 0.15;
            }
            let tag = if (rng.next_u64() % 2) == 0 { 0 } else { 1 };
            s.cells[0].queue.push_back(QimAtom {
                id: 1 + k as u32,
                tag,
                offset: 0,
                mass: 1.0,
                birth: 0.0,
                target: tgt,
                enter: 0.0,
            });
            s.totals[0] += 1.0;
            s.ledger[0][0] += 1.0;
        }
        if (rng.next_u64() % 2) == 0 {
            let rem = 0.1 + ((rng.next_u64() % 9) as f64) * 0.1;
            let rate = cap * (0.25 + ((rng.next_u64() % 4) as f64) * 0.25);
            s.cells[0].debt = rem;
            s.cells[0].debt_epoch = Some(QimServiceEpoch::new(t, rem, rate).expect("epoch"));
            s.cells[0].debt_to = 1;
        }

        let basic = road.qim_no_sink_before(&s, end);
        let dec: QimStrictDecision = road.qim_no_sink_decision_dt(&s, dt);
        if dec.candidate {
            strict_candidates += 1;
        }
        if dec.eligible {
            eligible_count += 1;
        }
        if dec.basic_holds {
            basic_holds += 1;
        }
        if basic && !dec.strict_holds {
            basic_implies_strict_violations += 1;
        }
        if dec.strict_holds {
            strict_holds += 1;
            if dec.extra_elision {
                strict_extra_elisions += 1;
            }
            let mut stepped = s.clone();
            let mut sink_events = 0u64;
            let stats = road
                .qim_step(&mut stepped, dt, Vec::new(), &mut |e| {
                    if e.to.is_none() {
                        sink_events += 1;
                    }
                })
                .expect("c04 positive step");
            if stats.sinks > 0 || sink_events > 0 {
                missed_sink_events += (stats.sinks as u64).max(sink_events);
            }
            if road.qim_check(&stepped).is_err() {
                qim_check_failures += 1;
            }
        }
    }

    json!({
        "trials": trials,
        "strict_candidates": strict_candidates,
        "eligible_count": eligible_count,
        "basic_holds": basic_holds,
        "strict_holds": strict_holds,
        "strict_extra_elisions": strict_extra_elisions,
        "missed_sink_events": missed_sink_events,
        "basic_implies_strict_violations": basic_implies_strict_violations,
        "qim_check_failures": qim_check_failures
    })
}

/// Negative boundary and R06 premise-rejection suite plus observer fault injection.
pub fn run_q10_strict_negative_suite() -> Value {
    let road = V1Road::new_shared_routes(
        "q10-c04-neg".into(),
        1.0,
        vec![
            vec![50.0, 10.0, 1.0, 1.0, 200.0, 1.0],
            vec![50.0, 10.0, 1.0, 1.0, 200.0, 1.0],
        ],
        vec![None, None],
        vec![vec![0, 1], vec![0]],
        vec![(0, 0), (1, 0)],
        vec![car_class()],
        vec![vec![0], vec![1]],
        vec![],
        10_000_000,
        Some(10_000_000),
        true,
    )
    .expect("c04 neg road");

    // 1. !clock_events with closed right endpoint a.target == end:
    //    t_closed = 10_000.0 (ulp = 1.8189894e-12), dt_closed = 1.0 + 2e-13 =>
    //    end_closed = t_closed + dt_closed == 10_001.0 in f64 while ready = end_closed - t_closed = 1.0 < dt_closed.
    //    Legacy `qim_no_sink_before(&s, end_closed)` returns `true` (10_001.0 >= 10_001.0),
    //    YET `qim_step(&mut s, dt_closed)` advances cursor to 1.0 where now = 10_001.0 == end_closed,
    //    skips the `clock_events` break, and emits 1 sink event!
    let mut cfg_no_ev = anchor_cfg();
    cfg_no_ev.clock_events = false;
    cfg_no_ev.clock_anchors = false;
    cfg_no_ev.source_causal = false;
    let t_closed = 10_000.0f64;
    let dt_closed = 1.0 + 2.0e-13;
    let end_closed = t_closed + dt_closed;
    let mut s_no_ev = road.qim_blank_config(t_closed, &cfg_no_ev).expect("no_ev state");
    s_no_ev.cells[0].queue.push_back(QimAtom {
        id: 1,
        tag: 1, // sink at cell 0 with target == end_closed!
        offset: 0,
        mass: 1.0,
        birth: 0.0,
        target: end_closed,
        enter: 0.0,
    });
    s_no_ev.totals[0] = 1.0;
    s_no_ev.ledger[0][0] = 1.0;
    let dec_no_ev = road.qim_no_sink_decision_dt(&s_no_ev, dt_closed);
    // Also isolate single-flag violation: clock_anchors=true but clock_events=false.
    let mut s_no_ev_only = road.qim_blank_config(10.0, &anchor_cfg()).expect("no_ev_only");
    s_no_ev_only.clock_events = false;
    let dec_no_ev_only = road.qim_no_sink_decision_dt(&s_no_ev_only, 1.0);
    let legacy_basic_at_closed_end = road.qim_no_sink_before(&s_no_ev, end_closed);
    let mut closed_end_sinks = 0u64;
    let mut s_no_ev_step = s_no_ev.clone();
    let st_no_ev = road
        .qim_step(&mut s_no_ev_step, dt_closed, Vec::new(), &mut |e| {
            if e.to.is_none() {
                closed_end_sinks += 1;
            }
        })
        .expect("closed end step");
    // Observer fault injection: an unsound predicate that relied on `qim_no_sink_before`
    // without `clock_events` would claim true here and incur missed_sink_events == 1.
    let fault_injected_missed_sinks = if legacy_basic_at_closed_end {
        (st_no_ev.sinks as u64).max(closed_end_sinks)
    } else {
        0
    };

    // 2. !clock_anchors
    let mut cfg_no_anc = anchor_cfg();
    cfg_no_anc.clock_anchors = false;
    let s_no_anc = road.qim_blank_config(10.0, &cfg_no_anc).expect("no_anc");
    let dec_no_anc = road.qim_no_sink_decision_dt(&s_no_anc, 1.0);

    // 3. dt == 0.0, dt < 0.0, NaN, and sub-ULP dt where s.t + dt == s.t
    let s_ok = road.qim_blank_config(86_000.0, &anchor_cfg()).expect("ok");
    let dec_dt_zero = road.qim_no_sink_decision_dt(&s_ok, 0.0);
    let dec_dt_neg = road.qim_no_sink_decision_dt(&s_ok, -0.5);
    let dec_dt_nan = road.qim_no_sink_decision_dt(&s_ok, f64::NAN);
    let dec_dt_sub_ulp = road.qim_no_sink_decision_dt(&s_ok, 1e-13);

    // 4. V03Bulk and FractionalV2 admission (single-premise isolation on anchor state)
    let mut s_bulk = road.qim_blank_config(10.0, &anchor_cfg()).expect("bulk");
    s_bulk.law = QimLaw::V03Bulk;
    let dec_bulk = road.qim_no_sink_decision_dt(&s_bulk, 1.0);

    let mut s_frac = road.qim_blank_config(10.0, &anchor_cfg()).expect("frac");
    s_frac.admission = QimAdmission::FractionalV2;
    let dec_frac = road.qim_no_sink_decision_dt(&s_frac, 1.0);

    // 5. 1-ULP upward rounding guard at t = 86_000.0:
    //    ulp(86_000.0) = 1.4551915228366852e-11.
    //    Lead non-sink atom has mass = 1.0e-11 (< ulp, > 0.5 * ulp), send_hi = 1.0,
    //    so without `.next_down()`, `fl(86000.0 + 1e-11 * (1 - 1e-12))` rounds UP to
    //    `86000.0 + ulp == end`, falsely breaking before inspecting the trailing sink atom!
    let t_hi = 86_000.0f64;
    let end_hi = t_hi.next_up();
    let dt_hi = end_hi - t_hi;
    let mut s_ulp = road.qim_blank_config(t_hi, &anchor_cfg()).expect("ulp state");
    s_ulp.cells[0].queue.push_back(QimAtom {
        id: 10,
        tag: 0, // non-sink transfer 0 -> 1
        offset: 0,
        mass: 1.0e-11,
        birth: 0.0,
        target: t_hi,
        enter: 0.0,
    });
    s_ulp.cells[0].queue.push_back(QimAtom {
        id: 11,
        tag: 1, // sink at cell 0
        offset: 0,
        mass: 1.0,
        birth: 0.0,
        target: t_hi,
        enter: 0.0,
    });
    s_ulp.totals[0] = 1.0 + 1.0e-11;
    s_ulp.ledger[0][0] = 1.0 + 1.0e-11;
    let dec_ulp = road.qim_no_sink_decision_dt(&s_ulp, dt_hi);

    json!({
        "no_clock_events_rejected": !dec_no_ev.eligible && !dec_no_ev.strict_holds && !dec_no_ev_only.eligible && !dec_no_ev_only.strict_holds,
        "no_clock_events_legacy_basic_false_positive": legacy_basic_at_closed_end,
        "no_clock_events_closed_endpoint_sinks_emitted": st_no_ev.sinks,
        "observer_fault_injection_missed_sinks": fault_injected_missed_sinks,
        "no_clock_anchors_rejected": !dec_no_anc.eligible && !dec_no_anc.strict_holds,
        "dt_zero_rejected": !dec_dt_zero.eligible && !dec_dt_zero.strict_holds,
        "dt_neg_rejected": !dec_dt_neg.eligible && !dec_dt_neg.strict_holds,
        "dt_nan_rejected": !dec_dt_nan.eligible && !dec_dt_nan.strict_holds,
        "dt_sub_ulp_rejected": !dec_dt_sub_ulp.eligible && !dec_dt_sub_ulp.strict_holds,
        "v03_bulk_rejected": !dec_bulk.eligible && !dec_bulk.strict_holds,
        "fractional_v2_rejected": !dec_frac.eligible && !dec_frac.strict_holds,
        "ulp_upward_rounding_guard_rejected_sink": dec_ulp.eligible && !dec_ulp.strict_holds
    })
}
