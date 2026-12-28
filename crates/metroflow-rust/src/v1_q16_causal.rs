//! Q16 J01 read-only 12-edge chronological cycle observer and legal `HoldUntil` control.
//! Completely outside `QIMSTAT4`/`QIMSTAT5` wire format and model identity.
//! All fields on `QimStepScratch` and `QimEngine` remain `None` unless the caller
//! explicitly configures `METROFLOW_QIM_CYCLE_TRACE` or `METROFLOW_QIM_HOLD_RULES`.

use super::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) const Q16_TARGET_CYCLE: [usize; 12] = [
    130, 135, 136, 133, 115, 116, 166, 176, 151, 113, 589, 590,
];
pub(crate) const Q16_EPS_NUM: f64 = 1e-11;
const Q16_H0_EPS: f64 = 1e-12;
const Q16_MAX_SNAPSHOTS: usize = 8192;

#[inline]
pub(crate) fn cycle_pos(cell: usize) -> Option<usize> {
    match cell {
        130 => Some(0),
        135 => Some(1),
        136 => Some(2),
        133 => Some(3),
        115 => Some(4),
        116 => Some(5),
        166 => Some(6),
        176 => Some(7),
        151 => Some(8),
        113 => Some(9),
        589 => Some(10),
        590 => Some(11),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HoldMode {
    #[default]
    LawfulQ17,
    LegacyQ16PreCand,
}

impl HoldMode {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::LawfulQ17 => "lawful_q17",
            Self::LegacyQ16PreCand => "legacy_q16_precand",
        }
    }
}

pub(crate) fn parse_hold_mode_env() -> CoreResult<HoldMode> {
    match std::env::var("METROFLOW_QIM_HOLD_MODE") {
        Ok(v) if v.trim().is_empty() || v.trim() == "lawful_q17" => Ok(HoldMode::LawfulQ17),
        Ok(v) if v.trim() == "legacy_q16_precand" => Ok(HoldMode::LegacyQ16PreCand),
        Ok(v) => Err(val(&format!("invalid METROFLOW_QIM_HOLD_MODE: {v}"))),
        Err(std::env::VarError::NotPresent) => Ok(HoldMode::LawfulQ17),
        Err(_) => Err(val("METROFLOW_QIM_HOLD_MODE is not valid UTF-8")),
    }
}

#[derive(Clone, Debug)]
pub(crate) struct HoldRule {
    pub vehicle_id: u32,
    pub offset: u32,
    pub from_cell: usize,
    pub to_cell: usize,
    pub release_t: f64,
}

pub(crate) fn parse_hold_rules_env() -> CoreResult<Option<Arc<[HoldRule]>>> {
    let raw = match std::env::var("METROFLOW_QIM_HOLD_RULES") {
        Ok(v) if !v.trim().is_empty() => v,
        Ok(_) => return Ok(None),
        Err(std::env::VarError::NotPresent) => return Ok(None),
        Err(_) => return Err(val("METROFLOW_QIM_HOLD_RULES is not valid UTF-8")),
    };
    let mut rules: Vec<HoldRule> = Vec::new();
    let mut seen = BTreeMap::<(u32, u32, usize, usize), ()>::new();
    for tok in raw.split(',') {
        let tok = tok.trim();
        if tok.is_empty() {
            return Err(val("empty token in METROFLOW_QIM_HOLD_RULES"));
        }
        let parts: Vec<&str> = tok.split(':').collect();
        if parts.len() != 5 {
            return Err(val(
                "METROFLOW_QIM_HOLD_RULES token must be vid:offset:from:to:release_bits",
            ));
        }
        let vehicle_id: u32 = parts[0]
            .parse()
            .map_err(|_| val("invalid vehicle_id in METROFLOW_QIM_HOLD_RULES"))?;
        let offset: u32 = parts[1]
            .parse()
            .map_err(|_| val("invalid offset in METROFLOW_QIM_HOLD_RULES"))?;
        let from_cell: usize = parts[2]
            .parse()
            .map_err(|_| val("invalid from_cell in METROFLOW_QIM_HOLD_RULES"))?;
        let to_cell: usize = parts[3]
            .parse()
            .map_err(|_| val("invalid to_cell in METROFLOW_QIM_HOLD_RULES"))?;
        let release_bits: u64 = parts[4]
            .parse()
            .map_err(|_| val("invalid release_bits in METROFLOW_QIM_HOLD_RULES"))?;
        let release_t = f64::from_bits(release_bits);
        if !release_t.is_finite() || release_t < 0.0 {
            return Err(val("METROFLOW_QIM_HOLD_RULES release_t must be finite and >= 0"));
        }
        if seen.insert((vehicle_id, offset, from_cell, to_cell), ()).is_some() {
            return Err(val("duplicate rule key in METROFLOW_QIM_HOLD_RULES"));
        }
        rules.push(HoldRule {
            vehicle_id,
            offset,
            from_cell,
            to_cell,
            release_t,
        });
    }
    Ok(Some(Arc::from(rules)))
}

#[inline]
pub(crate) fn find_hold_rule(
    rules: &[HoldRule],
    vehicle_id: u32,
    offset: u32,
    from_cell: usize,
    to_cell: Option<usize>,
) -> Option<(usize, &HoldRule)> {
    let to = to_cell?;
    for (idx, r) in rules.iter().enumerate() {
        if r.vehicle_id == vehicle_id
            && r.offset == offset
            && r.from_cell == from_cell
            && r.to_cell == to
        {
            return Some((idx, r));
        }
    }
    None
}

#[derive(Clone, Debug)]
struct AtomSnap {
    id: u32,
    tag: u32,
    offset: u32,
    dest: Option<usize>,
    fp_m: f64,
    enter_t: f64,
    target_t: f64,
}

#[derive(Clone, Debug)]
struct CellSnap {
    cell: usize,
    storage_m: f64,
    receive_m: f64,
    free_m: f64,
    green: bool,
    debt: f64,
    debt_to: usize,
    debt_deadline: Option<f64>,
    head_claim: bool,
    pending_claim: bool,
    head_claim_to_m: f64,
    pending_claim_m: f64,
    queue: VecDeque<AtomSnap>,
    incoming: Vec<AtomSnap>,
    /// (maturity_t, len_m, from_slab_start)
    holes: VecDeque<(f64, f64, bool)>,
    start_holes_len: usize,
}

#[derive(Clone, Debug)]
pub(crate) enum RawQ16EventKind {
    RoadMove {
        from: usize,
        to: Option<usize>,
        atom_id: u32,
        tag: u32,
        offset: u32,
        fp_m: f64,
        dest_after: Option<usize>,
        target_before: f64,
        hole_mat_t: Option<f64>,
    },
    SourceAdmit {
        to: usize,
        atom_id: u32,
        tag: u32,
        offset: u32,
        fp_m: f64,
    },
    Reject {
        from: Option<usize>,
        to: Option<usize>,
        atom_id: u32,
        reason_code: u8,
        required_m: f64,
        space_m: f64,
    },
    HoldHeld {
        rule_idx: usize,
        from: usize,
        to: usize,
        atom_id: u32,
        required_m: f64,
        space_m: f64,
        contested: bool,
    },
    HoldReleased {
        rule_idx: usize,
        from: usize,
        to: usize,
        atom_id: u32,
    },
    HoldPassed {
        rule_idx: usize,
        from: usize,
        to: usize,
        atom_id: u32,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct RawQ16Event {
    pub t: f64,
    pub node_ni: usize,
    pub local_seq: u64,
    pub kind: RawQ16EventKind,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Q16StepCapture {
    pub t_start: f64,
    pub t_end: f64,
    pub valid: bool,
    pub settle: bool,
    pub next_local_seq: u64,
    cells: Option<Box<[CellSnap; 12]>>,
    pub events: Vec<RawQ16Event>,
}

impl Q16StepCapture {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn clear(&mut self) {
        self.t_start = 0.0;
        self.t_end = 0.0;
        self.valid = false;
        self.settle = false;
        self.next_local_seq = 0;
        self.cells = None;
        self.events.clear();
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin_slab(
        &mut self,
        road: &V1Road,
        s: &QimRoadState,
        ext: &[(Vec<usize>, usize)],
        t: f64,
        end: f64,
        dt: f64,
        settle: bool,
        receive: &[f64],
        free: &[f64],
        start_holes: &[usize],
        reserved: &[f64],
        holes_event: bool,
    ) {
        self.clear();
        self.t_start = t;
        self.t_end = end;
        self.settle = settle;
        let mid = t + dt / 2.0;
        let mut head_claim_into = [0.0f64; 12];
        for (ci, c) in s.cells.iter().enumerate() {
            if c.head_claim {
                if let Some(a) = c.queue.front() {
                    if let Some(j) = road.qim_dest(ext, a) {
                        if let Some(k) = cycle_pos(j) {
                            head_claim_into[k] += a.mass * road.qim_footprint(ext, a.tag);
                        }
                    }
                }
            }
            let _ = ci;
        }
        let snaps: [CellSnap; 12] = std::array::from_fn(|k| {
            let v = Q16_TARGET_CYCLE[k];
            let c = &s.cells[v];
            let queue = c
                .queue
                .iter()
                .map(|a| AtomSnap {
                    id: a.id,
                    tag: a.tag,
                    offset: a.offset,
                    dest: road.qim_dest(ext, a),
                    fp_m: a.mass * road.qim_footprint(ext, a.tag),
                    enter_t: a.enter,
                    target_t: a.target,
                })
                .collect();
            let holes = c
                .holes
                .iter()
                .map(|&(mt, lm)| (mt, lm, true))
                .collect();
            let pending_claim_m = if c.pending_claim {
                c.pending
                    .front()
                    .map_or(0.0, |a| a.mass * road.qim_footprint(ext, a.tag))
            } else {
                0.0
            };
            let _ = reserved;
            CellSnap {
                cell: v,
                storage_m: road.qim_storage(s, v),
                receive_m: receive[v],
                free_m: free[v],
                green: road.green(v, mid),
                debt: c.debt,
                debt_to: c.debt_to,
                debt_deadline: c.debt_epoch.map(|e| e.deadline),
                head_claim: c.head_claim,
                pending_claim: c.pending_claim,
                head_claim_to_m: head_claim_into[k],
                pending_claim_m,
                queue,
                incoming: Vec::new(),
                holes,
                start_holes_len: if holes_event { start_holes[v] } else { c.holes.len() },
            }
        });
        self.cells = Some(Box::new(snaps));
        self.valid = true;
    }

    pub(crate) fn push_event(&mut self, t: f64, node_ni: usize, kind: RawQ16EventKind) {
        let local_seq = self.next_local_seq;
        self.next_local_seq += 1;
        self.events.push(RawQ16Event {
            t,
            node_ni,
            local_seq,
            kind,
        });
    }

    pub(crate) fn take_snapshot(&mut self) -> Q16StepCapture {
        let out = Q16StepCapture {
            t_start: self.t_start,
            t_end: self.t_end,
            valid: self.valid,
            settle: self.settle,
            next_local_seq: self.next_local_seq,
            cells: self.cells.take(),
            events: std::mem::take(&mut self.events),
        };
        self.valid = false;
        self.next_local_seq = 0;
        out
    }
}

#[derive(Clone, Debug)]
struct HoldTelemetry {
    vehicle_id: u32,
    offset: u32,
    from_cell: usize,
    to_cell: usize,
    release_t: f64,
    hold_checks: u64,
    contested_holds: u64,
    uncontested_holds: u64,
    first_hold_s: Option<f64>,
    last_hold_s: Option<f64>,
    first_hold_space_m: Option<f64>,
    min_hold_space_m: Option<f64>,
    required_m: Option<f64>,
    released_s: Option<f64>,
    passed_s: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct EvalMetrics {
    s_m: [f64; 12],
    o_m: [f64; 12],
    r_m: [f64; 12],
    h_m: [f64; 12],
    a_m: [f64; 12],
    b_m: [f64; 12],
    next_hole_s: [f64; 12],
    p_b: bool,
    p_b_exact: bool,
    p_h0: bool,
    boundary_ambiguous: bool,
}

fn eval_cycle(cells: &[CellSnap; 12]) -> EvalMetrics {
    let mut s_m = [0.0f64; 12];
    let mut o_m = [0.0f64; 12];
    let mut r_m = [0.0f64; 12];
    let mut h_m = [0.0f64; 12];
    let mut a_m = [0.0f64; 12];
    let mut b_m = [0.0f64; 12];
    let mut next_hole_s = [f64::INFINITY; 12];
    for k in 0..12 {
        let c = &cells[k];
        s_m[k] = c.storage_m;
        let q_occ: f64 = c.queue.iter().map(|a| a.fp_m).sum();
        let inc_occ: f64 = c.incoming.iter().map(|a| a.fp_m).sum();
        o_m[k] = q_occ + inc_occ;
        r_m[k] = c.head_claim_to_m + c.pending_claim_m;
        h_m[k] = c.holes.iter().map(|h| h.1).sum();
        if let Some(h0) = c.holes.iter().map(|h| h.0).min_by(f64::total_cmp) {
            next_hole_s[k] = h0;
        }
        b_m[k] = (s_m[k] - o_m[k]).max(0.0);
        a_m[k] = (s_m[k] - o_m[k] - r_m[k] - h_m[k]).max(0.0);
    }
    let mut p_b = true;
    let mut p_b_exact = true;
    let mut boundary_ambiguous = false;
    for k in 0..12 {
        let nk = (k + 1) % 12;
        let dest = Q16_TARGET_CYCLE[nk];
        let u = &cells[k];
        let Some(head) = u.queue.front() else {
            p_b = false;
            p_b_exact = false;
            continue;
        };
        if head.dest != Some(dest) || u.head_claim {
            p_b = false;
            p_b_exact = false;
            continue;
        }
        let req = head.fp_m;
        let strict = b_m[nk] + QIM_SPACE_EPS + Q16_EPS_NUM < req;
        let exact = b_m[nk] + QIM_SPACE_EPS < req;
        if strict != exact {
            boundary_ambiguous = true;
        }
        if !strict {
            p_b = false;
        }
        if !exact {
            p_b_exact = false;
        }
    }
    let p_h0 = p_b && h_m.iter().all(|&h| h <= Q16_H0_EPS);
    EvalMetrics {
        s_m,
        o_m,
        r_m,
        h_m,
        a_m,
        b_m,
        next_hole_s,
        p_b,
        p_b_exact,
        p_h0,
        boundary_ambiguous,
    }
}

fn opt_fin(x: f64) -> Value {
    if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}

fn snapshot_json(
    seq: u64,
    when: &str,
    trigger: &str,
    t: f64,
    phase: u8,
    node_ni: Option<usize>,
    local_seq: Option<u64>,
    detail: Value,
    cells: &[CellSnap; 12],
    m: &EvalMetrics,
) -> Value {
    let edges: Vec<Value> = (0..12)
        .map(|k| {
            let nk = (k + 1) % 12;
            let u = &cells[k];
            let v = &cells[nk];
            let head = u.queue.front();
            json!({
                "from": Q16_TARGET_CYCLE[k],
                "to": Q16_TARGET_CYCLE[nk],
                "head_id": head.map(|a| a.id),
                "head_tag": head.map(|a| a.tag),
                "head_offset": head.map(|a| a.offset),
                "head_dest": head.and_then(|a| a.dest),
                "head_req_m": head.map(|a| a.fp_m),
                "head_enter_s": head.map(|a| a.enter_t),
                "head_target_s": head.map(|a| a.target_t),
                "from_green": u.green,
                "from_debt": u.debt,
                "from_debt_to": if u.debt_to == usize::MAX { Value::Null } else { json!(u.debt_to) },
                "from_debt_deadline_s": u.debt_deadline.map(opt_fin).unwrap_or(Value::Null),
                "from_head_claim": u.head_claim,
                "from_queue_len": u.queue.len(),
                "from_incoming_len": u.incoming.len(),
                "to_storage_m": m.s_m[nk],
                "to_occ_m": m.o_m[nk],
                "to_reserved_m": m.r_m[nk],
                "to_holes_m": m.h_m[nk],
                "to_available_a_m": m.a_m[nk],
                "to_upper_b_m": m.b_m[nk],
                "to_next_hole_s": opt_fin(m.next_hole_s[nk]),
                "to_receive_m": v.receive_m,
                "to_free_m": v.free_m,
                "to_pending_claim": v.pending_claim,
            })
        })
        .collect();
    json!({
        "seq": seq,
        "when": when,
        "trigger": trigger,
        "t_s": t,
        "t_bits": t.to_bits(),
        "phase": phase,
        "node_ni": node_ni,
        "local_seq": local_seq,
        "detail": detail,
        "p_b": m.p_b,
        "p_b_exact": m.p_b_exact,
        "p_h0": m.p_h0,
        "boundary_ambiguous": m.boundary_ambiguous,
        "edges": edges,
    })
}

fn parse_window_pair(var: &str) -> CoreResult<Option<(f64, f64)>> {
    let raw = match std::env::var(var) {
        Ok(v) if !v.trim().is_empty() => v,
        Ok(_) => return Ok(None),
        Err(std::env::VarError::NotPresent) => return Ok(None),
        Err(_) => return Err(val(&format!("{var} is not valid UTF-8"))),
    };
    let (a, b) = raw
        .split_once(':')
        .ok_or_else(|| val(&format!("{var} must be lo:hi")))?;
    let lo: f64 = a.trim().parse().map_err(|_| val(&format!("invalid {var} lo")))?;
    let hi: f64 = b.trim().parse().map_err(|_| val(&format!("invalid {var} hi")))?;
    if !lo.is_finite() || !hi.is_finite() || !(hi > lo) {
        return Err(val(&format!("{var} requires finite lo < hi")));
    }
    Ok(Some((lo, hi)))
}

#[derive(Clone, Debug)]
struct EntryRecord {
    u_idx: usize,
    occ: u32,
    entry_kind: &'static str,
    vehicle_id: u32,
    tag: u32,
    offset: u32,
    from_cell: Option<usize>,
    to_cell: usize,
    t_s: f64,
    t_bits: u64,
    footprint_m: f64,
}

#[derive(Clone, Debug)]
struct WatchedPassage {
    from: usize,
    to: usize,
    vehicle_id: u32,
    offset: u32,
    t_s: f64,
    t_bits: u64,
}

#[derive(Clone, Debug)]
struct FlipRecord {
    t_s: f64,
    t_bits: u64,
    trigger: String,
    phase: u8,
    seq: u64,
    prior_snapshot: Value,
    post_snapshot: Value,
}

pub(crate) struct Q16CycleObserver {
    out_path: PathBuf,
    snap_window: (f64, f64),
    entry_window: (f64, f64),
    snap_cap: usize,
    snap_seq: u64,
    dropped_snapshots: u64,
    reject_events_in_window: u64,
    snapshots: Vec<Value>,
    entries: Vec<EntryRecord>,
    entry_occ: BTreeMap<(u32, u32, Option<usize>, usize), u32>,
    seen_rejects: BTreeMap<(Option<usize>, Option<usize>, u32, u8, u64, u64, u64), ()>,
    initialized: bool,
    last_t: f64,
    prev_p_b: bool,
    prev_p_b_exact: bool,
    prev_p_h0: bool,
    last_snapshot_value: Option<Value>,
    p_b_at_window_start: Option<(f64, bool, Value)>,
    first_p_b_flip: Option<FlipRecord>,
    first_p_b_exact_flip: Option<FlipRecord>,
    first_p_h0_flip: Option<FlipRecord>,
    p_b_true_flips: u64,
    p_b_reversions: u64,
    p_h0_true_flips: u64,
    p_h0_reversions: u64,
    boundary_ambiguous_count: u64,
    window_start_heads: BTreeMap<usize, u32>,
    head_passages_after_window: Vec<WatchedPassage>,
    cycle_moves_after_window_start: u64,
    hold_mode: HoldMode,
    holds: Vec<HoldTelemetry>,
    final_metrics: Option<EvalMetrics>,
    final_snapshot: Option<Value>,
    committed_slabs: u64,
    crosscheck_ok: bool,
}

impl Q16CycleObserver {
    pub(crate) fn from_env(hold_rules: Option<&[HoldRule]>, hold_mode: HoldMode) -> CoreResult<Option<Self>> {
        let out_path = match std::env::var_os("METROFLOW_QIM_CYCLE_TRACE") {
            Some(p) if !p.is_empty() => PathBuf::from(p),
            _ => return Ok(None),
        };
        if !out_path.is_absolute()
            || out_path.exists()
            || !out_path.parent().is_some_and(|d| d.is_dir())
        {
            return Err(val(
                "METROFLOW_QIM_CYCLE_TRACE requires a fresh absolute path under an existing directory",
            ));
        }
        let snap_window =
            parse_window_pair("METROFLOW_QIM_CYCLE_WINDOW")?.unwrap_or((40192.0, 40203.0));
        let entry_window =
            parse_window_pair("METROFLOW_QIM_CYCLE_ENTRY_WINDOW")?.unwrap_or((40192.0, 40202.0));
        let holds = hold_rules
            .unwrap_or(&[])
            .iter()
            .map(|r| HoldTelemetry {
                vehicle_id: r.vehicle_id,
                offset: r.offset,
                from_cell: r.from_cell,
                to_cell: r.to_cell,
                release_t: r.release_t,
                hold_checks: 0,
                contested_holds: 0,
                uncontested_holds: 0,
                first_hold_s: None,
                last_hold_s: None,
                first_hold_space_m: None,
                min_hold_space_m: None,
                required_m: None,
                released_s: None,
                passed_s: None,
            })
            .collect();
        Ok(Some(Self {
            out_path,
            snap_window,
            entry_window,
            snap_cap: Q16_MAX_SNAPSHOTS,
            snap_seq: 0,
            dropped_snapshots: 0,
            reject_events_in_window: 0,
            snapshots: Vec::new(),
            entries: Vec::new(),
            entry_occ: BTreeMap::new(),
            seen_rejects: BTreeMap::new(),
            initialized: false,
            last_t: 0.0,
            prev_p_b: false,
            prev_p_b_exact: false,
            prev_p_h0: false,
            last_snapshot_value: None,
            p_b_at_window_start: None,
            first_p_b_flip: None,
            first_p_b_exact_flip: None,
            first_p_h0_flip: None,
            p_b_true_flips: 0,
            p_b_reversions: 0,
            p_h0_true_flips: 0,
            p_h0_reversions: 0,
            boundary_ambiguous_count: 0,
            window_start_heads: BTreeMap::new(),
            head_passages_after_window: Vec::new(),
            cycle_moves_after_window_start: 0,
            hold_mode,
            holds,
            final_metrics: None,
            final_snapshot: None,
            committed_slabs: 0,
            crosscheck_ok: true,
        }))
    }

    fn record_snap(&mut self, val: Value, force: bool) {
        if force || self.snapshots.len() < self.snap_cap {
            self.snapshots.push(val);
        } else {
            self.dropped_snapshots += 1;
        }
    }

    fn in_snap_window(&self, t: f64) -> bool {
        t >= self.snap_window.0 && t <= self.snap_window.1
    }

    fn in_entry_window(&self, t: f64) -> bool {
        t >= self.entry_window.0 && t < self.entry_window.1
    }

    fn update_transitions(
        &mut self,
        t: f64,
        phase: u8,
        trigger: &str,
        prior_snap: &Value,
        post_snap: &Value,
        m: &EvalMetrics,
    ) {
        if m.boundary_ambiguous {
            self.boundary_ambiguous_count += 1;
        }
        if !self.initialized {
            self.initialized = true;
            self.prev_p_b = m.p_b;
            self.prev_p_b_exact = m.p_b_exact;
            self.prev_p_h0 = m.p_h0;
            self.last_snapshot_value = Some(post_snap.clone());
            if m.p_b {
                self.p_b_true_flips += 1;
                self.first_p_b_flip = Some(FlipRecord {
                    t_s: t,
                    t_bits: t.to_bits(),
                    trigger: trigger.to_string(),
                    phase,
                    seq: self.snap_seq,
                    prior_snapshot: prior_snap.clone(),
                    post_snapshot: post_snap.clone(),
                });
            }
            if m.p_b_exact {
                self.first_p_b_exact_flip = Some(FlipRecord {
                    t_s: t,
                    t_bits: t.to_bits(),
                    trigger: trigger.to_string(),
                    phase,
                    seq: self.snap_seq,
                    prior_snapshot: prior_snap.clone(),
                    post_snapshot: post_snap.clone(),
                });
            }
            if m.p_h0 {
                self.p_h0_true_flips += 1;
                self.first_p_h0_flip = Some(FlipRecord {
                    t_s: t,
                    t_bits: t.to_bits(),
                    trigger: trigger.to_string(),
                    phase,
                    seq: self.snap_seq,
                    prior_snapshot: prior_snap.clone(),
                    post_snapshot: post_snap.clone(),
                });
            }
            return;
        }
        if !self.prev_p_b && m.p_b {
            self.p_b_true_flips += 1;
            if self.first_p_b_flip.is_none() {
                self.first_p_b_flip = Some(FlipRecord {
                    t_s: t,
                    t_bits: t.to_bits(),
                    trigger: trigger.to_string(),
                    phase,
                    seq: self.snap_seq,
                    prior_snapshot: prior_snap.clone(),
                    post_snapshot: post_snap.clone(),
                });
            }
        } else if self.prev_p_b && !m.p_b {
            self.p_b_reversions += 1;
        }
        if !self.prev_p_b_exact && m.p_b_exact && self.first_p_b_exact_flip.is_none() {
            self.first_p_b_exact_flip = Some(FlipRecord {
                t_s: t,
                t_bits: t.to_bits(),
                trigger: trigger.to_string(),
                phase,
                seq: self.snap_seq,
                prior_snapshot: prior_snap.clone(),
                post_snapshot: post_snap.clone(),
            });
        }
        if !self.prev_p_h0 && m.p_h0 {
            self.p_h0_true_flips += 1;
            if self.first_p_h0_flip.is_none() {
                self.first_p_h0_flip = Some(FlipRecord {
                    t_s: t,
                    t_bits: t.to_bits(),
                    trigger: trigger.to_string(),
                    phase,
                    seq: self.snap_seq,
                    prior_snapshot: prior_snap.clone(),
                    post_snapshot: post_snap.clone(),
                });
            }
        } else if self.prev_p_h0 && !m.p_h0 {
            self.p_h0_reversions += 1;
        }
        self.prev_p_b = m.p_b;
        self.prev_p_b_exact = m.p_b_exact;
        self.prev_p_h0 = m.p_h0;
        self.last_snapshot_value = Some(post_snap.clone());
    }

    pub(crate) fn commit_slab(
        &mut self,
        road: &V1Road,
        post_state: &QimRoadState,
        mut cap: Q16StepCapture,
    ) -> CoreResult<()> {
        if !cap.valid {
            return Err(val("Q16CycleObserver received uninitialized Q16StepCapture"));
        }
        let mut cells = cap
            .cells
            .take()
            .ok_or_else(|| val("Q16CycleObserver missing slab-start cell snapshot"))?;
        self.committed_slabs += 1;
        self.last_t = cap.t_end;

        // Track window start status as soon as clock reaches entry_window.0.
        if self.p_b_at_window_start.is_none() && cap.t_start >= self.entry_window.0 {
            let m0 = eval_cycle(&cells);
            let s0 = snapshot_json(
                self.snap_seq,
                "window_start",
                "window_start",
                cap.t_start,
                0,
                None,
                None,
                json!({}),
                &cells,
                &m0,
            );
            for k in 0..12 {
                if let Some(head) = cells[k].queue.front() {
                    self.window_start_heads.insert(Q16_TARGET_CYCLE[k], head.id);
                }
            }
            self.p_b_at_window_start = Some((cap.t_start, m0.p_b, s0));
        }

        // Gather chronological events: Phase 0 = start-of-slab hole maturations in (t_start, t_end].
        #[derive(Clone)]
        enum ChronoEvent {
            HoleMature { k: usize, mat_t: f64, len_m: f64 },
            Raw(RawQ16Event),
        }
        let mut timeline: Vec<(f64, u8, usize, u64, ChronoEvent)> = Vec::new();
        if !cap.settle {
            for k in 0..12 {
                for &(mt, lm, from_start) in &cells[k].holes {
                    if from_start && mt > cap.t_start && mt <= cap.t_end {
                        timeline.push((
                            mt,
                            0,
                            k,
                            0,
                            ChronoEvent::HoleMature {
                                k,
                                mat_t: mt,
                                len_m: lm,
                            },
                        ));
                    }
                }
            }
        }
        for ev in cap.events.drain(..) {
            timeline.push((ev.t, 1, ev.node_ni, ev.local_seq, ChronoEvent::Raw(ev)));
        }
        timeline.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
                .then(a.3.cmp(&b.3))
        });

        let init_m = eval_cycle(&cells);
        if !self.initialized {
            let s0 = snapshot_json(
                self.snap_seq,
                "init",
                "init",
                cap.t_start,
                0,
                None,
                None,
                json!({}),
                &cells,
                &init_m,
            );
            self.update_transitions(cap.t_start, 0, "init", &s0, &s0, &init_m);
        }

        for (tau, phase, node_ni, local_seq, cev) in timeline {
            let pre_m = eval_cycle(&cells);
            let mut need_snap = self.in_snap_window(tau);
            let all_aligned = (0..12).all(|k| {
                let nk = (k + 1) % 12;
                cells[k]
                    .queue
                    .front()
                    .is_some_and(|a| a.dest == Some(Q16_TARGET_CYCLE[nk]))
            });
            let pre_cells_opt = if need_snap || all_aligned || self.prev_p_b || self.prev_p_h0 || self.prev_p_b_exact {
                Some(cells.clone())
            } else {
                None
            };
            let (trigger, detail, capture_reject) = match cev {
                ChronoEvent::HoleMature { k, mat_t, len_m } => {
                    let pos = cells[k]
                        .holes
                        .iter()
                        .position(|&(mt, lm, fs)| fs && mt.to_bits() == mat_t.to_bits() && lm.to_bits() == len_m.to_bits());
                    if let Some(idx) = pos {
                        cells[k].holes.remove(idx);
                    } else {
                        return Err(val(&format!(
                            "Q16CycleObserver failed to pop scheduled hole on cell {} at {}",
                            Q16_TARGET_CYCLE[k], mat_t
                        )));
                    }
                    (
                        "hole_mature",
                        json!({"cell": Q16_TARGET_CYCLE[k], "len_m": len_m, "mat_t_s": mat_t}),
                        false,
                    )
                }
                ChronoEvent::Raw(ev) => match ev.kind {
                    RawQ16EventKind::RoadMove {
                        from,
                        to,
                        atom_id,
                        tag,
                        offset,
                        fp_m,
                        dest_after,
                        target_before,
                        hole_mat_t,
                    } => {
                        if let Some(fk) = cycle_pos(from) {
                            let front = cells[fk].queue.pop_front().ok_or_else(|| {
                                val(&format!(
                                    "Q16CycleObserver queue underflow on cell {from} for vehicle {atom_id} at {tau}"
                                ))
                            })?;
                            if front.id != atom_id {
                                return Err(val(&format!(
                                    "Q16CycleObserver head mismatch on cell {from}: expected {}, got {} at {tau}",
                                    front.id, atom_id
                                )));
                            }
                            cells[fk].debt = 1.0;
                            cells[fk].debt_to = to.unwrap_or(usize::MAX);
                            if let Some(mt) = hole_mat_t {
                                cells[fk].holes.push_back((mt, fp_m, false));
                            }
                            if tau >= self.entry_window.0 {
                                self.cycle_moves_after_window_start += 1;
                                if let Some(dest) = to {
                                    if self.window_start_heads.get(&from) == Some(&atom_id)
                                        || (from == 151 && dest == 113)
                                        || (from == 113 && dest == 589)
                                    {
                                        if self.head_passages_after_window.len() < 4096 {
                                            self.head_passages_after_window.push(WatchedPassage {
                                                from,
                                                to: dest,
                                                vehicle_id: atom_id,
                                                offset,
                                                t_s: tau,
                                                t_bits: tau.to_bits(),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(dest) = to {
                            if let Some(tk) = cycle_pos(dest) {
                                cells[tk].incoming.push(AtomSnap {
                                    id: atom_id,
                                    tag,
                                    offset: offset + 1,
                                    dest: dest_after,
                                    fp_m,
                                    enter_t: tau,
                                    target_t: f64::NAN,
                                });
                                if cycle_pos(from).is_none() && self.in_entry_window(tau) {
                                    let occ_key = (atom_id, offset, Some(from), dest);
                                    let occ = *self.entry_occ.entry(occ_key).or_insert(0);
                                    self.entry_occ.insert(occ_key, occ + 1);
                                    let u_idx = self.entries.len();
                                    self.entries.push(EntryRecord {
                                        u_idx,
                                        occ,
                                        entry_kind: "road_entry",
                                        vehicle_id: atom_id,
                                        tag,
                                        offset,
                                        from_cell: Some(from),
                                        to_cell: dest,
                                        t_s: tau,
                                        t_bits: tau.to_bits(),
                                        footprint_m: fp_m,
                                    });
                                }
                            }
                        }
                        (
                            "road_move",
                            json!({
                                "from": from,
                                "to": to,
                                "vehicle_id": atom_id,
                                "tag": tag,
                                "offset": offset,
                                "fp_m": fp_m,
                                "ready_s": target_before,
                                "hole_mat_t_s": hole_mat_t,
                            }),
                            false,
                        )
                    }
                    RawQ16EventKind::SourceAdmit {
                        to,
                        atom_id,
                        tag,
                        offset,
                        fp_m,
                    } => {
                        if let Some(tk) = cycle_pos(to) {
                            cells[tk].incoming.push(AtomSnap {
                                id: atom_id,
                                tag,
                                offset,
                                dest: None,
                                fp_m,
                                enter_t: tau,
                                target_t: f64::NAN,
                            });
                            if self.in_entry_window(tau) {
                                let occ_key = (atom_id, offset, None, to);
                                let occ = *self.entry_occ.entry(occ_key).or_insert(0);
                                self.entry_occ.insert(occ_key, occ + 1);
                                let u_idx = self.entries.len();
                                self.entries.push(EntryRecord {
                                    u_idx,
                                    occ,
                                    entry_kind: "source_admit",
                                    vehicle_id: atom_id,
                                    tag,
                                    offset,
                                    from_cell: None,
                                    to_cell: to,
                                    t_s: tau,
                                    t_bits: tau.to_bits(),
                                    footprint_m: fp_m,
                                });
                            }
                        }
                        (
                            "source_admit",
                            json!({"to": to, "vehicle_id": atom_id, "tag": tag, "offset": offset, "fp_m": fp_m}),
                            false,
                        )
                    }
                    RawQ16EventKind::Reject {
                        from,
                        to,
                        atom_id,
                        reason_code,
                        required_m,
                        space_m,
                    } => {
                        if need_snap {
                            self.reject_events_in_window += 1;
                            let dk = to.and_then(cycle_pos);
                            let (bb, hb, ab) = dk
                                .map_or((0, 0, 0), |k| (pre_m.b_m[k].to_bits(), pre_m.h_m[k].to_bits(), pre_m.a_m[k].to_bits()));
                            let key = (from, to, atom_id, reason_code, bb, hb, ab);
                            if self.seen_rejects.insert(key, ()).is_some() {
                                need_snap = false;
                            }
                        }
                        (
                            "reject",
                            json!({
                                "from": from,
                                "to": to,
                                "vehicle_id": atom_id,
                                "reason_code": reason_code,
                                "required_m": required_m,
                                "space_m": opt_fin(space_m),
                            }),
                            true,
                        )
                    }
                    RawQ16EventKind::HoldHeld {
                        rule_idx,
                        from,
                        to,
                        atom_id,
                        required_m,
                        space_m,
                        contested,
                    } => {
                        if let Some(h) = self.holds.get_mut(rule_idx) {
                            h.hold_checks += 1;
                            if contested {
                                h.contested_holds += 1;
                            } else {
                                h.uncontested_holds += 1;
                            }
                            if h.first_hold_s.is_none() {
                                h.first_hold_s = Some(tau);
                                if space_m.is_finite() {
                                    h.first_hold_space_m = Some(space_m);
                                }
                            }
                            if space_m.is_finite() {
                                h.min_hold_space_m = Some(
                                    h.min_hold_space_m.map_or(space_m, |cur| cur.min(space_m)),
                                );
                            }
                            if h.required_m.is_none() && required_m.is_finite() {
                                h.required_m = Some(required_m);
                            }
                            h.last_hold_s = Some(tau);
                        }
                        (
                            "hold_held",
                            json!({
                                "rule_idx": rule_idx,
                                "from": from,
                                "to": to,
                                "vehicle_id": atom_id,
                                "required_m": opt_fin(required_m),
                                "space_m": opt_fin(space_m),
                                "contested": contested,
                            }),
                            false,
                        )
                    }
                    RawQ16EventKind::HoldReleased {
                        rule_idx,
                        from,
                        to,
                        atom_id,
                    } => {
                        if let Some(h) = self.holds.get_mut(rule_idx) {
                            if h.released_s.is_none() {
                                h.released_s = Some(tau);
                            }
                        }
                        (
                            "hold_released",
                            json!({"rule_idx": rule_idx, "from": from, "to": to, "vehicle_id": atom_id}),
                            false,
                        )
                    }
                    RawQ16EventKind::HoldPassed {
                        rule_idx,
                        from,
                        to,
                        atom_id,
                    } => {
                        if let Some(h) = self.holds.get_mut(rule_idx) {
                            if h.passed_s.is_none() {
                                h.passed_s = Some(tau);
                            }
                        }
                        (
                            "hold_passed",
                            json!({"rule_idx": rule_idx, "from": from, "to": to, "vehicle_id": atom_id}),
                            false,
                        )
                    }
                },
            };

            let post_m = eval_cycle(&cells);
            let flip_pb = (!self.prev_p_b && post_m.p_b) || (self.prev_p_b && !post_m.p_b);
            let flip_ph0 = (!self.prev_p_h0 && post_m.p_h0) || (self.prev_p_h0 && !post_m.p_h0);
            let flip_pb_exact = !self.prev_p_b_exact && post_m.p_b_exact;

            let mut pre_val_opt = None;
            if need_snap || flip_pb || flip_ph0 || flip_pb_exact {
                let s_seq = self.snap_seq;
                self.snap_seq += 1;
                let pre_snap_cells = pre_cells_opt.as_deref().unwrap_or(&cells);
                let pre_val = snapshot_json(
                    s_seq,
                    "pre",
                    trigger,
                    tau,
                    phase,
                    Some(node_ni),
                    Some(local_seq),
                    detail.clone(),
                    pre_snap_cells,
                    &pre_m,
                );
                let post_val = snapshot_json(
                    s_seq,
                    "post",
                    trigger,
                    tau,
                    phase,
                    Some(node_ni),
                    Some(local_seq),
                    detail,
                    &cells,
                    &post_m,
                );
                let prior = if pre_cells_opt.is_some() {
                    pre_val.clone()
                } else {
                    self.last_snapshot_value.clone().unwrap_or_else(|| pre_val.clone())
                };
                if need_snap && !capture_reject {
                    self.record_snap(pre_val, false);
                }
                if need_snap {
                    self.record_snap(post_val.clone(), false);
                }
                if flip_pb || flip_ph0 || flip_pb_exact {
                    self.update_transitions(tau, phase, trigger, &prior, &post_val, &post_m);
                } else {
                    if post_m.boundary_ambiguous {
                        self.boundary_ambiguous_count += 1;
                    }
                    self.prev_p_b = post_m.p_b;
                    self.prev_p_b_exact = post_m.p_b_exact;
                    self.prev_p_h0 = post_m.p_h0;
                    self.last_snapshot_value = Some(post_val);
                }
                pre_val_opt = Some(());
            }
            if pre_val_opt.is_none() {
                let _ = capture_reject;
                if post_m.boundary_ambiguous {
                    self.boundary_ambiguous_count += 1;
                }
                self.prev_p_b = post_m.p_b;
                self.prev_p_b_exact = post_m.p_b_exact;
                self.prev_p_h0 = post_m.p_h0;
            }
        }

        // End-of-slab merge & strict cross-check against authoritative post_state.cells.
        let ext_slice = &post_state.extra_routes;
        for k in 0..12 {
            let v = Q16_TARGET_CYCLE[k];
            let real_c = &post_state.cells[v];
            let sim_c = &mut cells[k];
            sim_c.incoming.sort_by(|a, b| a.enter_t.total_cmp(&b.enter_t));
            let mut sim_ids: Vec<u32> = sim_c.queue.iter().map(|a| a.id).collect();
            for inc in sim_c.incoming.drain(..) {
                sim_ids.push(inc.id);
                sim_c.queue.push_back(inc);
            }
            let real_ids: Vec<u32> = real_c.queue.iter().map(|a| a.id).collect();
            if sim_ids != real_ids {
                self.crosscheck_ok = false;
                return Err(val(&format!(
                    "Q16CycleObserver slab-end queue mismatch on cell {v} at t={}: sim_len={} real_len={} sim_head={:?} real_head={:?}",
                    cap.t_end,
                    sim_ids.len(),
                    real_ids.len(),
                    sim_ids.first(),
                    real_ids.first()
                )));
            }
            // Refresh exact post-slab queue metadata (dest, target, enter) & occupancy check.
            let mut sim_occ = 0.0f64;
            for a in &sim_c.queue {
                sim_occ += a.fp_m;
            }
            let real_occ: f64 = real_c
                .queue
                .iter()
                .map(|a| a.mass * road.qim_footprint(ext_slice, a.tag))
                .sum();
            if (sim_occ - real_occ).abs() > 1e-9 * real_occ.max(1.0) {
                self.crosscheck_ok = false;
                return Err(val(&format!(
                    "Q16CycleObserver occupancy mismatch on cell {v} at t={}: sim={sim_occ} real={real_occ}",
                    cap.t_end
                )));
            }
            let real_h_remaining: f64 = real_c
                .holes
                .iter()
                .enumerate()
                .filter(|&(idx, &(mt, _))| idx >= sim_c.start_holes_len || mt > cap.t_end)
                .map(|(_, &(_, lm))| lm)
                .sum();
            let sim_h_remaining: f64 = sim_c.holes.iter().map(|h| h.1).sum();
            if (sim_h_remaining - real_h_remaining).abs() > 1e-9 * real_h_remaining.max(1.0) {
                self.crosscheck_ok = false;
                return Err(val(&format!(
                    "Q16CycleObserver holes mismatch on cell {v} at t={}: sim={sim_h_remaining} real={real_h_remaining}",
                    cap.t_end
                )));
            }
            sim_c.debt = real_c.debt;
            sim_c.debt_to = real_c.debt_to;
            sim_c.debt_deadline = real_c.debt_epoch.map(|e| e.deadline);
            sim_c.head_claim = real_c.head_claim;
            sim_c.pending_claim = real_c.pending_claim;
            sim_c.queue = real_c
                .queue
                .iter()
                .map(|a| AtomSnap {
                    id: a.id,
                    tag: a.tag,
                    offset: a.offset,
                    dest: road.qim_dest(ext_slice, a),
                    fp_m: a.mass * road.qim_footprint(ext_slice, a.tag),
                    enter_t: a.enter,
                    target_t: a.target,
                })
                .collect();
        }
        let end_m = eval_cycle(&cells);
        let end_snap = snapshot_json(
            self.snap_seq,
            "slab_end",
            "slab_end",
            cap.t_end,
            2,
            None,
            None,
            json!({}),
            &cells,
            &end_m,
        );
        self.final_metrics = Some(end_m);
        self.final_snapshot = Some(end_snap.clone());
        self.last_snapshot_value = Some(end_snap);
        Ok(())
    }

    pub(crate) fn finish(&self, binding: &Value, state_sha256: &str) -> CoreResult<()> {
        let flip_json = |f: &Option<FlipRecord>| -> Value {
            match f {
                None => Value::Null,
                Some(r) => json!({
                    "t_s": r.t_s,
                    "t_bits": r.t_bits,
                    "trigger": r.trigger,
                    "phase": r.phase,
                    "seq": r.seq,
                    "prior_snapshot": r.prior_snapshot,
                    "post_snapshot": r.post_snapshot,
                }),
            }
        };
        let mut doc = serde_json::Map::new();
        doc.insert("schema".into(), json!("metroflow.q16.cycle_trace.v1"));
        doc.insert("binding".into(), binding.clone());
        doc.insert("end_t_s".into(), json!(self.last_t));
        doc.insert("end_state_sha256".into(), json!(state_sha256));
        doc.insert("target_cycle_cells".into(), json!(Q16_TARGET_CYCLE));
        doc.insert("eps_space_m".into(), json!(QIM_SPACE_EPS));
        doc.insert("eps_num_m".into(), json!(Q16_EPS_NUM));
        doc.insert("eps_h0_m".into(), json!(Q16_H0_EPS));
        doc.insert("snap_window_s".into(), json!([self.snap_window.0, self.snap_window.1]));
        doc.insert("entry_window_s".into(), json!([self.entry_window.0, self.entry_window.1]));
        doc.insert("snap_cap".into(), json!(self.snap_cap));
        doc.insert("dropped_snapshots".into(), json!(self.dropped_snapshots));
        doc.insert("reject_events_in_window".into(), json!(self.reject_events_in_window));
        doc.insert("committed_slabs".into(), json!(self.committed_slabs));
        doc.insert("crosscheck_ok".into(), json!(self.crosscheck_ok));
        doc.insert("boundary_ambiguous_count".into(), json!(self.boundary_ambiguous_count));
        doc.insert("p_b_at_window_start".into(), json!(self.p_b_at_window_start.as_ref().map(|(t, b, s)| json!({"t_s": t, "p_b": b, "snapshot": s}))));
        doc.insert("p_b_at_end".into(), json!(self.final_metrics.map(|m| m.p_b)));
        doc.insert("p_b_exact_at_end".into(), json!(self.final_metrics.map(|m| m.p_b_exact)));
        doc.insert("p_h0_at_end".into(), json!(self.final_metrics.map(|m| m.p_h0)));
        doc.insert("first_p_b_flip".into(), flip_json(&self.first_p_b_flip));
        doc.insert("first_p_b_exact_flip".into(), flip_json(&self.first_p_b_exact_flip));
        doc.insert("first_p_h0_flip".into(), flip_json(&self.first_p_h0_flip));
        doc.insert("p_b_true_flips".into(), json!(self.p_b_true_flips));
        doc.insert("p_b_reversions".into(), json!(self.p_b_reversions));
        doc.insert("p_h0_true_flips".into(), json!(self.p_h0_true_flips));
        doc.insert("p_h0_reversions".into(), json!(self.p_h0_reversions));
        doc.insert("window_start_heads".into(), Value::Object(self.window_start_heads.iter().map(|(&c, &id)| (c.to_string(), json!(id))).collect()));
        doc.insert("cycle_moves_after_window_start".into(), json!(self.cycle_moves_after_window_start));
        doc.insert("head_passages_after_window".into(), Value::Array(self.head_passages_after_window.iter().map(|p| json!({
            "from": p.from,
            "to": p.to,
            "vehicle_id": p.vehicle_id,
            "offset": p.offset,
            "t_s": p.t_s,
            "t_bits": p.t_bits,
        })).collect()));
        doc.insert("entries_in_window".into(), Value::Array(self.entries.iter().map(|e| json!({
            "u_idx": e.u_idx,
            "occ": e.occ,
            "entry_kind": e.entry_kind,
            "vehicle_id": e.vehicle_id,
            "tag": e.tag,
            "offset": e.offset,
            "from_cell": e.from_cell,
            "to_cell": e.to_cell,
            "t_s": e.t_s,
            "t_bits": e.t_bits,
            "footprint_m": e.footprint_m,
        })).collect()));
        doc.insert("hold_mode".into(), json!(self.hold_mode.as_str()));
        doc.insert("holds".into(), Value::Array(self.holds.iter().map(|h| json!({
            "vehicle_id": h.vehicle_id,
            "offset": h.offset,
            "from_cell": h.from_cell,
            "to_cell": h.to_cell,
            "release_t_s": h.release_t,
            "release_t_bits": h.release_t.to_bits(),
            "hold_mode": self.hold_mode.as_str(),
            "hold_checks": h.hold_checks,
            "contested_holds": h.contested_holds,
            "uncontested_holds": h.uncontested_holds,
            "fired": h.hold_checks > 0,
            "first_hold_s": h.first_hold_s,
            "last_hold_s": h.last_hold_s,
            "first_hold_space_m": h.first_hold_space_m,
            "min_hold_space_m": h.min_hold_space_m,
            "required_m": h.required_m,
            "released_s": h.released_s,
            "passed_s": h.passed_s,
        })).collect()));
        doc.insert("snapshots".into(), Value::Array(self.snapshots.clone()));
        doc.insert("final_snapshot".into(), json!(self.final_snapshot));
        let doc = Value::Object(doc);
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.out_path)
            .map_err(|e| val(&format!("failed to create {}: {e}", self.out_path.display())))?;
        let bytes = serde_json::to_vec(&doc).map_err(|e| val(&e.to_string()))?;
        f.write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| val(&format!("failed to write {}: {e}", self.out_path.display())))?;
        Ok(())
    }
}
