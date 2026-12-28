//! QIM engine, research identity `qim-engine-v0` (child module of `v1_engine`).
//!
//! Builds the ORIGINAL native V03 engine from an unchanged manifest (same calendar
//! compilation, router, route registry, access/egress laws, profiles, service runs and
//! freight sources), then replaces the two representation choices identified by the
//! QIM audit as the structural cause of unbounded state growth:
//!   1. fractional cohort legs released as continuous mass  ->  integer persons and
//!      vehicles obtained by deterministic hierarchical systematic sampling;
//!   2. infinitely divisible FIFO packets with inherited event intervals  ->
//!      indivisible road atoms (`v1_road::v1_qim_road`).
//! The original engine object is used only as an immutable registry; its dynamic state
//! is never advanced, so the original acceptance lane is untouched.
//!
//! qim-engine-v1 (follow-up G7, T04): freight consignments are separated from truck loads.
//! A consignment keeps its owner (calendar leg), origin depot, destination, ready time and
//! cargo mass; trucks are loads of consignments of one dispatch wave (same ready time) of at
//! most `capacity_kg` and `max_stops` stops, visited in depth-first order of the depot's
//! shortest-path tree, with tour legs routed on the original routing graph. A replica scale
//! (atoms of 1/m vehicle on a network with m-fold capacity and storage) gives the fluid
//! demand limit of the same law. Runs are described by a specification string; the
//! canonical state encoding is QIMSTAT4 (configuration and transition modes, claims, approach
//! and source debts, merge shares, holes, consignments); QIMSTAT3 states are not migrated.
use super::*;
use crate::v1_road::v1_qim_road::{QimAdmission, QimAtom, QimConfig, QimEvent, QimLaw, QimRoadState, QimServiceEpoch, QimStepScratch, QimTickStats,
    QIM_DEFAULT_WAVE_SPEED, QIM_ROAD_ID};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

#[path = "v1_event_fast.rs"]
mod event_fast;
#[path = "v1_move_trace.rs"]
mod move_trace;
#[path = "v1_qim_physics.rs"]
mod physics;
use crate::v1_road::v1_qim_road::queue_lock::Audit as QueueAudit;
#[path = "v1_qim_event_pass.rs"]
mod event_pass;
#[path = "v1_qim_snapshot.rs"]
mod snapshot;
use snapshot::PreviewWorkspace;
#[path = "v1_qim_route.rs"]
mod v1_qim_route;
pub(crate) use v1_qim_route::{QimRouter, RouteState, RoutingSpec};
#[path = "v1_qim_mm.rs"]
mod v1_qim_mm;
pub(crate) use v1_qim_mm::MmState;

pub const QIM_ENGINE_ID: &str = "qim-engine-v2";
static QIM_ACTIVE_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Returns the active QIM thread budget (defaulting to 1 unless explicitly configured
/// via `configure_qim_threads` or `METROFLOW_THREADS` / `RAYON_NUM_THREADS`).
pub fn active_qim_threads() -> usize {
    let cached = QIM_ACTIVE_THREADS.load(std::sync::atomic::Ordering::Relaxed);
    if cached > 0 {
        return cached;
    }
    for key in ["METROFLOW_THREADS", "RAYON_NUM_THREADS"] {
        if let Ok(raw) = std::env::var(key) {
            if let Ok(n) = raw.trim().parse::<usize>() {
                if n >= 1 {
                    return n;
                }
            }
        }
    }
    1
}

/// Configure the process-wide QIM thread count (`cli_threads` -> `METROFLOW_THREADS`
/// -> `RAYON_NUM_THREADS` -> default `1`). When `n == 1`, parallel observers and OD
/// precompute run directly on the calling thread without spawning a Rayon pool.
pub fn configure_qim_threads(cli_threads: Option<usize>) -> Result<usize, String> {
    let resolved = if let Some(n) = cli_threads {
        n
    } else if let Ok(raw) = std::env::var("METROFLOW_THREADS") {
        raw.trim()
            .parse::<usize>()
            .map_err(|_| format!("invalid METROFLOW_THREADS={raw:?}"))?
    } else if let Ok(raw) = std::env::var("RAYON_NUM_THREADS") {
        raw.trim()
            .parse::<usize>()
            .map_err(|_| format!("invalid RAYON_NUM_THREADS={raw:?}"))?
    } else {
        1
    };
    if resolved == 0 {
        return Err("invalid thread count: must be >= 1".to_owned());
    }
    if resolved > 1 {
        if let Err(err) = rayon::ThreadPoolBuilder::new()
            .num_threads(resolved)
            .build_global()
        {
            let current = rayon::current_num_threads();
            if current != resolved {
                return Err(format!(
                    "cannot configure Rayon pool to {resolved} threads (already initialized with {current}): {err}"
                ));
            }
        }
    }
    QIM_ACTIVE_THREADS.store(resolved, std::sync::atomic::Ordering::Relaxed);
    Ok(resolved)
}

fn env_flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "on"))
}

pub fn ablate_c06() -> bool {
    env_flag("METROFLOW_QIM_ABLATE_C06")
}

pub fn ablate_c07() -> bool {
    env_flag("METROFLOW_QIM_ABLATE_C07")
}

pub fn ablate_c08() -> bool {
    env_flag("METROFLOW_QIM_ABLATE_C08")
}

pub fn active_ablation_flags() -> Vec<&'static str> {
    let mut flags = Vec::new();
    if ablate_c06() {
        flags.push("C06");
    }
    if ablate_c07() {
        flags.push("C07");
    }
    if ablate_c08() {
        flags.push("C08");
    }
    flags
}
const GOLD: f64 = 0.618_033_988_749_894_9;
const PLASTIC: f64 = 0.754_877_666_246_692_7;
const SILVER: f64 = 0.414_213_562_373_095_1;
const NAN: f64 = f64::NAN;

fn frac(x: f64) -> f64 {
    x - x.floor()
}
/// Deterministic exact binary-rational systematic integerization: item i receives
/// floor(C_i + 1/2) - floor(C_{i-1} + 1/2) computed with zero rounding error via
/// `crate::q10_systematic::systematic_checked`.
/// Every contiguous block keeps its total strictly within (-1, +1) and grand total within 1/2.
pub(crate) fn systematic(masses: &[f64]) -> CoreResult<Vec<u32>> {
    crate::q10_systematic::systematic_checked(masses)
}
/// Inverse of the original release fraction (windows sorted by start, cumulative
/// weights, the same ordering as the original `birth_between`).
pub(crate) fn inv_profile(profile: &[(f64, f64, f64)], u: f64) -> f64 {
    let mut w: Vec<(f64, f64, f64)> = profile.to_vec();
    w.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = w.iter().map(|x| x.2).sum();
    let u = u.clamp(0., 1.) * total;
    let mut acc = 0.;
    for (a, b, p) in &w {
        if *p <= 0. {
            continue;
        }
        if u <= acc + p {
            return a + (u - acc) / p * (b - a);
        }
        acc += p;
    }
    w.last().map(|x| x.1).unwrap_or(0.)
}
fn law_pick(law: &[(f64, f64)], u: f64) -> f64 {
    if law.is_empty() {
        return 0.;
    }
    let mut acc = 0.;
    for (d, w) in law {
        acc += w;
        if u < acc {
            return *d;
        }
    }
    law.last().unwrap().0
}
/// Convert a requested fixed-grid horizon to a finite number of forward ticks.
/// The current clock is accumulated by the road solver and can have rounding drift.
fn ticks_to(now: f64, end: f64, dt: f64) -> CoreResult<u64> {
    let target = end / dt;
    let current = (now / dt).round();
    if !dt.is_finite() || dt <= 0.0 || !now.is_finite() || now < 0.0 ||
        !target.is_finite() || target < 0.0 || target >= u64::MAX as f64 ||
        (target - target.round()).abs() > 1e-9 || target.round() < current {
        return Err(bad("QIM horizon must be finite, forward and aligned with the fixed step"));
    }
    Ok(target.round() as u64 - current as u64)
}

fn time_key(t: f64) -> u64 {
    // Non-negative finite times only; bit order equals numeric order.
    t.max(0.).to_bits()
}
/// Cumulative release fraction of a piecewise-uniform profile at time x.
pub(crate) fn cdf_profile(profile: &[(f64, f64, f64)], x: f64) -> f64 {
    let total: f64 = profile.iter().map(|w| w.2.max(0.)).sum();
    if !(total > 0.) {
        return 0.;
    }
    let mut acc = 0.;
    for &(a, b, p) in profile {
        if p <= 0. {
            continue;
        }
        acc += p * if b > a { ((x - a) / (b - a)).clamp(0., 1.) } else if x >= a { 1. } else { 0. };
    }
    acc / total
}

/// Freight representation.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FreightPolicy {
    /// qim-engine-v0 (legacy, evidence only): at least ceil(cargo/2000 kg) trucks per cargo
    /// source and one direct trip each, i.e. about one truck per small source.
    PerSourceLegacy,
    /// v1: consignments consolidated per dispatch wave into depot tours of at most
    /// `capacity_kg` and `max_stops` stops.
    Consolidated { capacity_kg: f64, max_stops: usize },
}

    /// Dedicated transit right-of-way mode (`transit_row=off|dedicated|dedicated_closed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransitRowMode {
    Off,
    /// Parallel SI-geometry bus-only cells exempt from general-traffic car closures.
    Dedicated,
    /// Parallel SI-geometry bus-only cells with closures copied (car-queue isolation ablation).
    DedicatedClosed,
}

/// Causal active-cycle pigeonhole clearance guard (`cycle_guard=causal|off`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CycleGuardMode {
    Causal,
    Off,
}

/// Parsed run specification `<law>[;key=value]*` with keys w, admission (whole|v2),
/// replica, freight (consolidated|legacy), capacity_kg, max_stops.
#[derive(Clone, Debug)]
pub(crate) struct QimRunConfig {
    pub law: QimLaw,
    pub admission: QimAdmission,
    pub wave_speed: f64,
    pub replica: u32,
    pub freight: FreightPolicy,
    /// v4 road modes (defaults true): hole arrival as event boundary, event-time sources,
    /// contested storage by node weights. false reproduces the v3 law.
    pub holes_event: bool,
    pub source_event: bool,
    pub fair_merge: bool,
    /// qim-offer-v1 (spec admit=offer): sources admit a vehicle no earlier than its offer.
    pub admit_offer: bool,
    /// Charge the interval from a past offer to its processing pass to source waiting.
    pub wait_from_offer: bool,
    /// qim-source-weighted-v1 (spec source=weighted).
    pub source_weighted: bool,
    /// source-causal-v1: roads first, sources use instantaneous residual receive.
    pub source_causal: bool,
    /// clock-events-v1: chronological heap/road feedback within each reporting slab.
    pub clock_events: bool,
    /// clock-anchors-v1: persistent service epochs across report/event cuts.
    pub clock_anchors: bool,
    /// cfl-dyadic-v1: internal dyadic CFL sub-stepping (`dt_cfl * max(v_char, w) < min_len`).
    pub cfl_dyadic: bool,
    /// transit-row-v1: dedicated SI-geometry parallel bus-only cells in V1Road.
    pub transit_row: TransitRowMode,
    /// cycle-guard-causal-v1: integer pigeonhole clearance guard on active-turn SCCs.
    pub cycle_guard: CycleGuardMode,
    pub cycle_guard_explicit: bool,
    /// Dynamic route choice of car trips (None: fixed routes).
    pub routing: Option<RoutingSpec>,
    /// Multimodal layer: input path (spec `mm=<path>`) and its verified identity.
    pub live_transfers: bool,
    live_binding: [u8; 32],
    pub mm: Option<String>,
    pub mm_id: Option<String>,
}
impl QimRunConfig {
    pub(crate) fn parse(spec: &str) -> CoreResult<Self> {
        let mut parts = spec.split(';');
        let law = match parts.next().unwrap_or("").trim() {
            "" | "spatial-queue" => QimLaw::SpatialQueue,
            "point-queue" => QimLaw::PointQueue,
            "kinematic-wave" => QimLaw::KinematicWave,
            "v03-bulk" => QimLaw::V03Bulk,
            _ => return Err(bad("QIM law must be spatial-queue, point-queue, kinematic-wave or v03-bulk")),
        };
        let mut c = Self { law, admission: QimAdmission::WholeFootprint, wave_speed: QIM_DEFAULT_WAVE_SPEED, replica: 1,
            freight: FreightPolicy::Consolidated { capacity_kg: 2000., max_stops: 20 },
            holes_event: true, source_event: true, fair_merge: true, admit_offer: false, wait_from_offer: false, source_weighted: false, source_causal: false, clock_events: false, clock_anchors: false, cfl_dyadic: false, transit_row: TransitRowMode::Off, cycle_guard: CycleGuardMode::Causal, cycle_guard_explicit: false, routing: None, live_transfers: false, live_binding: [0;32], mm: None, mm_id: None };
        let (mut cap, mut stops, mut legacy) = (2000f64, 20usize, false);
        let (mut rspec, mut dynamic, mut rkeys) = (RoutingSpec::default(), false, false);
        let mut adaptive_mode=None;
        let mut adaptive_config=crate::v1_qim_adaptive_information::Config::default();
        let mut adaptive_keys=false;
        let mut tau_explicit=false;
        let mut source_seen = false;
        let mut clock_seen = false;
        for p in parts {
            let p = p.trim();
            if p.is_empty() {
                continue;
            }
            let (k, v) = p.split_once('=').ok_or_else(|| bad("QIM spec option must be key=value"))?;
            let v = v.trim();
            match k.trim() {
                "adaptive" => {
                    use crate::v1_qim_adaptive_information::Mode::*;
                    if adaptive_mode.is_some(){return Err(bad("duplicate adaptive mode"));}
                    adaptive_mode=Some(match v{"finite"=>Finite,"instant"=>Instant,"frozen"=>Frozen,_=>return Err(bad("invalid adaptive mode"))});
                    rkeys=true;
                }
                "activity_tau" => {adaptive_config.tau_s=v.parse().map_err(|_|bad("invalid tau"))?;tau_explicit=true;adaptive_keys=true;}
                "activity_kappa" => {adaptive_config.kappa=v.parse().map_err(|_|bad("invalid kappa"))?;adaptive_keys=true;}
                "info_latency" => {adaptive_config.latency_s=v.parse().map_err(|_|bad("invalid latency"))?;adaptive_keys=true;}
                "policy_seed" => {adaptive_config.seed=v.parse().map_err(|_|bad("invalid seed"))?;adaptive_keys=true;}
                "clock" => {
                    if clock_seen { return Err(bad("QIM clock option is repeated")); }
                    (c.clock_events, c.clock_anchors) = match v {
                        "events" => (true, false),
                        "anchors" => (true, true),
                        "slab" => (false, false),
                        _ => return Err(bad("QIM clock must be slab, events or anchors")),
                    };
                    clock_seen = true;
                }
                "transfers" => c.live_transfers = match v {
                    "live" => true,
                    "pass" => false,
                    _ => return Err(bad("QIM transfers must be live or pass")),
                },
                "w" => c.wave_speed = v.parse().map_err(|_| bad("QIM spec w"))?,
                "admission" => {
                    c.admission = match v {
                        "whole" => QimAdmission::WholeFootprint,
                        "v2" => QimAdmission::FractionalV2,
                        _ => return Err(bad("QIM spec admission must be whole or v2")),
                    }
                }
                "replica" => c.replica = v.parse().map_err(|_| bad("QIM spec replica"))?,
                "freight" => {
                    legacy = match v {
                        "consolidated" => false,
                        "legacy" => true,
                        _ => return Err(bad("QIM spec freight must be consolidated or legacy")),
                    }
                }
                "holes" => {
                    c.holes_event = match v {
                        "event" => true,
                        "step" => false,
                        _ => return Err(bad("QIM spec holes must be event or step")),
                    }
                }
                "source" => {
                    if source_seen && (c.source_causal || v == "causal") {
                        return Err(bad("QIM source=causal cannot be combined with another source option"));
                    }
                    (c.source_event, c.source_weighted, c.source_causal) = match v {
                        "event" => (true, false, false),
                        "step" => (false, false, false),
                        "weighted" => (true, true, false),
                        "causal" => (true, false, true),
                        _ => return Err(bad("QIM spec source must be event, step, weighted or causal")),
                    };
                    source_seen = true;
                }
                "merge" => {
                    c.fair_merge = match v {
                        "fair" => true,
                        "index" => false,
                        _ => return Err(bad("QIM spec merge must be fair or index")),
                    }
                }
                "admit" => {
                    c.admit_offer = match v {
                        "birth" => false,
                        "offer" => true,
                        _ => return Err(bad("QIM spec admit must be birth or offer")),
                    }
                }
                "wait_clock" => {
                    c.wait_from_offer = match v {
                        "pass" => false,
                        "offer" => true,
                        _ => return Err(bad("QIM wait_clock must be pass or offer")),
                    }
                }
                "routing" => {
                    dynamic = match v {
                        "dynamic" => true,
                        "fixed" => false,
                        _ => return Err(bad("QIM spec routing must be fixed or dynamic")),
                    }
                }
                "route_update" => {
                    rspec.update_s = v.parse().map_err(|_| bad("QIM spec route_update"))?;
                    rkeys = true;
                }
                "route_rel" => {
                    rspec.rel_gain = v.parse().map_err(|_| bad("QIM spec route_rel"))?;
                    rkeys = true;
                }
                "route_abs" => {
                    rspec.abs_gain = v.parse().map_err(|_| bad("QIM spec route_abs"))?;
                    rkeys = true;
                }
                "route_max" => {
                    rspec.max_switch = v.parse().map_err(|_| bad("QIM spec route_max"))?;
                    rkeys = true;
                }
                "route_gap" => {
                    rspec.min_gap_s = v.parse().map_err(|_| bad("QIM spec route_gap"))?;
                    rkeys = true;
                }
                "enroute" => {
                    rspec.enroute = match v {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad("QIM spec enroute must be on or off")),
                    };
                    rkeys = true;
                }
                "route_spillback" => {
                    match v {
                        "causal" => {
                            rspec.spillback = true;
                            rspec.spillback_upstream = false;
                        }
                        "causal_upstream" => {
                            rspec.spillback = true;
                            rspec.spillback_upstream = true;
                        }
                        "off" => {
                            rspec.spillback = false;
                            rspec.spillback_upstream = false;
                        }
                        _ => return Err(bad("QIM spec route_spillback must be off, causal or causal_upstream")),
                    }
                    rkeys = true;
                }
                "enroute_hyst" => {
                    rspec.enroute_hyst = match v {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad("QIM spec enroute_hyst must be on or off")),
                    };
                    rkeys = true;
                }
                "enroute_cap" => {
                    rspec.enroute_cap = match v {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad("QIM spec enroute_cap must be on or off")),
                    };
                    rkeys = true;
                }
                "dep_route" => {
                    rspec.dep_route = match v {
                        "on" => true,
                        "off" => false,
                        _ => return Err(bad("QIM spec dep_route must be on or off")),
                    };
                    rkeys = true;
                }
                "cfl" => {
                    c.cfl_dyadic = match v {
                        "dyadic" => true,
                        "off" => false,
                        _ => return Err(bad("QIM spec cfl must be off or dyadic")),
                    };
                }
                "transit_row" => {
                    c.transit_row = match v {
                        "off" => TransitRowMode::Off,
                        "dedicated" => TransitRowMode::Dedicated,
                        "dedicated_closed" => TransitRowMode::DedicatedClosed,
                        _ => return Err(bad("QIM spec transit_row must be off, dedicated or dedicated_closed")),
                    };
                }
                "cycle_guard" => {
                    c.cycle_guard = match v {
                        "causal" => CycleGuardMode::Causal,
                        "off" => CycleGuardMode::Off,
                        _ => return Err(bad("QIM spec cycle_guard must be causal or off")),
                    };
                    c.cycle_guard_explicit = true;
                }
                "mm" => {
                    if v.is_empty() {
                        return Err(bad("QIM spec mm needs the multimodal input path"));
                    }
                    c.mm = Some(v.to_string());
                }
                "capacity_kg" => cap = v.parse().map_err(|_| bad("QIM spec capacity_kg"))?,
                "max_stops" => stops = v.parse().map_err(|_| bad("QIM spec max_stops"))?,
                _ => return Err(bad("QIM spec: unknown option")),
            }
        }
        if !(c.wave_speed.is_finite() && c.wave_speed > 0.) || c.replica == 0 || c.replica > 64 || !(cap.is_finite() && cap > 0.) || stops == 0 {
            return Err(bad("QIM spec out of range"));
        }
        if c.live_transfers && (c.mm.is_none() || !c.admit_offer) {
            return Err(bad("QIM transfers=live requires mm and admit=offer"));
        }
        if c.wait_from_offer && !c.admit_offer {
            return Err(bad("QIM wait_clock=offer requires admit=offer"));
        }
        if c.source_causal && (c.admission != QimAdmission::WholeFootprint
            || !matches!(c.law, QimLaw::KinematicWave | QimLaw::PointQueue)
            || (c.law == QimLaw::KinematicWave && !c.holes_event)) {
            return Err(bad("QIM source=causal requires whole-footprint point-queue or kinematic-wave with event holes"));
        }
        if c.source_weighted && c.admission != QimAdmission::WholeFootprint {
            return Err(bad("QIM spec source=weighted needs whole-footprint admission"));
        }
        if c.admit_offer && !(c.source_event && c.admission == QimAdmission::WholeFootprint) {
            return Err(bad("QIM spec admit=offer needs event-time sources and whole-footprint admission"));
        }
        if legacy && c.replica != 1 {
            return Err(bad("QIM legacy freight is defined for replica 1 only"));
        }
        c.freight = if legacy { FreightPolicy::PerSourceLegacy } else { FreightPolicy::Consolidated { capacity_kg: cap, max_stops: stops } };
        if let Some(mode)=adaptive_mode {
            if !c.clock_anchors || !c.source_causal || !c.admit_offer {return Err(bad("adaptive routing needs causal anchors and offer admission"));}
            adaptive_config.mode=mode;
            if mode==crate::v1_qim_adaptive_information::Mode::Instant && !tau_explicit {adaptive_config.tau_s=0.;}
            adaptive_config.refresh_s=rspec.update_s;
            rspec.adaptive=Some(adaptive_config);
        }else if adaptive_keys{return Err(bad("adaptive parameters need an adaptive model"));}
        if rkeys && !dynamic {
            return Err(bad("QIM spec route options need routing=dynamic"));
        }
        if dynamic {
            if !rspec.valid() {
                return Err(bad("QIM spec routing parameters out of range"));
            }
            if c.admission != QimAdmission::WholeFootprint || c.law == QimLaw::V03Bulk {
                return Err(bad("QIM dynamic routing needs whole-footprint admission and a queue law"));
            }
            c.routing = Some(rspec);
        }
        if c.cycle_guard_explicit && c.cycle_guard == CycleGuardMode::Causal && c.admission != QimAdmission::WholeFootprint {
            return Err(bad("QIM spec cycle_guard=causal requires whole-footprint admission"));
        }
        if !c.cycle_guard_explicit && c.admission != QimAdmission::WholeFootprint {
            c.cycle_guard = CycleGuardMode::Off;
        }
        if c.transit_row != TransitRowMode::Off && c.mm.is_none() {
            return Err(bad("QIM spec transit_row requires mm="));
        }
        if c.clock_events && (!c.source_causal || !c.admit_offer
            || c.routing.as_ref().map_or(false, |r| !c.clock_anchors || (r.enroute && r.adaptive.is_none()))
            || (c.mm.is_some() && !c.live_transfers)) {
            return Err(bad("QIM event clocks require source=causal, admit=offer, fixed routing or anchors departure-only routing, and transfers=live with multimodal input"));
        }
        Ok(c)
    }
    pub(crate) fn canonical(&self) -> String {
        let law = match self.law {
            QimLaw::SpatialQueue => "spatial-queue",
            QimLaw::PointQueue => "point-queue",
            QimLaw::KinematicWave => "kinematic-wave",
            QimLaw::V03Bulk => "v03-bulk",
        };
        let adm = match self.admission {
            QimAdmission::WholeFootprint => "whole",
            QimAdmission::FractionalV2 => "v2",
        };
        let fr = match &self.freight {
            FreightPolicy::PerSourceLegacy => "freight=legacy".to_string(),
            FreightPolicy::Consolidated { capacity_kg, max_stops } => format!("freight=consolidated;capacity_kg={capacity_kg};max_stops={max_stops}"),
        };
        let mut s = format!(
            "{law};w={};admission={adm};replica={};{fr};holes={};source={};merge={}",
            self.wave_speed,
            self.replica,
            if self.holes_event { "event" } else { "step" },
            if self.source_causal { "causal" } else if self.source_weighted { "weighted" } else if self.source_event { "event" } else { "step" },
            if self.fair_merge { "fair" } else { "index" }
        );
        if self.admit_offer {
            s.push_str(";admit=offer");
            if self.wait_from_offer {
                s.push_str(";wait_clock=offer");
            }
        }
        if self.live_transfers { s.push_str(";transfers=live"); }
        if self.clock_anchors { s.push_str(";clock=anchors"); }
        else if self.clock_events { s.push_str(";clock=events"); }
        if self.cfl_dyadic { s.push_str(";cfl=dyadic"); }
        match self.transit_row {
            TransitRowMode::Off => {}
            TransitRowMode::Dedicated => s.push_str(";transit_row=dedicated"),
            TransitRowMode::DedicatedClosed => s.push_str(";transit_row=dedicated_closed"),
        }
        match (self.cycle_guard, self.cycle_guard_explicit) {
            (CycleGuardMode::Off, true) => s.push_str(";cycle_guard=off"),
            (CycleGuardMode::Causal, true) => s.push_str(";cycle_guard=causal"),
            _ => {}
        }
        if let Some(r) = &self.routing {
            s.push(';');
            s.push_str(&r.canonical());
        }
        if self.mm.is_some() {
            s.push_str(&format!(";mm={}", self.mm_id.as_deref().unwrap_or("unverified")));
        }
        s
    }
    fn identity(&self) -> String {
        let mut s = format!("{QIM_ENGINE_ID}+{QIM_ROAD_ID}+{}+{}", self.law.id(), self.admission.id());
        if self.law == QimLaw::KinematicWave {
            s.push_str(&format!("+w{}", self.wave_speed));
        }
        if self.replica != 1 {
            s.push_str(&format!("+replica{}", self.replica));
        }
        if self.freight == FreightPolicy::PerSourceLegacy {
            s.push_str("+freight-legacy");
        }
        if self.admission == QimAdmission::WholeFootprint {
            if self.law == QimLaw::KinematicWave && !self.holes_event {
                s.push_str("+holes-step");
            }
            if !self.source_event {
                s.push_str("+source-step");
            }
            if !self.fair_merge {
                s.push_str("+merge-index");
            }
            if self.admit_offer {
                s.push_str("+admit-offer");
                if self.wait_from_offer {
                    s.push_str("+offer-wait-v1");
                }
            }
            if self.source_weighted {
                s.push_str("+source-weighted");
            }
            if self.source_causal {
                s.push_str("+source-causal-v1");
            }
        }
        if self.live_transfers { s.push_str("+live-transfers-v1"); }
        if self.clock_events { s.push_str("+clock-events-v1"); }
        if self.clock_anchors { s.push_str("+clock-anchors-v1"); }
        if self.cfl_dyadic { s.push_str("+cfl-dyadic-v1"); }
        match self.transit_row {
            TransitRowMode::Off => {}
            TransitRowMode::Dedicated => s.push_str("+transit-row-dedicated-v1"),
            TransitRowMode::DedicatedClosed => s.push_str("+transit-row-dedicated-closed-v1"),
        }
        match (self.cycle_guard, self.cycle_guard_explicit) {
            (CycleGuardMode::Off, true) => s.push_str("+cycle-guard-off"),
            (CycleGuardMode::Causal, true) => s.push_str("+cycle-guard-causal-v1"),
            _ => {}
        }
        if let Some(r) = &self.routing {
            s.push_str(&r.identity());
        }
        if self.mm.is_some() {
            let id = self.mm_id.as_deref().unwrap_or("unverified");
            s.push_str(&format!("+{}-{}", v1_qim_mm::MM_ID, &id[..id.len().min(12)]));
        }
        s
    }
    /// Load and verify the multimodal input of spec `mm=` (identity and manifest binding).
    pub(crate) fn load_mm(&mut self, manifest: &serde_json::Value) -> CoreResult<Option<serde_json::Value>> {
        let Some(path) = self.mm.clone() else { return Ok(None) };
        let bytes = std::fs::read(&path).map_err(|e| bad(format!("multimodal input {path}: {e}")))?;
        let input: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| bad(e.to_string()))?;
        let id = crate::qim_mm_prepare::verify_identity(&input)?;
        if input["manifest_static_identity"] != manifest["static"]["identity"] {
            return Err(bad("multimodal input built for another manifest"));
        }
        self.mm_id = Some(id);
        if self.live_transfers {
            use sha2::{Digest, Sha256};
            let mut hash = Sha256::new();
            hash.update(b"qim-live-checkpoint-v1\0");
            hash.update(self.canonical().as_bytes());
            hash.update([0]);
            serde_json::to_writer(&mut hash, manifest).map_err(|e| bad(e.to_string()))?;
            hash.update([0]);
            serde_json::to_writer(&mut hash, &input).map_err(|e| bad(e.to_string()))?;
            self.live_binding = hash.finalize().into();
        }
        Ok(Some(input))
    }
}

/// Routing graph rebuilt from the manifest's static routing tables (route arcs, costs and
/// allowed turns), the same graph as the original router's, used for freight tour legs.
pub(crate) struct QimRouting {
    graph: V1RoutingGraph,
    link_index: HashMap<String, usize>,
    link_to: Vec<String>,
}
impl QimRouting {
    pub(crate) fn from_manifest(m: &serde_json::Value) -> CoreResult<Self> {
        let st = &m["static"];
        let get = |k: &str| st.get(k).cloned().ok_or_else(|| bad(format!("manifest static.{k} missing")));
        let links: Vec<String> = serde_json::from_value(get("link_ids")?).map_err(|e| bad(e.to_string()))?;
        let arcs: Vec<(String, String, String)> = serde_json::from_value(get("route_arcs")?).map_err(|e| bad(e.to_string()))?;
        let costs: Vec<(String, f64)> = serde_json::from_value(get("route_costs")?).map_err(|e| bad(e.to_string()))?;
        let turns: Vec<(String, String)> = serde_json::from_value(get("allowed_turns")?).map_err(|e| bad(e.to_string()))?;
        let link_index: HashMap<String, usize> = links.iter().enumerate().map(|(i, x)| (x.clone(), i)).collect();
        let mut link_to = vec![String::new(); links.len()];
        for a in &arcs {
            if let Some(&i) = link_index.get(&a.0) {
                link_to[i] = a.2.clone();
            }
        }
        let cost: HashMap<String, f64> = costs.into_iter().collect();
        let ordered = arcs
            .iter()
            .map(|a| cost.get(&a.0).copied().ok_or_else(|| bad("route cost missing")))
            .collect::<CoreResult<Vec<_>>>()?;
        let graph = V1RoutingGraph::new(arcs, ordered, Some(turns), 8)?;
        Ok(Self { graph, link_index, link_to })
    }
    fn path(&mut self, a: &str, b: &str) -> CoreResult<Option<Vec<usize>>> {
        let (found, _, _) = self.graph.search_inner(a, b, 1, 2000).map_err(bad)?;
        match found.first().filter(|p| !p.is_empty()) {
            None => Ok(None),
            Some(p) => Ok(Some(
                p.iter().map(|x| self.link_index.get(x).copied().ok_or_else(|| bad("unknown route link"))).collect::<CoreResult<Vec<_>>>()?,
            )),
        }
    }
}

/// A freight consignment: owner (calendar leg), destination, ready time and cargo.
#[derive(Clone, Debug)]
struct Consignment {
    owner_leg: u32,
    ready: f64,
    cargo: f64,
    /// Original depot route tag (depot -> destination).
    tag: u32,
    node: String,
}
/// One leg of a truck tour: route tag, unloading law and phase at its end, and the
/// consignment parts (consignment, kg) delivered there.
#[derive(Clone, Debug)]
struct TourLeg {
    tag: u32,
    law: SharedLaw,
    u: f64,
    parts: Vec<(u32, f64)>,
}
#[derive(Clone, Debug)]
struct Tour {
    depart: f64,
    legs: Vec<TourLeg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
enum Ev {
    Offer = 0,
    Arrive = 1,
    Internal = 2,
    BusDepart = 3,
    FreightRelease = 4,
    BusGroupArrive = 5,
    // Multimodal layer (spec `mm=`): person release, arrival at a stop, completion; bus run start,
    // bus at a stop (end of a road leg), bus departure after a dwell longer than the step.
    MmRelease = 6,
    MmAtStop = 7,
    MmDone = 8,
    MmRunStart = 9,
    MmBusStop = 10,
    MmBusDepart = 11,
    MmCheckDoors = 12,
    MmCheckIdleDoors = 13,
}
impl Ev {
    fn closes_doors(self) -> bool { matches!(self, Ev::MmCheckDoors | Ev::MmCheckIdleDoors) }
    fn from(x: u8) -> Self {
        match x {
            0 => Ev::Offer,
            1 => Ev::Arrive,
            2 => Ev::Internal,
            3 => Ev::BusDepart,
            4 => Ev::FreightRelease,
            6 => Ev::MmRelease,
            7 => Ev::MmAtStop,
            8 => Ev::MmDone,
            9 => Ev::MmRunStart,
            10 => Ev::MmBusStop,
            11 => Ev::MmBusDepart,
            12 => Ev::MmCheckDoors,
            13 => Ev::MmCheckIdleDoors,
            _ => Ev::BusGroupArrive,
        }
    }
}

/// One road vehicle trip (one road atom lifetime).
#[derive(Clone, Copy, Debug)]
struct VTrip {
    tag: u32,
    leg: u32,
    /// 0 car, 1 freight, 2 bus
    mode: u8,
    vehicle: u32,
    occupants: u16,
    release: f64,
    offered: f64,
    exit: f64,
    complete: f64,
    egress: f64,
    cargo: f64,
    run: u32,
}
/// Internal (no road) person trip.
#[derive(Clone, Copy, Debug)]
struct ITrip {
    leg: u32,
    persons: u16,
    release: f64,
    complete: f64,
}
#[derive(Clone, Copy, Debug)]
struct BusGroup {
    run: u32,
    leg: u32,
    persons: u32,
    boarded: u32,
    ready: f64,
    completed: u32,
}

const EVENT_KIND_NAMES: [&str; 14] = [
    "offer", "arrive", "internal", "bus_depart", "freight_release", "bus_group_arrive",
    "mm_release", "mm_at_stop", "mm_done", "mm_run_start", "mm_bus_stop", "mm_bus_depart",
    "mm_check_doors", "mm_check_idle_doors",
];

/// Observation of scheduler clamping, not a correction of the event's physical time.
/// Only source-causal-v1 serializes and reports this state; old state bytes stay unchanged.
#[derive(Clone, Copy, Debug, Default)]
struct EventLag {
    count: u64,
    sum_s: f64,
    max_s: f64,
}
impl EventLag {
    fn observe(&mut self, pass_start: f64, scheduled: f64) -> CoreResult<()> {
        if !pass_start.is_finite() || !scheduled.is_finite() || pass_start < 0. || scheduled < 0. {
            return Err(bad("QIM causal event audit requires finite nonnegative clocks"));
        }
        let lag = (pass_start - scheduled).max(0.);
        if lag > 0. {
            self.count = self.count.checked_add(1).ok_or_else(|| bad("QIM causal event audit count overflow"))?;
            self.sum_s += lag;
            self.max_s = self.max_s.max(lag);
            if !self.sum_s.is_finite() {
                return Err(bad("QIM causal event audit lag overflow"));
            }
        }
        Ok(())
    }
    fn valid(self) -> bool {
        self.sum_s.is_finite() && self.max_s.is_finite() && self.sum_s >= self.max_s
            && if self.count == 0 { self.sum_s == 0. && self.max_s == 0. }
               else { self.sum_s > 0. && self.max_s > 0. }
    }
}

#[derive(Default)]
struct RoadOutput {
    firsts: Vec<(u32, f64)>,
    moves: Vec<QimEvent>,
    sinks: Vec<QimEvent>,
    rejections: Vec<crate::v1_road::v1_qim_road::QimRejectEvent>,
    q16_capture: Option<crate::v1_road::v1_qim_road::q16_causal::Q16StepCapture>,
}
impl RoadOutput {
    fn push(&mut self, e: QimEvent, observe: bool) {
        if e.atom.offset == 0 { self.firsts.push((e.atom.id, e.atom.enter)); }
        if e.to.is_none() { self.sinks.push(e); }
        if observe { self.moves.push(e); }
    }
}

fn add_tick_stats(total: &mut QimTickStats, x: QimTickStats) {
    total.atoms_on_road = x.atoms_on_road;
    total.atoms_pending = x.atoms_pending;
    total.transfers += x.transfers;
    total.sinks += x.sinks;
    total.admissions += x.admissions;
    total.node_iterations += x.node_iterations;
    total.node_iteration_max = total.node_iteration_max.max(x.node_iteration_max);
    total.readiness_evaluations += x.readiness_evaluations;
}

pub(crate) struct QimEngine<'a> {
    road: &'a V1Road,
    dt: f64,
    // immutable registries
    legs: Vec<SharedJourneyLeg>,
    amounts: Vec<[f64; 3]>,
    children: Vec<Vec<u32>>,
    leg_tag: Vec<Option<u32>>,
    bus_runs: Vec<(u32, f64, f64)>, // tag, departure, capacity
    groups_by_run: Vec<Vec<u32>>,
    group_egress: Vec<SharedLaw>,
    cfg: QimRunConfig,
    consignments: Vec<Consignment>,
    tours: Vec<Tour>,
    freight_plan: serde_json::Value,
    // dynamic state
    road_state: QimRoadState,
    /// Private execution storage: never encoded or included in model identity.
    preview_workspace: PreviewWorkspace,
    step_scratch: QimStepScratch,
    preview_scratch: QimStepScratch,
    ablate_c08: bool,
    vtrips: Vec<VTrip>,
    itrips: Vec<ITrip>,
    bus_groups: Vec<BusGroup>,
    leg_completed: Vec<u32>,
    leg_completion_times: Vec<Vec<f64>>,
    leg_vehicles: Vec<u32>,
    heap: event_pass::Heap,
    seq: u64,
    // ledgers (integers)
    persons_requested: [u64; 4],
    persons_released: [u64; 4],
    persons_completed: [u64; 4],
    persons_unsupported: [u64; 4],
    vehicles_offered: [u64; 3],
    vehicles_completed: [u64; 3],
    cargo_requested: f64,
    cargo_delivered: f64,
    consignment_kg: Vec<f64>,
    consignment_done: Vec<f64>,
    trucks_dispatched: u64,
    trucks_completed: u64,
    /// Diagnostics: cells whose load is recorded after every step (G4 spillback).
    pub(crate) watch: Vec<usize>,
    pub(crate) watch_rows: Vec<Vec<f32>>,
    pub(crate) series: Vec<[f64; 9]>,
    integerization: serde_json::Value,
    /// Dynamic route choice (spec routing=dynamic), or link-cost observation for exports.
    router: Option<QimRouter>,
    route: Option<RouteState>,
    /// Multimodal layer (spec mm=): the unsupported census kept for the attach, then the state.
    mm_seed: Option<(Vec<usize>, Vec<u32>)>,
    mm: Option<Box<MmState>>,
    /// Integer realization made before the registry: counts and phase keys of the kept legs.
    sparse: Option<Arc<crate::v1_calendar::SparseRealization>>,
    /// Offer/entry audit per vehicle mode (car, freight, bus leg): [first-cell entries,
    /// entries before the offer, largest lead (s), summed lead (s), releases after the offer].
    pub(crate) offer_audit: [[f64; 5]; 3],
    causal_event_lag: [EventLag; 14],
    /// [boundary visits, road previews, committed prefix replays, zero settlements].
    event_fast: event_fast::Work,
    clock_event_audit: [u64; 4],
    physics: Option<Box<physics::Observer>>,
    queue_audit: Option<Box<QueueAudit>>,
    move_trace: Option<Box<move_trace::Observer>>,
    q16_cycle_obs: Option<Box<crate::v1_road::v1_qim_road::q16_causal::Q16CycleObserver>>,
    q16_hold_rules: Option<Arc<[crate::v1_road::v1_qim_road::q16_causal::HoldRule]>>,
    drain_active: bool,
    drain_suppressed_releases: u64,
}

impl<'a> QimEngine<'a> {
    fn schedule(&mut self, t: f64, ev: Ev, id: u32) {
        self.seq += 1;
        self.heap.push(Reverse((time_key(t), ev.closes_doors(), self.seq, ev as u8, id)));
    }

    pub(crate) fn new(engine: &'a NativeWholeEngine, cfg: &QimRunConfig, routing: Option<&mut QimRouting>) -> CoreResult<Self> {
        let m = cfg.replica as f64;
        if engine.realization.is_some() && (cfg.replica != 1 || cfg.mm.is_none()) {
            return Err(bad("the integer calendar realization needs replica=1 and the multimodal layer (mm=)"));
        }
        let road = &engine.road;
        let dt = engine.step;
        let legs: Vec<SharedJourneyLeg> = engine.journey.legs().to_vec();
        let amounts = engine.amounts.clone();
        let n = legs.len();
        let tag_index: HashMap<&str, u32> = engine.tags.iter().enumerate().map(|(i, t)| (t.as_str(), i as u32)).collect();
        let mut children: Vec<Vec<u32>> = vec![Vec::new(); n];
        for (i, l) in legs.iter().enumerate() {
            if let Some(p) = l.2 {
                if p < n {
                    children[p].push(i as u32);
                }
            }
        }
        let leg_tag: Vec<Option<u32>> = legs
            .iter()
            .map(|l| if l.5 == 1 { tag_index.get(l.0.as_str()).copied() } else { None })
            .collect();
        let (buses_all, people_all, freight, _cars) = engine.service.qim_export();
        let (bus_meta, freight_meta) = engine.journey.qim_service_meta();
        // With the multimodal layer the legacy fixed-corridor groups are not used (their legs are
        // multimodal transit persons; the corridors are the `original24` service candidate).
        let (buses, people) = if cfg.mm.is_some() { (Vec::new(), Vec::new()) } else { (buses_all, people_all) };
        let mut bus_runs = Vec::new();
        for b in &buses {
            let tag = *tag_index
                .get(format!("bus:{}:0", b.0).as_str())
                .ok_or_else(|| bad("QIM bus route tag missing"))?;
            bus_runs.push((tag, b.1[0], b.2 * m));
        }
        let mut groups_by_run = vec![Vec::new(); buses.len()];
        let group_mass: Vec<f64> = people.iter().map(|p| p.4 * m).collect();
        let group_persons = systematic(&group_mass)?;
        let mut bus_groups = Vec::new();
        let mut group_egress = Vec::new();
        for (k, p) in people.iter().enumerate() {
            let leg = bus_meta.get(k).map(|m| m.0 as u32).unwrap_or(u32::MAX);
            groups_by_run[p.0].push(k as u32);
            bus_groups.push(BusGroup { run: p.0 as u32, leg, persons: group_persons[k], boarded: 0, ready: p.3, completed: 0 });
            group_egress.push(bus_meta.get(k).map(|m| m.5.clone()).unwrap_or_else(|| Arc::new(vec![(0., 1.)])));
        }
        let (consignments, tours, ext, freight_plan) =
            Self::build_freight(road, cfg, &freight, &engine.freight_cargo, &freight_meta, &tag_index, routing)?;
        let cargo_requested: f64 = consignments.iter().map(|c| c.cargo).sum();
        let ncons = consignments.len();
        let road_cfg = QimConfig {
            law: cfg.law,
            admission: cfg.admission,
            wave_speed: cfg.wave_speed,
            scale: m,
            extra_routes: Arc::new(ext),
            holes_event: cfg.holes_event,
            source_event: cfg.source_event,
            fair_merge: cfg.fair_merge,
            admit_offer: cfg.admit_offer,
            wait_from_offer: cfg.wait_from_offer,
            source_weighted: cfg.source_weighted,
            source_causal: cfg.source_causal,
            clock_events: cfg.clock_events,
            clock_anchors: cfg.clock_anchors,
            cycle_guard_causal: cfg.admission == QimAdmission::WholeFootprint && cfg.cycle_guard == CycleGuardMode::Causal,
        };
        let mut s = Self {
            road,
            dt,
            legs,
            amounts,
            children,
            leg_tag,
            bus_runs,
            groups_by_run,
            group_egress,
            cfg: cfg.clone(),
            consignments,
            tours,
            freight_plan,
            road_state: road.qim_blank_config(0., &road_cfg)?,
            preview_workspace: PreviewWorkspace::from_env()?,
            step_scratch: QimStepScratch::default(),
            preview_scratch: QimStepScratch::default(),
            ablate_c08: ablate_c08(),
            vtrips: Vec::new(),
            itrips: Vec::new(),
            bus_groups,
            leg_completed: vec![0; n],
            leg_completion_times: vec![Vec::new(); n],
            leg_vehicles: vec![0; n],
            heap: BinaryHeap::new(),
            seq: 0,
            persons_requested: [0; 4],
            persons_released: [0; 4],
            persons_completed: [0; 4],
            persons_unsupported: [0; 4],
            vehicles_offered: [0; 3],
            vehicles_completed: [0; 3],
            cargo_requested,
            cargo_delivered: 0.,
            consignment_kg: vec![0.; ncons],
            consignment_done: vec![NAN; ncons],
            trucks_dispatched: 0,
            trucks_completed: 0,
            watch: Vec::new(),
            watch_rows: Vec::new(),
            series: Vec::new(),
            integerization: serde_json::Value::Null,
            router: None,
            route: None,
            mm_seed: None,
            mm: None,
            sparse: engine.realization.clone(),
            offer_audit: [[0.; 5]; 3],
            causal_event_lag: [EventLag::default(); 14],
            event_fast: event_fast::Work::default(),
            clock_event_audit: [0; 4],
            physics: None,
            queue_audit: None,
            move_trace: None,
            q16_cycle_obs: None,
            q16_hold_rules: None,
            drain_active: false,
            drain_suppressed_releases: 0,
        };
        s.integerize(&freight)?;
        Ok(s)
    }

    /// Consignments from the original freight sources and the truck tours that carry them.
    /// Legacy (v0): ceil(cargo/2000 kg) or more trucks per source, one direct trip each.
    /// Consolidated (v1): per dispatch wave (same ready time) the consignments are grouped
    /// by destination node into stops; stops are visited in the depth-first order of the
    /// depot's shortest-path tree (lexicographic order of their depot routes) and packed
    /// into tours of at most `capacity_kg` and `max_stops`; the first leg is the original
    /// depot route, later legs are routed stop to stop on the original routing graph. A stop
    /// heavier than the capacity is split into full loads. Replica m: every tour is run m
    /// times with 1/m of its cargo.
    #[allow(clippy::type_complexity)]
    fn build_freight(
        road: &V1Road,
        cfg: &QimRunConfig,
        freight: &[crate::v1_journey::Source],
        cargo_kg: &[f64],
        meta: &[SharedFreightMeta],
        tag_index: &HashMap<&str, u32>,
        mut routing: Option<&mut QimRouting>,
    ) -> CoreResult<(Vec<Consignment>, Vec<Tour>, Vec<(Vec<usize>, usize)>, serde_json::Value)> {
        let mut cons = Vec::with_capacity(freight.len());
        for (f, src) in freight.iter().enumerate() {
            let tag = *tag_index.get(format!("freight:{}", src.0).as_str()).ok_or_else(|| bad("QIM freight route tag missing"))?;
            let last = *road.qim_route_path(tag as usize).last().ok_or_else(|| bad("QIM empty freight route"))?;
            let node = match routing.as_deref() {
                Some(r) => r.link_to.get(last).cloned().unwrap_or_default(),
                None => format!("cell:{last}"),
            };
            cons.push(Consignment {
                owner_leg: meta.get(f).map(|m| m.0 as u32).unwrap_or(u32::MAX),
                ready: src.1,
                cargo: cargo_kg.get(f).copied().unwrap_or(0.),
                tag,
                node,
            });
        }
        let law_of = |f: usize| meta.get(f).map(|m| m.3.clone()).unwrap_or_else(|| Arc::new(vec![(0., 1.)]));
        let fluid_trucks: f64 = freight.iter().map(|f| f.2).sum();
        let mut legacy_trucks = systematic(&freight.iter().map(|f| f.2).collect::<Vec<_>>())?;
        for (f, c) in cons.iter().enumerate() {
            legacy_trucks[f] = legacy_trucks[f].max((c.cargo / 2000.).ceil() as u32);
        }
        let mut ext: Vec<(Vec<usize>, usize)> = Vec::new();
        let mut ext_index: HashMap<Vec<usize>, u32> = HashMap::new();
        let base = road.qim_route_count() as u32;
        let mut tours: Vec<Tour> = Vec::new();
        let mut unrouted_legs = 0usize;
        let mut waves = 0usize;
        let mut stops_total = 0usize;
        match &cfg.freight {
            FreightPolicy::PerSourceLegacy => {
                for (f, c) in cons.iter().enumerate() {
                    let trucks = legacy_trucks[f];
                    let phase = frac((f as f64 + 1.) * SILVER);
                    for k in 0..trucks {
                        tours.push(Tour {
                            depart: c.ready,
                            legs: vec![TourLeg {
                                tag: c.tag,
                                law: law_of(f),
                                u: frac((k as f64 + phase) / trucks.max(1) as f64),
                                parts: vec![(f as u32, c.cargo / trucks.max(1) as f64)],
                            }],
                        });
                    }
                }
            }
            FreightPolicy::Consolidated { capacity_kg, max_stops } => {
                let (capacity_kg, max_stops) = (*capacity_kg, *max_stops);
                let routing = routing.as_deref_mut().ok_or_else(|| bad("QIM consolidated freight needs the routing tables"))?;
                let mut order: Vec<usize> = (0..cons.len()).filter(|&f| cons[f].cargo > 0.).collect();
                order.sort_by(|&a, &b| cons[a].ready.total_cmp(&cons[b].ready).then(a.cmp(&b)));
                let mut w = 0;
                while w < order.len() {
                    let t0 = cons[order[w]].ready;
                    let mut e = w;
                    while e < order.len() && cons[order[e]].ready == t0 {
                        e += 1;
                    }
                    waves += 1;
                    let mut stops: Vec<(String, Vec<usize>)> = Vec::new();
                    let mut stop_of: HashMap<String, usize> = HashMap::new();
                    for &f in &order[w..e] {
                        let key = cons[f].node.clone();
                        let k = match stop_of.get(&key) {
                            Some(&k) => k,
                            None => {
                                stops.push((key.clone(), Vec::new()));
                                stop_of.insert(key, stops.len() - 1);
                                stops.len() - 1
                            }
                        };
                        stops[k].1.push(f);
                    }
                    stops.sort_by(|a, b| {
                        road.qim_route_path(cons[a.1[0]].tag as usize).cmp(road.qim_route_path(cons[b.1[0]].tag as usize))
                    });
                    stops_total += stops.len();
                    // (legs, load, node of the last stop)
                    let mut current: Option<(Vec<TourLeg>, f64, String)> = None;
                    for (node, members) in stops {
                        let load: f64 = members.iter().map(|&f| cons[f].cargo).sum();
                        let law = law_of(members[0]);
                        if load > capacity_kg {
                            if let Some((legs, _, _)) = current.take() {
                                tours.push(Tour { depart: t0, legs });
                            }
                            // Split a heavy stop into full loads, consignment by consignment.
                            let mut parts: Vec<(u32, f64)> = Vec::new();
                            let mut room = capacity_kg;
                            for &f in &members {
                                let mut left = cons[f].cargo;
                                while left > 1e-12 {
                                    let take = left.min(room);
                                    parts.push((f as u32, take));
                                    left -= take;
                                    room -= take;
                                    if room <= 1e-12 {
                                        tours.push(Tour { depart: t0, legs: vec![TourLeg { tag: cons[members[0]].tag, law: law.clone(), u: 0., parts: std::mem::take(&mut parts) }] });
                                        room = capacity_kg;
                                    }
                                }
                            }
                            if !parts.is_empty() {
                                tours.push(Tour { depart: t0, legs: vec![TourLeg { tag: cons[members[0]].tag, law, u: 0., parts }] });
                            }
                            continue;
                        }
                        let parts: Vec<(u32, f64)> = members.iter().map(|&f| (f as u32, cons[f].cargo)).collect();
                        let fits = current.as_ref().map_or(false, |(legs, l, _)| legs.len() < max_stops && l + load <= capacity_kg + 1e-9);
                        let leg_tag = if fits {
                            let last = current.as_ref().unwrap().2.clone();
                            match routing.path(&last, &node)? {
                                Some(p) => Some(match ext_index.get(&p) {
                                    Some(&t) => t,
                                    None => {
                                        let class = road.qim_route_class(cons[members[0]].tag as usize);
                                        ext.push((p.clone(), class));
                                        let t = base + ext.len() as u32 - 1;
                                        ext_index.insert(p, t);
                                        t
                                    }
                                }),
                                None => {
                                    unrouted_legs += 1;
                                    None
                                }
                            }
                        } else {
                            None
                        };
                        let mut appended = false;
                        if let (Some(tag), Some((legs, l, last))) = (leg_tag, current.as_mut()) {
                            legs.push(TourLeg { tag, law: law.clone(), u: 0., parts: parts.clone() });
                            *l += load;
                            *last = node.clone();
                            appended = true;
                        }
                        if !appended {
                            if let Some((legs, _, _)) = current.take() {
                                tours.push(Tour { depart: t0, legs });
                            }
                            current = Some((vec![TourLeg { tag: cons[members[0]].tag, law, u: 0., parts }], load, node));
                        }
                    }
                    if let Some((legs, _, _)) = current.take() {
                        tours.push(Tour { depart: t0, legs });
                    }
                    w = e;
                }
                for (k, t) in tours.iter_mut().enumerate() {
                    for (j, l) in t.legs.iter_mut().enumerate() {
                        l.u = frac((k as f64 + 1.) * SILVER + j as f64 * GOLD);
                    }
                }
            }
        }
        let planned_tours = tours.len();
        if cfg.replica > 1 {
            let m = cfg.replica as f64;
            let mut rep = Vec::with_capacity(tours.len() * cfg.replica as usize);
            for t in &tours {
                for _ in 0..cfg.replica {
                    let mut c = t.clone();
                    for l in c.legs.iter_mut() {
                        for p in l.parts.iter_mut() {
                            p.1 /= m;
                        }
                    }
                    rep.push(c);
                }
            }
            tours = rep;
        }
        let legs: usize = tours.iter().map(|t| t.legs.len()).sum();
        let max_load = tours.iter().map(|t| t.legs.iter().flat_map(|l| l.parts.iter().map(|p| p.1)).sum::<f64>()).fold(0., f64::max);
        let planned_m: f64 = tours
            .iter()
            .flat_map(|t| t.legs.iter())
            .map(|l| road.qim_path_ext(&ext, l.tag).iter().map(|&c| road.qim_cell_length(c)).sum::<f64>())
            .sum();
        let plan = serde_json::json!({
            "policy": match &cfg.freight { FreightPolicy::PerSourceLegacy => "per-source-legacy", _ => "consolidated-depot-tours" },
            "consignments": cons.len(),
            "consignments_with_cargo": cons.iter().filter(|c| c.cargo > 0.).count(),
            "cargo_kg": cons.iter().map(|c| c.cargo).sum::<f64>(),
            "dispatch_waves": waves,
            "stops": stops_total,
            "tours_planned": planned_tours,
            "trucks": tours.len(),
            "legs": legs,
            "max_truck_load_kg": max_load,
            "extension_routes": ext.len(),
            "unrouted_stop_to_stop_legs": unrouted_legs,
            "planned_truck_path_m": planned_m,
            "fluid_truck_equivalents": fluid_trucks,
            "legacy_per_source_trucks": legacy_trucks.iter().map(|&x| x as u64).sum::<u64>(),
        });
        Ok((cons, tours, ext, plan))
    }

    /// Create the road trip of leg k of tour `tour` at time t.
    fn freight_leg_trip(&mut self, tour: usize, k: usize, t: f64) -> (u32, u32) {
        let l = &self.tours[tour].legs[k];
        let e = law_pick(&l.law, l.u);
        let cargo: f64 = l.parts.iter().map(|p| p.1).sum();
        let tag = l.tag;
        let vid = self.vtrips.len() as u32;
        self.vtrips.push(VTrip {
            tag,
            leg: tour as u32,
            mode: 1,
            vehicle: tour as u32,
            occupants: 0,
            release: t,
            offered: t,
            exit: NAN,
            complete: NAN,
            egress: e,
            cargo,
            run: k as u32,
        });
        self.vehicles_offered[1] += 1;
        (vid, tag)
    }

    /// Hierarchical systematic sampling of outward legs, in calendar order
    /// (home -> purpose -> destination -> mode). Return trips are created causally.
    fn integerize(&mut self, freight: &[crate::v1_journey::Source]) -> CoreResult<()> {
        let n = self.legs.len();
        // Car outward legs with a physical route: integer vehicles.
        let car_out: Vec<usize> = (0..n)
            .filter(|&l| self.legs[l].2.is_none() && self.legs[l].5 == 1 && self.leg_tag[l].is_some())
            .collect();
        let m = self.cfg.replica as f64;
        let veh = match &self.sparse {
            Some(s) => {
                if car_out.iter().any(|&l| s.category[l] != 1) || s.category.iter().filter(|&&c| c == 1).count() != car_out.len() {
                    return Err(bad("integer realization: car legs differ from the registry (a selected pair has no road route)"));
                }
                car_out.iter().map(|&l| s.counts[l]).collect()
            }
            None => systematic(&car_out.iter().map(|&l| self.amounts[l][1] * m).collect::<Vec<_>>())?,
        };
        let mut hour_int: BTreeMap<i64, f64> = BTreeMap::new();
        let mut occ_extra_mass = Vec::new();
        let mut fluid_car_persons = 0.;
        let mut fluid_car_vehicles = 0.;
        for (idx, &l) in car_out.iter().enumerate() {
            fluid_car_persons += self.amounts[l][0];
            fluid_car_vehicles += self.amounts[l][1];
            let occupancy = if self.amounts[l][1] > 0. { self.amounts[l][0] / self.amounts[l][1] } else { 1. };
            for _ in 0..veh[idx] {
                occ_extra_mass.push((occupancy - 1.).max(0.));
            }
        }
        let extra = systematic(&occ_extra_mass)?;
        let mut vehicle_counter = 0u32;
        let mut extra_iter = extra.into_iter();
        let mut car_persons_int = 0u64;
        let mut car_return_persons = 0u64;
        for (idx, &l) in car_out.iter().enumerate() {
            let v = veh[idx];
            self.leg_vehicles[l] = v;
            let key = self.sparse.as_ref().map_or(l as f64, |s| s.ordinals[l as usize] as f64);
            let phi = frac((key + 1.) * GOLD);
            let psi = frac((key + 1.) * PLASTIC);
            let chi = frac((key + 1.) * SILVER);
            let profile = self.legs[l].4.clone();
            let access = self.legs[l].6.clone();
            let egress = self.legs[l].7.clone();
            for k in 0..v {
                let occupants = 1 + extra_iter.next().unwrap_or(0) as u16;
                car_persons_int += occupants as u64;
                car_return_persons += occupants as u64 * self.children[l].len() as u64;
                let u = (k as f64 + phi) / v as f64;
                let release = inv_profile(&profile, u);
                *hour_int.entry((release / 3600.).floor() as i64).or_default() += 1.;
                let a = law_pick(&access, frac((k as f64 + psi) / v as f64));
                let e = law_pick(&egress, frac((k as f64 + chi) / v as f64));
                let id = self.vtrips.len() as u32;
                self.vtrips.push(VTrip {
                    tag: self.leg_tag[l].unwrap(),
                    leg: l as u32,
                    mode: 0,
                    vehicle: vehicle_counter,
                    occupants,
                    release,
                    offered: NAN,
                    exit: NAN,
                    complete: NAN,
                    egress: e,
                    cargo: 0.,
                    run: u32::MAX,
                });
                vehicle_counter += 1;
                self.schedule(release + a, Ev::Offer, id);
            }
        }
        // Internal outward legs: integer persons.
        let int_out: Vec<usize> = (0..n).filter(|&l| self.legs[l].2.is_none() && self.legs[l].5 == 2).collect();
        let per = match &self.sparse {
            Some(s) => {
                if int_out.iter().any(|&l| s.category[l] != 2) || s.category.iter().filter(|&&c| c == 2).count() != int_out.len() {
                    return Err(bad("integer realization: internal legs differ from the registry"));
                }
                int_out.iter().map(|&l| s.counts[l]).collect()
            }
            None => systematic(&int_out.iter().map(|&l| self.amounts[l][0] * m).collect::<Vec<_>>())?,
        };
        let mut internal_persons = 0u64;
        let mut internal_return = 0u64;
        for (idx, &l) in int_out.iter().enumerate() {
            let c = per[idx];
            let key = self.sparse.as_ref().map_or(l as f64, |s| s.ordinals[l as usize] as f64);
            let phi = frac((key + 1.) * GOLD);
            let psi = frac((key + 1.) * PLASTIC);
            let profile = self.legs[l].4.clone();
            let law = self.legs[l].6.clone();
            for k in 0..c {
                let u = (k as f64 + phi) / c as f64;
                let release = inv_profile(&profile, u);
                let d = law_pick(&law, frac((k as f64 + psi) / c as f64));
                let id = self.itrips.len() as u32;
                self.itrips.push(ITrip { leg: l as u32, persons: 1, release, complete: NAN });
                internal_persons += 1;
                self.persons_released[1] += 1;
                self.schedule(release + d, Ev::Internal, id);
            }
            internal_return += c as u64 * self.children[l].len() as u64;
            self.leg_vehicles[l] = c;
        }
        // Unsupported outward legs (kind 0 or unrouted, not assigned to a service).
        let bus_legs: std::collections::HashSet<u32> = self.bus_groups.iter().map(|g| g.leg).collect();
        let uns_out: Vec<usize> = (0..n)
            .filter(|&l| {
                self.legs[l].2.is_none()
                    && (self.legs[l].5 == 0 || (self.legs[l].5 == 1 && self.leg_tag[l].is_none()))
                    && !bus_legs.contains(&(l as u32))
                    && self.amounts[l][2] == 0.
            })
            .collect();
        let uns = match &self.sparse {
            Some(s) => {
                if uns_out.iter().any(|&l| s.category[l] != 3) || s.category.iter().filter(|&&c| c == 3).count() != uns_out.len() {
                    return Err(bad("integer realization: legs outside the road differ from the registry"));
                }
                uns_out.iter().map(|&l| s.counts[l]).collect()
            }
            None => systematic(&uns_out.iter().map(|&l| self.amounts[l][0] * m).collect::<Vec<_>>())?,
        };
        let unsupported_persons: u64 = uns.iter().map(|&x| x as u64).sum();
        let unsupported_return: u64 = uns_out.iter().zip(&uns).map(|(&l, &c)| c as u64 * self.children[l].len() as u64).sum();
        let bus_persons: u64 = self.bus_groups.iter().map(|g| g.persons as u64).sum();
        self.persons_requested[0] = car_persons_int + car_return_persons;
        self.persons_requested[1] = internal_persons + internal_return;
        self.persons_requested[2] = bus_persons;
        self.persons_requested[3] = unsupported_persons + unsupported_return;
        self.persons_unsupported[3] = self.persons_requested[3];
        if self.cfg.mm.is_some() {
            self.mm_seed = Some((uns_out.clone(), uns.clone()));
        }
        for k in 0..self.tours.len() {
            let rel = self.tours[k].depart;
            self.schedule(rel, Ev::FreightRelease, k as u32);
        }
        for b in 0..self.bus_runs.len() {
            let dep = self.bus_runs[b].1;
            self.schedule(dep, Ev::BusDepart, b as u32);
        }
        let int_fluid: f64 = int_out.iter().map(|&l| self.amounts[l][0]).sum();
        let uns_fluid: f64 = uns_out.iter().map(|&l| self.amounts[l][0]).sum();
        let audit = match &self.sparse {
            Some(s) => serde_json::json!({"realized_before_registry": crate::v1_calendar::REALIZATION, "dense_legs": s.dense_legs, "kept_legs": n,
                "categories": ["car vehicles", "internal persons", "persons not carried by a car"], "fluid": s.fluid, "integer": s.integer,
                "guaranteed": "the systematic sampling of the dense calendar, made while it is enumerated; |integer - fluid| <= 1/2 per category"}),
            None => self.integerization_audit(&car_out, &veh, &hour_int),
        };
        self.integerization = serde_json::json!({
            "replica_scale": self.cfg.replica,
            "audit": audit,
            "method": "hierarchical systematic sampling, offset 1/2, calendar leg order; golden/plastic/silver per-leg phases",
            "car_outward_legs": car_out.len(),
            "car_vehicle_mass_fluid": fluid_car_vehicles,
            "car_vehicles_integer": vehicle_counter,
            "car_person_mass_fluid": fluid_car_persons,
            "car_persons_integer": car_persons_int,
            "internal_outward_legs": int_out.len(),
            "internal_person_mass_fluid": int_fluid,
            "internal_persons_integer": internal_persons,
            "bus_groups": self.bus_groups.len(),
            "bus_persons_integer": bus_persons,
            "freight_sources": freight.len(),
            "freight": self.freight_plan.clone(),
            "cargo_requested_kg": self.cargo_requested,
            "unsupported_outward_legs": uns_out.len(),
            "unsupported_person_mass_fluid": uns_fluid,
            "unsupported_persons_integer": unsupported_persons,
        });
        Ok(())
    }

    /// G7: error of the integer car calendar against the fluid calendar by grouping. For
    /// a grouping whose legs form `runs` maximal blocks of consecutive legs in sampling
    /// order, systematic sampling with offset 1/2 guarantees |integer - fluid| < runs; for
    /// one block (leg, window of consecutive legs, calendar prefix) the error is below one
    /// vehicle. Other groupings (origin, destination, OD, link, hour) are measured here. All
    /// numbers are in replica units (divide by the replica scale for vehicles).
    fn integerization_audit(&self, car_out: &[usize], veh: &[u32], hour_int: &BTreeMap<i64, f64>) -> serde_json::Value {
        let m = self.cfg.replica as f64;
        let fluid: Vec<f64> = car_out.iter().map(|&l| self.amounts[l][1] * m).collect();
        fn summarize(groups: &HashMap<u64, (f64, f64, usize, usize)>) -> serde_json::Value {
            let mut errs: Vec<f64> = Vec::with_capacity(groups.len());
            let (mut ge1, mut ge2, mut violations, mut max_runs) = (0usize, 0usize, 0usize, 0usize);
            let mut max_rel_10 = 0f64;
            // Tolerance of the proposed G7 link criterion: |error| <= 2 + 3 sqrt(fluid) for
            // groups with fluid >= 100 (three standard deviations of independent rounding).
            let (mut big, mut big_within) = (0usize, 0usize);
            for (fl, it, runs, _) in groups.values() {
                let e = (it - fl).abs();
                if *fl >= 100. {
                    big += 1;
                    big_within += (e <= 2. + 3. * fl.sqrt()) as usize;
                }
                errs.push(e);
                ge1 += (e >= 1.) as usize;
                ge2 += (e >= 2.) as usize;
                violations += (e >= *runs as f64 + 1e-6) as usize;
                max_runs = max_runs.max(*runs);
                if *fl >= 10. {
                    max_rel_10 = max_rel_10.max(e / fl);
                }
            }
            errs.sort_by(|a, b| a.total_cmp(b));
            let n = errs.len();
            let q = |p: f64| if n == 0 { 0. } else { errs[((p * (n - 1) as f64).round() as usize).min(n - 1)] };
            serde_json::json!({"groups": n, "max_abs": q(1.), "p95_abs": q(0.95), "median_abs": q(0.5),
                "mean_abs": if n == 0 { 0. } else { errs.iter().sum::<f64>() / n as f64 },
                "groups_abs_ge_1": ge1, "groups_abs_ge_2": ge2, "max_rel_where_fluid_ge_10": max_rel_10,
                "max_runs": max_runs, "bound_violations_abs_lt_runs": violations,
                "groups_fluid_ge_100": big, "groups_fluid_ge_100_within_2_plus_3_sqrt": big_within})
        }
        let group = |keys: &dyn Fn(usize) -> Vec<u64>| -> serde_json::Value {
            let mut g: HashMap<u64, (f64, f64, usize, usize)> = HashMap::new();
            for idx in 0..car_out.len() {
                let mut ks = keys(idx);
                ks.sort_unstable();
                ks.dedup();
                for k in ks {
                    let e = g.entry(k).or_insert((0., 0., 0, usize::MAX));
                    e.0 += fluid[idx];
                    e.1 += veh[idx] as f64;
                    if e.3 == usize::MAX || e.3 + 1 != idx {
                        e.2 += 1;
                    }
                    e.3 = idx;
                }
            }
            summarize(&g)
        };
        let path = |idx: usize| self.road.qim_route_path(self.leg_tag[car_out[idx]].unwrap() as usize);
        let by_leg = group(&|idx| vec![idx as u64]);
        let by_window = group(&|idx| vec![(idx / 64) as u64]);
        let by_origin = group(&|idx| vec![path(idx)[0] as u64]);
        let by_destination = group(&|idx| vec![*path(idx).last().unwrap() as u64]);
        let by_od = group(&|idx| vec![((path(idx)[0] as u64) << 32) | *path(idx).last().unwrap() as u64]);
        let by_link = group(&|idx| path(idx).iter().map(|&c| c as u64).collect());
        // Hour of release: fluid share of each leg's profile in the hour against integer releases.
        let mut hour_fluid: BTreeMap<i64, f64> = BTreeMap::new();
        for (idx, &l) in car_out.iter().enumerate() {
            let prof = &self.legs[l].4;
            for h in 0..30i64 {
                let share = cdf_profile(prof, (h + 1) as f64 * 3600.) - cdf_profile(prof, h as f64 * 3600.);
                if share > 0. {
                    *hour_fluid.entry(h).or_default() += fluid[idx] * share;
                }
            }
        }
        let mut hours = Vec::new();
        let mut hour_max = 0f64;
        for h in 0..30i64 {
            let (fl, it) = (hour_fluid.get(&h).copied().unwrap_or(0.), hour_int.get(&h).copied().unwrap_or(0.));
            if fl > 0. || it > 0. {
                hour_max = hour_max.max((it - fl).abs());
                hours.push(serde_json::json!([h, fl, it]));
            }
        }
        let sparse: Vec<usize> = (0..car_out.len()).filter(|&i| fluid[i] < 1.).collect();
        let sparse_fluid: f64 = sparse.iter().map(|&i| fluid[i]).sum();
        let sparse_int: f64 = sparse.iter().map(|&i| veh[i] as f64).sum();
        let mut sparse_hist = [0usize; 3];
        for &i in &sparse {
            sparse_hist[(veh[i] as usize).min(2)] += 1;
        }
        serde_json::json!({
            "unit": "vehicles x replica scale",
            "guaranteed": "one block of consecutive legs in sampling order: |error| < 1; a grouping with r blocks: |error| < r",
            "car_vehicles": {"fluid": fluid.iter().sum::<f64>(), "integer": veh.iter().map(|&x| x as f64).sum::<f64>()},
            "by_leg": by_leg, "by_window_of_64_legs": by_window, "by_origin_cell": by_origin,
            "by_destination_cell": by_destination, "by_origin_destination": by_od, "by_link_volume": by_link,
            "by_release_hour": {"rows_hour_fluid_integer": hours, "max_abs": hour_max},
            "sparse_legs_fluid_below_one": {"legs": sparse.len(), "fluid": sparse_fluid, "integer": sparse_int,
                "legs_with_0_1_2plus": sparse_hist},
        })
    }

    fn spawn_returns(&mut self, leg: usize, completion: f64, occupants: u16, vehicle: u32) {
        if self.drain_active {
            self.drain_suppressed_releases += 1;
            return;
        }
        let slot = self.leg_completed[leg];
        self.leg_completed[leg] += 1;
        self.leg_completion_times[leg].push(completion);
        let total = self.leg_vehicles[leg].max(1);
        for ci in 0..self.children[leg].len() {
            let r = self.children[leg][ci] as usize;
            let (dwell, kind, profile, origin_law, destination_law) = {
                let c = &self.legs[r];
                (c.3, c.5, c.4.clone(), c.6.clone(), c.7.clone())
            };
            let key = self.sparse.as_ref().map_or(r as f64, |s| s.ordinals[r as usize] as f64);
            let phi = frac((key + 1.) * GOLD);
            let psi = frac((key + 1.) * PLASTIC);
            let chi = frac((key + 1.) * SILVER);
            let u = ((slot as f64 + phi) / total as f64).min(1.);
            let release = inv_profile(&profile, u).max(completion + dwell);
            match (kind, self.leg_tag[r]) {
                (1, Some(tag)) => {
                    let a = law_pick(&origin_law, frac((slot as f64 + psi) / total as f64));
                    let e = law_pick(&destination_law, frac((slot as f64 + chi) / total as f64));
                    let id = self.vtrips.len() as u32;
                    self.vtrips.push(VTrip {
                        tag,
                        leg: r as u32,
                        mode: 0,
                        vehicle,
                        occupants,
                        release,
                        offered: NAN,
                        exit: NAN,
                        complete: NAN,
                        egress: e,
                        cargo: 0.,
                        run: u32::MAX,
                    });
                    self.schedule(release + a, Ev::Offer, id);
                }
                (2, _) => {
                    let d = law_pick(&origin_law, frac((slot as f64 + psi) / total as f64));
                    let id = self.itrips.len() as u32;
                    self.itrips.push(ITrip { leg: r as u32, persons: occupants, release, complete: NAN });
                    self.persons_released[1] += occupants as u64;
                    self.schedule(release + d, Ev::Internal, id);
                }
                _ => {
                    self.persons_unsupported[0] += occupants as u64;
                }
            }
        }
    }

    fn bus_eligible(&self, g: &BusGroup, t: f64) -> u32 {
        let cutoff = if self.cfg.clock_events { t } else { t + 1e-10 };
        if g.ready > cutoff {
            return 0;
        }
        let leg = g.leg as usize;
        let avail = match self.legs.get(leg).and_then(|l| l.2) {
            None => g.persons,
            Some(p) => {
                let dwell = self.legs[leg].3;
                let done = self
                    .leg_completion_times
                    .get(p)
                    .map(|v| v.iter().filter(|&&c| c + dwell <= cutoff).count())
                    .unwrap_or(0) as u32;
                done.min(g.persons)
            }
        };
        avail.saturating_sub(g.boarded)
    }

    /// Shared event body; the legacy caller retains its original horizon/frozen-pass policy.
    fn heap_offers(&mut self, t: f64, horizon: f64, live: bool) -> CoreResult<Vec<QimAtom>> {
        let mut offers: Vec<QimAtom> = Vec::new();
        let mut pass = event_pass::EventPass::new(&mut self.heap, horizon, live);
        let mut handled = 0u64;
        while let Some((te, ev, id)) = pass.next(&mut self.heap) {
            if self.cfg.clock_events {
                handled += 1;
                if handled > 5_000_000 { return Err(bad("event-clock same-time heap closure exceeded 5000000 events")); }
            }
            let raw = te;
            if self.cfg.source_causal {
                self.causal_event_lag.get_mut(ev as usize)
                    .ok_or_else(|| bad("QIM causal event audit: invalid event kind"))?
                    .observe(t, raw)?;
            }
            let te = te.max(t);
            match Ev::from(ev) {
                Ev::MmRelease if self.drain_active => {
                    self.drain_suppressed_releases += 1;
                }
                e @ (Ev::MmRelease | Ev::MmAtStop | Ev::MmDone | Ev::MmRunStart | Ev::MmBusStop | Ev::MmBusDepart | Ev::MmCheckDoors | Ev::MmCheckIdleDoors) => {
                    self.mm_event(e, id, if self.cfg.live_transfers { te } else { raw }, t, &mut offers)?;
                }
                Ev::Offer if self.drain_active => {
                    self.drain_suppressed_releases += 1;
                }
                Ev::Offer => {
                    if self.vtrips[id as usize].mode == 0 && self.routing_active() {
                        if self.cfg.routing.as_ref().is_some_and(|s|s.adaptive.is_some()){
                            self.adaptive_begin(id,te)?;
                            let tag=self.vtrips[id as usize].tag;
                            let cell=self.road.qim_path_ext(&self.road_state.extra_routes,tag)[0];
                            self.adaptive_entry(id,cell,te,true)?;
                        }else{self.route_departure(id, te);}
                    }
                    let v = &mut self.vtrips[id as usize];
                    v.offered = te;
                    offers.push(QimAtom { id, tag: v.tag, offset: 0, mass: 1.0, birth: v.release.min(te), target: te, enter: t });
                    self.vehicles_offered[v.mode as usize] += 1;
                    if v.mode == 0 {
                        self.persons_released[0] += v.occupants as u64;
                    }
                }
                Ev::Arrive => {
                    let v = self.vtrips[id as usize];
                    self.vehicles_completed[v.mode as usize] += 1;
                    match v.mode {
                        0 => {
                            self.persons_completed[0] += v.occupants as u64;
                            self.spawn_returns(v.leg as usize, v.complete, v.occupants, v.vehicle);
                        }
                        1 => {
                            self.cargo_delivered += v.cargo;
                            let (tour, k) = (v.leg as usize, v.run as usize);
                            let parts = self.tours[tour].legs[k].parts.clone();
                            for (c, kg) in parts {
                                let c = c as usize;
                                self.consignment_kg[c] += kg;
                                if self.consignment_done[c].is_nan() && self.consignment_kg[c] >= self.consignments[c].cargo * (1. - 1e-9) {
                                    self.consignment_done[c] = te;
                                }
                            }
                            if k + 1 < self.tours[tour].legs.len() {
                                let (vid, tag) = self.freight_leg_trip(tour, k + 1, te);
                                offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: te, enter: t });
                            } else {
                                self.trucks_completed += 1;
                            }
                        }
                        _ => {}
                    }
                }
                Ev::Internal => {
                    let it = &mut self.itrips[id as usize];
                    it.complete = te;
                    let (leg, persons) = (it.leg as usize, it.persons);
                    self.persons_completed[1] += persons as u64;
                    if self.legs[leg].2.is_none() {
                        self.spawn_returns(leg, te, persons, u32::MAX);
                    }
                }
                Ev::FreightRelease if self.drain_active => {
                    self.drain_suppressed_releases += 1;
                }
                Ev::FreightRelease => {
                    let (vid, tag) = self.freight_leg_trip(id as usize, 0, te);
                    self.trucks_dispatched += 1;
                    offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: te, enter: t });
                }
                Ev::BusDepart if self.drain_active => {
                    self.drain_suppressed_releases += 1;
                }
                Ev::BusDepart => {
                    let (tag, _, capacity) = self.bus_runs[id as usize];
                    let mut load = 0u32;
                    let groups = self.groups_by_run[id as usize].clone();
                    for gk in groups {
                        let g = self.bus_groups[gk as usize];
                        let room = (capacity.floor().max(0.) as u32).saturating_sub(load);
                        let take = self.bus_eligible(&g, te).min(room);
                        if take > 0 {
                            self.bus_groups[gk as usize].boarded += take;
                            load += take;
                        }
                    }
                    self.persons_released[2] += load as u64;
                    let vid = self.vtrips.len() as u32;
                    self.vtrips.push(VTrip {
                        tag,
                        leg: u32::MAX,
                        mode: 2,
                        vehicle: id,
                        occupants: load.min(u16::MAX as u32) as u16,
                        release: te,
                        offered: te,
                        exit: NAN,
                        complete: NAN,
                        egress: 0.,
                        cargo: 0.,
                        run: id,
                    });
                    offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: te, enter: t });
                    self.vehicles_offered[2] += 1;
                }
                Ev::BusGroupArrive => {
                    let g = self.bus_groups[id as usize];
                    let done = g.boarded - g.completed;
                    self.bus_groups[id as usize].completed = g.boarded;
                    self.persons_completed[2] += done as u64;
                    if (g.leg as usize) < self.legs.len() && self.legs[g.leg as usize].2.is_none() {
                        for _ in 0..done {
                            self.leg_completion_times[g.leg as usize].push(te);
                        }
                    }
                }
            }
        }
        Ok(offers)
    }

    fn attach_q16_causal(&mut self) -> CoreResult<()> {
        use crate::v1_road::v1_qim_road::q16_causal;
        let rules = q16_causal::parse_hold_rules_env()?;
        let hold_mode = q16_causal::parse_hold_mode_env()?;
        let obs = q16_causal::Q16CycleObserver::from_env(rules.as_deref(), hold_mode)?;
        if self.ablate_c08 && (rules.is_some() || obs.is_some()) {
            return Err(bad("Q16 causal observer/hold rules cannot run under METROFLOW_QIM_ABLATE_C08"));
        }
        self.step_scratch.q16_hold_mode = hold_mode;
        self.preview_scratch.q16_hold_mode = hold_mode;
        if let Some(ref r) = rules {
            self.step_scratch.q16_hold_rules = Some(Arc::clone(r));
            self.preview_scratch.q16_hold_rules = Some(Arc::clone(r));
            self.step_scratch.q16_rule_latched = vec![false; r.len()];
            self.preview_scratch.q16_rule_latched = vec![false; r.len()];
        } else {
            self.step_scratch.q16_rule_latched.clear();
            self.preview_scratch.q16_rule_latched.clear();
        }
        if obs.is_some() {
            self.step_scratch.q16_step_capture = Some(q16_causal::Q16StepCapture::new());
            self.preview_scratch.q16_step_capture = Some(q16_causal::Q16StepCapture::new());
        }
        self.q16_hold_rules = rules;
        self.q16_cycle_obs = obs.map(Box::new);
        Ok(())
    }

    fn road_segment(&mut self, dt: f64, offers: Vec<QimAtom>) -> CoreResult<(QimTickStats, RoadOutput)> {
        let mut output = RoadOutput::default();
        let observe = self.route.is_some() || self.physics.is_some() || self.move_trace.is_some();
        let stats = if self.ablate_c08 {
            self.road.qim_step_ablated(&mut self.road_state, dt, offers, &mut |e| output.push(e, observe))?
        } else {
            self.road.qim_step_with_scratch(&mut self.road_state, dt, offers, &mut self.step_scratch, &mut |e| output.push(e, observe))?
        };
        if let Some(rejs) = self.step_scratch.rej_capture.as_mut() {
            output.rejections.append(rejs);
        }
        if let Some(cap) = self.step_scratch.q16_step_capture.as_mut() {
            if cap.valid {
                output.q16_capture = Some(cap.take_snapshot());
            }
        }
        Ok((stats, output))
    }

    /// Commit observer and engine effects once, never for a discarded road preview.
    fn accept_road_output(&mut self, output: RoadOutput) -> CoreResult<()> {
        let RoadOutput { firsts, moves, sinks, rejections, q16_capture } = output;
        if let Some(audit) = self.physics.as_mut() { audit.commit(&self.road_state, &moves)?; }
        if let Some(tr) = self.move_trace.as_mut() { tr.commit(self.road, &self.road_state, &moves, &rejections); }
        if let (Some(obs), Some(cap)) = (self.q16_cycle_obs.as_mut(), q16_capture) {
            obs.commit_slab(self.road, &self.road_state, cap)?;
        }
        let observe = self.route.is_some();
        for (id, entered) in firsts {
            let v = &self.vtrips[id as usize];
            let row = &mut self.offer_audit[(v.mode as usize).min(2)];
            row[0] += 1.;
            let lead = v.offered - entered;
            if lead > 1e-9 {
                row[1] += 1.;
                row[2] = row[2].max(lead);
                row[3] += lead;
            }
            if v.release > v.offered + 1e-9 {
                row[4] += 1.;
            }
        }
        if observe {
            self.route_after_step(&moves)?;
        }
        for e in sinks {
            let id = e.atom.id as usize;
            self.vtrips[id].exit = e.end;
            let v = self.vtrips[id];
            if v.mode == 2 && self.mm.is_some() {
                self.mm_bus_exit(id, e.end);
            } else if v.mode == 2 {
                for gk in self.groups_by_run[v.run as usize].clone() {
                    let g = self.bus_groups[gk as usize];
                    if g.boarded > g.completed {
                        let law = self.group_egress[gk as usize].clone();
                        let d = law_pick(&law, frac((gk as f64 + 1.) * SILVER));
                        self.schedule(e.end + d, Ev::BusGroupArrive, gk);
                    }
                }
                self.vtrips[id].complete = e.end;
                self.schedule(e.end, Ev::Arrive, id as u32);
            } else {
                let c = e.end + v.egress;
                self.vtrips[id].complete = c;
                self.schedule(c, Ev::Arrive, id as u32);
            }
        }
        Ok(())
    }

    fn record_outer_tick(&mut self, stats: QimTickStats, started: Instant, wall: &mut f64) {
        if !self.watch.is_empty() {
            let mut row = Vec::with_capacity(1 + 4 * self.watch.len());
            row.push(self.road_state.t as f32);
            for &c in &self.watch {
                let (occ, atoms, ready) = self.road.qim_cell_load(&self.road_state, c);
                let holes = self.road.qim_cell_holes(&self.road_state, c);
                row.extend([occ as f32, atoms as f32, ready as f32, holes as f32]);
            }
            self.watch_rows.push(row);
        }
        let secs = started.elapsed().as_secs_f64();
        *wall += secs;
        self.series.push([
            self.road_state.t,
            stats.atoms_on_road as f64,
            stats.atoms_pending as f64,
            stats.transfers as f64,
            stats.sinks as f64,
            stats.admissions as f64,
            stats.node_iteration_max as f64,
            stats.node_iterations as f64,
            secs,
        ]);
        if self.cfg.clock_events && self.road_state.t > 0. && self.road_state.t % 3600. == 0. {
            eprintln!("QIM_CLOCK_PROGRESS time_s={} boundary_visits={} preview_steps={} prefix_replays={}",
                self.road_state.t, self.clock_event_audit[0], self.clock_event_audit[1], self.clock_event_audit[2]);
        }
    }

    /// Event times subdivide the reporting slab; no hidden fixed microstep is introduced.
    fn advance_events(&mut self, end_s: f64, wall: &mut f64) -> CoreResult<()> {
        let fast = self.event_fast.enabled;
        let ticks = ticks_to(self.road_state.t, end_s, self.dt)?;
        let physical_routing = self.route_physical_clock();
        for _ in 0..ticks {
            let t0 = self.road_state.t;
            let outer_end = t0 + self.dt;
            let started = Instant::now();
            if !physical_routing {
                if self.route.is_some() { self.route_refresh(t0)?; }
                if self.mm.is_some() { self.mm_access_due(t0); }
            }
            let mut total = QimTickStats::default();
            let mut visits = 0u64;
            while self.road_state.t < outer_end {
                visits += 1;
                if visits > 5_000_000 {
                    return Err(bad("event-clock reporting slab exceeded 5000000 boundary visits"));
                }
                self.clock_event_audit[0] += 1;
                let t = self.road_state.t;
                if physical_routing {
                    // Left-state phase: refresh and observe before crossings at t or
                    // Offers at t. The outer endpoint remains unprocessed on return.
                    self.route_refresh(t)?;
                    loop {
                        let due = self.mm.as_ref().and_then(|m| m.access_times.get(m.access_next)).copied();
                        match due {
                            Some(at) if !at.is_finite() || at < t =>
                                return Err(bad("QIM routing access clock missed a finite physical boundary")),
                            Some(at) if at == t => self.mm_access_due(t),
                            _ => break,
                        }
                    }
                }
                let (stats, output) = self.road_segment(0., Vec::new())?;
                if fast { self.event_fast.evaluations += 1; }
                self.clock_event_audit[3] += 1;
                add_tick_stats(&mut total, stats);
                self.accept_road_output(output)?;
                // All ready road outputs now participate in the existing same-time
                // non-closing/closing heap order before any positive time is advanced.
                let offers = self.heap_offers(t, t, true)?;
                let (stats, output) = if self.event_fast.reuse(stats, offers.is_empty()) {
                    self.event_fast.skipped += 1;
                    (stats, RoadOutput::default())
                } else {
                    if fast { self.event_fast.evaluations += 1; }
                    self.road_segment(0., offers)?
                };
                self.clock_event_audit[3] += 1;
                add_tick_stats(&mut total, stats);
                if !output.sinks.is_empty() {
                    return Err(bad("event-clock offered atoms produced a same-time road output"));
                }
                self.accept_road_output(output)?;
                if self.road_state.t != t {
                    return Err(bad("event-clock zero settlement advanced the road clock"));
                }
                let next = match self.heap.peek() {
                    Some(Reverse((key, _, _, _, _))) => {
                        let scheduled = f64::from_bits(*key);
                        if !scheduled.is_finite() || scheduled <= t {
                            return Err(bad("event-clock heap did not close at the current finite time"));
                        }
                        scheduled.min(outer_end)
                    }
                    None => outer_end,
                };
                let next = if physical_routing { self.route_next_boundary(t, next)? } else { next };
                let next = if self.cfg.cfl_dyadic {
                    let dt_cfl = self.dt_cfl();
                    if dt_cfl < self.dt {
                        let k = ((t / dt_cfl) + 1e-12).floor() + 1.0;
                        let edge = (k * dt_cfl).min(outer_end);
                        if edge > t { next.min(edge) } else { next }
                    } else {
                        next
                    }
                } else {
                    next
                };
                if !(next > t) { return Err(bad("event-clock next boundary does not advance time")); }

                let seg_dt = next - t;
                let strict_dec = if fast {
                    let dec = self.road.qim_no_sink_decision_dt(&self.road_state, seg_dt);
                    if dec.candidate {
                        self.event_fast.strict_candidates += 1;
                    }
                    if dec.strict_holds {
                        self.event_fast.strict_holds += 1;
                    }
                    if dec.extra_elision {
                        self.event_fast.strict_extra_elisions += 1;
                    }
                    Some(dec)
                } else {
                    None
                };
                let (stats, output) = if strict_dec.is_some_and(|d| d.strict_holds) {
                    let mut output = RoadOutput::default();
                    let observe = self.route.is_some() || self.physics.is_some() || self.move_trace.is_some();
                    std::mem::swap(&mut self.step_scratch.cg_scratch, &mut self.preview_scratch.cg_scratch);
                    let step_res = self.road.qim_step_with_scratch(&mut self.road_state, seg_dt, Vec::new(),
                        &mut self.preview_scratch, &mut |e| output.push(e, observe));
                    std::mem::swap(&mut self.step_scratch.cg_scratch, &mut self.preview_scratch.cg_scratch);
                    let stats = step_res?;
                    if let Some(rejs) = self.preview_scratch.rej_capture.as_mut() {
                        output.rejections.append(rejs);
                    }
                    if let Some(cap) = self.preview_scratch.q16_step_capture.as_mut() {
                        if cap.valid {
                            output.q16_capture = Some(cap.take_snapshot());
                        }
                    }
                    if !output.sinks.is_empty() {
                        self.event_fast.missed_sink_events += output.sinks.len() as u64;
                    }
                    self.clock_event_audit[1] += 1;
                    self.event_fast.direct += 1;
                    self.event_fast.evaluations += 1;
                    (stats, output)
                } else {
                    if fast {
                        self.event_fast.snapshots += 1;
                        self.event_fast.evaluations += 1;
                    }
                    let mut preview = self.preview_workspace.snapshot(&self.road_state);
                    let mut output = RoadOutput::default();
                    let observe = self.route.is_some() || self.physics.is_some() || self.move_trace.is_some();
                    let preview_stats = if self.ablate_c08 {
                        self.road.qim_step_ablated(&mut preview, seg_dt, Vec::new(), &mut |e| output.push(e, observe))?
                    } else {
                        let saved_cg_seq = self.road_state.cg_seq;
                        self.step_scratch.cg_scratch.begin_preview_undo(saved_cg_seq);
                        std::mem::swap(&mut self.step_scratch.cg_scratch, &mut self.preview_scratch.cg_scratch);
                        let step_res = self.road.qim_step_with_scratch(&mut preview, seg_dt, Vec::new(), &mut self.preview_scratch, &mut |e| output.push(e, observe));
                        std::mem::swap(&mut self.step_scratch.cg_scratch, &mut self.preview_scratch.cg_scratch);
                        if step_res.is_err() {
                            self.step_scratch.cg_scratch.abort_preview_undo();
                        }
                        step_res?
                    };
                    if let Some(rejs) = self.preview_scratch.rej_capture.as_mut() {
                        output.rejections.append(rejs);
                    }
                    if let Some(cap) = self.preview_scratch.q16_step_capture.as_mut() {
                        if cap.valid {
                            output.q16_capture = Some(cap.take_snapshot());
                        }
                    }
                    self.clock_event_audit[1] += 1;
                    let first = output.sinks.iter().map(|e| e.end).min_by(f64::total_cmp);
                    match first {
                        Some(at) if at <= t || !at.is_finite() => {
                            if !self.ablate_c08 {
                                self.step_scratch.cg_scratch.abort_preview_undo();
                            }
                            let e = output.sinks.iter().min_by(|a, b| a.end.total_cmp(&b.end)).unwrap();
                            let cell = &self.road_state.cells[e.from as usize];
                            return Err(bad(format!(
                                "event-clock road preview found an output before or at its settled start: \
                                 start={t:?} next={next:?} sink={e:?} road_debt={} debt_to={} head={:?}",
                                cell.debt, cell.debt_to, cell.queue.front()
                            )));
                        }
                        Some(at) if at < next => {
                            if !self.ablate_c08 {
                                self.step_scratch.cg_scratch.rollback_preview_undo();
                            }
                            self.clock_event_audit[2] += 1;
                            if fast { self.event_fast.evaluations += 1; }
                            self.preview_workspace.recycle(preview, false);
                            drop(output);
                            self.road_segment(at - t, Vec::new())?
                        }
                        _ => {
                            if !self.ablate_c08 {
                                self.step_scratch.cg_scratch.commit_preview_undo();
                            }
                            std::mem::swap(&mut self.road_state, &mut preview);
                            self.preview_workspace.recycle(preview, true);
                            (preview_stats, output)
                        }
                    }
                };
                // Positive segments are half open. The next loop settles their right
                // endpoint; an outer endpoint is deliberately left unsettled for restart.
                if !output.sinks.is_empty() {
                    return Err(bad("event-clock committed prefix produced an external road output before boundary settlement"));
                }
                if !(self.road_state.t > t) || self.road_state.t > outer_end {
                    return Err(bad("event-clock positive segment did not stay inside its reporting slab"));
                }
                add_tick_stats(&mut total, stats);
                self.accept_road_output(output)?;
            }
            if let Some(a) = self.queue_audit.as_mut() { a.sample(self.road, &self.road_state)?; }
            self.record_outer_tick(total, started, wall);
        }
        Ok(())
    }

    /// Physical dyadic CFL sub-step `dt * 2^{-m}` strictly satisfying `dt_cfl * v_char < min_len`.
    pub(crate) fn dt_cfl(&self) -> f64 {
        let mut min_len = f64::INFINITY;
        for c in 0..self.road.qim_cell_count() {
            min_len = min_len.min(self.road.qim_cell_length(c));
        }
        let v_char = self.road.qim_max_characteristic_speed(self.cfg.wave_speed);
        let mut sub = self.dt;
        if min_len.is_finite() && min_len > 0.0 && v_char.is_finite() && v_char > 0.0 {
            let mut m = 0u32;
            while sub * v_char >= min_len && m < 12 {
                sub *= 0.5;
                m += 1;
            }
        }
        sub
    }

    /// Advance to `end_s` (aligned with the step).
    pub(crate) fn advance(&mut self, end_s: f64, wall: &mut f64) -> CoreResult<()> {
        if self.cfg.clock_events { return self.advance_events(end_s, wall); }
        let ticks = ticks_to(self.road_state.t, end_s, self.dt)?;
        let sub_dt = if self.cfg.cfl_dyadic { self.dt_cfl() } else { self.dt };
        let sub_n = ((self.dt / sub_dt).round() as usize).max(1);
        for _ in 0..ticks {
            let started = Instant::now();
            if sub_n == 1 {
                let t = self.road_state.t;
                if self.route.is_some() {
                    self.route_refresh(t)?;
                }
                if self.mm.is_some() {
                    self.mm_access_due(t);
                }
                let event_src = self.road_state.source_event && self.road_state.admission == QimAdmission::WholeFootprint;
                let horizon = if event_src { t + self.dt - 1e-10 } else { t + 1e-10 };
                let offers = self.heap_offers(t, horizon, self.cfg.live_transfers)?;
                let (stats, output) = self.road_segment(self.dt, offers)?;
                self.accept_road_output(output)?;
                if let Some(a) = self.queue_audit.as_mut() { a.sample(self.road, &self.road_state)?; }
                self.record_outer_tick(stats, started, wall);
            } else {
                let mut total = QimTickStats::default();
                for _ in 0..sub_n {
                    let t = self.road_state.t;
                    if self.route.is_some() {
                        self.route_refresh(t)?;
                    }
                    if self.mm.is_some() {
                        self.mm_access_due(t);
                    }
                    let event_src = self.road_state.source_event && self.road_state.admission == QimAdmission::WholeFootprint;
                    let horizon = if event_src { t + sub_dt - 1e-10 } else { t + 1e-10 };
                    let offers = self.heap_offers(t, horizon, self.cfg.live_transfers)?;
                    let (stats, output) = self.road_segment(sub_dt, offers)?;
                    add_tick_stats(&mut total, stats);
                    self.accept_road_output(output)?;
                }
                if let Some(a) = self.queue_audit.as_mut() { a.sample(self.road, &self.road_state)?; }
                self.record_outer_tick(total, started, wall);
            }
        }
        Ok(())
    }

    pub(crate) fn check(&self) -> CoreResult<()> {
        self.road.qim_check(&self.road_state)?;
        let on_road: usize = self.road_state.cells.iter().map(|c| c.queue.len() + c.pending.len()).sum();
        let offered: u64 = self.vehicles_offered.iter().sum();
        let exited = self.vtrips.iter().filter(|v| !v.exit.is_nan()).count() as u64;
        if offered != exited + on_road as u64 {
            return Err(bad("QIM vehicle ledger: offered != exited + on road"));
        }
        self.route_check()?;
        self.mm_check()?;
        if self.cfg.source_causal && self.causal_event_lag.iter().any(|r| !r.valid()) {
            return Err(bad("QIM causal event audit state invalid"));
        }
        Ok(())
    }

    /// Canonical little-endian encoding of the complete dynamic state.
    pub(crate) fn encode(&self) -> Vec<u8> {
        fn f(b: &mut Vec<u8>, x: f64) {
            b.extend_from_slice(&x.to_bits().to_le_bytes())
        }
        fn u(b: &mut Vec<u8>, x: u64) {
            b.extend_from_slice(&x.to_le_bytes())
        }
        let mut b: Vec<u8> = Vec::new();
        if self.cfg.live_transfers {
            b.extend_from_slice(b"QIMSTAT5");
            b.extend_from_slice(&self.cfg.live_binding);
            f(&mut b, self.dt);
        } else {
            b.extend_from_slice(b"QIMSTAT4");
        }
        u(&mut b, self.road_state.law.code() as u64);
        u(&mut b, (self.road_state.admission == QimAdmission::FractionalV2) as u64);
        let trow_bits: u64 = match self.cfg.transit_row {
            TransitRowMode::Off => 0,
            TransitRowMode::Dedicated => 1,
            TransitRowMode::DedicatedClosed => 2,
        };
        u(&mut b, (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3) | ((self.road_state.source_weighted as u64) << 4) | ((self.road_state.wait_from_offer as u64) << 5) | ((self.road_state.source_causal as u64) << 6) | ((self.cfg.clock_events as u64) << 7) | ((self.cfg.clock_anchors as u64) << 8) | ((self.cfg.cfl_dyadic as u64) << 9) | (trow_bits << 10) | (((self.cfg.cycle_guard == CycleGuardMode::Off) as u64) << 12));
        f(&mut b, self.road_state.wave_speed);
        f(&mut b, self.road_state.scale);
        // Route extension built from the manifest; dynamic routes are encoded in the routing section.
        u(&mut b, self.route.as_ref().filter(|r| r.active).map_or(self.road_state.extra_routes.len(), |r| r.static_ext) as u64);
        u(&mut b, self.tours.len() as u64);
        f(&mut b, self.road_state.t);
        for x in self.road_state.totals {
            f(&mut b, x);
        }
        for l in &self.road_state.ledger {
            for x in l {
                f(&mut b, *x);
            }
        }
        u(&mut b, self.road_state.cells.len() as u64);
        for c in &self.road_state.cells {
            f(&mut b, c.x);
            f(&mut b, c.speed);
            for l in c.latent {
                f(&mut b, l.unwrap_or(-1.));
            }
            for x in c.counters {
                f(&mut b, x);
            }
            f(&mut b, c.credit);
            f(&mut b, c.head_start.unwrap_or(-1.));
            f(&mut b, c.pending_credit);
            u(&mut b, (c.head_claim as u64) | ((c.pending_claim as u64) << 1));
            f(&mut b, c.debt);
            u(&mut b, c.debt_to as u64);
            f(&mut b, c.src_debt);
            f(&mut b, c.share);
            u(&mut b, c.holes.len() as u64);
            for h in &c.holes {
                f(&mut b, h.0);
                f(&mut b, h.1);
            }
            for q in [&c.queue, &c.pending] {
                u(&mut b, q.len() as u64);
                for a in q {
                    u(&mut b, ((a.id as u64) << 32) | a.tag as u64);
                    u(&mut b, a.offset as u64);
                    f(&mut b, a.mass);
                    f(&mut b, a.birth);
                    f(&mut b, a.target);
                    f(&mut b, a.enter);
                }
            }
        }
        u(&mut b, self.vtrips.len() as u64);
        for v in &self.vtrips {
            u(&mut b, ((v.tag as u64) << 32) | v.leg as u64);
            u(&mut b, ((v.vehicle as u64) << 32) | ((v.occupants as u64) << 8) | v.mode as u64);
            for x in [v.release, v.offered, v.exit, v.complete, v.egress, v.cargo] {
                f(&mut b, x);
            }
            u(&mut b, v.run as u64);
        }
        u(&mut b, self.itrips.len() as u64);
        for it in &self.itrips {
            u(&mut b, ((it.leg as u64) << 16) | it.persons as u64);
            f(&mut b, it.release);
            f(&mut b, it.complete);
        }
        for g in &self.bus_groups {
            u(&mut b, ((g.boarded as u64) << 32) | g.completed as u64);
        }
        for x in &self.leg_completed {
            u(&mut b, *x as u64);
        }
        for times in &self.leg_completion_times {
            u(&mut b, times.len() as u64);
            for &x in times {
                f(&mut b, x);
            }
        }
        let mut heap: Vec<_> = self.heap.iter().map(|r| r.0).collect();
        heap.sort();
        u(&mut b, heap.len() as u64);
        for (k, _, s, e, id) in heap {
            u(&mut b, k);
            u(&mut b, s);
            u(&mut b, ((e as u64) << 32) | id as u64);
        }
        u(&mut b, self.seq);
        for arr in [
            &self.persons_requested[..],
            &self.persons_released[..],
            &self.persons_completed[..],
            &self.persons_unsupported[..],
            &self.vehicles_offered[..],
            &self.vehicles_completed[..],
        ] {
            for x in arr {
                u(&mut b, *x);
            }
        }
        f(&mut b, self.cargo_delivered);
        u(&mut b, self.trucks_dispatched);
        u(&mut b, self.trucks_completed);
        u(&mut b, self.consignment_kg.len() as u64);
        for (kg, done) in self.consignment_kg.iter().zip(&self.consignment_done) {
            f(&mut b, *kg);
            f(&mut b, *done);
        }
        self.route_encode(&mut b);
        self.mm_encode(&mut b);
        if self.road_state.admit_offer {
            for row in &self.offer_audit {
                for x in row {
                    f(&mut b, *x);
                }
            }
        }
        if self.road_state.source_weighted {
            for c in &self.road_state.cells {
                f(&mut b, c.src_share);
            }
        }
        if self.road_state.source_causal {
            for row in &self.causal_event_lag {
                u(&mut b, row.count);
                f(&mut b, row.sum_s);
                f(&mut b, row.max_s);
            }
        }
        if self.cfg.clock_events {
            f(&mut b, self.dt);
            for x in self.clock_event_audit { u(&mut b, x); }
        }
        if self.cfg.clock_anchors {
            b.extend_from_slice(b"QIMANC01");
            u(&mut b, 1); // persistent service-epoch representation version
            u(&mut b, self.road_state.cells.len() as u64);
            for c in &self.road_state.cells {
                u(&mut b, (c.debt_epoch.is_some() as u64) | ((c.src_debt_epoch.is_some() as u64) << 1));
                for epoch in [c.debt_epoch, c.src_debt_epoch].into_iter().flatten() {
                    for x in [epoch.start, epoch.debt, epoch.rate, epoch.deadline] { f(&mut b, x); }
                }
            }
        }
        if let Some(free) = &self.road_state.adaptive_free {
            b.extend_from_slice(b"QIMFREE1");
            u(&mut b, free.len() as u64);
            for (&id, row) in free {
                u(&mut b, u64::from(id));
                for &value in row { f(&mut b, value); }
            }
        }
        b
    }

    /// Inverse of `encode` on an engine built from the same manifest and law. Every
    /// dynamic field is replaced; immutable registries are rebuilt deterministically.
    pub(crate) fn decode(&mut self, bytes: &[u8]) -> CoreResult<()> {
        struct R<'b> { b: &'b [u8], i: usize }
        impl<'b> R<'b> {
            fn u(&mut self) -> CoreResult<u64> {
                let s = self.b.get(self.i..self.i + 8).ok_or_else(|| bad("QIM state truncated"))?;
                self.i += 8;
                Ok(u64::from_le_bytes(s.try_into().unwrap()))
            }
            fn f(&mut self) -> CoreResult<f64> { Ok(f64::from_bits(self.u()?)) }
            fn len(&mut self, max: usize) -> CoreResult<usize> {
                let n = self.u()? as usize;
                if n > max { return Err(bad("QIM state length bound")); }
                Ok(n)
            }
        }
        // Migration policy: QIMSTAT3 states (qim-engine-v1, qim-road-v3) are not resumed by v2;
        // rerun from the manifest. The identity check below refuses any other configuration.
        let magic: &[u8] = if self.cfg.live_transfers { b"QIMSTAT5" } else { b"QIMSTAT4" };
        if bytes.get(..8) != Some(magic) { return Err(bad("QIM state does not match the selected scheduler version")); }
        let mut r = R { b: bytes, i: 8 };
        if self.cfg.live_transfers {
            if bytes.get(8..40) != Some(&self.cfg.live_binding[..]) {
                return Err(bad("live checkpoint manifest, multimodal input or run specification differs"));
            }
            r.i = 40;
            if r.u()? != self.dt.to_bits() { return Err(bad("live checkpoint time step differs")); }
        }
        let law = r.u()?;
        let legacy = r.u()?;
        let modes = r.u()?;
        let trow_bits: u64 = match self.cfg.transit_row {
            TransitRowMode::Off => 0,
            TransitRowMode::Dedicated => 1,
            TransitRowMode::DedicatedClosed => 2,
        };
        let want = (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3) | ((self.road_state.source_weighted as u64) << 4) | ((self.road_state.wait_from_offer as u64) << 5) | ((self.road_state.source_causal as u64) << 6) | ((self.cfg.clock_events as u64) << 7) | ((self.cfg.clock_anchors as u64) << 8) | ((self.cfg.cfl_dyadic as u64) << 9) | (trow_bits << 10) | (((self.cfg.cycle_guard == CycleGuardMode::Off) as u64) << 12);
        if modes ^ want == 8 {
            // Checkpoint migration policy between the birth- and offer-admission laws: none. A
            // birth-law state may hold cars that entered before their offers; replay from t = 0.
            return Err(bad("QIM state of the other admission law (admit=birth vs admit=offer): no migration, replay from t = 0"));
        }
        if modes != want {
            return Err(bad("QIM state road modes differ from the engine specification"));
        }
        let (w, scale) = (r.f()?, r.f()?);
        let (next, ntours) = (r.u()?, r.u()?);
        if law != self.road_state.law.code() as u64
            || legacy != (self.road_state.admission == QimAdmission::FractionalV2) as u64
            || w.to_bits() != self.road_state.wave_speed.to_bits()
            || scale.to_bits() != self.road_state.scale.to_bits()
            || next != self.road_state.extra_routes.len() as u64
            || ntours != self.tours.len() as u64
        {
            return Err(bad("QIM state configuration differs from the engine specification"));
        }
        // Every dynamic field of the road state is overwritten below; the clone keeps the
        // static configuration (law, admission, wave speed, scale, route extension).
        let mut rs = self.road_state.clone();
        rs.t = r.f()?;
        for x in rs.totals.iter_mut() { *x = r.f()?; }
        for l in rs.ledger.iter_mut() { for x in l.iter_mut() { *x = r.f()?; } }
        let ncell = r.len(1 << 24)?;
        if ncell != rs.cells.len() { return Err(bad("QIM state cell count")); }
        let lim = 1usize << 28;
        for c in rs.cells.iter_mut() {
            c.x = r.f()?;
            c.speed = r.f()?;
            for l in c.latent.iter_mut() { let v = r.f()?; *l = if v == -1. { None } else { Some(v) }; }
            for x in c.counters.iter_mut() { *x = r.f()?; }
            c.credit = r.f()?;
            let hs = r.f()?; c.head_start = if hs == -1. { None } else { Some(hs) };
            c.pending_credit = r.f()?;
            let flags = r.u()?;
            if flags > 3 { return Err(bad("QIM state claim flags")); }
            c.head_claim = flags & 1 == 1;
            c.pending_claim = flags & 2 == 2;
            c.debt = r.f()?;
            c.debt_to = r.u()? as usize;
            c.src_debt = r.f()?;
            c.share = r.f()?;
            let nh = r.len(lim)?;
            c.holes.clear();
            for _ in 0..nh { let a = r.f()?; let b = r.f()?; c.holes.push_back((a, b)); }
            for which in 0..2 {
                let n = r.len(lim)?;
                let mut q = std::collections::VecDeque::with_capacity(n);
                for _ in 0..n {
                    let w = r.u()?;
                    let offset = r.u()? as u32;
                    let mass = r.f()?; let birth = r.f()?; let target = r.f()?; let enter = r.f()?;
                    q.push_back(QimAtom { id: (w >> 32) as u32, tag: w as u32, offset, mass, birth, target, enter });
                }
                if which == 0 { c.queue = q } else { c.pending = q }
            }
        }
        let nv = r.len(lim)?;
        let mut vtrips = Vec::with_capacity(nv);
        for _ in 0..nv {
            let w0 = r.u()?; let w1 = r.u()?;
            let (release, offered, exit, complete, egress, cargo) = (r.f()?, r.f()?, r.f()?, r.f()?, r.f()?, r.f()?);
            let run = r.u()? as u32;
            vtrips.push(VTrip { tag: (w0 >> 32) as u32, leg: w0 as u32, mode: (w1 & 0xff) as u8, vehicle: (w1 >> 32) as u32,
                occupants: ((w1 >> 8) & 0xffff) as u16, release, offered, exit, complete, egress, cargo, run });
        }
        let ni = r.len(lim)?;
        let mut itrips = Vec::with_capacity(ni);
        for _ in 0..ni {
            let w = r.u()?;
            let (release, complete) = (r.f()?, r.f()?);
            itrips.push(ITrip { leg: (w >> 16) as u32, persons: (w & 0xffff) as u16, release, complete });
        }
        for g in self.bus_groups.iter_mut() { let w = r.u()?; g.boarded = (w >> 32) as u32; g.completed = w as u32; }
        for x in self.leg_completed.iter_mut() { *x = r.u()? as u32; }
        for times in self.leg_completion_times.iter_mut() {
            let n = r.len(lim)?;
            times.clear();
            for _ in 0..n { times.push(r.f()?); }
        }
        let nh = r.len(lim)?;
        let mut heap = BinaryHeap::with_capacity(nh);
        for _ in 0..nh {
            let k = r.u()?; let sq = r.u()?; let w = r.u()?;
            heap.push(Reverse((k, Ev::from((w >> 32) as u8).closes_doors(), sq, (w >> 32) as u8, w as u32)));
        }
        self.seq = r.u()?;
        for arr in [&mut self.persons_requested[..], &mut self.persons_released[..], &mut self.persons_completed[..], &mut self.persons_unsupported[..]] {
            for x in arr.iter_mut() { *x = r.u()?; }
        }
        for arr in [&mut self.vehicles_offered[..], &mut self.vehicles_completed[..]] {
            for x in arr.iter_mut() { *x = r.u()?; }
        }
        self.cargo_delivered = r.f()?;
        self.trucks_dispatched = r.u()?;
        self.trucks_completed = r.u()?;
        let nc = r.len(lim)?;
        if nc != self.consignment_kg.len() { return Err(bad("QIM state consignment count")); }
        for k in 0..nc { self.consignment_kg[k] = r.f()?; self.consignment_done[k] = r.f()?; }
        let dynamic_routes = self.route_decode(bytes, &mut r.i)?;
        if !dynamic_routes.is_empty() {
            let mut ext = (*rs.extra_routes).clone();
            ext.extend(dynamic_routes);
            rs.extra_routes = Arc::new(ext);
        }
        self.mm_decode(bytes, &mut r.i)?;
        if self.road_state.admit_offer {
            for row in self.offer_audit.iter_mut() {
                for x in row.iter_mut() {
                    *x = r.f()?;
                }
            }
        }
        if self.road_state.source_weighted {
            for c in rs.cells.iter_mut() {
                c.src_share = r.f()?;
            }
        }
        let mut causal_event_lag = [EventLag::default(); 14];
        if self.road_state.source_causal {
            for row in &mut causal_event_lag {
                *row = EventLag { count: r.u()?, sum_s: r.f()?, max_s: r.f()? };
                if !row.valid() { return Err(bad("QIM causal event audit checkpoint invalid")); }
            }
        }
        let mut clock_event_audit = [0; 4];
        if self.cfg.clock_events {
            if r.u()? != self.dt.to_bits() { return Err(bad("event-clock checkpoint reporting step differs")); }
            for x in &mut clock_event_audit { *x = r.u()?; }
            if clock_event_audit[2] > clock_event_audit[1] {
                return Err(bad("event-clock checkpoint work counters invalid"));
            }
        }
        if self.cfg.clock_anchors {
            if bytes.get(r.i..r.i + 8) != Some(b"QIMANC01") {
                return Err(bad("QIM anchor checkpoint representation tag differs"));
            }
            r.i += 8;
            if r.u()? != 1 { return Err(bad("QIM anchor checkpoint representation version differs")); }
            let count = r.len(rs.cells.len())?;
            if count != rs.cells.len() { return Err(bad("QIM anchor checkpoint cell count differs")); }
            for c in &mut rs.cells {
                let flags = r.u()?;
                if flags & !3 != 0 { return Err(bad("QIM anchor checkpoint active flags invalid")); }
                let mut epochs = [None, None];
                for (which, slot) in epochs.iter_mut().enumerate() {
                    if flags & (1 << which) == 0 { continue; }
                    let e = QimServiceEpoch { start: r.f()?, debt: r.f()?, rate: r.f()?, deadline: r.f()? };
                    if !(e.start.is_finite() && e.start >= 0. && e.debt.is_finite() && e.debt > 0.
                        && e.rate.is_finite() && e.rate >= 0. && e.deadline.is_finite())
                        || (e.rate == 0. && e.deadline.to_bits() != e.start.to_bits())
                        || (e.rate > 0. && e.deadline < e.start) {
                        return Err(bad("QIM anchor checkpoint epoch fields invalid"));
                    }
                    *slot = Some(e);
                }
                c.debt_epoch = epochs[0];
                c.src_debt_epoch = epochs[1];
            }
        }
        if let Some(free) = &mut rs.adaptive_free {
            if bytes.get(r.i..r.i + 8) != Some(b"QIMFREE1") {
                return Err(bad("adaptive passage checkpoint tag differs"));
            }
            r.i += 8;
            let mut owners = std::collections::BTreeSet::new();
            for atom in rs.cells.iter().flat_map(|cell| &cell.queue) {
                if !owners.insert(atom.id) { return Err(bad("duplicate adaptive road trip")); }
            }
            let count = r.len(owners.len())?;
            if count != owners.len() { return Err(bad("adaptive passage checkpoint omits resident trip")); }
            free.clear();
            let mut previous = None;
            for _ in 0..count {
                let id = u32::try_from(r.u()?).map_err(|_| bad("invalid adaptive trip ID"))?;
                let row = [r.f()?, r.f()?, r.f()?];
                if !owners.remove(&id) || previous.is_some_and(|p| p >= id)
                    || row.iter().any(|x| !x.is_finite() || *x < 0.) {
                    return Err(bad("adaptive passage checkpoint trip, order or state invalid"));
                }
                free.insert(id,row);
                previous=Some(id);
            }
        }
        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }
        self.clock_event_audit = clock_event_audit;
        self.causal_event_lag = causal_event_lag;
        self.road_state = rs;
        // Diagnostic history is not checkpointed. In the physical routing domain the
        // endpoint is still unprocessed, so only requests strictly before it were emitted.
        // The historical observer-only/slab rule remains unchanged.
        let (t_now, dt) = (self.road_state.t, self.dt);
        let physical_routing = self.route_physical_clock();
        if let Some(route) = self.route.as_mut() {
            route.od_next = route.od_times.iter().filter(|&&x|
                if physical_routing { x < t_now } else { x <= t_now - dt + 1e-9 }).count();
        }
        if physical_routing {
            if let Some(mm) = self.mm.as_mut() {
                mm.access_next = mm.access_times.iter().filter(|&&x| x < t_now).count();
            }
        }
        self.vtrips = vtrips;
        self.itrips = itrips;
        self.heap = heap;
        self.series.clear();
        self.check()?;
        Ok(())
    }

    pub(crate) fn report(&self) -> serde_json::Value {
        let mut out_tt = Vec::new();
        let mut ret_tt = Vec::new();
        let mut road_tt = Vec::new();
        for v in &self.vtrips {
            if v.mode == 0 && !v.complete.is_nan() && v.complete <= self.road_state.t {
                let tt = v.complete - v.release;
                if self.legs[v.leg as usize].2.is_none() {
                    out_tt.push(tt)
                } else {
                    ret_tt.push(tt)
                }
                if !v.exit.is_nan() {
                    road_tt.push(v.exit - v.offered);
                }
            }
        }
        fn summary(mut x: Vec<f64>) -> serde_json::Value {
            if x.is_empty() {
                return serde_json::json!({"count":0});
            }
            x.sort_by(|a, b| a.total_cmp(b));
            let q = |p: f64| x[((p * (x.len() - 1) as f64).round() as usize).min(x.len() - 1)];
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            serde_json::json!({"count":x.len(),"mean":mean,"p50":q(0.5),"p95":q(0.95),"max":x[x.len()-1]})
        }
        let on_road: usize = self.road_state.cells.iter().map(|c| c.queue.len()).sum();
        let pending: usize = self.road_state.cells.iter().map(|c| c.pending.len()).sum();
        let mut delays: Vec<f64> = Vec::new();
        for (c, d) in self.consignments.iter().zip(&self.consignment_done) {
            if !d.is_nan() {
                delays.push(d - c.ready);
            }
        }
        let delivered_consignments = delays.len();
        let owners: std::collections::HashSet<u32> = self.consignments.iter().map(|c| c.owner_leg).collect();
        let on_road_freight = self.vtrips.iter().filter(|v| v.mode == 1 && v.exit.is_nan()).count();
        let bus_boarded: u64 = self.bus_groups.iter().map(|g| g.boarded as u64).sum();
        let bus_alighted: u64 = self.bus_groups.iter().map(|g| g.completed as u64).sum();
        let supported = [self.persons_requested[0], self.persons_requested[1], self.persons_requested[2]];
        // With the multimodal layer, mode 3 of the person ledger is carried by it: its released,
        // completed and unreachable persons are reported here (the stored counters are unchanged);
        // bus vehicle runs are runs, their stop-to-stop road legs are reported separately.
        let mmt = self.mm_ledger_totals();
        let (mut p_released, mut p_completed, mut p_unreachable) = (self.persons_released, self.persons_completed, [0u64; 4]);
        if let Some(m) = mmt {
            p_released[3] = m[1];
            p_completed[3] = m[2];
            p_unreachable[3] = m[3];
        }
        let person_legs = match mmt {
            Some(m) => serde_json::json!({"modes": ["car", "internal_no_road", "bus", "multimodal_layer"],
                "requested_supported": supported, "completed": p_completed,
                "multimodal_requested": m[0], "multimodal_released": m[1], "multimodal_completed": m[2], "multimodal_unreachable": m[3],
                "unsupported_requested": m[4], "unsupported_return_legs_seen": self.persons_unsupported[0]}),
            None => serde_json::json!({"modes": ["car", "internal_no_road", "bus", "unsupported"],
                "requested_supported": supported, "completed": self.persons_completed,
                "unsupported_requested": self.persons_requested[3],
                "unsupported_return_legs_seen": self.persons_unsupported[0]}),
        };
        let bus = match mmt {
            Some(m) => serde_json::json!({"vehicle_runs_offered": m[5], "vehicle_runs_completed": m[6],
                "bus_road_legs_offered": self.vehicles_offered[2], "bus_road_legs_completed": self.vehicles_completed[2],
                "passengers_boarded": m[7], "passengers_alighted": m[8], "passenger_groups": 0}),
            None => serde_json::json!({"vehicle_runs_offered": self.vehicles_offered[2], "vehicle_runs_completed": self.vehicles_completed[2],
                "passengers_boarded": bus_boarded, "passengers_alighted": bus_alighted, "passenger_groups": self.bus_groups.len()}),
        };
        let audit: Vec<serde_json::Value> = ["car", "freight", "bus_leg"].iter().zip(&self.offer_audit).map(|(m, r)| serde_json::json!({
            "mode": m, "first_cell_entries": r[0], "entries_before_offer": r[1], "max_lead_s": r[2],
            "mean_lead_s": if r[1] > 0. { r[3] / r[1] } else { 0. }, "releases_after_offer": r[4]})).collect();
        let mut report = serde_json::json!({
            "model_identity": self.cfg.identity(),
            "run_spec": self.cfg.canonical(),
            "offer_entry_audit": {"rows": audit, "admission": if self.road_state.admit_offer { "offer" } else { "birth" },
                "scope": if self.road_state.admit_offer { "whole run (kept in the state)" } else { "since this process started (birth-law state unchanged)" }},
            "replica_scale": self.cfg.replica,
            "road_law": self.road_state.law.id(),
            "admission": self.road_state.admission.id(),
            "wave_speed_m_s": self.road_state.wave_speed,
            "time_s": self.road_state.t,
            "integerization": self.integerization,
            "persons": {
                "modes": ["car","internal","bus","unsupported_outward_tree"],
                "requested": self.persons_requested,
                "released": p_released,
                "completed": p_completed,
                "unsupported": self.persons_unsupported,
                "unreachable": p_unreachable,
            },
            "vehicles": {"modes":["car","freight","bus"],"offered": self.vehicles_offered, "completed": self.vehicles_completed,
                "on_road": on_road, "pending_entry": pending, "trips_created": self.vtrips.len()},
            "cargo_kg": {"requested": self.cargo_requested, "delivered": self.cargo_delivered},
            "freight": {
                "plan": self.freight_plan,
                "consignments": self.consignments.len(),
                "consignment_owners": owners.len(),
                "consignments_delivered": delivered_consignments,
                "consignment_delivery_delay_s": summary(delays),
                "trucks_dispatched": self.trucks_dispatched,
                "trucks_completed": self.trucks_completed,
                "truck_legs_on_road_or_pending": on_road_freight,
            },
            "product": {
                "note": "vehicle trips and person-legs are separate ledgers; bus vehicle runs are not passenger completions",
                "vehicle_trips": {"classes": ["car", "freight_leg", if mmt.is_some() { "bus_road_leg" } else { "bus_run" }],
                    "offered": self.vehicles_offered, "completed": self.vehicles_completed},
                "person_legs": person_legs,
                "bus": bus,
            },
            "car_travel_time_s": {"outward_release_to_completion": summary(out_tt), "return_release_to_completion": summary(ret_tt),
                "road_offer_to_exit": summary(road_tt)},
            "road_ledger_by_class": self.road_state.ledger,
            "road_totals": self.road_state.totals,
            "multimodal": self.mm_report(),
            "cycle_guard": {
                "policy": if self.road_state.cycle_guard_causal { "causal-scc-pigeonhole-v1" } else { "off" },
                "road_holds": self.road_state.cg_holds[0],
                "source_holds": self.road_state.cg_holds[1],
                "holds": self.road_state.cg_holds[0] + self.road_state.cg_holds[1],
                "resolved_holds": self.road_state.cg_holds[2],
                "resolved_road_holds": self.road_state.cg_diag_resolved[0],
                "resolved_source_holds": self.road_state.cg_diag_resolved[1],
                "road_hold_duration_sum_s": self.road_state.cg_diag_dur_sum_s[0],
                "source_hold_duration_sum_s": self.road_state.cg_diag_dur_sum_s[1],
                "max_road_hold_s": self.road_state.cg_diag_dur_max_s[0],
                "max_source_hold_s": self.road_state.cg_diag_dur_max_s[1],
                "active_holds_end": self.road_state.cells.iter().filter(|c| !c.cg_road_held_since.is_nan()).count()
                    + self.road_state.cells.iter().filter(|c| !c.cg_src_held_since.is_nan()).count(),
                "max_hold_s": self.road_state.cg_max_hold_s,
            },
        });
        if self.cfg.source_causal {
            let events: Vec<_> = self.causal_event_lag.iter().enumerate().map(|(kind, row)| serde_json::json!({
                "kind": kind, "name": EVENT_KIND_NAMES[kind], "count": row.count,
                "lag_sum_s": row.sum_s, "lag_max_s": row.max_s,
            })).collect();
            let bus = report["multimodal"]["counters"]["live_transfers"].clone();
            report["causal_event_audit"] = serde_json::json!({
                "scope": "whole run; strictly positive scheduled-time clamp lag, retained in checkpoint",
                "events": events, "bus_road_exit_lag": bus,
            });
        }
        if self.cfg.clock_events {
            report["preview_workspace"] = self.preview_workspace.report();
            report["clock_event_audit"] = serde_json::json!({
                "scope": "whole run; actual event-driver work counters retained in checkpoint",
                "boundary_visits": self.clock_event_audit[0],
                "preview_steps": self.clock_event_audit[1],
                "prefix_replays": self.clock_event_audit[2],
                "zero_settlements": self.clock_event_audit[3],
            });
            self.report_work(&mut report);
        }
        report
    }

    /// G2: what a saved state holds (active congestion, credits, claims, debts, holes,
    /// vehicles in flight by mode, freight tours and bus passengers in progress).
    pub(crate) fn state_census(&self) -> serde_json::Value {
        let rs = &self.road_state;
        let mut in_flight = [0u64; 3];
        for v in &self.vtrips {
            if !v.offered.is_nan() && v.exit.is_nan() {
                in_flight[v.mode as usize] += 1;
            }
        }
        let after_road_before_completion = self.vtrips.iter().filter(|v| !v.exit.is_nan() && v.complete > rs.t).count();
        serde_json::json!({
            "t": rs.t,
            "road_vehicles_by_mode_car_freight_bus": in_flight,
            "vehicles_in_egress_or_unloading": after_road_before_completion,
            "atoms_on_road": rs.cells.iter().map(|c| c.queue.len()).sum::<usize>(),
            "atoms_pending_at_sources": rs.cells.iter().map(|c| c.pending.len()).sum::<usize>(),
            "sources_with_pending_credit": rs.cells.iter().filter(|c| c.pending_credit > 0.).count(),
            "sources_with_whole_footprint_claim": rs.cells.iter().filter(|c| c.pending_claim).count(),
            "approaches_with_service_debt": rs.cells.iter().filter(|c| c.debt > 0.).count(),
            "heads_with_legacy_credit": rs.cells.iter().filter(|c| c.credit > 0.).count(),
            "holes_in_transit": rs.cells.iter().map(|c| c.holes.iter().filter(|h| h.0 > rs.t).count()).sum::<usize>(),
            "freight_tours_in_progress": self.trucks_dispatched - self.trucks_completed,
            "consignments_delivered": self.consignment_done.iter().filter(|d| !d.is_nan()).count(),
            "bus_passengers_onboard_or_egress": self.bus_groups.iter().map(|g| (g.boarded - g.completed) as u64).sum::<u64>(),
            "multimodal_persons_by_state": self.mm_census(),
            "scheduled_events": self.heap.len(),
            "stuck_census": self.road.qim_stuck_census(rs),
        })
    }

    pub(crate) fn hourly(&self) -> serde_json::Value {
        let mut rows = Vec::new();
        let mut h = 0usize;
        let mut acc = [0f64; 9];
        let mut cnt = 0usize;
        let emit = |rows: &mut Vec<serde_json::Value>, h: usize, acc: &[f64; 9]| {
            rows.push(serde_json::json!({"hour":h,"max_atoms_on_road":acc[1],"max_pending":acc[2],"transfers":acc[3],
                "sinks":acc[4],"admissions":acc[5],"max_node_iterations":acc[6],"node_iterations":acc[7],"wall_s":acc[8]}));
        };
        for r in &self.series {
            let hour = ((r[0] - 1e-9) / 3600.).floor().max(0.) as usize;
            if hour != h && cnt > 0 {
                emit(&mut rows, h, &acc);
                acc = [0.; 9];
                cnt = 0;
            }
            h = hour;
            cnt += 1;
            acc[1] = acc[1].max(r[1]);
            acc[2] = acc[2].max(r[2]);
            acc[3] += r[3];
            acc[4] += r[4];
            acc[5] += r[5];
            acc[6] = acc[6].max(r[6]);
            acc[7] += r[7];
            acc[8] += r[8];
        }
        if cnt > 0 {
            emit(&mut rows, h, &acc);
        }
        serde_json::Value::Array(rows)
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

/// Validate the executable specification and its multimodal binding without constructing
/// the city engine. The returned fields use the same typed parser/identity as a native run.
pub fn qim_spec_binding(manifest: &serde_json::Value, law: &str) -> CoreResult<serde_json::Value> {
    let mut cfg = QimRunConfig::parse(law)?;
    cfg.load_mm(manifest)?;
    Ok(serde_json::json!({"manifest_static_identity": manifest["static"]["identity"],
        "city_identity": manifest["calendar"]["city_identity"],
        "model_identity": cfg.identity(), "run_spec": cfg.canonical()}))
}

/// Run the QIM identity from t=0 to `end_s` on an unchanged original manifest.
/// `digest_at` lists times at which the canonical dynamic-state digest is recorded.
#[path = "v1_qim_stream.rs"]
mod native_stream;

pub fn run_qim_native(manifest: serde_json::Value, end_s: f64, digest_at: &[f64], law: &str) -> CoreResult<serde_json::Value> {
    let (report, _) = run_qim_native_impl(manifest, end_s, digest_at, law, None, None, None)?;
    Ok(report)
}

/// Run the unmodified QIM identity to `end_s`, then freeze new exogenous releases and drain
/// the active `end_s` cohort (`on_road` + `pending`) to `drain_end_s`.
pub fn run_qim_native_with_drain(
    manifest: serde_json::Value,
    end_s: f64,
    digest_at: &[f64],
    law: &str,
    drain_end_s: f64,
) -> CoreResult<(serde_json::Value, serde_json::Value)> {
    if !drain_end_s.is_finite() || drain_end_s <= end_s {
        return Err(bad("drain_end_s must be finite and strictly greater than end_s"));
    }
    let (report, drain) = run_qim_native_impl(manifest, end_s, digest_at, law, None, None, Some(drain_end_s))?;
    Ok((report, drain.ok_or_else(|| bad("missing drain diagnostic payload"))?))
}

/// Stream bounded observations from the same native physical path. Manifest SHA
/// is supplied by the caller that parsed the original bytes.
pub fn run_qim_stream_native(manifest: serde_json::Value, end_s: f64, digest_at: &[f64], law: &str,
    interval_s: f64, manifest_sha: &str, writer: &mut dyn std::io::Write, checkpoint: Option<&str>) -> CoreResult<serde_json::Value> {
    run_qim_stream_checkpointed(manifest,end_s,digest_at,law,interval_s,manifest_sha,writer,checkpoint,None)
}

/// Save an intermediate canonical state at a requested digest anchor of the uninterrupted run.
pub fn run_qim_stream_checkpointed(manifest: serde_json::Value, end_s: f64, digest_at: &[f64], law: &str,
    interval_s: f64, manifest_sha: &str, writer: &mut dyn std::io::Write, checkpoint: Option<&str>,
    intermediate: Option<(f64,&str)>) -> CoreResult<serde_json::Value> {
    if let Some((t,path))=intermediate {
        if !(t>0. && t<end_s) || digest_at.iter().filter(|&&a|a==t).count()!=1
            || checkpoint==Some(path) || std::path::Path::new(path).exists() {
            return Err(bad("intermediate checkpoint needs one distinct interior digest anchor and a fresh path"));
        }
    }
    let mut observer=native_stream::StreamObserver::new(&manifest,end_s,interval_s,manifest_sha,writer,checkpoint)?;
    let (report, _) = run_qim_native_impl(manifest, end_s, digest_at, law, Some(&mut observer), intermediate, None)?;
    Ok(report)
}

/// Construct parallel SI-geometry dedicated transit right-of-way cells in `manifest["static"]`
/// for every corridor cell used by scheduled buses in `mm_input`, isolating bus storage and
/// node discharge from general-traffic car queues while preserving exact kinematic-wave physics.
/// Returns the original general-traffic cell count `orig_n` and parent link indices of each
/// appended dedicated bus cell `orig_n + k` so callers can assert zero car/freight leakage
/// onto dedicated bus cells `>= orig_n` and fold corridor projections cleanly.
fn apply_transit_row(
    manifest: &mut serde_json::Value,
    mm_input: &mut serde_json::Value,
    mode: TransitRowMode,
) -> CoreResult<Option<(usize, Vec<usize>)>> {
    if mode == TransitRowMode::Off {
        return Ok(None);
    }
    let st = manifest
        .get_mut("static")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| bad("transit_row: manifest.static missing"))?;
    let link_ids: Vec<String> = serde_json::from_value(
        st.get("link_ids")
            .cloned()
            .ok_or_else(|| bad("transit_row: link_ids missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let groups: Vec<Vec<f64>> = serde_json::from_value(
        st.get("groups")
            .cloned()
            .ok_or_else(|| bad("transit_row: groups missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let signals: Vec<serde_json::Value> = serde_json::from_value(
        st.get("signals")
            .cloned()
            .ok_or_else(|| bad("transit_row: signals missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let incoming: Vec<Vec<usize>> = serde_json::from_value(
        st.get("incoming")
            .cloned()
            .ok_or_else(|| bad("transit_row: incoming missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let route_arcs: Vec<(String, String, String)> = serde_json::from_value(
        st.get("route_arcs")
            .cloned()
            .ok_or_else(|| bad("transit_row: route_arcs missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let route_costs: Vec<(String, f64)> = serde_json::from_value(
        st.get("route_costs")
            .cloned()
            .ok_or_else(|| bad("transit_row: route_costs missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let allowed_turns: Vec<(String, String)> = serde_json::from_value(
        st.get("allowed_turns")
            .cloned()
            .ok_or_else(|| bad("transit_row: allowed_turns missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;
    let windows: Vec<(usize, f64, f64, f64)> = serde_json::from_value(
        st.get("windows")
            .cloned()
            .ok_or_else(|| bad("transit_row: windows missing"))?,
    )
    .map_err(|e| bad(e.to_string()))?;

    let orig_n = link_ids.len();
    if groups.len() != orig_n || signals.len() != orig_n || route_arcs.len() != orig_n {
        return Err(bad("transit_row: static table lengths differ"));
    }
    let mut bus_cells_set = std::collections::BTreeSet::<usize>::new();
    let lines = mm_input["service"]["lines"]
        .as_array()
        .ok_or_else(|| bad("transit_row: mm service.lines missing"))?;
    for l in lines {
        for leg in l["legs"].as_array().ok_or_else(|| bad("transit_row: line legs"))? {
            for c in leg.as_array().ok_or_else(|| bad("transit_row: leg cells"))? {
                let ci = c.as_u64().ok_or_else(|| bad("transit_row: cell index"))? as usize;
                if ci >= orig_n {
                    return Err(bad("transit_row: bus cell index out of range"));
                }
                bus_cells_set.insert(ci);
            }
        }
        if let Some(detours) = l.get("detours").and_then(serde_json::Value::as_array) {
            for d in detours {
                if let Some(cells) = d.get(1).and_then(serde_json::Value::as_array) {
                    for c in cells {
                        let ci = c.as_u64().ok_or_else(|| bad("transit_row: detour cell"))? as usize;
                        if ci >= orig_n {
                            return Err(bad("transit_row: detour cell out of range"));
                        }
                        bus_cells_set.insert(ci);
                    }
                }
            }
        }
    }
    let mut orig_to_bus: HashMap<usize, usize> = HashMap::with_capacity(bus_cells_set.len());
    let mut id_to_bus_id: HashMap<String, String> = HashMap::with_capacity(bus_cells_set.len());
    let mut arc_by_link: HashMap<&str, (&str, &str)> = HashMap::with_capacity(orig_n);
    for (lid, a, b) in &route_arcs {
        arc_by_link.insert(lid.as_str(), (a.as_str(), b.as_str()));
    }

    let mut new_link_ids = link_ids.clone();
    let mut new_groups = groups.clone();
    let mut new_signals = signals.clone();
    let mut new_incoming = incoming.clone();
    let mut new_arcs = route_arcs.clone();
    let mut new_costs = route_costs.clone();
    let mut new_turns = allowed_turns.clone();
    let mut new_windows = windows.clone();

    let mut bus_incoming_by_head: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &c in &bus_cells_set {
        let bus_c = new_link_ids.len();
        orig_to_bus.insert(c, bus_c);
        let bus_lid = format!("{}|busrow", link_ids[c]);
        id_to_bus_id.insert(link_ids[c].clone(), bus_lid.clone());
        new_link_ids.push(bus_lid.clone());
        let g = &groups[c];
        // Dedicated 1-lane SI bus right-of-way: exact corridor length and link speed,
        // dedicated single-lane bus send/receive rate, whole-footprint A5 storage >= 24 m (2 buses).
        let bus_group = vec![
            g[0],
            g[1],
            g[2].max(0.35),
            g[3].max(0.35),
            g[0].max(24.0),
            1.0,
        ];
        new_groups.push(bus_group);
        new_signals.push(signals[c].clone());
        let &(from_n, to_n) = arc_by_link
            .get(link_ids[c].as_str())
            .ok_or_else(|| bad("transit_row: missing route arc"))?;
        new_arcs.push((bus_lid.clone(), from_n.to_owned(), to_n.to_owned()));
        // High car/freight static routing cost ensures general traffic never routes onto bus-only ROW.
        new_costs.push((bus_lid, 1.0e9));
        bus_incoming_by_head
            .entry(to_n.to_owned())
            .or_default()
            .push(bus_c);
    }
    for (_, mut row) in bus_incoming_by_head {
        row.sort_unstable();
        new_incoming.push(row);
    }
    for (u_id, v_id) in &allowed_turns {
        if let (Some(bu), Some(bv)) = (id_to_bus_id.get(u_id), id_to_bus_id.get(v_id)) {
            new_turns.push((bu.clone(), bv.clone()));
        }
    }
    if mode == TransitRowMode::DedicatedClosed {
        for &(c, a, b, f) in &windows {
            if let Some(&bus_c) = orig_to_bus.get(&c) {
                new_windows.push((bus_c, a, b, f));
            }
        }
    }

    st.insert("link_ids".into(), serde_json::json!(new_link_ids));
    st.insert("groups".into(), serde_json::json!(new_groups));
    st.insert("signals".into(), serde_json::json!(new_signals));
    st.insert("incoming".into(), serde_json::json!(new_incoming));
    st.insert("route_arcs".into(), serde_json::json!(new_arcs));
    st.insert("route_costs".into(), serde_json::json!(new_costs));
    st.insert("allowed_turns".into(), serde_json::json!(new_turns));
    st.insert("windows".into(), serde_json::json!(new_windows));

    // Remap all multimodal bus legs and detours onto the dedicated bus-ROW cells.
    let lines_mut = mm_input["service"]["lines"]
        .as_array_mut()
        .ok_or_else(|| bad("transit_row: mm lines mut"))?;
    for l in lines_mut {
        for leg in l["legs"].as_array_mut().ok_or_else(|| bad("transit_row: legs mut"))? {
            for cell in leg.as_array_mut().ok_or_else(|| bad("transit_row: leg mut"))? {
                let ci = cell.as_u64().ok_or_else(|| bad("transit_row: cell u64"))? as usize;
                *cell = serde_json::json!(orig_to_bus[&ci]);
            }
        }
        if let Some(detours) = l.get_mut("detours").and_then(serde_json::Value::as_array_mut) {
            for d in detours {
                if let Some(cells) = d.get_mut(1).and_then(serde_json::Value::as_array_mut) {
                    for cell in cells {
                        let ci = cell.as_u64().ok_or_else(|| bad("transit_row: detour u64"))? as usize;
                        *cell = serde_json::json!(orig_to_bus[&ci]);
                    }
                }
            }
        }
    }
    if mode == TransitRowMode::DedicatedClosed {
        if let Some(closures) = mm_input.get_mut("closures").and_then(serde_json::Value::as_array_mut) {
            for cl in closures {
                if let Some(ci) = cl.get(0).and_then(serde_json::Value::as_u64).map(|x| x as usize) {
                    if let Some(&bus_c) = orig_to_bus.get(&ci) {
                        cl[0] = serde_json::json!(bus_c);
                    }
                }
            }
        }
    }
    let parent_links: Vec<usize> = bus_cells_set.iter().copied().collect();
    Ok(Some((orig_n, parent_links)))
}

fn verify_transit_row_isolation(q: &QimEngine<'_>, orig_n: Option<usize>) -> CoreResult<()> {
    let Some(orig_n) = orig_n else { return Ok(()) };
    let ext = &q.road_state.extra_routes;
    for v in &q.vtrips {
        if v.mode != 2 {
            let p = q.road.qim_path_ext(ext, v.tag);
            if p.iter().any(|&c| c >= orig_n) {
                return Err(bad("transit_row isolation violated: non-bus vehicle routed onto dedicated bus cell"));
            }
        }
    }
    for r in 0..q.road.qim_route_count() {
        if q.road.qim_route_path(r).iter().any(|&c| c >= orig_n) {
            return Err(bad("transit_row isolation violated: static registry route enters dedicated bus cell"));
        }
    }
    Ok(())
}

fn observe_state_digest(q: &QimEngine<'_>, bytes: &[u8], sha: String) -> serde_json::Value {
    let rs = &q.road_state;
    serde_json::json!({
        "time_s": rs.t,
        "state_bytes": bytes.len(),
        "sha256": sha,
        "jam_census": q.road.qim_jam_census(rs),
        "stuck_census": q.road.qim_stuck_census(rs),
        "cells": {
            "mass": rs.cells.iter().map(|x| x.queue.len()).collect::<Vec<_>>(),
            "entered": rs.cells.iter().map(|x| x.counters[0]).collect::<Vec<_>>(),
            "exited": rs.cells.iter().map(|x| x.counters[1]).collect::<Vec<_>>(),
            "speed": rs.cells.iter().map(|x| x.speed).collect::<Vec<_>>(),
            "pending": rs.cells.iter().map(|x| x.pending.len()).collect::<Vec<_>>()
        },
        "totals": rs.totals,
        "ledger": rs.ledger
    })
}

fn run_frozen_demand_drain(q: &mut QimEngine<'_>, end_s: f64, drain_end_s: f64) -> CoreResult<serde_json::Value> {
    use std::collections::{BTreeMap, BTreeSet};
    let _ = ticks_to(q.road_state.t, drain_end_s, q.dt)?;
    let mut cohort: BTreeMap<u32, (u8, u8)> = BTreeMap::new(); // id -> (mode, 0=on_road|1=pending)
    let mut init_on_road = 0u64;
    let mut init_pending = 0u64;
    let mut init_by_mode = [0u64; 3];
    let mut init_entered = Vec::with_capacity(q.road_state.cells.len());
    let mut init_departed = Vec::with_capacity(q.road_state.cells.len());
    for c in &q.road_state.cells {
        init_entered.push(c.counters[0]);
        init_departed.push(c.counters[1]);
        for a in &c.queue {
            let mode = q.vtrips.get(a.id as usize).map_or(0u8, |v| v.mode.min(2));
            cohort.insert(a.id, (mode, 0));
            init_on_road += 1;
            init_by_mode[mode as usize] += 1;
        }
        for a in &c.pending {
            let mode = q.vtrips.get(a.id as usize).map_or(0u8, |v| v.mode.min(2));
            cohort.insert(a.id, (mode, 1));
            init_pending += 1;
            init_by_mode[mode as usize] += 1;
        }
    }
    let stuck_start = q.road.qim_stuck_census(&q.road_state);
    let holds_start = q.road_state.cg_holds;
    let transit_start = q.mm.as_ref().map(|_| q.report()["multimodal"]["by_mode"]["transit"].clone());

    q.drain_active = true;
    q.drain_suppressed_releases = 0;
    let mut drain_wall = 0.0;
    q.advance(drain_end_s, &mut drain_wall)?;
    q.check()?;
    let stuck_end = q.road.qim_stuck_census(&q.road_state);
    let mut cycle_cells = BTreeSet::new();
    if let Some(cycles) = stuck_end["cycles"].as_array() {
        for cyc in cycles {
            if let Some(arr) = cyc.as_array() {
                for cell in arr {
                    if let Some(ci) = cell.as_u64() {
                        cycle_cells.insert(ci as usize);
                    }
                }
            }
        }
    }
    let mut stalled_cells = BTreeSet::new();
    let long_window = drain_end_s - end_s >= 3600.0;
    let mut rem_map: BTreeMap<u32, (usize, u8)> = BTreeMap::new(); // id -> (cell, 0=queue|1=pending)
    let mut on_road_end = 0u64;
    let mut pending_end = 0u64;
    for (ci, c) in q.road_state.cells.iter().enumerate() {
        on_road_end += c.queue.len() as u64;
        pending_end += c.pending.len() as u64;
        if long_window && !c.queue.is_empty() && c.counters[1] == init_departed[ci] {
            stalled_cells.insert(ci);
        }
        if long_window && !c.pending.is_empty() && c.counters[0] == init_entered[ci] {
            stalled_cells.insert(ci);
        }
        for a in &c.queue {
            rem_map.insert(a.id, (ci, 0));
        }
        for a in &c.pending {
            rem_map.insert(a.id, (ci, 1));
        }
    }
    let mut exited = 0u64;
    let mut exited_by_mode = [0u64; 3];
    let mut still_moving = 0u64;
    let mut permanently_blocked = 0u64;
    let mut blocked_by_mode = [0u64; 3];
    let mut moving_by_mode = [0u64; 3];
    let mut rem_in_queue = 0u64;
    let mut rem_in_pending = 0u64;
    for (&id, &(mode, _orig_loc)) in &cohort {
        let mi = mode as usize;
        match rem_map.get(&id) {
            None => {
                exited += 1;
                exited_by_mode[mi] += 1;
            }
            Some(&(ci, loc)) => {
                if loc == 0 {
                    rem_in_queue += 1;
                } else {
                    rem_in_pending += 1;
                }
                if cycle_cells.contains(&ci) || stalled_cells.contains(&ci) {
                    permanently_blocked += 1;
                    blocked_by_mode[mi] += 1;
                } else {
                    still_moving += 1;
                    moving_by_mode[mi] += 1;
                }
            }
        }
    }
    let conservation_ok = exited + rem_in_queue + rem_in_pending == cohort.len() as u64
        && rem_in_queue == on_road_end
        && rem_in_pending == pending_end;
    let transit_end = q.mm.as_ref().map(|_| q.report()["multimodal"]["by_mode"]["transit"].clone());
    let locked_start = stuck_start["cycles"].as_array().map_or(0, Vec::len);
    let locked_end = stuck_end["cycles"].as_array().map_or(0, Vec::len);
    Ok(serde_json::json!({
        "schema": "metroflow_q14_frozen_demand_drain_v1",
        "frozen_at_s": end_s,
        "drain_end_s": drain_end_s,
        "drain_wall_s": drain_wall,
        "suppressed_releases": q.drain_suppressed_releases,
        "cohort_86400_total": cohort.len() as u64,
        "cohort_86400_on_road": init_on_road,
        "cohort_86400_pending": init_pending,
        "cohort_by_mode": {"car": init_by_mode[0], "freight": init_by_mode[1], "bus": init_by_mode[2]},
        "exited_by_drain_end": exited,
        "exited_by_mode": {"car": exited_by_mode[0], "freight": exited_by_mode[1], "bus": exited_by_mode[2]},
        "still_on_road_at_drain_end": on_road_end,
        "still_pending_at_drain_end": pending_end,
        "still_moving_legitimately": still_moving,
        "still_moving_by_mode": {"car": moving_by_mode[0], "freight": moving_by_mode[1], "bus": moving_by_mode[2]},
        "permanently_blocked": permanently_blocked,
        "permanently_blocked_by_mode": {"car": blocked_by_mode[0], "freight": blocked_by_mode[1], "bus": blocked_by_mode[2]},
        "cycle_cells_at_drain_end": cycle_cells.len(),
        "stalled_cells_at_drain_end": stalled_cells.len(),
        "physical_cycles_at_end_s": locked_start,
        "physical_cycles_at_drain_end": locked_end,
        "stuck_census_at_end_s": stuck_start,
        "stuck_census_at_drain_end": stuck_end,
        "cg_holds_delta": [
            q.road_state.cg_holds[0].saturating_sub(holds_start[0]),
            q.road_state.cg_holds[1].saturating_sub(holds_start[1]),
            q.road_state.cg_holds[2].saturating_sub(holds_start[2]),
        ],
        "cg_max_hold_s_at_drain": q.road_state.cg_max_hold_s,
        "transit_at_end_s": transit_start,
        "transit_at_drain_end": transit_end,
        "qim_check_ok": true,
        "conservation_ok": conservation_ok,
    }))
}

fn run_qim_native_impl(mut manifest: serde_json::Value, end_s: f64, digest_at: &[f64], law: &str,
    mut observer: Option<&mut native_stream::StreamObserver<'_>>, intermediate: Option<(f64,&str)>,
    drain_end_s: Option<f64>) -> CoreResult<(serde_json::Value, Option<serde_json::Value>)> {
    let include_car_clusters = match std::env::var("METROFLOW_QIM_ACCESS_CAR_CLUSTERS") {
        Err(std::env::VarError::NotPresent) => false,
        Ok(v) if v == "0" => false,
        Ok(v) if v == "1" => true,
        _ => return Err(bad("METROFLOW_QIM_ACCESS_CAR_CLUSTERS must be 0 or 1")),
    };
    let mut cfg = QimRunConfig::parse(law)?;
    let mut mm_input = cfg.load_mm(&manifest)?;
    let trow_info = if let Some(inp) = mm_input.as_mut() {
        apply_transit_row(&mut manifest, inp, cfg.transit_row)?
    } else {
        None
    };
    let orig_cells_trow = trow_info.as_ref().map(|(n0, _)| *n0);
    let mm_manifest = mm_input.as_ref().map(|_| manifest.clone());
    let binding = serde_json::json!({"manifest_static_identity": manifest["static"]["identity"],
        "city_identity": manifest["calendar"]["city_identity"], "model_identity": cfg.identity(), "run_spec": cfg.canonical()});
    let mut routing = QimRouting::from_manifest(&manifest)?;
    // Route choice, or link-cost observation for the exports: METROFLOW_QIM_OD_TIMES=t1,t2,...
    // with METROFLOW_QIM_OD_OUT=path (time-dependent OD costs between route origins and
    // destinations), METROFLOW_QIM_TRIP_TABLE=path with METROFLOW_QIM_TRIP_CELLS=c1,c2,...
    let od_times: Vec<f64> = match std::env::var("METROFLOW_QIM_OD_TIMES") {
        Ok(s) => s
            .split(',')
            .filter(|x| !x.trim().is_empty())
            .map(|x| x.trim().parse::<f64>().map_err(|_| bad("METROFLOW_QIM_OD_TIMES")))
            .collect::<CoreResult<Vec<_>>>()?,
        Err(_) => Vec::new(),
    };
    let mut router = if cfg.routing.is_some() || !od_times.is_empty() || std::env::var("METROFLOW_QIM_TRIP_TABLE").is_ok() || std::env::var_os("METROFLOW_QIM_LINK_TRAJ").is_some() || mm_input.is_some() {
        Some(QimRouter::from_manifest(&manifest)?)
    } else {
        None
    };
    if let Some(r) = router.as_mut() {
        r.bus_only_from = orig_cells_trow;
    }
    let build_started = Instant::now();
    let (engine, calendar_legs, calendar_totals) = build_native_input_realized(manifest, 1)?;
    let original_build_s = build_started.elapsed().as_secs_f64();
    let init_started = Instant::now();
    let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing))?;
    verify_transit_row_isolation(&q, orig_cells_trow)?;
    // Multimodal layer before route choice (its bus legs are static route extensions); accessibility
    // snapshots at METROFLOW_QIM_ACCESS_TIMES=t1,t2,..., written with the realized costs to
    // METROFLOW_QIM_ACCESS_OUT.
    if let (Some(inp), Some(man)) = (mm_input.as_ref(), mm_manifest.as_ref()) {
        q.mm_attach(inp, man)?;
        if let Ok(s) = std::env::var("METROFLOW_QIM_ACCESS_TIMES") {
            let mut times = s
                .split(',')
                .filter(|x| !x.trim().is_empty())
                .map(|x| x.trim().parse::<f64>().map_err(|_| bad("METROFLOW_QIM_ACCESS_TIMES")))
                .collect::<CoreResult<Vec<_>>>()?;
            times.sort_by(f64::total_cmp);
            if let Some(mm) = q.mm.as_mut() {
                mm.access_times = times;
            }
        }
    }
    drop(mm_manifest);
    if let Some(router) = router {
        q.attach_routing(router, cfg.routing.clone(), od_times)?;
    }
    q.physics = physics::Observer::from_env(q.road, &q.road_state, q.dt)?;
    q.queue_audit = QueueAudit::open(q.dt, end_s)?;
    q.move_trace = move_trace::Observer::from_env()?;
    if let Some(p) = std::env::var_os("METROFLOW_QIM_TRIP_CAUSES") {
        let path = std::path::PathBuf::from(p);
        if !path.is_absolute() || path.exists() || !path.parent().is_some_and(|d| d.is_dir()) {
            return Err(bad("METROFLOW_QIM_TRIP_CAUSES requires a fresh absolute path under an existing directory"));
        }
        if !q.mm_active() {
            return Err(bad("METROFLOW_QIM_TRIP_CAUSES requires multimodal layer"));
        }
    }
    if q.move_trace.is_some() {
        q.step_scratch.rej_capture = Some(Vec::new());
        q.preview_scratch.rej_capture = Some(Vec::new());
    }
    q.attach_q16_causal()?;
    if std::env::var_os("METROFLOW_QIM_EVENT_FAST").as_deref() == Some(std::ffi::OsStr::new("1")) {
        q.enable_event_fast();
    }
    let init_s = init_started.elapsed().as_secs_f64();
    // Diagnostics for G4: METROFLOW_QIM_WATCH_UPSTREAM=<cell index>:<hops> records the load of
    // the cell and of the cells upstream of it on registered routes after every step.
    let mut watch_meta = serde_json::Value::Null;
    if let Ok(w) = std::env::var("METROFLOW_QIM_WATCH_UPSTREAM") {
        let (c, h) = w.split_once(':').ok_or_else(|| bad("METROFLOW_QIM_WATCH_UPSTREAM must be cell:hops"))?;
        let cell: usize = c.parse().map_err(|_| bad("watch cell"))?;
        let hops: usize = h.parse().map_err(|_| bad("watch hops"))?;
        if cell >= q.road.qim_cell_count() {
            return Err(bad("watch cell outside the network"));
        }
        let up = q.road.qim_upstream_cells(cell, hops);
        q.watch = std::iter::once(cell).chain(up.iter().map(|x| x.0)).collect();
        watch_meta = serde_json::json!({"cell": cell, "hops": hops,
            "columns": "t, then per watched cell: occupied m, atoms, ready atoms, holes in transit m",
            "per_cell": 4,
            "cells": q.watch.iter().map(|&c| serde_json::json!({"cell": c, "length_m": q.road.qim_cell_length(c),
                "storage_m": q.road.qim_cell_storage(c),
                "hops": up.iter().find(|x| x.0 == c).map(|x| x.1).unwrap_or(0),
                "distance_m": up.iter().find(|x| x.0 == c).map(|x| x.2).unwrap_or(0.)})).collect::<Vec<_>>()});
    }
    let dt = q.dt;
    let steps = end_s / dt;
    if !steps.is_finite() || (steps - steps.round()).abs() > 1e-9 || end_s <= 0. {
        return Err(bad("QIM horizon must align with the fixed step"));
    }
    let mut wall = 0.;
    let mut digests = Vec::new();
    let mut checkpoints = digest_at.to_vec();
    checkpoints.sort_by(|a, b| a.total_cmp(b));
    if let Some(o)=observer.as_deref_mut() {
        if checkpoints.len()>288 || checkpoints.iter().any(|&t|!t.is_finite()||t<0.||t>end_s||ticks_to(0.,t,dt).is_err()) {
            return Err(bad("invalid stream digest anchors"));
        }
        o.header(&q,&cfg)?;
        if cfg.routing.is_some() { q.enable_route_probes()?; }
    }
    let mut mid_checkpoints: Vec<f64> = checkpoints.iter().copied().filter(|&c| c > 0. && c < end_s).collect();
    mid_checkpoints.sort_by(f64::total_cmp);
    mid_checkpoints.dedup_by(|a, b| a.to_bits() == b.to_bits());
    for c in mid_checkpoints {
        if let Some(o)=observer.as_deref_mut(){o.advance_to(&mut q,c,&mut wall)?;}
        else {q.advance(c, &mut wall)?;}
        q.check()?;
        let bytes = q.encode();
        if let Some((_,path))=intermediate.filter(|&(t,_)|t==c) {
            use std::io::Write;
            let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|bad(e.to_string()))?;
            file.write_all(&bytes).and_then(|_|file.sync_all()).map_err(|e|bad(e.to_string()))?;
        }
        let sha = sha256_hex(&bytes);
        digests.push(observe_state_digest(&q, &bytes, sha));
    }
    if let Some(o)=observer.as_deref_mut(){o.advance_to(&mut q,end_s,&mut wall)?;}
    else {q.advance(end_s, &mut wall)?;}
    let check_started = Instant::now();
    q.check()?;
    verify_transit_row_isolation(&q, orig_cells_trow)?;
    let bytes = q.encode();
    let encode_check_s = check_started.elapsed().as_secs_f64();
    let final_sha=sha256_hex(&bytes);
    digests.push(observe_state_digest(&q, &bytes, final_sha.clone()));
    let mut report = q.report();
    if let Some(o)=observer.as_deref_mut(){o.finish(&mut report,&bytes,&final_sha)?;}
    drop(bytes);
    if q.route.is_some() {
        report["route_choice"] = q.route_report();
    }
    if let Some(probes) = q.route_probes_report() {
        report["route_probes"] = probes;
    }
    if let Ok(p) = std::env::var("METROFLOW_QIM_TRIP_TABLE") {
        let watch: Vec<usize> = match std::env::var("METROFLOW_QIM_TRIP_CELLS") {
            Ok(s) => s
                .split(',')
                .filter(|x| !x.trim().is_empty())
                .map(|x| x.trim().parse::<usize>().map_err(|_| bad("METROFLOW_QIM_TRIP_CELLS: cell indices")))
                .collect::<CoreResult<Vec<_>>>()?,
            Err(_) => Vec::new(),
        };
        if watch.len() > 64 {
            return Err(bad("METROFLOW_QIM_TRIP_CELLS: at most 64 cells"));
        }
        std::fs::write(&p, q.trip_table_csv(&watch)).map_err(|e| bad(e.to_string()))?;
    }
    if let Ok(p) = std::env::var("METROFLOW_QIM_OD_OUT") {
        std::fs::write(&p, q.od_csv()).map_err(|e| bad(e.to_string()))?;
    }
    if let Ok(p) = std::env::var("METROFLOW_QIM_LINK_TRAJ") {
        let traj = q.link_traj_json();
        std::fs::write(&p, serde_json::to_vec(&traj).map_err(|e| bad(e.to_string()))?)
            .map_err(|e| bad(e.to_string()))?;
    }
    if q.mm_active() {
        let realized = q.mm_realized();
        report["multimodal_realized"] = serde_json::json!({"outward_by_mode": realized["outward_by_mode"],
            "route_cost_verification": realized["route_cost_verification"]});
        if let Some(mm) = q.mm.as_ref() {
            report["multimodal_access_city"] = serde_json::json!(mm.access_rows.iter().map(|r| serde_json::json!({"t": r["t"], "resident_weighted_mean": r["resident_weighted_mean"]})).collect::<Vec<_>>());
        }
        if let Ok(p) = std::env::var("METROFLOW_QIM_MM_TRIPS") {
            std::fs::write(&p, q.mm_trips_csv()).map_err(|e| bad(e.to_string()))?;
        }
        if let Some(p) = std::env::var_os("METROFLOW_QIM_TRIP_CAUSES") {
            let path = std::path::PathBuf::from(p);
            if !path.is_absolute() || path.exists() || !path.parent().is_some_and(|d| d.is_dir()) {
                return Err(bad("METROFLOW_QIM_TRIP_CAUSES requires a fresh absolute path under an existing directory"));
            }
            let doc = q.mm_trip_causes_json(&binding)?;
            let mut f = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&path)
                .map_err(|e| bad(e.to_string()))?;
            use std::io::Write as _;
            f.write_all(serde_json::to_vec(&doc).map_err(|e| bad(e.to_string()))?.as_slice())
                .map_err(|e| bad(e.to_string()))?;
        }
        if let Ok(p) = std::env::var("METROFLOW_QIM_ACCESS_OUT") {
            let mut binding = binding.clone();
            binding["end_s"] = serde_json::json!(q.road_state.t);
            let observe_choice = std::env::var("METROFLOW_QIM_CHOICE_OBSERVE").as_deref() == Ok("1");
            let observe_dest = match std::env::var("METROFLOW_QIM_DEST_OBSERVE") {
                Err(std::env::VarError::NotPresent) => false,
                Ok(v) if v=="0" => false,
                Ok(v) if v=="1" => true,
                _ => return Err(bad("METROFLOW_QIM_DEST_OBSERVE must be 0 or 1")),
            };
            let full = q.mm_full_access(include_car_clusters, observe_choice, observe_dest);
            if observe_dest {
                if full["choice_by_purpose_od"].is_null() {
                    return Err(bad("destination observer cannot encode registered purposes"));
                }
                report["qim_choice_by_purpose_od"]=full["choice_by_purpose_od"].clone();
            }
            if observe_choice {
                report["qim_choice_by_purpose_hour"] = full["choice_by_purpose_hour"].clone();
            }
            let out = serde_json::json!({"binding": binding, "full": full, "snapshots": q.mm.as_ref().map(|m| m.access_rows.clone()), "realized": realized,
                "budgets_s": [1800., 2700.], "tau_s": 1200., "measures": "per mode [cumulative jobs within 1800 s, within 2700 s, sum of jobs x exp(-cost/1200 s)]"});
            std::fs::write(&p, serde_json::to_vec(&out).map_err(|e| bad(e.to_string()))?).map_err(|e| bad(e.to_string()))?;
        }
    }
    report["original_identity"] = serde_json::json!(engine.identity);
    report["calendar_legs"] = serde_json::json!(calendar_legs);
    if let Some(r) = &engine.realization {
        report["calendar_realization"] = serde_json::json!({"name": crate::v1_calendar::REALIZATION, "dense_legs": r.dense_legs, "kept_legs": calendar_legs,
            "categories": ["car vehicles", "internal persons", "persons not carried by a car"], "fluid": r.fluid, "integer": r.integer});
    }
    report["calendar_totals_fluid"] = serde_json::json!([calendar_totals.0, calendar_totals.1, calendar_totals.2]);
    report["unique_paths"] = serde_json::json!(engine.unique_paths);
    report["timing_s"] = serde_json::json!({"original_registry_build": original_build_s, "qim_integerize": init_s,
        "simulation": wall, "final_check_encode": encode_check_s});
    report["state_digests"] = serde_json::Value::Array(digests);
    report["hourly"] = q.hourly();
    if !q.watch.is_empty() {
        report["watch"] = watch_meta;
        report["watch_series"] = serde_json::json!(q.watch_rows);
    }
    if std::env::var("METROFLOW_QIM_CELL_FLAGS").is_ok() {
        report["cell_is_route_origin"] = serde_json::json!(q.road.qim_origin_cells());
        report["cell_entered_end"] = serde_json::json!(q.road_state.cells.iter().map(|c| c.counters[0]).collect::<Vec<_>>());
    }
    // Per-minute series: [t, atoms_on_road, pending, transfers, sinks, admissions, max node iterations].
    report["series_per_minute"] = serde_json::Value::Array(
        q.series
            .iter()
            .filter(|r| ((r[0] / 60.).round() * 60. - r[0]).abs() < 1e-6)
            .map(|r| serde_json::json!([r[0], r[1], r[2], r[3], r[4], r[5], r[6]]))
            .collect(),
    );
    report["max_atoms_on_road"] = serde_json::json!(q.series.iter().map(|r| r[1] as u64).max().unwrap_or(0));
    report["max_node_iterations_per_step"] = serde_json::json!(q.series.iter().map(|r| r[6] as u64).max().unwrap_or(0));
    report["steps"] = serde_json::json!(q.series.len());
    report["step_s"] = serde_json::json!(dt);
    if let Some((orig_n, ref parents)) = trow_info {
        report["transit_row_orig_cells"] = serde_json::json!(orig_n);
        report["transit_row_parent_links"] = serde_json::json!(parents);
    }
    if let Some(a) = q.queue_audit.as_ref() { a.finish(&report, &binding)?; }
    if let Some(audit) = q.physics.as_mut() { audit.finish(&binding, &report)?; }
    if let Some(tr) = q.move_trace.as_mut() { tr.finish(&binding, &report)?; }
    if let Some(obs) = q.q16_cycle_obs.as_ref() {
        let end_sha = report["state_digests"]
            .as_array()
            .and_then(|arr| arr.last())
            .and_then(|v| v["sha256"].as_str())
            .unwrap_or("");
        obs.finish(&binding, end_sha)?;
    }
    let drain_report = match drain_end_s {
        Some(target_s) => Some(run_frozen_demand_drain(&mut q, end_s, target_s)?),
        None => None,
    };
    Ok((report, drain_report))
}


fn validate_split_digests(digest_at: &[f64], end_s: f64, dt: f64) -> CoreResult<Vec<f64>> {
    let mut out = Vec::with_capacity(digest_at.len());
    for &t in digest_at {
        if !t.is_finite() || t <= 0.0 || t > end_s + 1e-9 || ticks_to(0., t.min(end_s), dt).is_err() {
            return Err(bad(format!("invalid or unaligned digest time: {t}")));
        }
        out.push(if (t - end_s).abs() <= 1e-9 { end_s } else { t });
    }
    out.sort_by(f64::total_cmp);
    for w in out.windows(2) {
        if (w[1] - w[0]).abs() <= 1e-9 {
            return Err(bad(format!("duplicate digest time: {}", w[1])));
        }
    }
    Ok(out)
}

/// Save the canonical dynamic state at `at_s` to `path` (fresh-process restart input),
/// optionally capturing requested digest anchors in `(0, at_s]` without double-counting `at_s`.
pub fn qim_save_state_with_digests(
    mut manifest: serde_json::Value,
    at_s: f64,
    law: &str,
    path: &str,
    digest_at: &[f64],
) -> CoreResult<serde_json::Value> {
    let mut cfg = QimRunConfig::parse(law)?;
    let mut mm_input = cfg.load_mm(&manifest)?;
    let trow_info = if let Some(inp) = mm_input.as_mut() {
        apply_transit_row(&mut manifest, inp, cfg.transit_row)?
    } else {
        None
    };
    let orig_cells_trow = trow_info.as_ref().map(|(n0, _)| *n0);
    let mm_manifest = mm_input.as_ref().map(|_| manifest.clone());
    let mut routing = QimRouting::from_manifest(&manifest)?;
    let mut router = if cfg.routing.is_some() || mm_input.is_some() { Some(QimRouter::from_manifest(&manifest)?) } else { None };
    if let Some(r) = router.as_mut() {
        r.bus_only_from = orig_cells_trow;
    }
    let (engine, _, _) = build_native_input_realized(manifest, 1)?;
    let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing))?;
    verify_transit_row_isolation(&q, orig_cells_trow)?;
    if let (Some(inp), Some(man)) = (mm_input.as_ref(), mm_manifest.as_ref()) {
        q.mm_attach(inp, man)?;
    }
    drop(mm_manifest);
    if let Some(router) = router {
        q.attach_routing(router, cfg.routing.clone(), Vec::new())?;
    }
    if std::env::var_os("METROFLOW_QIM_EVENT_FAST").as_deref() == Some(std::ffi::OsStr::new("1")) {
        q.enable_event_fast();
    }
    q.attach_q16_causal()?;
    let mut wall = 0.;
    let mut pre_digests = Vec::new();
    let max_t = digest_at.iter().copied().fold(at_s, f64::max);
    let valid_times = validate_split_digests(digest_at, max_t, q.dt)?;
    for &t in &valid_times {
        if t < at_s - 1e-9 {
            q.advance(t, &mut wall)?;
            q.check()?;
            let tb = q.encode();
            let tsha = sha256_hex(&tb);
            pre_digests.push(observe_state_digest(&q, &tb, tsha));
        }
    }
    q.advance(at_s, &mut wall)?;
    q.check()?;
    verify_transit_row_isolation(&q, orig_cells_trow)?;
    let bytes = q.encode();
    let ckpt_sha = sha256_hex(&bytes);
    pre_digests.push(observe_state_digest(&q, &bytes, ckpt_sha.clone()));
    if let Some(obs) = q.q16_cycle_obs.as_ref() {
        let save_binding = serde_json::json!({
            "mode": "save",
            "at_s": q.road_state.t,
            "run_spec": cfg.canonical(),
            "model_identity": cfg.identity(),
        });
        obs.finish(&save_binding, &ckpt_sha)?;
    }
    std::fs::write(path, &bytes).map_err(|e| bad(e.to_string()))?;
    let mut out = serde_json::json!({"time_s": q.road_state.t, "state_bytes": bytes.len(), "sha256": ckpt_sha, "simulation_s": wall,
        "run_spec": cfg.canonical(), "model_identity": cfg.identity(), "state_census": q.state_census(),
        "state_digests": pre_digests, "event_fast_active": q.event_fast.enabled});
    let rep = q.report();
    if q.cfg.clock_events {
        out["clock_event_audit"] = rep["clock_event_audit"].clone();
        out["preview_workspace"] = rep["preview_workspace"].clone();
    }
    if let Some(ew) = rep.get("event_work") {
        out["event_work"] = ew.clone();
    }
    Ok(out)
}

/// Save the canonical dynamic state at `at_s` to `path` (fresh-process restart input).
pub fn qim_save_state(manifest: serde_json::Value, at_s: f64, law: &str, path: &str) -> CoreResult<serde_json::Value> {
    qim_save_state_with_digests(manifest, at_s, law, path, &[])
}

/// Fresh-process resume with disjoint observation merge `T = (T∩(0,c]) ⊔ (T∩(c,end_s])`
/// and optional frozen-demand drain `end_s -> drain_end_s`.
pub fn qim_resume_state_with_digests_and_drain(
    mut manifest: serde_json::Value,
    path: &str,
    end_s: f64,
    law: &str,
    digest_at: &[f64],
    prior_digests: Option<&[serde_json::Value]>,
    drain_end_s: Option<f64>,
) -> CoreResult<(serde_json::Value, Option<serde_json::Value>)> {
    if let Some(d_end) = drain_end_s {
        if !d_end.is_finite() || d_end <= end_s {
            return Err(bad("drain_end_s must be finite and strictly greater than end_s"));
        }
    }
    let mut cfg = QimRunConfig::parse(law)?;
    let mut mm_input = cfg.load_mm(&manifest)?;
    let trow_info = if let Some(inp) = mm_input.as_mut() {
        apply_transit_row(&mut manifest, inp, cfg.transit_row)?
    } else {
        None
    };
    let orig_cells_trow = trow_info.as_ref().map(|(n0, _)| *n0);
    let mm_manifest = mm_input.as_ref().map(|_| manifest.clone());
    let mut routing = QimRouting::from_manifest(&manifest)?;
    let mut router = if cfg.routing.is_some() || mm_input.is_some() { Some(QimRouter::from_manifest(&manifest)?) } else { None };
    if let Some(r) = router.as_mut() {
        r.bus_only_from = orig_cells_trow;
    }
    let (engine, _, _) = build_native_input_realized(manifest, 1)?;
    let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing))?;
    verify_transit_row_isolation(&q, orig_cells_trow)?;
    if let (Some(inp), Some(man)) = (mm_input.as_ref(), mm_manifest.as_ref()) {
        q.mm_attach(inp, man)?;
    }
    drop(mm_manifest);
    if let Some(router) = router {
        q.attach_routing(router, cfg.routing.clone(), Vec::new())?;
    }
    let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
    q.decode(&bytes)?;
    let reencoded = q.encode();
    if reencoded != bytes {
        return Err(bad("QIM decode/encode round trip differs"));
    }
    if std::env::var_os("METROFLOW_QIM_EVENT_FAST").as_deref() == Some(std::ffi::OsStr::new("1")) {
        q.enable_event_fast();
    }
    q.attach_q16_causal()?;
    let start = q.road_state.t;
    let valid_times = validate_split_digests(digest_at, end_s, q.dt)?;
    let mut merged_digests: Vec<serde_json::Value> = Vec::new();
    if !valid_times.is_empty() {
        let priors = prior_digests.ok_or_else(|| bad("RESTART-TIME resume with --digest-times requires prior receipt digests"))?;
        for &t in &valid_times {
            if t <= start + 1e-9 {
                let found = priors.iter().find(|d| {
                    d["time_s"].as_f64().is_some_and(|x| (x - t).abs() <= 1e-6)
                        && d["sha256"].as_str().is_some_and(|s| s.len() == 64)
                });
                let entry = found.ok_or_else(|| bad(format!("RESTART-TIME prior receipt missing requested digest at {t} s")))?;
                merged_digests.push(entry.clone());
            }
        }
    }
    let mut wall = 0.;
    for &t in &valid_times {
        if t > start + 1e-9 && t < end_s - 1e-9 {
            q.advance(t, &mut wall)?;
            q.check()?;
            let tb = q.encode();
            let tsha = sha256_hex(&tb);
            merged_digests.push(observe_state_digest(&q, &tb, tsha));
        }
    }
    q.advance(end_s, &mut wall)?;
    q.check()?;
    verify_transit_row_isolation(&q, orig_cells_trow)?;
    let out = q.encode();
    let end_sha = sha256_hex(&out);
    let resumed_sha = sha256_hex(&bytes);
    let mut report = q.report();
    if q.route.is_some() {
        report["route_choice"] = q.route_report();
    }
    report["resumed_from_s"] = serde_json::json!(start);
    report["resumed_state_sha256"] = serde_json::json!(resumed_sha);
    if let Some((orig_n, ref parents)) = trow_info {
        report["transit_row_orig_cells"] = serde_json::json!(orig_n);
        report["transit_row_parent_links"] = serde_json::json!(parents);
    }
    merged_digests.push(observe_state_digest(&q, &out, end_sha.clone()));
    report["state_digests"] = serde_json::Value::Array(merged_digests);
    report["timing_s"] = serde_json::json!({"simulation": wall});
    if let Some(obs) = q.q16_cycle_obs.as_ref() {
        let res_binding = serde_json::json!({
            "mode": "resume",
            "resumed_from_s": start,
            "resumed_state_sha256": resumed_sha,
            "end_s": q.road_state.t,
            "run_spec": cfg.canonical(),
            "model_identity": cfg.identity(),
        });
        obs.finish(&res_binding, &end_sha)?;
    }
    let drain_report = match drain_end_s {
        Some(target_s) => {
            // Detach causal observer / hold rules before frozen-demand drain so drain does not alter observer state.
            q.q16_cycle_obs = None;
            q.step_scratch.q16_step_capture = None;
            q.preview_scratch.q16_step_capture = None;
            Some(run_frozen_demand_drain(&mut q, end_s, target_s)?)
        }
        None => None,
    };
    Ok((report, drain_report))
}

/// Fresh-process resume with disjoint observation merge `T = (T∩(0,c]) ⊔ (T∩(c,end_s])`.
pub fn qim_resume_state_with_digests(
    manifest: serde_json::Value,
    path: &str,
    end_s: f64,
    law: &str,
    digest_at: &[f64],
    prior_digests: Option<&[serde_json::Value]>,
) -> CoreResult<serde_json::Value> {
    let (rep, _) = qim_resume_state_with_digests_and_drain(manifest, path, end_s, law, digest_at, prior_digests, None)?;
    Ok(rep)
}

/// Fresh-process resume: rebuild registries from the manifest, decode the saved state,
/// verify its digest round trip, then advance to `end_s`.
pub fn qim_resume_state(manifest: serde_json::Value, path: &str, end_s: f64, law: &str) -> CoreResult<serde_json::Value> {
    qim_resume_state_with_digests(manifest, path, end_s, law, &[], None)
}

#[cfg(test)]
mod tests {
    include!("v1_qim_a10_fixture.rs");
    include!("v1_qim_adaptive_route_tests.rs");
    #[test]
    fn physics_observer_keeps_state_and_rejects_existing_output() {
        let road = event_clock_road();
        for events in [false, true] {
            let mut reference = event_clock_freight_fixture(&road, 1., events);
            let mut q = event_clock_freight_fixture(&road, 1., events);
            let path = std::env::temp_dir().join(format!("qim_audit_{}_{}.json", std::process::id(), events));
            q.physics = Some(Box::new(physics::Observer::new(&road, &q.road_state, path.clone()).unwrap()));
            reference.advance(12., &mut 0.).unwrap();
            q.advance(12., &mut 0.).unwrap();
            assert_eq!(reference.encode(), q.encode());
            let report = serde_json::json!({"state_digests":[], "steps":2, "step_s":1.});
            let a = q.physics.as_mut().unwrap();
            a.finish(&serde_json::Value::Null, &report).unwrap();
            assert!(a.finish(&serde_json::Value::Null, &report).is_err());
            let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(v["fifo_checks"], 1);
            assert_eq!(v["fifo_violations"], 0);
            assert_eq!(v["conservation_violations"], 0);
            assert_eq!(v["intervals"][0]["production_veh_m_s"], 50.);
            assert_eq!(v["intervals"][0]["stock_end_veh"], 1);
            if events { assert_eq!(v["intervals"][0]["accumulation_veh"], 1.); }
        }
    }

    #[test]
    fn qim_checkpoint_clocks_must_be_finite_forward_and_on_grid() {
        assert_eq!(super::ticks_to(10.0,10.0,5.0).unwrap(),0);
        assert_eq!(super::ticks_to(10.0,15.0,5.0).unwrap(),1);
        for t in [1.0,5.0,11.0,-1.0,f64::NAN,f64::INFINITY] {
            assert!(super::ticks_to(10.0,t,5.0).is_err());
        }
    }
    use super::*;

    fn scientific_report(q: &QimEngine<'_>) -> serde_json::Value {
        let mut report = q.report();
        report.as_object_mut().unwrap().remove("preview_workspace");
        report
    }

    #[test]
    fn qim_causal_source_spec_is_explicit_and_rejects_incompatible_laws() {
        let base = "kinematic-wave;admit=offer;wait_clock=offer";
        let old = QimRunConfig::parse(base).unwrap();
        assert!(!old.source_causal);
        assert_eq!(old.canonical(), "kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;admit=offer;wait_clock=offer");
        assert!(!old.identity().contains("source-causal"));
        let causal = QimRunConfig::parse(&format!("{base};source=causal")).unwrap();
        assert!(causal.source_causal && causal.source_event && !causal.source_weighted);
        assert_eq!(causal.canonical(), old.canonical().replace("source=event", "source=causal"));
        assert!(causal.identity().contains("+source-causal-v1"));
        assert_eq!(QimRunConfig::parse(&causal.canonical()).unwrap().canonical(), causal.canonical());
        assert!(QimRunConfig::parse("point-queue;source=causal").is_ok());
        for spec in [
            "spatial-queue;source=causal", "v03-bulk;source=causal",
            "kinematic-wave;source=causal;admission=v2",
            "kinematic-wave;source=causal;holes=step",
            "kinematic-wave;source=causal;source=weighted",
            "kinematic-wave;source=weighted;source=causal",
            "kinematic-wave;source=causal;source=event",
        ] {
            assert!(QimRunConfig::parse(spec).is_err(), "{spec}");
        }
    }

    #[test]
    fn qim_causal_lateness_counts_only_actual_clamping() {
        let mut row = EventLag::default();
        // Scheduled inside the coming slab, or exactly at its start: no lateness.
        row.observe(10., 10.75).unwrap();
        row.observe(10., 10.).unwrap();
        assert_eq!(row.count, 0);
        // A previous road pass has already hidden these physical event times.
        row.observe(11., 10.25).unwrap();
        row.observe(11., 10.5).unwrap();
        assert_eq!(row.count, 2);
        assert_eq!(row.sum_s, 1.25);
        assert_eq!(row.max_s, 0.75);
        assert!(row.valid());
        for (now, scheduled) in [(f64::NAN, 1.), (1., f64::INFINITY), (1., -1.)] {
            assert!(row.observe(now, scheduled).is_err());
        }
        assert!(!EventLag { count: 0, sum_s: 1., max_s: 1. }.valid());
        assert!(!EventLag { count: 1, sum_s: f64::NAN, max_s: 1. }.valid());
    }

    #[test]
    fn qim_causal_checkpoint_audit_roundtrip_and_mode_separation() {
        let manifest = valley_manifest().expect("Valley manifest is required for causal codec regression");
        let (engine, _, _) = build_native_input(manifest.clone(), 1).unwrap();
        let old_cfg = QimRunConfig::parse("kinematic-wave;admit=offer;wait_clock=offer").unwrap();
        let cfg = QimRunConfig::parse("kinematic-wave;source=causal;admit=offer;wait_clock=offer").unwrap();
        let make = |c: &QimRunConfig| {
            let mut routing = QimRouting::from_manifest(&manifest).unwrap();
            QimEngine::new(&engine, c, Some(&mut routing)).unwrap()
        };
        let mut q = make(&cfg);
        let mut old = make(&old_cfg);
        let zero = q.encode();
        // The new law changes only bit6 and appends its own audit at initialization.
        let mut old_prefix = zero[..zero.len() - 14 * 24].to_vec();
        let modes = u64::from_le_bytes(old_prefix[24..32].try_into().unwrap());
        old_prefix[24..32].copy_from_slice(&(modes & !(1 << 6)).to_le_bytes());
        assert_eq!(old.encode(), old_prefix, "legacy wire acquired a new field");
        assert!(old.report().get("causal_event_audit").is_none());
        q.causal_event_lag[Ev::Arrive as usize].observe(11., 10.25).unwrap();
        q.causal_event_lag[Ev::Arrive as usize].observe(11., 10.5).unwrap();
        let bytes = q.encode();
        let mut restored = make(&cfg);
        restored.decode(&bytes).unwrap();
        assert_eq!(restored.encode(), bytes, "late-event state was lost during resume");
        assert_eq!(scientific_report(&restored), scientific_report(&q));
        let report = restored.report();
        let row = &report["causal_event_audit"]["events"][Ev::Arrive as usize];
        assert_eq!(row["count"].as_u64(), Some(2));
        assert_eq!(row["lag_sum_s"].as_f64(), Some(1.25));
        assert_eq!(row["lag_max_s"].as_f64(), Some(0.75));
        assert!(report["causal_event_audit"]["bus_road_exit_lag"].is_null());
        assert!(old.decode(&bytes).is_err(), "new law was accepted as the old law");
        assert!(restored.decode(&old.encode()).is_err(), "old law was accepted as the new law");
        let mut invalid = bytes.clone();
        let sum_at = invalid.len() - 14 * 24 + 24 + 8;
        invalid[sum_at..sum_at + 8].copy_from_slice(&f64::NAN.to_bits().to_le_bytes());
        assert!(make(&cfg).decode(&invalid).is_err(), "invalid audit clock was accepted");
        assert!(make(&cfg).decode(&bytes[..bytes.len()-8]).is_err(), "truncated audit was accepted");
    }


    #[test]
    fn q09_cfl_spillback_and_transit_row_spec_and_canonical() {
        let base = "kinematic-wave;source=causal;admit=offer;wait_clock=offer;clock=anchors";
        let b = QimRunConfig::parse(base).unwrap();
        assert!(!b.cfl_dyadic);
        assert_eq!(b.transit_row, TransitRowMode::Off);
        assert!(!b.canonical().contains("cfl="));
        assert!(!b.canonical().contains("transit_row="));

        let cfl = QimRunConfig::parse(&format!("{base};cfl=dyadic")).unwrap();
        assert!(cfl.cfl_dyadic);
        assert!(cfl.canonical().contains(";cfl=dyadic"));
        assert!(cfl.identity().contains("+cfl-dyadic-v1"));
        assert_eq!(QimRunConfig::parse(&cfl.canonical()).unwrap().canonical(), cfl.canonical());
        assert!(QimRunConfig::parse(&format!("{base};cfl=bad")).is_err());

        let sp = QimRunConfig::parse(&format!("{base};routing=dynamic;adaptive=finite;enroute=on;route_spillback=causal")).unwrap();
        assert!(sp.routing.as_ref().unwrap().spillback);
        assert!(sp.canonical().contains(";route_spillback=causal"));
        assert!(sp.identity().contains("+spillback-causal-v1"));
        assert!(QimRunConfig::parse(&format!("{base};routing=dynamic;enroute=off;route_spillback=causal")).is_err());

        assert!(QimRunConfig::parse(&format!("{base};transit_row=dedicated")).is_err());
        let tr = QimRunConfig::parse(&format!("{base};transfers=live;mm=unused;transit_row=dedicated")).unwrap();
        assert_eq!(tr.transit_row, TransitRowMode::Dedicated);
        assert!(tr.canonical().contains(";transit_row=dedicated"));
        assert!(tr.identity().contains("+transit-row-dedicated-v1"));
        let trc = QimRunConfig::parse(&format!("{base};transfers=live;mm=unused;transit_row=dedicated_closed")).unwrap();
        assert_eq!(trc.transit_row, TransitRowMode::DedicatedClosed);
    }

    #[test]
    fn qim_event_clock_spec_requires_the_supported_causal_domain() {
        let base = "kinematic-wave;source=causal;admit=offer;wait_clock=offer";
        let old = QimRunConfig::parse(base).unwrap();
        let explicit_slab = QimRunConfig::parse(&format!("{base};clock=slab")).unwrap();
        assert_eq!(old.canonical(), explicit_slab.canonical());
        assert_eq!(old.identity(), explicit_slab.identity());
        let event = QimRunConfig::parse(&format!("{base};clock=events")).unwrap();
        assert!(event.clock_events);
        assert_eq!(event.canonical(), format!("{};clock=events", old.canonical()));
        assert!(event.identity().contains("+clock-events-v1"));
        let live = QimRunConfig::parse(&format!("{base};mm=unused;clock=events;transfers=live")).unwrap();
        assert!(live.canonical().ends_with(";transfers=live;clock=events;mm=unverified"));
        for spec in [
            "point-queue;clock=events",
            "point-queue;source=causal;clock=events",
            "point-queue;source=causal;admit=offer;clock=events;routing=dynamic",
            "point-queue;source=causal;admit=offer;clock=events;mm=unused",
            "point-queue;source=causal;admit=offer;clock=events;clock=slab",
        ] {
            assert!(QimRunConfig::parse(spec).is_err(), "{spec}");
        }
    }

    fn event_clock_road() -> V1Road {
        let class = vec![10., 2., 2., 4., 2., 1., 5., 1., 0.2, 0.3, 10., 0., 5.];
        V1Road::new_shared_routes(
            "qim-clock-two-leg-fixture".into(), 0.25,
            vec![vec![100.,10.,1.,1.,100.,1.]; 2], vec![None; 2],
            vec![vec![0], vec![1]], vec![(0,1), (1,1)],
            vec![class.clone(), class], vec![vec![0], vec![1]], vec![],
            10_000_000, Some(10_000_000), true,
        ).unwrap()
    }

    /// One truck at the end of leg0; zero unloading must release leg1 at its sink time.
    fn event_clock_freight_fixture<'a>(road: &'a V1Road, dt: f64, events: bool) -> QimEngine<'a> {
        let spec = format!("point-queue;source=causal;admit=offer;wait_clock=offer{}",
            if events { ";clock=events" } else { "" });
        let cfg = QimRunConfig::parse(&spec).unwrap();
        let mut road_cfg = QimConfig::new(QimLaw::PointQueue);
        road_cfg.source_causal = true;
        road_cfg.clock_events = events;
        road_cfg.admit_offer = true;
        road_cfg.wait_from_offer = true;
        let mut rs = road.qim_blank_config(10., &road_cfg).unwrap();
        rs.cells[0].queue.push_back(QimAtom {
            id: 0, tag: 0, offset: 0, mass: 1., birth: 0., target: 10.25, enter: 0.,
        });
        rs.cells[0].counters[0] = 1.;
        rs.ledger[1][0] = 1.;
        rs.totals[0] = 1.;
        let legs = (0..2).map(|tag| TourLeg { tag, law: Arc::new(vec![(0.,1.)]), u: 0.5, parts: vec![] }).collect();
        QimEngine {
            road, dt, legs: vec![], amounts: vec![], children: vec![], leg_tag: vec![],
            bus_runs: vec![], groups_by_run: vec![], group_egress: vec![], cfg,
            consignments: vec![], tours: vec![Tour { depart: 0., legs }], freight_plan: serde_json::Value::Null,
            road_state: rs,
            preview_workspace: PreviewWorkspace::new(snapshot::PreviewStorage::Reuse),
            step_scratch: QimStepScratch::default(),
            preview_scratch: QimStepScratch::default(),
            ablate_c08: ablate_c08(),
            vtrips: vec![VTrip { tag: 0, leg: 0, mode: 1, vehicle: 0, occupants: 0,
                release: 0., offered: 0., exit: NAN, complete: NAN, egress: 0., cargo: 0., run: 0 }],
            itrips: vec![], bus_groups: vec![], leg_completed: vec![], leg_completion_times: vec![], leg_vehicles: vec![],
            heap: BinaryHeap::new(), seq: 0, persons_requested: [0;4], persons_released: [0;4],
            persons_completed: [0;4], persons_unsupported: [0;4],
            vehicles_offered: [0,1,0], vehicles_completed: [0;3],
            cargo_requested: 0., cargo_delivered: 0., consignment_kg: vec![], consignment_done: vec![],
            trucks_dispatched: 1, trucks_completed: 0, watch: vec![], watch_rows: vec![], series: vec![],
            integerization: serde_json::Value::Null, router: None, route: None, mm_seed: None, mm: None, sparse: None,
            event_fast: event_fast::Work::default(),
            offer_audit: [[0.;5];3], causal_event_lag: [EventLag::default();14], clock_event_audit: [0;4],
            physics: None,
            queue_audit: None,
            move_trace: None,
            q16_cycle_obs: None,
            q16_hold_rules: None,
            drain_active: false,
            drain_suppressed_releases: 0,
        }
    }

    #[test]
    fn move_trace_preserves_wire_state_and_skips_discarded_previews() {
        let road = event_clock_road();
        let mut plain = event_clock_freight_fixture(&road, 1.0, true);
        plain.advance(12., &mut 0.).unwrap();
        let expected_bytes = plain.encode();

        let out = std::env::temp_dir().join(format!("qim_move_trace_test_{}.json", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let mut traced = event_clock_freight_fixture(&road, 1.0, true);
        traced.move_trace = Some(Box::new(move_trace::Observer::open(out.clone(), Some("moves:0:8")).unwrap()));
        traced.step_scratch.rej_capture = Some(Vec::new());
        traced.preview_scratch.rej_capture = Some(Vec::new());
        traced.advance(12., &mut 0.).unwrap();
        assert_eq!(traced.encode(), expected_bytes, "move_trace altered wire state");
        assert!(traced.clock_event_audit[2] >= 1, "expected at least one discarded preview replay");
        let rep = traced.report();
        traced.move_trace.as_mut().unwrap().finish(&serde_json::json!({}), &rep).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        // Leg 0 exits cell 0 at t=10.25 (1 committed move); leg 1 stays on cell 1 at t=12.0.
        // Discarded preview replay must not double-count leg 0's exit.
        assert!(traced.vtrips[1].exit.is_nan());
        assert_eq!(doc["total_moves"].as_u64(), Some(1));
        assert_eq!(doc["window_moves"].as_array().unwrap().len(), 1);
        // Existing file path must fail closed
        assert!(move_trace::Observer::open(out.clone(), None).is_err());
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn qim_event_clock_zero_unload_uses_the_actual_road_output_time() {
        let road = event_clock_road();
        for dt in [1., 0.5, 0.25] {
            let mut q = event_clock_freight_fixture(&road, dt, true);
            q.check().unwrap();
            q.advance(12., &mut 0.).unwrap();
            q.check().unwrap();
            assert_eq!(q.vtrips.len(), 2);
            assert_eq!(q.vtrips[0].exit, 10.25);
            assert_eq!(q.vtrips[1].offered, 10.25, "reporting dt={dt} postponed feedback");
            assert_eq!(q.road_state.cells[1].queue.front().unwrap().enter, 10.25);
            assert_eq!(q.causal_event_lag[Ev::Arrive as usize].count, 0);
            assert_eq!(q.series.len(), (2. / dt) as usize, "internal events leaked into outer step count");
            assert!(q.clock_event_audit[0] > 0);
            assert_eq!(q.clock_event_audit[3], 2 * q.clock_event_audit[0]);
        }
        for (dt, offered) in [(1., 11.), (0.5, 10.5)] {
            let mut old = event_clock_freight_fixture(&road, dt, false);
            old.advance(12., &mut 0.).unwrap();
            old.check().unwrap();
            assert_eq!(old.vtrips[1].offered, offered, "historical slab law changed");
        }
    }

    #[test]
    fn qim_preview_storage_rejected_and_accepted_paths_keep_wire_and_observers() {
        let road = event_clock_road();
        let mut reference = event_anchor_fixture(&road, 1.);
        reference.preview_workspace = PreviewWorkspace::new(snapshot::PreviewStorage::Clone);
        reference.advance(11., &mut 0.).unwrap();
        reference.check().unwrap();
        let checkpoint = reference.encode();
        let prefix_report = scientific_report(&reference);
        let diag = reference.preview_workspace.report();
        assert!(diag["accepted"].as_u64().unwrap() > 0);
        assert!(diag["rejected"].as_u64().unwrap() > 0);
        reference.advance(12., &mut 0.).unwrap();
        reference.check().unwrap();
        let final_wire = reference.encode();
        let final_report = scientific_report(&reference);
        for mode in [snapshot::PreviewStorage::Reuse, snapshot::PreviewStorage::Parallel] {
            let mut q = event_anchor_fixture(&road, 1.);
            q.preview_workspace = PreviewWorkspace::new(mode);
            q.advance(11., &mut 0.).unwrap();
            q.check().unwrap();
            assert_eq!(q.encode(), checkpoint, "{mode:?} prefix wire");
            assert_eq!(scientific_report(&q), prefix_report, "{mode:?} prefix observers");
            let diag = q.preview_workspace.report();
            assert_eq!(diag["snapshots"], serde_json::json!(q.clock_event_audit[1]));
            assert!(diag["refreshes"].as_u64().unwrap() > 0);
            assert!(diag["retained_backing_bytes"].as_u64().unwrap() <= snapshot::RETENTION_CAP_BYTES as u64);
            let mut restored = event_anchor_fixture(&road, 1.);
            restored.preview_workspace = PreviewWorkspace::new(mode);
            restored.decode(&checkpoint).unwrap();
            assert_eq!(restored.encode(), checkpoint);
            assert_eq!(restored.preview_workspace.report()["snapshots"], 0);
            q.advance(12., &mut 0.).unwrap();
            restored.advance(12., &mut 0.).unwrap();
            q.check().unwrap();
            restored.check().unwrap();
            for completed in [&q, &restored] {
                assert_eq!(completed.encode(), final_wire, "{mode:?} final wire");
                assert_eq!(scientific_report(completed), final_report, "{mode:?} final observers");
                assert_eq!(completed.clock_event_audit, reference.clock_event_audit);
            }
        }
    }

    #[test]
    fn qim_event_clock_checkpoint_preserves_boundaries_work_and_law_identity() {
        let road = event_clock_road();
        let mut q = event_clock_freight_fixture(&road, 1., true);
        let old = event_clock_freight_fixture(&road, 1., false);
        let mut old_prefix = q.encode();
        old_prefix.truncate(old_prefix.len() - 40);
        let mode = u64::from_le_bytes(old_prefix[24..32].try_into().unwrap());
        old_prefix[24..32].copy_from_slice(&(mode & !(1 << 7)).to_le_bytes());
        assert_eq!(old_prefix, old.encode(), "event clock changed the earlier causal checkpoint payload");
        q.advance(11., &mut 0.).unwrap();
        let bytes = q.encode();
        let mut resumed = event_clock_freight_fixture(&road, 1., true);
        resumed.decode(&bytes).unwrap();
        assert_eq!(resumed.encode(), bytes);
        assert_eq!(resumed.clock_event_audit, q.clock_event_audit);
        assert!(event_clock_freight_fixture(&road, 1., false).decode(&bytes).is_err());
        assert!(event_clock_freight_fixture(&road, 0.5, true).decode(&bytes).is_err());
        assert!(event_clock_freight_fixture(&road, 1., true).decode(&old.encode()).is_err());
        q.advance(12., &mut 0.).unwrap();
        resumed.advance(12., &mut 0.).unwrap();
        assert_eq!(resumed.encode(), q.encode(), "event-clock fresh resume diverged");
        assert_eq!(scientific_report(&resumed), scientific_report(&q));
    }


    fn event_clock_road_rate(rate: f64) -> V1Road {
        let class = vec![10.,2.,2.,4.,2.,1.,5.,1.,0.2,0.3,10.,0.,5.];
        V1Road::new_shared_routes(
            "qim-clock-nondyadic-fixture".into(), 0.25,
            vec![vec![100.,10.,rate,rate,100.,1.];2], vec![None;2],
            vec![vec![0],vec![1]], vec![(0,1),(1,1)], vec![class.clone(),class],
            vec![vec![0],vec![1]], vec![], 10_000_000, Some(10_000_000), true,
        ).unwrap()
    }

    /// A prior truck has just passed at24000 and owes one unit of service;
    /// the next ready truck cannot exit until that debt is discharged.
    fn event_clock_debt_fixture<'a>(road: &'a V1Road, dt: f64) -> QimEngine<'a> {
        let mut q = event_clock_freight_fixture(road, dt, true);
        let t = 24000.;
        q.road_state.t = t;
        q.road_state.cells[0].queue.front_mut().unwrap().target = t;
        q.road_state.cells[0].debt = 1.;
        q.road_state.cells[0].debt_to = 2; // sink sentinel
        q.road_state.cells[0].counters = [2.,1.,0.,t,0.];
        q.road_state.ledger[1] = [2.,1.,0.,0.,0.];
        q.road_state.totals = [2.,1.,0.,t,0.,0.,0.];
        q.tours.push(Tour { depart: 0., legs: vec![TourLeg {
            tag: 0, law: Arc::new(vec![(0.,1.)]), u: 0.5, parts: vec![],
        }] });
        q.vtrips.push(VTrip { tag: 0, leg: 1, mode: 1, vehicle: 1, occupants: 0,
            release: 0., offered: 0., exit: t, complete: t, egress: 0., cargo: 0., run: 0 });
        q.vehicles_offered[1] = 2;
        q.vehicles_completed[1] = 1;
        q.trucks_dispatched = 2;
        q.trucks_completed = 1;
        q
    }

    #[test]
    fn qim_event_clock_nondyadic_service_deadline_releases_zero_unload() {
        // 1/3 rounds the absolute deadline down; 1/6 rounds it up at24000s.
        // Both must be the same represented event in preview, prefix and settlement.
        for rate in [3.,6.] {
            let road = event_clock_road_rate(rate);
            let expected = 24000. + 1. / rate;
            for dt in [1.,0.5,0.25] {
                let mut q = event_clock_debt_fixture(&road, dt);
                q.check().unwrap();
                q.advance(24002., &mut 0.).unwrap();
                q.check().unwrap();
                assert_eq!(q.vtrips.len(), 3);
                assert_eq!(q.vtrips[0].exit, expected, "rate={rate}, dt={dt}");
                assert_eq!(q.vtrips[2].offered, expected, "feedback postponed at rate={rate}, dt={dt}");
                assert_eq!(q.road_state.cells[1].queue.front().unwrap().enter, expected);
                assert_eq!(q.causal_event_lag[Ev::Arrive as usize].count, 0);
            }
        }
    }

    #[test]
    fn qim_event_clock_road_outputs_precede_equal_time_heap_closure() {
        let road = event_clock_road();
        let mut q = event_clock_freight_fixture(&road, 1., true);
        let t = q.road_state.t;
        q.road_state.cells[0].queue.front_mut().unwrap().target = t;
        q.road_state.cells[1].queue.push_back(QimAtom {
            id: 1, tag: 1, offset: 0, mass: 1., birth: 0., target: t, enter: 0.,
        });
        q.road_state.cells[1].counters[0] = 1.;
        q.road_state.ledger[1][0] = 2.;
        q.road_state.totals[0] = 2.;
        q.tours.push(Tour { depart: 0., legs: vec![TourLeg {
            tag: 1, law: Arc::new(vec![(0.,1.)]), u: 0.5, parts: vec![],
        }] });
        q.vtrips.push(VTrip { tag: 1, leg: 1, mode: 1, vehicle: 1, occupants: 0,
            release: 0., offered: 0., exit: NAN, complete: NAN, egress: 0., cargo: 0., run: 0 });
        q.vehicles_offered[1] = 2;
        q.trucks_dispatched = 2;
        q.check().unwrap();
        let (_, output) = q.road_segment(0., vec![]).unwrap();
        assert_eq!(output.sinks.len(), 2);
        q.accept_road_output(output).unwrap();
        q.check().unwrap();
        // Exercise the ordering handoff with the actual two generated Arrive entries.
        // The closing handler is not executed: this test isolates heap phase ordering.
        let mut heap = q.heap.clone();
        heap.push(Reverse((time_key(t), true, 0, Ev::MmCheckDoors as u8, 99)));
        let mut pass = event_pass::EventPass::new(&mut heap, t, true);
        assert_eq!(pass.next(&mut heap).unwrap(), (t, Ev::Arrive as u8, 0));
        assert_eq!(pass.next(&mut heap).unwrap(), (t, Ev::Arrive as u8, 1));
        assert_eq!(pass.next(&mut heap).unwrap(), (t, Ev::MmCheckDoors as u8, 99));
        assert!(pass.next(&mut heap).is_none());
    }


    /// A real non-MM BusDepart handler and one road segment, with a passenger
    /// whose eligibility boundary is adjacent to a representable departure time.
    fn event_clock_bus_boundary(events: bool, returning: bool, departure: f64) -> u32 {
        let class = vec![10.,2.,2.,4.,2.,1.,5.,1.,0.2,0.3,10.,0.,5.];
        let road = V1Road::new_shared_routes(
            "qim-clock-bus-boundary".into(), 1.,
            vec![vec![100.,10.,1.,1.,100.,1.];2], vec![None;2],
            vec![vec![0],vec![1]], vec![(0,2),(1,2)],
            vec![class.clone(),class.clone(),class], vec![vec![0],vec![1]], vec![],
            10_000_000, Some(10_000_000), true,
        ).unwrap();
        let mut q = event_clock_freight_fixture(&road, 1., events);
        q.road_state.t = departure;
        q.road_state.cells[0].queue.clear();
        q.road_state.cells[0].counters.fill(0.);
        q.road_state.totals = [0.;7];
        for row in &mut q.road_state.ledger { *row = [0.;5]; }
        q.vtrips.clear();
        q.vehicles_offered = [0;3];
        q.vehicles_completed = [0;3];
        q.tours.clear();
        q.trucks_dispatched = 0;
        let leg = |name: &str, parent: Option<usize>, dwell: f64| -> SharedJourneyLeg {
            (name.into(),1.,parent,dwell,Arc::new(vec![(0.,256.,1.)]),2,
                Arc::new(vec![(0.,1.)]),Arc::new(vec![(0.,1.)]))
        };
        q.legs = if returning { vec![leg("out",None,0.),leg("return",Some(0),1.)] }
                 else { vec![leg("out",None,0.)] };
        let n = q.legs.len();
        q.amounts = vec![[1.,0.,0.];n];
        q.children = vec![vec![];n];
        q.leg_tag = vec![None;n];
        q.leg_completed = vec![0;n];
        q.leg_vehicles = vec![0;n];
        q.leg_completion_times = vec![vec![];n];
        let future = f64::from_bits(128.0f64.to_bits() + 1);
        if returning {
            let completed = future - 1.;
            assert_eq!(completed + 1., future);
            q.leg_completion_times[0].push(completed);
            q.leg_completed[0] = 1;
        }
        q.bus_runs = vec![(0,departure,1.)];
        q.groups_by_run = vec![vec![0]];
        q.group_egress = vec![Arc::new(vec![(0.,1.)])];
        q.bus_groups = vec![BusGroup {
            run: 0, leg: if returning { 1 } else { 0 }, persons: 1, boarded: 0,
            ready: if returning { 128. } else { future }, completed: 0,
        }];
        q.persons_requested[2] = 1;
        q.schedule(departure,Ev::BusDepart,0);
        q.check().unwrap();
        let offers = q.heap_offers(departure,departure,true).unwrap();
        assert_eq!(offers.len(),1, "the scheduled bus still departs when empty");
        let (stats,output) = q.road_segment(1.,offers).unwrap();
        assert_eq!(stats.admissions,1);
        q.accept_road_output(output).unwrap();
        q.check().unwrap();
        assert_eq!(q.vtrips[0].mode,2);
        assert_eq!(q.vtrips[0].occupants as u32,q.bus_groups[0].boarded);
        q.bus_groups[0].boarded
    }

    #[test]
    fn qim_event_clock_non_mm_bus_does_not_board_a_future_ready_group() {
        let future = f64::from_bits(128.0f64.to_bits() + 1);
        assert_eq!(event_clock_bus_boundary(true,false,128.),0);
        assert_eq!(event_clock_bus_boundary(true,false,future),1);
        assert_eq!(event_clock_bus_boundary(false,false,128.),1, "legacy tolerance changed");
    }

    #[test]
    fn qim_event_clock_non_mm_bus_waits_for_parent_completion_plus_dwell() {
        let future = f64::from_bits(128.0f64.to_bits() + 1);
        assert_eq!(event_clock_bus_boundary(true,true,128.),0);
        assert_eq!(event_clock_bus_boundary(true,true,future),1);
        assert_eq!(event_clock_bus_boundary(false,true,128.),1, "legacy tolerance changed");
    }


    // Independent fast and legacy workspaces.
    #[test]
    fn event_fast_anchor_checkpoints_and_guard() {
        let road = event_clock_road();
        for dt in [1., 0.5, 0.25] {
            let mut a = event_anchor_fixture(&road, dt);
            let mut b = event_anchor_fixture(&road, dt);
            assert!(b.enable_event_fast());
            assert!(road.qim_no_sink_before(&b.road_state, 10.25));
            assert!(!road.qim_no_sink_before(&b.road_state, f64::from_bits(10.25_f64.to_bits()+1)));
            for end in [11., 12.] {
                a.advance(end, &mut 0.).unwrap();
                b.advance(end, &mut 0.).unwrap();
                b.check().unwrap();
                assert_eq!(a.encode(), b.encode());
            }
            let work = &b.report()["event_work"];
            assert!(work["skipped_settlements"].as_u64().unwrap() > 0);
            assert!(work["direct_steps"].as_u64().unwrap() > 0);
            assert_eq!(b.vtrips[1].offered, 10.25);
            assert!(a.report().get("event_work").is_none());
        }
        let mut old = event_clock_freight_fixture(&road, 1., true);
        assert!(!old.enable_event_fast());
        let mut old = event_anchor_fixture(&road, 1.);
        old.ablate_c08 = true;
        assert!(!old.enable_event_fast());
    }

    #[test]
    fn event_fast_save_resume_preserves_wire_and_interval_work() {
        let road = event_clock_road();
        for dt in [1., 0.5, 0.25] {
            let mut full_plain = event_anchor_fixture(&road, dt);
            full_plain.advance(12., &mut 0.).unwrap();
            full_plain.check().unwrap();
            let full_plain_bytes = full_plain.encode();

            let mut full_fast = event_anchor_fixture(&road, dt);
            assert!(full_fast.enable_event_fast());
            full_fast.advance(12., &mut 0.).unwrap();
            full_fast.check().unwrap();
            assert_eq!(full_fast.encode(), full_plain_bytes);
            let full_rep = full_fast.report();
            let fw = &full_rep["event_work"];
            let full_copied = full_rep["preview_workspace"]["copied_bytes"].as_u64().unwrap();

            for (save_fast, resume_fast) in [(false, false), (false, true), (true, false), (true, true)] {
                let mut first = event_anchor_fixture(&road, dt);
                if save_fast {
                    assert!(first.enable_event_fast());
                }
                first.advance(11., &mut 0.).unwrap();
                first.check().unwrap();
                // Mid-process toggling must be refused after advancing.
                assert!(!first.enable_event_fast());
                let ckpt = first.encode();
                let r1 = first.report();

                let mut second = event_anchor_fixture(&road, dt);
                second.decode(&ckpt).unwrap();
                assert_eq!(second.encode(), ckpt);
                if resume_fast {
                    assert!(second.enable_event_fast());
                }
                second.advance(12., &mut 0.).unwrap();
                second.check().unwrap();
                assert_eq!(second.encode(), full_plain_bytes);
                let r2 = second.report();

                if save_fast && resume_fast {
                    let w1 = &r1["event_work"];
                    let w2 = &r2["event_work"];
                    for k in [
                        "visits",
                        "replays",
                        "skipped_settlements",
                        "direct_steps",
                        "road_evaluations",
                        "snapshots",
                        "strict_candidates",
                        "strict_holds",
                        "strict_extra_elisions",
                        "missed_sink_events",
                    ] {
                        assert_eq!(
                            w1[k].as_u64().unwrap() + w2[k].as_u64().unwrap(),
                            fw[k].as_u64().unwrap(),
                            "interval additivity failed for {k} at dt={dt}"
                        );
                    }
                    for w in [w1, w2] {
                        let v = w["visits"].as_u64().unwrap();
                        let r = w["replays"].as_u64().unwrap();
                        let z = w["skipped_settlements"].as_u64().unwrap();
                        let d = w["direct_steps"].as_u64().unwrap();
                        assert_eq!(w["road_evaluations"].as_u64().unwrap(), 3 * v + r - z);
                        assert_eq!(w["snapshots"].as_u64().unwrap(), v - d);
                    }
                    let c1 = r1["preview_workspace"]["copied_bytes"].as_u64().unwrap();
                    let c2 = r2["preview_workspace"]["copied_bytes"].as_u64().unwrap();
                    assert_eq!(c1 + c2, full_copied, "copied_bytes additivity failed at dt={dt}");
                }
            }
        }
    }

    fn event_anchor_fixture<'a>(road: &'a V1Road, dt: f64) -> QimEngine<'a> {
        let mut q = event_clock_freight_fixture(road, dt, true);
        q.cfg.clock_anchors = true;
        q.road_state.clock_anchors = true;
        q
    }

    fn event_anchor_debt_fixture<'a>(road: &'a V1Road, dt: f64, rate: f64) -> QimEngine<'a> {
        let mut q = event_clock_debt_fixture(road, dt);
        q.cfg.clock_anchors = true;
        q.road_state.clock_anchors = true;
        let start = q.road_state.t;
        q.road_state.cells[0].debt_epoch = Some(QimServiceEpoch {
            start, debt: 1., rate, deadline: start + 1. / rate,
        });
        q
    }

    #[test]
    fn qim_anchor_clock_spec_and_earlier_wire_are_separate() {
        let base = "kinematic-wave;source=causal;admit=offer;wait_clock=offer;mm=unused;transfers=live";
        let events = QimRunConfig::parse(&format!("{base};clock=events")).unwrap();
        let anchors = QimRunConfig::parse(&format!("{base};clock=anchors")).unwrap();
        assert!(anchors.clock_anchors && anchors.clock_events && anchors.source_causal);
        assert!(!events.clock_anchors);
        assert_eq!(anchors.canonical(), events.canonical().replace(";clock=events", ";clock=anchors"));
        assert!(anchors.canonical().ends_with(";transfers=live;clock=anchors;mm=unverified"));
        for token in ["+source-causal-v1","+clock-events-v1","+clock-anchors-v1"] {
            assert!(anchors.identity().contains(token));
        }
        assert!(!events.identity().contains("+clock-anchors-v1"));
        for spec in [
            "point-queue;clock=anchors", "point-queue;source=causal;clock=anchors",
            "point-queue;source=causal;admit=offer;clock=anchors;routing=dynamic",
            "point-queue;source=causal;admit=offer;clock=anchors;mm=unused",
            "point-queue;source=causal;admit=offer;clock=events;clock=anchors",
        ] { assert!(QimRunConfig::parse(spec).is_err(), "{spec}"); }

        let road = event_clock_road();
        let old = event_clock_freight_fixture(&road,1.,true);
        let new = event_anchor_fixture(&road,1.);
        new.check().unwrap();
        let bytes = new.encode();
        let earlier = old.encode();
        // Empty anchors add only their tagged header and two cell option flags.
        assert_eq!(bytes.len(), earlier.len() + 24 + 2*8);
        let mut prefix = bytes[..earlier.len()].to_vec();
        let mode = u64::from_le_bytes(prefix[24..32].try_into().unwrap());
        prefix[24..32].copy_from_slice(&(mode & !(1<<8)).to_le_bytes());
        assert_eq!(prefix,earlier,"the earlier event-clock payload changed");
        assert!(event_clock_freight_fixture(&road,1.,true).decode(&bytes).is_err());
        assert!(event_anchor_fixture(&road,1.).decode(&earlier).is_err());
    }

    #[test]
    fn qim_anchor_clock_active_road_and_source_epochs_survive_restart() {
        let road = event_clock_road_rate(3.);
        let mut q = event_anchor_debt_fixture(&road,0.25,3.);
        q.check().unwrap();
        q.advance(24000.5,&mut 0.).unwrap();
        q.check().unwrap();
        assert!(q.road_state.cells.iter().any(|c| c.debt_epoch.is_some()));
        assert!(q.road_state.cells.iter().any(|c| c.src_debt_epoch.is_some()));
        let bytes = q.encode();
        let epoch_bits = |q: &QimEngine<'_>| {
            q.road_state.cells.iter().map(|c| {
                [c.debt_epoch,c.src_debt_epoch].map(|e|
                    e.map(|x| [x.start.to_bits(),x.debt.to_bits(),x.rate.to_bits(),x.deadline.to_bits()]))
            }).collect::<Vec<_>>()
        };
        let saved = epoch_bits(&q);
        let mut restored = event_anchor_debt_fixture(&road,0.25,3.);
        restored.decode(&bytes).unwrap();
        assert_eq!(restored.encode(),bytes);
        assert_eq!(epoch_bits(&restored),saved,"decode silently reanchored an active obligation");
        q.advance(24002.,&mut 0.).unwrap();
        restored.advance(24002.,&mut 0.).unwrap();
        assert_eq!(restored.encode(),q.encode());
        assert_eq!(scientific_report(&restored),scientific_report(&q));

        let at = bytes.windows(8).rposition(|x| x == b"QIMANC01").unwrap();
        let replace_word = |offset: usize, value: u64| {
            let mut bad = bytes.clone();
            bad[offset..offset+8].copy_from_slice(&value.to_le_bytes());
            bad
        };
        for bad in [
            replace_word(at+8,2), // unsupported representation version
            replace_word(at+16,3), // registry cell count differs
            replace_word(at+24,4), // unknown option flag
            replace_word(at+32,f64::NAN.to_bits()), // first active epoch start
            bytes[..bytes.len()-1].to_vec(),
        ] {
            assert!(event_anchor_debt_fixture(&road,0.25,3.).decode(&bad).is_err());
        }

        let mut paused = event_anchor_debt_fixture(&road,0.25,3.);
        let start = paused.road_state.t;
        paused.road_state.cells[0].debt_epoch = Some(QimServiceEpoch {start,debt:1.,rate:0.,deadline:start});
        paused.check().unwrap();
        let bytes = paused.encode();
        let mut restored = event_anchor_debt_fixture(&road,0.25,3.);
        restored.decode(&bytes).unwrap();
        assert_eq!(restored.encode(),bytes,"paused service epoch changed during decode");
    }

    #[test]
    fn qim_anchor_clock_nondyadic_feedback_is_preserved_across_reporting_grids() {
        for rate in [3.,6.] {
            let road = event_clock_road_rate(rate);
            let expected = 24000. + 1. / rate;
            for dt in [1.,0.5,0.25] {
                let mut q = event_anchor_debt_fixture(&road,dt,rate);
                q.check().unwrap();
                q.advance(24002.,&mut 0.).unwrap();
                q.check().unwrap();
                assert_eq!(q.vtrips[0].exit,expected,"rate={rate},dt={dt}");
                assert_eq!(q.vtrips[2].offered,expected);
                assert_eq!(q.road_state.cells[1].queue.front().unwrap().enter,expected);
                assert_eq!(q.causal_event_lag[Ev::Arrive as usize].count,0);
                assert_eq!(q.series.len(),(2./dt) as usize);
            }
        }
    }


    /// Small native graph with a slower parallel crossing and a two-leg freight feedback
    /// chain. The car observation state is a retained past cost; no future traffic is read.
    fn anchor_route_manifest() -> serde_json::Value {
        let class = vec![10., 2., 2., 4., 2., 1., 5., 1., 0.2, 0.3, 10., 0., 5.];
        let mut groups = vec![vec![100., 10., 1., 1., 100., 1.]; 6];
        groups[2][0] = 180.;
        serde_json::json!({"static": {
            "identity": "anchor-route-fixture", "link_ids": ["o", "main", "crossing", "d", "f0", "f1"],
            "route_arcs": [["o","O","J"],["main","J","K"],["crossing","J","K"],
                ["d","K","D"],["f0","F0","F1"],["f1","F1","F2"]],
            "route_costs": [["o",10.],["main",10.],["crossing",18.],["d",10.],["f0",10.],["f1",10.]],
            "allowed_turns": [["o","main"],["o","crossing"],["main","d"],["crossing","d"],["f0","f1"]],
            "groups": groups, "signals": [null,null,null,null,null,null],
            "classes": [class.clone(),class], "windows": []
        }, "calendar": {"city_identity": "anchor-route-city"}})
    }

    fn anchor_route_road() -> V1Road {
        let m = anchor_route_manifest();
        V1Road::new_shared_routes("anchor-route-fixture".into(), 5.,
            serde_json::from_value(m["static"]["groups"].clone()).unwrap(), vec![None;6],
            vec![vec![4],vec![5],vec![0,1,3]], vec![(0,1),(1,1),(2,0)],
            serde_json::from_value(m["static"]["classes"].clone()).unwrap(),
            vec![vec![0],vec![1,2],vec![3],vec![4],vec![5]], vec![],
            10_000_000, Some(10_000_000), true).unwrap()
    }

    fn anchor_route_fixture<'a>(road: &'a V1Road, dt: f64, h: f64, od_times: Vec<f64>) -> QimEngine<'a> {
        // Assemble the proposed domain directly so RED exercises the old transition
        // behavior independently of the (separately tested) public parser rejection.
        let mut q = event_anchor_fixture(road, dt);
        let mut rc = QimConfig::new(QimLaw::PointQueue);
        rc.source_causal = true;
        rc.clock_events = true;
        rc.clock_anchors = true;
        rc.admit_offer = true;
        rc.wait_from_offer = true;
        q.road_state = road.qim_blank_config(0., &rc).unwrap();
        q.road_state.cells[4].queue.push_back(QimAtom {
            id: 0, tag: 0, offset: 0, mass: 1., birth: 0., target: 12.25, enter: 0.,
        });
        q.road_state.cells[4].counters[0] = 1.;
        q.road_state.ledger[1][0] = 1.;
        q.road_state.totals[0] = 1.;
        q.legs = vec![("cars".into(),2.,None,0.,Arc::new(vec![]),0,
            Arc::new(vec![(0.,1.)]),Arc::new(vec![(0.,1.)]))];
        q.amounts = vec![[2.,0.,0.]];
        q.children = vec![vec![]];
        q.leg_tag = vec![Some(2)];
        q.leg_completed = vec![0];
        q.leg_completion_times = vec![vec![]];
        q.leg_vehicles = vec![2];
        q.persons_requested[0] = 2;
        for release in [f64::from_bits(h.to_bits()-1),h] {
            let id = q.vtrips.len() as u32;
            q.vtrips.push(VTrip { tag: 2, leg: 0, mode: 0, vehicle: id, occupants: 1,
                release, offered: NAN, exit: NAN, complete: NAN, egress: 0., cargo: 0., run: 0 });
            q.schedule(release, Ev::Offer, id);
        }
        let spec = RoutingSpec { update_s: h, rel_gain: 0., abs_gain: 1., enroute: false,
            ..RoutingSpec::default() };
        q.cfg.routing = Some(spec.clone());
        q.attach_routing(QimRouter::from_manifest(&anchor_route_manifest()).unwrap(),Some(spec),od_times).unwrap();
        let r = q.route.as_mut().unwrap();
        r.obs[1] = 20.;
        r.mov_watch = (0..6).collect();
        q
    }

    #[test]
    fn event_fast_late_fifo_sink_and_future_accounting() {
        let road = anchor_route_road();
        let mut q = anchor_route_fixture(&road, 1., 10., Vec::new());
        let s = &mut q.road_state;
        assert_eq!(s.extra_routes.len(), 0);
        Arc::make_mut(&mut s.extra_routes).extend([(vec![0], 0), (vec![1], 0)]);
        let atom = |id, tag, target| QimAtom {
            id, tag, offset: 0, mass: 1., birth: 0., target, enter: 0.,
        };
        s.cells[0].queue.push_back(atom(1, 2, 0.125));
        s.cells[0].queue.push_back(atom(2, 3, 0.25));
        assert!(!road.qim_no_sink_before(s, 1.));
        assert!(road.qim_no_sink_before(s, 0.25));
        s.cells[0].queue[1].target = f64::NAN;
        assert!(!road.qim_no_sink_before(s, 1.));
        s.cells[0].queue.clear();
        // Malformed future offer in a source with a registered upstream movement.
        s.cells[1].pending.push_back(atom(1, 4, 1.));
        let (stats, _) = q.road_segment(0., Vec::new()).unwrap();
        assert_eq!((stats.transfers, stats.admissions, stats.sinks), (0, 0, 0));
        assert!(stats.repeat_blocked);
    }

    #[test]
    fn event_fast_allows_passive_observation_only() {
        let road = anchor_route_road();
        let passive = || {
            let mut q = anchor_route_fixture(&road, 1., 10., Vec::new());
            assert!(!q.enable_event_fast());
            q.cfg.routing = None;
            q.attach_routing(QimRouter::from_manifest(&anchor_route_manifest()).unwrap(),
                None, Vec::new()).unwrap();
            q.route.as_mut().unwrap().mov_watch = (0..6).collect();
            q
        };
        let mut a = passive();
        let mut b = passive();
        assert!(b.enable_event_fast());
        for end in [10., 11., 13., 20.] {
            a.advance(end, &mut 0.).unwrap();
            b.advance(end, &mut 0.).unwrap();
            assert_eq!(a.encode(), b.encode());
            assert_eq!(anchor_route_wire(&a), anchor_route_wire(&b));
            let x = a.route.as_ref().unwrap();
            let y = b.route.as_ref().unwrap();
            assert_eq!(x.acc_sum, y.acc_sum);
            assert_eq!(x.acc_n, y.acc_n);
            assert_eq!(x.obs, y.obs);
            assert_eq!(x.mov_diag, y.mov_diag);
            assert_eq!(a.route_report(), b.route_report());
        }
        assert!(!b.route.as_ref().unwrap().mov_diag.is_empty());
        assert!(b.event_fast.direct > 0 && b.event_fast.skipped > 0);
    }

    fn anchor_route_wire(q: &QimEngine<'_>) -> Vec<u8> {
        let mut bytes = Vec::new();
        q.route_encode(&mut bytes);
        bytes
    }

    #[test]
    fn qim_anchor_route_spec_admits_only_departure_only_domain() {
        let base = "kinematic-wave;source=causal;admit=offer;wait_clock=offer";
        let old = QimRunConfig::parse(&format!("{base};routing=dynamic;enroute=off")).unwrap();
        let c = QimRunConfig::parse(&format!("{base};clock=anchors;routing=dynamic;enroute=off")).unwrap();
        assert!(c.clock_anchors && !c.routing.as_ref().unwrap().enroute);
        assert_eq!(c.canonical().replace(";clock=anchors",""),old.canonical());
        assert_eq!(c.identity().replace("+clock-events-v1+clock-anchors-v1",""),old.identity());
        assert_eq!(QimRunConfig::parse(&c.canonical()).unwrap().canonical(),c.canonical());
        for suffix in [
            "clock=anchors;routing=dynamic",
            "clock=anchors;routing=dynamic;enroute=on",
            "clock=events;routing=dynamic;enroute=off",
            "clock=anchors;routing=dynamic;enroute=off;mm=unused",
        ] { assert!(QimRunConfig::parse(&format!("{base};{suffix}")).is_err(),"{suffix}"); }
    }

    #[test]
    fn qim_route_probes_preserve_state_and_bind_actual_information_and_outcomes() {
        let road = anchor_route_road();
        let h = 7.3_f64;
        let mut control = anchor_route_fixture(&road,5.,h,vec![]);
        let mut observed = anchor_route_fixture(&road,5.,h,vec![]);
        assert!(control.route_probes_report().is_none());
        observed.enable_route_probes().unwrap();
        assert_eq!(observed.encode(),control.encode(),"enabling diagnostics changed modeled bytes");
        control.advance(25.,&mut 0.).unwrap();
        observed.advance(25.,&mut 0.).unwrap();
        control.check().unwrap(); observed.check().unwrap();
        assert_eq!(observed.encode(),control.encode(),"probes changed route decisions or physical state");
        assert_eq!(observed.route_report(),control.route_report());
        let report = observed.route_probes_report().unwrap();
        assert_eq!(report["coverage"]["evaluations_seen"],2);
        assert_eq!(report["coverage"]["switches_seen"],1);
        assert_eq!(report["coverage"]["record_count"],1);
        let p = &report["records"][0];
        assert_eq!(p["trip_id"],1);
        assert_eq!(p["decision"],"switched");
        assert_eq!(p["decision_time_s"],f64::from_bits(h.to_bits()-1));
        assert_eq!(p["information_time_s"],0.);
        assert_eq!(p["planned_known_cost_s"],40.);
        assert_eq!(p["candidate_known_cost_s"],38.);
        assert_eq!(p["planned_path_cells"],serde_json::json!([0,1,3]));
        assert_eq!(p["candidate_path_cells"],serde_json::json!([0,2,3]));
        assert_eq!(p["selected_for"].as_array().unwrap().len(),2);
        assert_eq!(p["ex_post"]["road_exit_observed"],false);
        assert!(p["ex_post"]["road_offer_to_exit_s"].is_null());
        assert!(report["instantaneous_reference_cost_s"].is_null());
        let bytes = observed.encode();
        let mut resumed = anchor_route_fixture(&road,5.,h,vec![]);
        resumed.decode(&bytes).unwrap();
        assert!(resumed.route_probes_report().is_none(),"diagnostic history entered checkpoint");
        assert_eq!(resumed.encode(),bytes);
        for q in [&mut control,&mut observed,&mut resumed] { q.advance(100.,&mut 0.).unwrap(); q.check().unwrap(); }
        assert_eq!(observed.encode(),control.encode());
        assert_eq!(resumed.encode(),control.encode());
        let report = observed.route_probes_report().unwrap();
        let v = &control.vtrips[1];
        assert!(v.exit.is_finite() && v.complete.is_finite());
        assert_eq!(report["records"][0]["ex_post"]["road_offer_to_exit_s"],v.exit-v.offered);
        assert_eq!(report["records"][0]["ex_post"]["road_prediction_error_s"],v.exit-v.offered-38.);
    }

    #[test]
    fn qim_route_probes_do_not_report_scheduled_future_egress_as_completion() {
        let road = anchor_route_road();
        let mut q = anchor_route_fixture(&road,5.,7.3,vec![]);
        q.vtrips[1].egress = 200.;
        q.enable_route_probes().unwrap();
        q.advance(100.,&mut 0.).unwrap();
        q.check().unwrap();
        let report = q.route_probes_report().unwrap();
        let p = &report["records"][0]["ex_post"];
        assert_eq!(p["road_exit_observed"],true);
        assert_eq!(p["completion_observed"],false);
        assert!(p["scheduled_completion_s"].as_f64().unwrap()>100.);
        assert!(p["completion_s"].is_null());
        assert!(p["release_to_completion_s"].is_null());
    }

    #[test]
    fn qim_route_probes_record_bounded_search_failure_as_unobserved_candidate() {
        let road = anchor_route_road();
        let mut q = anchor_route_fixture(&road,5.,7.3,vec![]);
        q.route.as_mut().unwrap().spec.abs_gain = 3.;
        q.enable_route_probes().unwrap();
        q.advance(25.,&mut 0.).unwrap();
        let report = q.route_probes_report().unwrap();
        let p = &report["records"][0];
        assert_eq!(p["decision"],"kept_no_candidate_within_gain_bound");
        assert_eq!(p["required_gain_s"],3.);
        assert_eq!(p["planned_known_cost_s"],40.);
        assert!(p["candidate_known_cost_s"].is_null());
        assert!(p["candidate_path_cells"].is_null());
        assert_eq!(p["selected_known_cost_s"],40.);
        assert_eq!(q.route.as_ref().unwrap().counters[2],0);
        q.cfg.clock_anchors = false;
        assert!(q.enable_route_probes().is_err());
    }

    #[test]
    fn qim_anchor_route_refresh_and_od_never_run_early_or_twice() {
        let road = anchor_route_road();
        let h = 7.3_f64;
        let future = f64::from_bits(h.to_bits()+1);
        let mut q = anchor_route_fixture(&road,5.,h,vec![0.,h,future]);
        q.route_refresh(0.).unwrap();
        assert_eq!(q.route.as_ref().unwrap().counters[0],1);
        let before = anchor_route_wire(&q);
        q.route_refresh(f64::from_bits(h.to_bits()-1)).unwrap();
        assert_eq!(anchor_route_wire(&q),before,"future refresh executed through an epsilon");
        assert_eq!(q.route.as_ref().unwrap().od_rows.len(),1,"future OD executed early");
        q.route_refresh(h).unwrap();
        assert_eq!(q.route.as_ref().unwrap().counters[0],2);
        assert_eq!(q.route.as_ref().unwrap().od_rows.len(),2);
        assert_eq!(q.route.as_ref().unwrap().od_rows[1].0,h);
        let at = anchor_route_wire(&q);
        q.route_refresh(h).unwrap();
        assert_eq!(anchor_route_wire(&q),at,"same boundary refreshed twice");
        assert_eq!(q.route.as_ref().unwrap().od_rows.len(),2);
        q.route_refresh(future).unwrap();
        assert_eq!(q.route.as_ref().unwrap().counters[0],2);
        assert_eq!(q.route.as_ref().unwrap().od_rows[2].0,future);
    }

    #[test]
    fn qim_anchor_route_nonaligned_refresh_offer_tie_and_legal_crossing_all_grids() {
        let road = anchor_route_road();
        let h = 7.3;
        let times = vec![0.,h,8.1,h+h,h+h+h];
        let mut reference = None;
        for dt in [5.,2.5,1.25] {
            let mut q = anchor_route_fixture(&road,dt,h,times.clone());
            q.advance(25.,&mut 0.).unwrap();
            q.check().unwrap();
            let r = q.route.as_ref().unwrap();
            assert_eq!(r.counters[0],4,"report grid dt={dt} changed refresh count");
            assert_eq!(r.last_update,h+h+h,"report grid dt={dt} postponed refresh");
            assert_eq!(r.od_rows.iter().map(|x|x.0).collect::<Vec<_>>(),times,"OD timestamps were rounded");
            assert_eq!(r.od_rows[0].3,38.);
            assert_eq!(r.od_rows[1].3,35.,"OD at refresh did not see refreshed costs");
            let ext = &q.road_state.extra_routes;
            assert_eq!(road.qim_path_ext(ext,q.vtrips[1].tag),[0,2,3],"pre-refresh car must use legal crossing");
            assert!(q.road_state.cells[2].counters[0]>0.,"selected crossing received no actual car");
            assert_eq!(road.qim_path_ext(ext,q.vtrips[2].tag),[0,1,3],"tied Offer must see new costs");
            assert_eq!(r.counters[4],0);
            assert!(r.trips.values().all(|x|x.enroute==0));
            assert_eq!((q.vtrips[0].tag,q.vtrips[3].tag),(0,1),"freight routes changed");
            let route = anchor_route_wire(&q);
            if let Some((wire,rows)) = &reference {
                assert_eq!(&route,wire,"modeled routing state changed with reporting dt={dt}");
                assert_eq!(&r.od_rows,rows);
            } else { reference = Some((route,r.od_rows.clone())); }
        }
    }

    #[test]
    fn qim_anchor_route_discarded_previews_never_contribute_observations() {
        let road = anchor_route_road();
        let mut reference = None;
        for mode in [snapshot::PreviewStorage::Clone,snapshot::PreviewStorage::Reuse,snapshot::PreviewStorage::Parallel] {
            let mut q = anchor_route_fixture(&road,5.,7.3,vec![]);
            q.preview_workspace = PreviewWorkspace::new(mode);
            q.advance(25.,&mut 0.).unwrap();
            q.check().unwrap();
            assert!(q.clock_event_audit[2]>0,"fixture did not discard a preview");
            assert!(q.preview_workspace.report()["accepted"].as_u64().unwrap()>0);
            let r = q.route.as_ref().unwrap();
            let observed: f64 = r.mov_diag.values().map(|x|x[0]).sum();
            let actual: f64 = q.road_state.cells.iter().map(|x|x.counters[1]).sum();
            assert_eq!(observed,actual,"discarded preview crossing contaminated observations");
            assert_eq!(r.obs[4],0.5625,"freight observation refreshed at the wrong times or twice");
            assert_eq!(r.counters[9],2,"Offer was evaluated more than once");
            let bytes = q.encode();
            if let Some(wire) = &reference { assert_eq!(&bytes,wire,"preview storage changed modeled state"); }
            else { reference = Some(bytes); }
        }
    }

    #[test]
    fn qim_anchor_route_restart_at_and_between_refreshes_preserves_future_od() {
        let road = anchor_route_road();
        for h in [7.3,10.] {
            let times = vec![0.,7.3,8.1,10.,10.1,14.6,20.,21.9];
            let mut q = anchor_route_fixture(&road,5.,h,times.clone());
            q.advance(10.,&mut 0.).unwrap();
            let checkpoint = q.encode();
            let prefix_rows = q.route.as_ref().unwrap().od_rows.clone();
            let expected_cursor = times.iter().filter(|&&t|t<10.).count();
            assert_eq!(q.route.as_ref().unwrap().od_next,expected_cursor);
            let mut restored = anchor_route_fixture(&road,5.,h,times);
            restored.decode(&checkpoint).unwrap();
            assert_eq!(restored.encode(),checkpoint,"modeled routing fields lost at checkpoint");
            assert_eq!(restored.route.as_ref().unwrap().od_next,expected_cursor,"OD cursor used old slab-start rule");
            q.advance(25.,&mut 0.).unwrap();
            restored.advance(25.,&mut 0.).unwrap();
            q.check().unwrap();
            restored.check().unwrap();
            assert_eq!(restored.encode(),q.encode(),"same-grid routing continuation diverged");
            let suffix: Vec<_> = q.route.as_ref().unwrap().od_rows.iter().filter(|x|x.0>=10.).copied().collect();
            assert_eq!(restored.route.as_ref().unwrap().od_rows,suffix,"future OD rows duplicated or skipped");
            let mut joined = prefix_rows;
            joined.extend_from_slice(&restored.route.as_ref().unwrap().od_rows);
            assert_eq!(joined,q.route.as_ref().unwrap().od_rows);
            assert_eq!(restored.route.as_ref().unwrap().counters[0],q.route.as_ref().unwrap().counters[0]);
        }
    }


    fn anchor_route_attach_access(q: &mut QimEngine<'_>, times: Vec<f64>) {
        let mut manifest = anchor_route_manifest();
        manifest["static"]["class_names"] = serde_json::json!(["car","scheduled_bus"]);
        manifest["static"]["activities"] = serde_json::json!([
            ["h0","H",0,0,0,[[0.,1.]]],["d0","D",0,0,0,[[0.,1.]]]]);
        manifest["calendar"] = serde_json::json!({
            "city_identity":"anchor-route-city","schedule_identity":"anchor-route-access",
            "labels":["none","h0","h1","\"work\"","d0","d1","\"car\"","home"],
            "profiles":[[[0.,3600.,1.]]],"homes":[[1,2.,0]],
            "targets":[[3,0,0,2.,2.,false,[[4,2.]]]],
            "modes":[[6,6,1.,1.,false]],"laws":[],"freight":[],
            "config":[2.,0.,0.,3600.,1000.],"constants":[0,7,2,2,2,2,6,6],"freight_profile":0
        });
        let decl: crate::v1_calendar::FactorizedDeclaration =
            serde_json::from_value(manifest["calendar"].clone()).unwrap();
        let calendar = decl.compile(1<<20).unwrap();
        q.legs = calendar.owned_legs().iter().map(|row|
            ("fixture-leg".into(),2.,row.parent.map(|p|p as usize),0.,Arc::new(vec![]),0,
                Arc::new(vec![(0.,1.)]),Arc::new(vec![(0.,1.)]))).collect();
        let n = q.legs.len();
        assert!(n>0);
        q.children = vec![vec![];n];
        for (i,leg) in q.legs.iter().enumerate() {
            if let Some(parent) = leg.2 { q.children[parent].push(i as u32); }
        }
        q.amounts = vec![[2.,0.,0.];n];
        q.leg_tag = vec![Some(2);n];
        q.leg_completed = vec![0;n];
        q.leg_completion_times = vec![vec![];n];
        q.leg_vehicles = vec![2;n];
        let input = serde_json::json!({
            "identity":"anchor-route-access","manifest_static_identity":"anchor-route-fixture",
            "rules":{"walk_max_crow_m":1000.,"access_walk_max_s":600.,"transfer_walk_max_s":600.},
            "nodes":["O","J","K","D","F0","F1","F2"],
            "xy":[[0.,0.],[100.,0.],[200.,0.],[300.,0.],[0.,100.],[100.,100.],[200.,100.]],
            "walk":[[0,3,300.,60.]],"bike":[[0,3,300.,30.],[3,0,300.,30.]],
            "doors":[["H",0],["D",3]],"service":{"id":"empty","lines":[]}
        });
        // Use the real attach/access consumer in the required attach order.
        let old = q.route.take().unwrap();
        q.router = None;
        q.cfg.mm = Some("in-memory-unit-fixture".into());
        q.cfg.mm_id = Some("anchor-route-access".into());
        q.cfg.live_transfers = true;
        q.mm_seed = Some((vec![],vec![]));
        q.mm_attach(&input,&manifest).unwrap();
        q.mm.as_mut().unwrap().access_times = times;
        q.attach_routing(QimRouter::from_manifest(&manifest).unwrap(),Some(old.spec),old.od_times).unwrap();
        q.route.as_mut().unwrap().obs = old.obs;
    }

    #[test]
    fn qim_anchor_route_access_uses_refreshed_costs_strict_times_and_restart_cursor() {
        let road = anchor_route_road();
        let h = 7.3_f64;
        let after = f64::from_bits(h.to_bits()+1);
        let times = vec![0.,h,after,8.1,10.,14.6];
        let make = |dt| {
            let mut q = anchor_route_fixture(&road,dt,h,vec![h]);
            anchor_route_attach_access(&mut q,times.clone());
            q
        };
        let mut reference = None;
        for dt in [5.,2.5,1.25] {
            let mut q = make(dt);
            q.advance(10.,&mut 0.).unwrap();
            q.check().unwrap();
            let m = q.mm.as_ref().unwrap();
            assert_eq!(m.access_rows.iter().map(|x|x["t"].as_f64().unwrap()).collect::<Vec<_>>(),times[..4]);
            let c0 = m.access_rows[0]["resident_weighted_mean"]["car"][2].as_f64().unwrap();
            let c1 = m.access_rows[1]["resident_weighted_mean"]["car"][2].as_f64().unwrap();
            assert!((c0 - 2.*(-38_f64/1200.).exp()).abs()<1e-14);
            assert!((c1 - 2.*(-35_f64/1200.).exp()).abs()<1e-14,"access sampled before the tied refresh");
            let prefix = m.access_rows.clone();
            let bytes = q.encode();
            let mut resumed = make(dt);
            resumed.decode(&bytes).unwrap();
            assert_eq!(resumed.mm.as_ref().unwrap().access_next,4);
            q.advance(20.,&mut 0.).unwrap();
            resumed.advance(20.,&mut 0.).unwrap();
            assert_eq!(q.encode(),resumed.encode());
            let mut joined = prefix;
            joined.extend_from_slice(&resumed.mm.as_ref().unwrap().access_rows);
            assert_eq!(joined,q.mm.as_ref().unwrap().access_rows);
            if let Some(rows) = &reference { assert_eq!(&joined,rows); }
            else { reference=Some(joined); }
        }
    }

    #[test]
    fn qim_anchor_route_public_binding_uses_typed_canonical_spec() {
        let manifest = anchor_route_manifest();
        let law = "point-queue;source=causal;admit=offer;clock=anchors;routing=dynamic;enroute=off";
        let binding = qim_spec_binding(&manifest,law).unwrap();
        let cfg = QimRunConfig::parse(law).unwrap();
        assert_eq!(binding["manifest_static_identity"],manifest["static"]["identity"]);
        assert_eq!(binding["city_identity"],manifest["calendar"]["city_identity"]);
        assert_eq!(binding["model_identity"],cfg.identity());
        assert_eq!(binding["run_spec"],cfg.canonical());
        assert_eq!(binding,qim_spec_binding(&manifest,&cfg.canonical()).unwrap());
        assert!(qim_spec_binding(&manifest,&law.replace("enroute=off","enroute=on")).is_err());
        assert!(qim_spec_binding(&manifest,&format!("{law};mm=/nonexistent/anchor-route-fixture;transfers=live")).is_err());
    }


    #[test]
    fn qim_anchor_route_legacy_refresh_tolerance_and_slab_schedule_are_unchanged() {
        let road = anchor_route_road();
        let h = 7.3_f64;
        let future = f64::from_bits(h.to_bits()+1);
        let mut q = anchor_route_fixture(&road,5.,h,vec![0.,h,future]);
        q.cfg.clock_anchors = false;
        q.cfg.clock_events = false;
        q.road_state.clock_anchors = false;
        q.road_state.clock_events = false;
        q.route_refresh(0.).unwrap();
        q.route_refresh(f64::from_bits(h.to_bits()-1)).unwrap();
        let r = q.route.as_ref().unwrap();
        assert_eq!(r.counters[0],2,"legacy epsilon behavior was changed");
        assert_eq!(r.od_rows.len(),3);
        assert!(r.od_rows[1..].iter().all(|x|x.0==f64::from_bits(h.to_bits()-1)));
        let mut delayed = anchor_route_fixture(&road,5.,h,vec![h]);
        delayed.cfg.clock_anchors = false;
        delayed.route_refresh(0.).unwrap();
        delayed.route_refresh(10.).unwrap();
        assert_eq!(delayed.route.as_ref().unwrap().last_update,10.);
        assert_eq!(delayed.route.as_ref().unwrap().next_update,h+h);
        assert_eq!(delayed.route.as_ref().unwrap().od_rows[0].0,10.);
    }

    #[test]
    fn qim_anchor_route_checkpoint_rejects_lost_phase_and_nonfinite_observations() {
        let road = anchor_route_road();
        let make = || anchor_route_fixture(&road,5.,7.3,vec![]);
        let mut q = make();
        q.advance(10.,&mut 0.).unwrap();
        let bytes = q.encode();
        let at = bytes.windows(8).position(|x|x==b"QIMROUT2").unwrap();
        for (offset,value) in [(48,7.3_f64),(48,15.),(56,f64::NAN),(128,f64::NAN)] {
            let mut corrupt = bytes.clone();
            corrupt[at+offset..at+offset+8].copy_from_slice(&value.to_bits().to_le_bytes());
            assert!(make().decode(&corrupt).is_err(),"invalid retained routing state accepted at field {offset}");
        }
        let mut restored = make();
        restored.decode(&bytes).unwrap();
        assert_eq!(restored.encode(),bytes,"valid retained state rejected or rewritten");
    }

    fn valley_manifest() -> Option<serde_json::Value> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json");
        serde_json::from_slice(&std::fs::read(p).ok()?).ok()
    }

    /// Freight tour builder contract on the Valley day, for the default policy (2,000 kg, 20 stops)
    /// and a 1 kg / 3-stop policy that forces splits of consignments and merges of several
    /// consignments into one truck: (i) every truck load is within the capacity and every tour has
    /// at most max_stops legs; (ii) a tour departs no earlier than every consignment it carries is
    /// ready; (iii) every leg ends at the stop node of its consignments and consecutive legs connect
    /// (head node of a leg's last link = tail node of the next leg's first link); (iv) every
    /// consignment's cargo is carried exactly once over all parts; (v) after a fresh-process restart
    /// with trucks in flight the run continues bit for bit; (vi) by the end of the day every truck
    /// has completed its tour and every consignment is delivered, no earlier than it was ready.
    #[test]
    fn qim_freight_tour_builder_contract() {
        let manifest = valley_manifest().expect("Valley manifest (artifacts/akm3_k11_original_preflight_20261130) is required");
        let router = QimRouter::from_manifest(&manifest).unwrap();
        let (engine, _, _) = build_native_input(manifest.clone(), 1).unwrap();
        for (cap, stops) in [(2000.0f64, 20usize), (1.0, 3)] {
            let cfg = QimRunConfig::parse(&format!("kinematic-wave;capacity_kg={cap};max_stops={stops}")).unwrap();
            let mut routing = QimRouting::from_manifest(&manifest).unwrap();
            let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing)).unwrap();
            let ext = q.road_state.extra_routes.clone();
            let mut carried = vec![0f64; q.consignments.len()];
            let mut parts_of = vec![0usize; q.consignments.len()];
            let (mut merged_legs, mut multi_leg_tours) = (0usize, 0usize);
            for t in &q.tours {
                let load: f64 = t.legs.iter().flat_map(|l| l.parts.iter().map(|p| p.1)).sum();
                assert!(load <= cap * (1. + 1e-9) + 1e-12, "truck load {load} above capacity {cap}");
                assert!(!t.legs.is_empty() && t.legs.len() <= stops);
                multi_leg_tours += (t.legs.len() > 1) as usize;
                for (k, l) in t.legs.iter().enumerate() {
                    let p = q.road.qim_path_ext(&ext, l.tag);
                    let last = *p.last().unwrap();
                    merged_legs += (l.parts.len() > 1) as usize;
                    for &(c, w) in &l.parts {
                        let c = c as usize;
                        assert!(t.depart >= q.consignments[c].ready - 1e-9, "tour departs before its cargo is ready");
                        assert_eq!(router.nodes[router.head[last] as usize], q.consignments[c].node, "leg does not end at its stop");
                        carried[c] += w;
                        parts_of[c] += 1;
                    }
                    if k > 0 {
                        let a = *q.road.qim_path_ext(&ext, t.legs[k - 1].tag).last().unwrap();
                        assert_eq!(router.head[a], router.tail[p[0]], "consecutive tour legs do not connect");
                    }
                }
            }
            for (c, w) in q.consignments.iter().zip(&carried) {
                assert!((c.cargo - w).abs() <= 1e-9 * c.cargo.max(1.), "consignment cargo {} carried {}", c.cargo, w);
            }
            let split = parts_of.iter().filter(|&&n| n > 1).count();
            println!("QIM_FREIGHT cap={cap} stops={stops} consignments={} tours={} multi_leg_tours={multi_leg_tours} merged_legs={merged_legs} split_consignments={split}",
                q.consignments.len(), q.tours.len());
            if cap < 2. {
                assert!(split > 0 && merged_legs > 0, "the small-capacity policy must split and merge");
            }
            // Restart with trucks in flight.
            let mut wall = 0.;
            let mut t = 21600.;
            q.advance(t, &mut wall).unwrap();
            while !(q.trucks_dispatched > q.trucks_completed) && t < 80000. {
                t += 600.;
                q.advance(t, &mut wall).unwrap();
            }
            assert!(q.trucks_dispatched > q.trucks_completed, "no truck in flight before 80,000 s");
            let bytes = q.encode();
            let mut routing2 = QimRouting::from_manifest(&manifest).unwrap();
            let mut q2 = QimEngine::new(&engine, &cfg, Some(&mut routing2)).unwrap();
            q2.decode(&bytes).unwrap();
            assert_eq!(q2.encode(), bytes);
            q.advance(86400., &mut wall).unwrap();
            q2.advance(86400., &mut wall).unwrap();
            assert_eq!(q.encode(), q2.encode(), "restart with trucks in flight diverges");
            assert_eq!(q.trucks_completed, q.trucks_dispatched);
            for (k, c) in q.consignments.iter().enumerate() {
                if c.cargo > 0. {
                    assert!((c.cargo - q.consignment_kg[k]).abs() <= 1e-6 * c.cargo.max(1.), "consignment {k} not delivered");
                    assert!(q.consignment_done[k].is_finite() && q.consignment_done[k] >= c.ready, "consignment {k} completion time");
                }
            }
        }
    }

    /// Route-choice contract with real switches: Valley with both directions of the g10 bridge
    /// closed 07:00-12:00 (announced). Only cars switch; a switched route keeps the trip's first and
    /// last link and is a chain of allowed turns; en-route switches respect route_max (also 0); the
    /// state round-trips through encode/decode in a fresh engine during the closure and both
    /// engines stay bit-identical afterwards.
    #[test]
    fn qim_dynamic_routing_switch_contract_and_restart() {
        let mut manifest = valley_manifest().expect("Valley manifest is required");
        {
            let st = manifest["static"].as_object_mut().unwrap();
            let w = st.get_mut("windows").unwrap().as_array_mut().unwrap();
            w.push(serde_json::json!([0, 25200.0, 43200.0, 0.0]));
            w.push(serde_json::json!([1, 25200.0, 43200.0, 0.0]));
            st.insert("identity".into(), serde_json::json!("test-bridge-closure"));
        }
        let (engine, _, _) = build_native_input(manifest.clone(), 1).unwrap();
        for (spec, max_switch) in [("kinematic-wave;routing=dynamic", 2u8), ("kinematic-wave;routing=dynamic;route_max=0", 0u8)] {
            let cfg = QimRunConfig::parse(spec).unwrap();
            let make = || {
                let mut routing = QimRouting::from_manifest(&manifest).unwrap();
                let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing)).unwrap();
                q.attach_routing(QimRouter::from_manifest(&manifest).unwrap(), cfg.routing.clone(), Vec::new()).unwrap();
                q
            };
            let mut q = make();
            let mut wall = 0.;
            q.advance(30000., &mut wall).unwrap();
            q.check().unwrap();
            let bytes = q.encode();
            let mut q2 = make();
            q2.decode(&bytes).unwrap();
            assert_eq!(q2.encode(), bytes, "routing state round trip");
            q.advance(50000., &mut wall).unwrap();
            q2.advance(50000., &mut wall).unwrap();
            assert_eq!(q.encode(), q2.encode(), "restart with switched trips diverges");
            let r = q.route.as_ref().unwrap();
            let router = q.router.as_ref().unwrap();
            let ext = q.road_state.extra_routes.clone();
            let (mut dep, mut enr) = (0usize, 0usize);
            for (&id, tr) in &r.trips {
                let v = &q.vtrips[id as usize];
                assert_eq!(v.mode, 0, "only cars switch");
                assert!(tr.enroute <= max_switch, "route_max exceeded");
                let (po, pf) = (q.road.qim_path_ext(&ext, tr.orig_tag), q.road.qim_path_ext(&ext, v.tag));
                assert_eq!(po.first(), pf.first(), "origin link changed");
                assert_eq!(po.last(), pf.last(), "destination link changed");
                for k in 1..pf.len() {
                    assert!(router.succ[pf[k - 1]].contains(&(pf[k] as u32)), "switched route is not a chain of allowed turns");
                }
                assert_eq!(q.road.qim_class_ext(&ext, tr.orig_tag), q.road.qim_class_ext(&ext, v.tag), "class changed");
                dep += tr.departure as usize;
                enr += (tr.enroute > 0) as usize;
            }
            println!("QIM_ROUTE_CONTRACT {spec}: switched {} (departure {dep}, en route {enr}), routes {}", r.trips.len(), r.dyn_routes.len());
            assert!(dep > 0, "the closure must cause departure switches");
            if max_switch == 0 {
                assert_eq!(enr, 0, "route_max=0 allows no en-route switch");
            }
        }
    }

    /// Multimodal contract on the Valley day with the arterial-base service: (i) the multimodal
    /// persons partition the unsupported census exactly; (ii) every person trip keeps its calendar
    /// leg and that leg's mode; a return trip exists only after an outward trip of its parent leg
    /// completed, and is released no earlier than that completion plus the activity dwell;
    /// (iii) at 08:30 passengers are on board and waiting, the fresh-process restart reproduces
    /// the state, and both runs stay bit-identical to 12:00; (iv) bus road legs completed are
    /// counted separately from passenger completions.
    #[test]
    fn qim_multimodal_transit_contract_and_restart() {
        use crate::qim_mm_prepare::{prepare, Service};
        let manifest = valley_manifest().expect("Valley manifest is required");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (matrix, _) = crate::frozen_city::Matrix::load(&root.join("scenarios/v1/release_matrix.json")).unwrap();
        let case = matrix.cases.iter().find(|c| c.id == "valley_weekday_s7").unwrap();
        let input = prepare(&root, &matrix, case, &manifest, Service::ArterialBase, false).unwrap();
        let path = std::env::temp_dir().join(format!("qim_mm_contract_{}.json", std::process::id()));
        std::fs::write(&path, serde_json::to_vec(&input).unwrap()).unwrap();
        let mut cfg = QimRunConfig::parse(&format!("kinematic-wave;mm={}", path.display())).unwrap();
        cfg.load_mm(&manifest).unwrap();
        let (engine, _, _) = build_native_input(manifest.clone(), 1).unwrap();
        let make = || {
            let mut routing = QimRouting::from_manifest(&manifest).unwrap();
            let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing)).unwrap();
            q.mm_attach(&input, &manifest).unwrap();
            q
        };
        let mut q = make();
        let mm = q.mm.as_ref().unwrap();
        assert_eq!(mm.requested.iter().sum::<u64>(), q.persons_requested[3], "partition of the unsupported census");
        let mut wall = 0.;
        q.advance(30600., &mut wall).unwrap();
        q.check().unwrap();
        let rep = q.mm_report();
        let tr = &rep["by_mode"]["transit"];
        let (onboard, waiting) = (q.mm.as_ref().unwrap().runs.iter().map(|r| r.onboard.len()).sum::<usize>(), tr["waiting"].as_u64().unwrap());
        println!("QIM_MM_CONTRACT at 30600: on board {onboard}, waiting {waiting}, completed {}", tr["completed"]);
        assert!(onboard > 0 && waiting > 0, "restart point must hold passengers on board and waiting");
        let bytes = q.encode();
        let mut q2 = make();
        q2.decode(&bytes).unwrap();
        assert_eq!(q2.encode(), bytes, "multimodal state round trip");
        q.advance(43200., &mut wall).unwrap();
        q2.advance(43200., &mut wall).unwrap();
        assert_eq!(q.encode(), q2.encode(), "restart with passengers diverges");
        q.check().unwrap();
        let mm = q.mm.as_ref().unwrap();
        let mut first_done: HashMap<u32, f64> = HashMap::new();
        for t in &mm.trips {
            assert_eq!(mm.leg_mm[t.leg as usize].0, t.mode, "person trip mode differs from its calendar leg");
            if t.complete.is_finite() && q.legs[t.leg as usize].2.is_none() {
                let e = first_done.entry(t.leg).or_insert(f64::INFINITY);
                *e = e.min(t.complete);
            }
        }
        let mut returns = 0;
        for t in &mm.trips {
            if let Some(p) = q.legs[t.leg as usize].2 {
                returns += 1;
                let done = first_done.get(&(p as u32)).copied().expect("return without a completed outward trip of its parent leg");
                assert!(t.release + 1e-9 >= done + q.legs[t.leg as usize].3, "return released before completion + dwell");
            }
        }
        assert!(returns > 0, "returns must exist by noon");
        assert!(q.vehicles_completed[2] > 0 && mm.counters[1] > 0);
        // (v) to the end of the day: nobody is left waiting at a stop after the last run of its
        // line (denied persons replan or are stranded), queues stay in order of arrival (check),
        // and the top-level person ledger carries the multimodal layer's totals.
        q.advance(86400., &mut wall).unwrap();
        q.check().unwrap();
        let rep = q.mm_report();
        let tr = &rep["by_mode"]["transit"];
        println!(
            "QIM_MM_CONTRACT at 86400: completed {}, waiting {}, stranded {}, replanned {}, denied {}",
            tr["completed"], tr["waiting"], tr["stranded"], tr["persons_replanned"], tr["persons_denied_at_least_once"]
        );
        assert_eq!(tr["waiting"].as_u64(), Some(0), "persons wait at a stop that no run will reach");
        let full = q.report();
        let m = q.mm_ledger_totals().unwrap();
        assert_eq!(full["persons"]["completed"][3].as_u64(), Some(m[2]));
        let mmr = q.mm.as_ref().unwrap().requested;
        assert_eq!(full["product"]["person_legs"]["multimodal_requested"].as_u64(), Some(mmr[0] + mmr[1] + mmr[2]));
        assert_eq!(full["product"]["person_legs"]["unsupported_requested"].as_u64(), Some(mmr[3]));
        assert_eq!(tr["stranded_by_reason"]["replan_limit"].as_u64(), Some(0), "a replan loop reached its bound");
        assert_eq!(full["product"]["bus"]["vehicle_runs_offered"].as_u64(), Some(m[5]));
        let _ = std::fs::remove_file(&path);
    }
}

#[cfg(test)]
mod realization_sampler_tests {
    /// The running sampler of the calendar and the batch sampler of this engine are one rule.
    #[test]
    fn running_sampler_equals_the_batch_one() {
        let mut z = 0x9E37_79B9_7F4A_7C15u64;
        let mut masses = Vec::new();
        for i in 0..20000 {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            let u = (z >> 11) as f64 / 9007199254740992.;
            masses.push(match i % 7 {
                0 => 0.,
                1 => u * 3.,
                2 => f64::from_bits(0.5_f64.to_bits() - 1),
                3 => 0.25,
                _ => u * 0.05,
            });
        }
        let batch = super::systematic(&masses).unwrap();
        let mut run = crate::v1_calendar::Systematic::new();
        let stream: Vec<u32> = masses.iter().map(|&m| run.try_take(m).unwrap()).collect();
        assert_eq!(batch, stream);
        assert!(batch.iter().map(|&x| x as u64).sum::<u64>() > 1000);
        // Fail-closed parity on invalid / saturating inputs
        for bad in [f64::NAN, -1e-9, f64::INFINITY, 4_294_967_296.0] {
            assert!(super::systematic(&[bad]).is_err());
            let mut r = crate::v1_calendar::Systematic::new();
            assert!(r.try_take(bad).is_err());
        }
    }
}
