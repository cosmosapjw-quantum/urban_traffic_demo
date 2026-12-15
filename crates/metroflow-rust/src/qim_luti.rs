//! Multi-epoch causal LUTI operator on QIM-KW multimodal days (`qim-luti-v1`).
//!
//! One epoch n of the coupled dynamics, with two separated time scales:
//!   X_n  city stock (blocks: residents = original + placed in-migrants, housing capacity, jobs;
//!        roads, doors and activities unchanged);
//!   D_n  calendar demand prepared from X_n (`prepare_snapshot`, step 5 s); the calendar turns
//!        residents and job/service support into person-legs (work 0.5, service 0.2 of the
//!        population on a weekday, destinations by job mass, exogenous mode shares);
//!   one QIM-KW multimodal day of D_n (fast scale, 0 to 86,400 s, its own process);
//!   A_n  accessibility of the completed day: the full-denominator realized record of every
//!        requested outward person-leg (`qim_access_full_v1`) and the causal expected snapshots;
//!   X_{n+1} growth of the slow epoch (7 days, `SLOW`): exogenous in-migrants (`increment`) are
//!        housed by a growth rule from A_n only; nothing of day n+1 is known.
//! A representative day stands for the whole slow epoch (stated assumption). The day must be
//! complete (end 86,400 s) before its record is used, and the record is bound to the manifest
//! of D_n. New residents of X_{n+1} never alter the record of day n.
//!
//! Residents are block stocks, not individuals: persistent residents stay in their block (no
//! relocation, no births or deaths); in-migrants are an exogenous scenario, placed once and then
//! persistent; in-migrants a rule cannot house stay outside the city (pending, no trips) and are
//! offered housing first in the next epoch. Daily person-legs are regenerated from the stocks by
//! the calendar every day (an activity draw, not a person identity).
//!
//! D08 adapters (accessibility input of growth). `legacy`: survivor mean door-to-door cost of
//! completed outward trips (`d08_rows`), eligibility mean <= 1,800 s, score = causal expected
//! composite accessibility at 08:00 (the first QIM LUTI step). `full`: full-denominator median
//! door-to-door cost (persons not completed ranked last; undefined when fewer than half
//! completed), eligibility median <= 1,800 s (equivalently: at least half of the requested
//! persons arrive within 1,800 s), score = realized unconditional impedance accessibility
//! (total jobs x mean over requested persons of exp(-cost / 1,200 s), 0 when not completed) with
//! its standard error. Both pass through the D08 compiler `compile_accessibility`.
//!
//! Growth rules (one construction season per epoch: at most 10 projects of 25 m, a project adds
//! max(1, capacity / 20) housing units, as the M04 site rule):
//!   A  existing M04 `Growth::advance`: hard ranking of the scores, build then fill in rank order;
//!   B  Hansen-type smooth allocation: residents in proportion to score x developable capacity
//!      (water filling under the capacities), projects where the allocation exceeds the vacancy;
//!   C  bounded tie band: projects go to the blocks clearly above the 10th score; blocks whose
//!      scores lie within `tie_z` standard errors of it are tied and ordered by continuity (a
//!      project in the previous epoch first) and block id, never by the noisy score difference;
//!      residents fill the selected blocks in proportion to their capacity. Kept for comparison:
//!      with the within-day standard errors the band holds tens of blocks, so the label order
//!      decides (review finding, Section L of the report);
//!   C2 C with the band centred on the 10th order statistic and the common half width z x median
//!      SE; the same label-ordered tie-break (kept for comparison);
//!   C3 label-invariant tie band: every candidate not distinguishable from or better than the
//!      10th score (score >= s_10 - z x median SE) shares the in-migrants in proportion to its
//!      developable capacity (vacancy + one site), with no ordering inside the band; projects
//!      where the share exceeds the vacancy (at most 10, largest shortfall); in-migrants the band
//!      cannot house go to the other candidates' vacancies in proportion to vacancy.
//! The calendar caps work legs at the city's jobs (fixed work target): in-migrants add service
//! legs and spread the fixed work legs over more homes; this is not induced demand.
use crate::causal::{Key, Observation};
use crate::core_error::{CoreError, CoreResult};
use crate::frozen_city::{self, Case, Matrix};
use crate::lagged_growth::{compile_accessibility, Accessibility, Block, Entry, Growth, Site};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const LUTI_ID: &str = "qim-luti-v1";
pub const DAY: f64 = 86400.;
pub const SLOW: f64 = 7. * 86400.;
pub const MAX_ACCESS_S: f64 = 1800.;
pub const SITE_LENGTH_M: f64 = 25.;
pub const SITES_PER_EPOCH: usize = 10;
pub const SNAPSHOT_T: f64 = 28800.;
pub const STEP_S: f64 = 5.;

fn bad(s: impl Into<String>) -> CoreError {
    CoreError::value(s.into())
}
fn je(e: serde_json::Error) -> CoreError {
    bad(e.to_string())
}
/// Engine run spec without its multimodal input part.
pub fn spec_without_mm(s: &str) -> String {
    s.split(';').filter(|p| !p.starts_with("mm=")).collect::<Vec<_>>().join(";")
}
fn digest<T: Serialize>(x: &T) -> CoreResult<String> {
    Ok(frozen_city::hash(&serde_json::to_vec(x).map_err(je)?))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub case: String,
    /// "legacy" | "full"
    pub adapter: String,
    /// "A" | "B" | "C" | "C2" | "C3"
    pub rule: String,
    /// Exogenous housed-person assignments for a controlled, no-construction experiment.
    /// Empty under all endogenous growth rules. Remaining applicants stay pending.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fixed_placements: BTreeMap<String, u64>,
    pub increment: u64,
    /// Bus service of every epoch (`metroflow-qim-mm-prepare` SERVICE), or `prior:<rule>`: the
    /// arterial-base lines on day 0, then each epoch's upgrade chosen by the transit-plan rule
    /// from the previous epoch's completed day.
    pub service: String,
    pub bridge_urban: bool,
    /// Rule C: half width of the tie band in standard errors.
    pub tie_z: f64,
    /// Static road patch carried through every epoch: (unpatched base manifest, patched manifest)
    /// of the frozen city; the static keys that differ between them are replaced in each epoch's
    /// manifest after checking that the epoch holds the unpatched values (roads do not grow).
    #[serde(default)]
    pub road_patch: Option<(String, String)>,
}

/// Apply the declared static road patch to a prepared manifest (new static identity).
pub fn apply_road_patch(manifest: &mut Value, patch: &Option<(String, String)>) -> CoreResult<Value> {
    let Some((base_p, patched_p)) = patch else { return Ok(Value::Null) };
    let read = |p: &str| -> CoreResult<Value> { serde_json::from_slice(&std::fs::read(p).map_err(|e| bad(format!("{p}: {e}")))?).map_err(je) };
    let (base, patched) = (read(base_p)?, read(patched_p)?);
    let (bs, ps) = (base["static"].as_object().ok_or_else(|| bad("road patch base static"))?, patched["static"].as_object().ok_or_else(|| bad("road patch static"))?);
    let skip = ["identity", "city_identity", "schedule_identity"];
    let keys: Vec<String> = ps.keys().filter(|k| !skip.contains(&k.as_str()) && bs.get(*k) != ps.get(*k)).cloned().collect();
    if keys.is_empty() || bs.keys().any(|k| !ps.contains_key(k)) {
        return Err(bad("road patch: no static difference, or keys removed"));
    }
    let st = manifest["static"].as_object_mut().ok_or_else(|| bad("manifest static"))?;
    for k in &keys {
        if st.get(k) != bs.get(k) {
            return Err(bad(format!("road patch: the epoch's static {k} differs from the unpatched base")));
        }
        st.insert(k.clone(), ps[k].clone());
    }
    st.insert("identity".into(), json!(""));
    let id = frozen_city::hash(&serde_json::to_vec(&manifest["static"]).map_err(je)?);
    manifest["static"]["identity"] = json!(id);
    Ok(json!({"patched_keys": keys, "base_static_identity": base["static"]["identity"], "patched_static_identity": patched["static"]["identity"], "static_identity": id}))
}
impl Config {
    pub fn check(&self) -> CoreResult<()> {
        if !["legacy", "full"].contains(&self.adapter.as_str()) || !["A", "B", "C", "C2", "C3", "fixed-placement-v1"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: adapter legacy|full, rule A|B|C|C2|C3|fixed-placement-v1"));
        }
        if self.rule != "fixed-placement-v1" && !self.fixed_placements.is_empty() {
            return Err(bad("fixed_placements requires fixed-placement-v1"));
        }
        if self.fixed_placements.iter().any(|(block, amount)| block.is_empty() || *amount == 0) {
            return Err(bad("fixed placements require a nonempty block ID and a positive count"));
        }
        if self.adapter == "legacy" && ["C", "C2", "C3"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: tie-band rules need score standard errors (adapter full)"));
        }
        if !(self.tie_z.is_finite() && self.tie_z >= 0.) || self.increment > 1_000_000 {
            return Err(bad("LUTI config out of range"));
        }
        match self.service.strip_prefix("prior:") {
            Some(r) => {
                let (rule, budget) = match r.split_once('@') {
                    Some((x, b)) => (x, Some(b)),
                    None => (r, None),
                };
                if !["load", "denied", "delay", "marginal"].contains(&rule)
                    || budget.is_some_and(|b| b.parse::<f64>().map_or(true, |x| !(x.is_finite() && x >= 0.)))
                {
                    return Err(bad("LUTI config: prior:load|denied|delay|marginal[@bus_km]"));
                }
            }
            None => {
                crate::qim_mm_prepare::Service::parse(&self.service)?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    pub id: String,
    /// Residents of the frozen city (persistent, never relocated).
    pub original: u64,
    /// In-migrants placed so far (persistent once placed).
    pub inmigrants: u64,
    pub base_capacity: u64,
    /// Housing capacity added by projects so far.
    pub added: u64,
}
impl Stock {
    pub fn residents(&self) -> u64 {
        self.original + self.inmigrants
    }
    pub fn capacity(&self) -> u64 {
        self.base_capacity + self.added
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub schema: String,
    pub luti: String,
    pub config: Config,
    pub epoch: u32,
    /// Start of the slow epoch n on the campaign clock (n x 7 days); day n is [time_s, time_s + 1 d).
    pub time_s: f64,
    /// Native identity of X_n.
    pub city_identity: String,
    /// City identity carried by the calendar of D_n (the frozen city's at n = 0).
    pub run_city_identity: String,
    pub manifest_static_identity: String,
    pub stocks: Vec<Stock>,
    /// In-migrants not housed yet (outside the city, no trips).
    pub pending: u64,
    /// In-migrants requested so far (sum of the increments).
    pub requested_inmigrants: u64,
    /// Growth summaries of epochs 1..n (lineage of the multimodal input).
    pub chain: Vec<Value>,
    /// Blocks with a project in the last epoch (continuity of rule C).
    pub last_projects: Vec<String>,
    pub doors: BTreeMap<String, String>,
    /// Bus service of each epoch's day (index = epoch).
    #[serde(default)]
    pub services: Vec<String>,
    /// Identity of the multimodal input of this epoch's day; the day's records must carry it.
    #[serde(default)]
    pub mm_identity: String,
    /// Engine run spec of the campaign's days without its `mm=` part (fixed at the first step).
    #[serde(default)]
    pub run_spec: String,
}

impl State {
    /// Service of the day of this epoch.
    pub fn service(&self) -> String {
        self.services.get(self.epoch as usize).cloned().unwrap_or_else(|| self.config.service.clone())
    }
    fn check(&self) -> CoreResult<()> {
        self.config.check()?;
        let mut last = "";
        for s in &self.stocks {
            if s.id.as_str() <= last || s.residents() > s.capacity() {
                return Err(bad("LUTI stock ledger"));
            }
            last = &s.id;
        }
        let placed: u64 = self.stocks.iter().map(|s| s.inmigrants).sum();
        if placed + self.pending != self.requested_inmigrants || self.schema != "qim_luti_state_v1" || self.luti != LUTI_ID {
            return Err(bad("LUTI in-migrant ledger"));
        }
        Ok(())
    }
}

/// Epoch 0: the frozen city (D08 native snapshot) and its calendar manifest at step 5 s.
fn config_prior(s: &str) -> bool {
    s.starts_with("prior:")
}

pub fn init(root: &Path, matrix: &Matrix, case: &Case, config: Config) -> CoreResult<(State, Value, Value)> {
    init_with_step(root, matrix, case, config, STEP_S)
}

pub fn init_with_step(root: &Path, matrix: &Matrix, case: &Case, config: Config, step_s: f64) -> CoreResult<(State, Value, Value)> {
    if !(step_s.is_finite() && step_s > 0.) {
        return Err(bad("LUTI step_s must be finite and positive"));
    }
    config.check()?;
    let s_cfg_service = config.service.clone();
    if config.case != case.id {
        return Err(bad("LUTI config case"));
    }
    let (snapshot, city) = crate::qim_mm_prepare::native_snapshot(root, case, matrix)?;
    let (mut manifest, _) = crate::v1_prepare_city::prepare(root, case, matrix, step_s)?;
    apply_road_patch(&mut manifest, &config.road_patch)?;
    let mut stocks: Vec<Stock> = city.blocks.iter().map(|b| Stock { id: b.0.clone(), original: b.1, inmigrants: 0, base_capacity: b.2, added: 0 }).collect();
    stocks.sort_by(|a, b| a.id.cmp(&b.id));
    let s = State {
        schema: "qim_luti_state_v1".into(),
        luti: LUTI_ID.into(),
        config,
        epoch: 0,
        time_s: 0.,
        city_identity: city.identity.clone(),
        run_city_identity: manifest["calendar"]["city_identity"].as_str().unwrap_or("").into(),
        manifest_static_identity: manifest["static"]["identity"].as_str().unwrap_or("").into(),
        stocks,
        pending: 0,
        requested_inmigrants: 0,
        chain: Vec::new(),
        last_projects: Vec::new(),
        doors: city.doors,
        services: vec![if config_prior(&s_cfg_service) { "arterial-base".to_string() } else { s_cfg_service.clone() }],
        mm_identity: String::new(),
        run_spec: String::new(),
    };
    s.check()?;
    Ok((s, snapshot, manifest))
}

/// Accessibility judgement of one block for growth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Judgement {
    pub block: String,
    pub eligible: bool,
    pub no_observation: bool,
    /// D08 cost (s) of the adapter, None when the block has no D08 row.
    pub cost_s: Option<f64>,
    pub score: f64,
    pub se: f64,
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// Adapter: the access record of the completed day -> D08 accessibility and growth scores.
pub fn judge(state: &State, access: &Value) -> CoreResult<(Vec<Judgement>, Accessibility, Value)> {
    let b = &access["binding"];
    if b["manifest_static_identity"].as_str() != Some(state.manifest_static_identity.as_str())
        || b["city_identity"].as_str() != Some(state.run_city_identity.as_str())
    {
        return Err(bad("LUTI: the access record is not of this epoch's demand"));
    }
    let end = num(&b["end_s"]).unwrap_or(-1.);
    if (end - DAY).abs() > 1e-6 || (num(&access["full"]["end_s"]).unwrap_or(-1.) - DAY).abs() > 1e-6 {
        return Err(bad("LUTI: the day is not complete (end 86,400 s required)"));
    }
    let spec = b["run_spec"].as_str().unwrap_or("");
    if !state.mm_identity.is_empty() && !spec.split(';').any(|p| p == format!("mm={}", state.mm_identity)) {
        return Err(bad("LUTI: the access record is not of this epoch's multimodal input"));
    }
    if !state.run_spec.is_empty() && spec_without_mm(spec) != state.run_spec {
        return Err(bad("LUTI: the day ran another engine spec than the campaign's days"));
    }
    if access["full"]["schema"].as_str() != Some("qim_access_full_v1") {
        return Err(bad("access: full record schema"));
    }
    let stamp = DAY;
    let mut rows: Vec<(String, Observation)> = Vec::new();
    let mut score: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut noobs: BTreeSet<String> = BTreeSet::new();
    let full_rows = access["full"]["rows"].as_array().ok_or_else(|| bad("access: full.rows"))?;
    let total_jobs = num(&access["full"]["total_opportunities"]).ok_or_else(|| bad("access: total opportunities"))?;
    let obs = |block: &str, seconds: f64, mass: f64, start: f64, end: f64, source: &str, measure: &str| Observation {
        key: Key { kind: "route".into(), id: "qim-door-to-door".into(), class: "all-modes".into() },
        seconds,
        stamp_s: stamp,
        start_s: start,
        end_s: end,
        mass_veh: mass,
        sensor_xy: [0., 0.],
        source: source.into(),
        version: LUTI_ID.into(),
        population: format!("block-{block}"),
        measure: measure.into(),
    };
    match state.config.adapter.as_str() {
        "legacy" => {
            for r in access["realized"]["d08_rows"].as_array().ok_or_else(|| bad("access: realized.d08_rows"))? {
                let (blk, persons, mean, s, e) = (r["block"].as_str().ok_or_else(|| bad("block"))?, num(&r["persons"]).ok_or_else(|| bad("persons"))?,
                    num(&r["mean_s"]).ok_or_else(|| bad("mean"))?, num(&r["start_s"]).ok_or_else(|| bad("start"))?, num(&r["end_s"]).ok_or_else(|| bad("end"))?);
                if e > stamp + 1e-6 {
                    return Err(bad("access: a legacy D08 row ends after the day"));
                }
                rows.push((blk.to_string(), obs(blk, mean, persons, s, e, "completed_QIM_person_trips",
                    "persons-weighted mean door-to-door seconds of completed outward trips (survivor mean)")));
            }
            let snaps = access["snapshots"].as_array().ok_or_else(|| bad("access: snapshots"))?;
            let snap = snaps.iter().find(|s| (num(&s["t"]).unwrap_or(-1.) - SNAPSHOT_T).abs() < 1e-6).ok_or_else(|| bad("access: no snapshot at 08:00"))?;
            for r in snap["blocks"].as_array().ok_or_else(|| bad("snapshot blocks"))? {
                score.insert(r["block"].as_str().ok_or_else(|| bad("snapshot block"))?.to_string(), (num(&r["composite"][2]).ok_or_else(|| bad("legacy composite"))?, 0.));
            }
        }
        _ => {
            for r in full_rows {
                let blk = r["block"].as_str().ok_or_else(|| bad("block"))?;
                if r["no_observation"].as_bool() == Some(true) {
                    noobs.insert(blk.to_string());
                    continue;
                }
                let req = num(&r["requested"]).ok_or_else(|| bad("requested"))?;
                let med = num(&r["median_full_s"]).unwrap_or(f64::INFINITY);
                rows.push((blk.to_string(), obs(blk, med, req, 0., stamp, "completed_QIM_full_denominator",
                    "full-denominator median door-to-door seconds over requested persons (not completed ranked last)")));
                let imp = num(&r["impedance_mean"]).ok_or_else(|| bad("impedance"))?;
                let se = num(&r["impedance_se"]).ok_or_else(|| bad("impedance se"))?;
                score.insert(blk.to_string(), (imp * total_jobs, se * total_jobs));
            }
        }
    }
    let acc = compile_accessibility(&state.city_identity, &rows, stamp)?;
    let cost: BTreeMap<&str, f64> = acc.costs.iter().map(|(b, c)| (b.as_str(), *c)).collect();
    let mut out = Vec::new();
    for s in &state.stocks {
        let c = cost.get(s.id.as_str()).copied();
        let (sc, se) = score.get(&s.id).copied().unwrap_or((0., 0.));
        out.push(Judgement {
            block: s.id.clone(),
            eligible: c.is_some_and(|x| x.is_finite() && x <= MAX_ACCESS_S),
            no_observation: noobs.contains(&s.id),
            cost_s: c,
            score: sc,
            se,
        });
    }
    let rec = json!({"adapter": state.config.adapter, "compiled_blocks": acc.costs.len(), "source_version": acc.source_version,
        "eligible": out.iter().filter(|j| j.eligible).count(), "no_observation": noobs.len()});
    Ok((out, acc, rec))
}

/// Outcome of a growth rule: in-migrants placed per block (stock order), projects (block index,
/// added units), in-migrants left pending.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub placed: Vec<u64>,
    pub projects: Vec<(usize, u64)>,
    pub pending: u64,
    /// Tie-band rules: (half width, blocks above the band, blocks in the band or S of C3).
    pub band: Option<[f64; 3]>,
}

/// Site registry shared by the rules: residential blocks with a door (M04 site rule).
fn site_units(cap: u64) -> u64 {
    (cap / 20).max(1)
}

/// Largest-remainder rounding of nonnegative real shares summing to `n` (ties by index).
fn round_shares(x: &[f64], n: u64) -> Vec<u64> {
    let mut out: Vec<u64> = x.iter().map(|v| v.floor().max(0.) as u64).collect();
    let used: u64 = out.iter().sum();
    let mut rest: Vec<(f64, usize)> = x.iter().enumerate().map(|(i, v)| (v - v.floor(), i)).collect();
    rest.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for k in 0..(n.saturating_sub(used) as usize).min(rest.len()) {
        out[rest[k].1] += 1;
    }
    out
}

/// Proportional water filling: x_i = min(cap_i, lambda w_i) with sum x = min(n, sum cap); then
/// integerized under the caps (largest remainder, ties by index).
pub fn water_fill(n: u64, w: &[f64], cap: &[u64]) -> Vec<u64> {
    let total_cap: u64 = cap.iter().sum();
    let target = n.min(total_cap);
    let mut x = vec![0f64; w.len()];
    let mut free: Vec<usize> = (0..w.len()).filter(|&i| cap[i] > 0 && w[i] > 0.).collect();
    let mut left = target as f64;
    // Blocks with zero weight receive nothing unless every weighted block is full.
    loop {
        let ws: f64 = free.iter().map(|&i| w[i]).sum();
        if free.is_empty() || ws <= 0. || left <= 1e-12 {
            break;
        }
        let lam = left / ws;
        let sat: Vec<usize> = free.iter().copied().filter(|&i| lam * w[i] >= cap[i] as f64 - x[i]).collect();
        if sat.is_empty() {
            for &i in &free {
                x[i] += lam * w[i];
            }
            left = 0.;
            break;
        }
        for &i in &sat {
            left -= cap[i] as f64 - x[i];
            x[i] = cap[i] as f64;
        }
        free.retain(|i| !sat.contains(i));
    }
    let placed_real: f64 = x.iter().sum();
    if left > 1e-9 {
        // Weighted capacity exhausted: spread the rest over unweighted capacity by capacity.
        let rest: Vec<usize> = (0..w.len()).filter(|&i| (x[i] as u64) < cap[i]).collect();
        let rc: f64 = rest.iter().map(|&i| cap[i] as f64 - x[i]).sum();
        if rc > 0. {
            let f = (left / rc).min(1.);
            for &i in &rest {
                x[i] += f * (cap[i] as f64 - x[i]);
            }
        }
    }
    let _ = placed_real;
    let mut y = round_shares(&x, target);
    // Rounding may push a block over its cap by one: move such units to the largest remainders.
    let mut over: u64 = 0;
    for i in 0..y.len() {
        if y[i] > cap[i] {
            over += y[i] - cap[i];
            y[i] = cap[i];
        }
    }
    let mut order: Vec<usize> = (0..y.len()).collect();
    order.sort_by(|&a, &b| (x[b] - x[b].floor()).total_cmp(&(x[a] - x[a].floor())).then(a.cmp(&b)));
    for i in order {
        if over == 0 {
            break;
        }
        let room = cap[i] - y[i];
        let k = room.min(over);
        y[i] += k;
        over -= k;
    }
    y
}

/// Rule A: the existing M04 `Growth::advance` (hard ranking, build then fill in rank order).
fn rule_a(state: &State, judg: &[Judgement], acc: &Accessibility, n: u64) -> CoreResult<Plan> {
    let blocks: Vec<Block> = state.stocks.iter().map(|s| Block { id: s.id.clone(), residents: s.residents(), housing_capacity: s.capacity() }).collect();
    let mut score: Vec<(f64, String)> = judg.iter().map(|j| (j.score, j.block.clone())).collect();
    score.sort_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1)));
    let rank: BTreeMap<String, i64> = score.iter().enumerate().map(|(i, (_, b))| (b.clone(), i as i64)).collect();
    let (mut entries, mut sites) = (Vec::new(), Vec::new());
    for s in &state.stocks {
        let (Some(node), Some(&p)) = (state.doors.get(&s.id), rank.get(&s.id)) else { continue };
        if s.residents() == 0 {
            continue;
        }
        let eid = format!("door-{}", s.id);
        entries.push(Entry { id: eid.clone(), block: s.id.clone(), city_identity: state.city_identity.clone(), node: node.clone(),
            construction_length_m: SITE_LENGTH_M, capacity_veh_s: 1. });
        sites.push(Site { block: s.id.clone(), entry_id: eid, added_capacity: site_units(s.capacity()), priority: p });
    }
    let g = Growth::new(&state.city_identity, blocks, entries, sites, SITE_LENGTH_M * SITES_PER_EPOCH as f64, SLOW, MAX_ACCESS_S)?;
    let s0 = g.initial();
    let s1 = g.advance(&s0, acc, SLOW, n, &[])?;
    let placed: Vec<u64> = state.stocks.iter().enumerate().map(|(i, s)| s1.allocations[i] - s.residents()).collect();
    let projects = s1.added.iter().enumerate().filter(|(_, a)| **a > 0).map(|(i, a)| (i, *a)).collect();
    Ok(Plan { placed, projects, pending: s1.pending_increment, band: None })
}

/// Candidate blocks of every rule: eligible, residential, with a door.
fn candidates(state: &State, judg: &[Judgement]) -> Vec<usize> {
    (0..state.stocks.len())
        .filter(|&i| judg[i].eligible && state.stocks[i].residents() > 0 && state.doors.contains_key(&state.stocks[i].id))
        .collect()
}

/// Rule B: Hansen-type smooth allocation under finite capacity.
fn rule_b(state: &State, judg: &[Judgement], n: u64) -> Plan {
    let c = candidates(state, judg);
    let vac: Vec<u64> = c.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents()).collect();
    let site: Vec<u64> = c.iter().map(|&i| site_units(state.stocks[i].capacity())).collect();
    let w: Vec<f64> = c.iter().enumerate().map(|(k, &i)| judg[i].score.max(0.) * (vac[k] + site[k]) as f64).collect();
    // Projects are allowed where the allocation exceeds the vacancy; at most 10, the largest
    // shortfalls first; blocks refused a project are capped at their vacancy and the allocation
    // is recomputed until the project set is stable.
    let mut allowed: Vec<bool> = vec![true; c.len()];
    let mut x;
    loop {
        let cap: Vec<u64> = (0..c.len()).map(|k| vac[k] + if allowed[k] { site[k] } else { 0 }).collect();
        x = water_fill(n, &w, &cap);
        let mut need: Vec<(u64, usize)> = (0..c.len()).filter(|&k| allowed[k] && x[k] > vac[k]).map(|k| (x[k] - vac[k], k)).collect();
        if need.len() <= SITES_PER_EPOCH {
            break;
        }
        need.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, k) in &need[SITES_PER_EPOCH..] {
            allowed[k] = false;
        }
    }
    let mut placed = vec![0u64; state.stocks.len()];
    let mut projects = Vec::new();
    for (k, &i) in c.iter().enumerate() {
        placed[i] = x[k];
        if x[k] > vac[k] {
            projects.push((i, site[k]));
        }
    }
    let total: u64 = placed.iter().sum();
    Plan { placed, projects, pending: n - total, band: None }
}

/// Rule C: bounded tie band with continuity, proportional filling of the selected blocks.
fn rule_c(state: &State, judg: &[Judgement], n: u64) -> Plan {
    rule_c_band(state, judg, n, false)
}

/// Rule C2 (repair of C): the band is anchored on the K-th order statistic of the candidate
/// scores (a continuous function of the scores) with the common half width z x median standard
/// error of the candidates, so the band edges do not jump when the K-th block changes identity.
fn rule_c2(state: &State, judg: &[Judgement], n: u64) -> Plan {
    rule_c_band(state, judg, n, true)
}

fn rule_c_band(state: &State, judg: &[Judgement], n: u64, order_statistic: bool) -> Plan {
    let c = candidates(state, judg);
    let mut order: Vec<usize> = c.clone();
    order.sort_by(|&a, &b| judg[b].score.total_cmp(&judg[a].score).then(state.stocks[a].id.cmp(&state.stocks[b].id)));
    let k = SITES_PER_EPOCH.min(order.len());
    let mut chosen: Vec<usize> = Vec::new();
    let mut band_rec = [0f64; 3];
    if k > 0 {
        let pivot = order[k - 1];
        let (sk, ek) = (judg[pivot].score, judg[pivot].se);
        let z = state.config.tie_z;
        let common = {
            let mut v: Vec<f64> = c.iter().map(|&i| judg[i].se).collect();
            v.sort_by(f64::total_cmp);
            if v.is_empty() { 0. } else { v[v.len() / 2] }
        };
        let band = |i: usize| if order_statistic { z * common } else { z * (judg[i].se * judg[i].se + ek * ek).sqrt() };
        let above: Vec<usize> = order.iter().copied().filter(|&i| judg[i].score - sk > band(i)).collect();
        let mut tied: Vec<usize> = order.iter().copied().filter(|&i| (judg[i].score - sk).abs() <= band(i)).collect();
        band_rec = [if order_statistic { z * common } else { z * ek * std::f64::consts::SQRT_2 }, above.len() as f64, tied.len() as f64];
        let last: BTreeSet<&str> = state.last_projects.iter().map(|s| s.as_str()).collect();
        tied.sort_by(|&a, &b| {
            let (pa, pb) = (last.contains(state.stocks[a].id.as_str()), last.contains(state.stocks[b].id.as_str()));
            pb.cmp(&pa).then(state.stocks[a].id.cmp(&state.stocks[b].id))
        });
        chosen.extend(above.iter().copied().take(k));
        for i in tied {
            if chosen.len() >= k {
                break;
            }
            if !chosen.contains(&i) {
                chosen.push(i);
            }
        }
        for &i in &order {
            if chosen.len() >= k {
                break;
            }
            if !chosen.contains(&i) {
                chosen.push(i);
            }
        }
    }
    let mut placed = vec![0u64; state.stocks.len()];
    let mut projects = Vec::new();
    // Selected blocks: vacancy plus one project each, filled in proportion to that capacity.
    let cap: Vec<u64> = chosen.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents() + site_units(state.stocks[i].capacity())).collect();
    let w: Vec<f64> = cap.iter().map(|&x| x as f64).collect();
    let x = water_fill(n, &w, &cap);
    let mut left = n;
    for (k2, &i) in chosen.iter().enumerate() {
        placed[i] = x[k2];
        left -= x[k2];
        let vac = state.stocks[i].capacity() - state.stocks[i].residents();
        if x[k2] > vac {
            projects.push((i, site_units(state.stocks[i].capacity())));
        }
    }
    if left > 0 {
        // Remaining in-migrants: vacancies of the other candidates, in proportion to vacancy.
        let rest: Vec<usize> = c.iter().copied().filter(|i| !chosen.contains(i)).collect();
        let cap: Vec<u64> = rest.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents()).collect();
        let w: Vec<f64> = cap.iter().map(|&x| x as f64).collect();
        let y = water_fill(left, &w, &cap);
        for (k2, &i) in rest.iter().enumerate() {
            placed[i] += y[k2];
            left -= y[k2];
        }
    }
    Plan { placed, projects, pending: left, band: Some(band_rec) }
}

/// Rule C3 (second repair of the tie band, label invariant): S = the candidates whose score is not
/// distinguishable from or better than the K-th order statistic (score >= s_K - z x median SE).
/// The in-migrants are water-filled over S in proportion to developable capacity (vacancy + one
/// site): ties are shared, never broken by label or continuity. Projects where the share exceeds
/// the vacancy, at most 10 by largest shortfall (others capped at their vacancy, recomputed); what
/// S cannot house goes to the other candidates' vacancies in proportion to vacancy. Only exact
/// equalities of real shares are resolved by stock order (largest-remainder rounding, one unit).
fn rule_c3(state: &State, judg: &[Judgement], n: u64) -> Plan {
    let c = candidates(state, judg);
    let mut sc: Vec<f64> = c.iter().map(|&i| judg[i].score).collect();
    sc.sort_by(|a, b| b.total_cmp(a));
    let k = SITES_PER_EPOCH.min(sc.len());
    if k == 0 {
        return Plan { placed: vec![0; state.stocks.len()], projects: Vec::new(), pending: n, band: Some([0., 0., 0.]) };
    }
    let sk = sc[k - 1];
    let mut ses: Vec<f64> = c.iter().map(|&i| judg[i].se).collect();
    ses.sort_by(f64::total_cmp);
    let h = state.config.tie_z * ses[ses.len() / 2];
    let s: Vec<usize> = c.iter().copied().filter(|&i| judg[i].score >= sk - h).collect();
    let above = s.iter().filter(|&&i| judg[i].score > sk + h).count();
    let vac: Vec<u64> = s.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents()).collect();
    let site: Vec<u64> = s.iter().map(|&i| site_units(state.stocks[i].capacity())).collect();
    let w: Vec<f64> = (0..s.len()).map(|q| (vac[q] + site[q]) as f64).collect();
    let mut allowed = vec![true; s.len()];
    let mut x;
    loop {
        let cap: Vec<u64> = (0..s.len()).map(|q| vac[q] + if allowed[q] { site[q] } else { 0 }).collect();
        x = water_fill(n, &w, &cap);
        let mut need: Vec<(u64, usize)> = (0..s.len()).filter(|&q| allowed[q] && x[q] > vac[q]).map(|q| (x[q] - vac[q], q)).collect();
        if need.len() <= SITES_PER_EPOCH {
            break;
        }
        need.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, q) in &need[SITES_PER_EPOCH..] {
            allowed[q] = false;
        }
    }
    let mut placed = vec![0u64; state.stocks.len()];
    let mut projects = Vec::new();
    let mut left = n;
    for (q, &i) in s.iter().enumerate() {
        placed[i] = x[q];
        left -= x[q];
        if x[q] > vac[q] {
            projects.push((i, site[q]));
        }
    }
    if left > 0 {
        let rest: Vec<usize> = c.iter().copied().filter(|i| !s.contains(i)).collect();
        let cap: Vec<u64> = rest.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents()).collect();
        let w: Vec<f64> = cap.iter().map(|&v| v as f64).collect();
        let y = water_fill(left, &w, &cap);
        for (q, &i) in rest.iter().enumerate() {
            placed[i] += y[q];
            left -= y[q];
        }
    }
    Plan { placed, projects, pending: left, band: Some([h, above as f64, s.len() as f64]) }
}

/// Controlled intervention at existing doors, with the same observed-day eligibility and
/// capacity constraints as rule B. The empty map is its frozen-stock control.
fn fixed_placement(state: &State, judgements: &[Judgement], offered: u64) -> CoreResult<Plan> {
    let mut pending = offered;
    let mut placed = vec![0; state.stocks.len()];
    for (block, &amount) in &state.config.fixed_placements {
        let i = state.stocks.binary_search_by(|stock| stock.id.cmp(block))
            .map_err(|_| bad("fixed placement: unknown block"))?;
        let stock = &state.stocks[i];
        if !judgements[i].eligible || stock.residents() == 0 || !state.doors.contains_key(block)
            || amount > stock.capacity() - stock.residents() {
            return Err(bad("fixed placement: site ineligible or insufficient vacancy"));
        }
        pending = pending.checked_sub(amount).ok_or_else(|| bad("fixed placement exceeds applicants"))?;
        placed[i] = amount;
    }
    Ok(Plan { placed, projects: Vec::new(), pending, band: None })
}

/// Growth decision of `rule` ("A" | "B" | "C") from an access record, without materializing.
pub fn plan_for(state: &State, access: &Value, rule: &str) -> CoreResult<(Plan, Vec<Judgement>)> {
    let (judg, acc, _) = judge(state, access)?;
    let n = state.config.increment + state.pending;
    let p = match rule {
        "A" => rule_a(state, &judg, &acc, n)?,
        "B" => rule_b(state, &judg, n),
        "C" => rule_c(state, &judg, n),
        "C2" => rule_c2(state, &judg, n),
        "C3" => rule_c3(state, &judg, n),
        "fixed-placement-v1" if state.config.rule == rule => fixed_placement(state, &judg, n)?,
        _ => return Err(bad("unknown or unconfigured growth rule")),
    };
    Ok((p, judg))
}

/// Score perturbation of an access record: every block score (full: impedance mean; legacy:
/// expected composite at 08:00) is multiplied by 1 + eps * u, u in [-1, 1] from a fixed hash of
/// (sample, block). Eligibility inputs are left unchanged.
pub fn perturb_scores(access: &Value, eps: f64, sample: u64) -> Value {
    let u = |b: &str| {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ sample.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for x in b.bytes() {
            h = (h ^ x as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        (h >> 11) as f64 / (1u64 << 53) as f64 * 2. - 1.
    };
    let mut a = access.clone();
    if let Some(rows) = a["full"]["rows"].as_array_mut() {
        for r in rows.iter_mut() {
            let b = r["block"].as_str().unwrap_or("").to_string();
            if let Some(x) = r["impedance_mean"].as_f64() {
                r["impedance_mean"] = json!(x * (1. + eps * u(&b)));
            }
        }
    }
    if let Some(snaps) = a["snapshots"].as_array_mut() {
        for s in snaps.iter_mut() {
            if let Some(rows) = s["blocks"].as_array_mut() {
                for r in rows.iter_mut() {
                    let b = r["block"].as_str().unwrap_or("").to_string();
                    if let Some(x) = r["composite"][2].as_f64() {
                        r["composite"][2] = json!(x * (1. + eps * u(&b)));
                    }
                }
            }
        }
    }
    a
}

/// One slow epoch: growth from the completed day's access record, the next city snapshot, its
/// calendar manifest and the growth summary. `snapshot` is X_n.
pub fn step(matrix: &Matrix, case: &Case, state: &State, snapshot: Value, access: &Value) -> CoreResult<(State, Value, Value, Value)> {
    step_with_step(matrix, case, state, snapshot, access, STEP_S)
}

pub fn step_with_step(matrix: &Matrix, case: &Case, state: &State, snapshot: Value, access: &Value, step_s: f64) -> CoreResult<(State, Value, Value, Value)> {
    if !(step_s.is_finite() && step_s > 0.) {
        return Err(bad("LUTI step_s must be finite and positive"));
    }
    state.check()?;
    let (base, city) = frozen_city::bind_snapshot(snapshot)?;
    if city.identity != state.city_identity {
        return Err(bad("LUTI: snapshot is not X_n"));
    }
    for (s, b) in state.stocks.iter().zip(city.blocks.iter()) {
        if s.id != b.id || s.residents() != b.residents || s.capacity() != b.housing_capacity {
            return Err(bad("LUTI: snapshot stock differs from the ledger"));
        }
    }
    let (judg, acc, adapter) = judge(state, access)?;
    let n_total = state.config.increment + state.pending;
    let plan = match state.config.rule.as_str() {
        "A" => rule_a(state, &judg, &acc, n_total)?,
        "B" => rule_b(state, &judg, n_total),
        "C2" => rule_c2(state, &judg, n_total),
        "C3" => rule_c3(state, &judg, n_total),
        "fixed-placement-v1" => fixed_placement(state, &judg, n_total)?,
        "C" => rule_c(state, &judg, n_total),
        _ => return Err(bad("unknown growth rule")),
    };
    // Ledger: placed + pending = requested; capacity respected; projects within the season.
    let placed_total: u64 = plan.placed.iter().sum();
    if placed_total + plan.pending != n_total || plan.projects.len() > SITES_PER_EPOCH {
        return Err(bad("LUTI growth ledger"));
    }
    let mut next = state.clone();
    if next.run_spec.is_empty() {
        next.run_spec = spec_without_mm(access["binding"]["run_spec"].as_str().unwrap_or(""));
    }
    let mut added = vec![0u64; state.stocks.len()];
    for &(i, a) in &plan.projects {
        added[i] = a;
    }
    for (i, s) in next.stocks.iter_mut().enumerate() {
        s.added += added[i];
        s.inmigrants += plan.placed[i];
        if s.residents() > s.capacity() || (plan.placed[i] > 0 && !judg[i].eligible) {
            return Err(bad("LUTI: placement beyond capacity or eligibility"));
        }
    }
    next.pending = plan.pending;
    next.requested_inmigrants = state.requested_inmigrants + state.config.increment;
    // X_{n+1}: the same city with the new stocks; unhoused in-migrants stay outside (pending).
    let mut snap = base;
    {
        let rows = snap["blocks"].as_array_mut().ok_or_else(|| bad("snapshot blocks"))?;
        let ix: BTreeMap<&str, usize> = next.stocks.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
        for row in rows.iter_mut() {
            let id = row["id"].as_str().ok_or_else(|| bad("block id"))?.to_string();
            let s = &next.stocks[*ix.get(id.as_str()).ok_or_else(|| bad("block unknown"))?];
            row["residents"] = json!(s.residents());
            row["housing_capacity"] = json!(s.capacity());
        }
    }
    let population: u64 = next.stocks.iter().map(|s| s.residents()).sum();
    snap["requested_population"] = json!(population);
    snap["unplaced_residents"] = json!(0);
    snap["identity"] = json!("");
    let (snap, next_city) = frozen_city::bind_snapshot(snap)?;
    let (mut manifest, report) = crate::v1_prepare_city::prepare_snapshot(snap.clone(), case, matrix, step_s)?;
    let road_patch = apply_road_patch(&mut manifest, &state.config.road_patch)?;
    next.epoch = state.epoch + 1;
    next.time_s = state.time_s + SLOW;
    next.city_identity = next_city.identity.clone();
    next.run_city_identity = manifest["calendar"]["city_identity"].as_str().unwrap_or("").into();
    next.manifest_static_identity = manifest["static"]["identity"].as_str().unwrap_or("").into();
    next.last_projects = plan.projects.iter().map(|&(i, _)| state.stocks[i].id.clone()).collect();
    let decisions: Vec<Value> = judg.iter().enumerate()
        .filter(|(i, _)| plan.placed[*i] > 0 || added[*i] > 0)
        .map(|(i, j)| json!({"block": j.block, "placed": plan.placed[i], "added_capacity": added[i], "residents_after": next.stocks[i].residents(),
            "capacity_after": next.stocks[i].capacity(), "score": j.score, "se": j.se, "cost_s": j.cost_s})).collect();
    let summary = json!({"luti": LUTI_ID, "growth_model": format!("{LUTI_ID}:{}:{}", state.config.adapter, state.config.rule), "status": "APPLIED",
        "epoch": next.epoch, "decided_at_s": next.time_s, "observed_day": [state.time_s, state.time_s + DAY], "slow_epoch_s": SLOW,
        "city_identity": state.city_identity, "next_city_identity": next.city_identity,
        "access_record_sha256": digest(access)?, "adapter": adapter,
        "increment": state.config.increment, "offered": n_total, "placed": placed_total, "pending": plan.pending, "projects": plan.projects.len(), "band": plan.band, "run_spec": next.run_spec,
        "added_capacity": added.iter().sum::<u64>(), "eligible_blocks": judg.iter().filter(|j| j.eligible).count(),
        "decisions": decisions,
        "judgements": judg.iter().map(|j| json!([j.block, j.eligible, j.no_observation, j.cost_s, j.score, j.se])).collect::<Vec<_>>(),
        "next_manifest": {"static_identity": manifest["static"]["identity"], "population": report["population"], "requested_workers": report["requested_workers"],
            "allocated_workers": report["allocated_workers"], "unassigned_workers": report["unassigned_workers"], "service_assigned": report["service_assigned"]},
        "road_patch": road_patch, "population_after": population, "original_residents": next.stocks.iter().map(|s| s.original).sum::<u64>(),
        "inmigrants_placed_total": next.stocks.iter().map(|s| s.inmigrants).sum::<u64>(), "pending_total": next.pending});
    next.chain.push(summary.clone());
    next.check()?;
    Ok((next, snap, manifest, summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(stocks: Vec<(&str, u64, u64)>, rule: &str) -> State {
        State {
            schema: "qim_luti_state_v1".into(),
            luti: LUTI_ID.into(),
            config: Config { case: "c".into(), adapter: "full".into(), rule: rule.into(), fixed_placements: BTreeMap::new(), increment: 100, service: "none".into(), bridge_urban: false, tie_z: 1., road_patch: None },
            epoch: 0,
            time_s: 0.,
            city_identity: "city".into(),
            run_city_identity: "run".into(),
            manifest_static_identity: "m".into(),
            stocks: stocks.iter().map(|&(id, r, c)| Stock { id: id.into(), original: r, inmigrants: 0, base_capacity: c, added: 0 }).collect(),
            pending: 0,
            requested_inmigrants: 0,
            chain: vec![],
            last_projects: vec![],
            doors: stocks.iter().map(|&(id, _, _)| (id.to_string(), format!("n{id}"))).collect(),
            services: vec![],
            mm_identity: String::new(),
            run_spec: String::new(),
        }
    }

    fn access(rows: Vec<Value>, d08: Vec<Value>) -> Value {
        json!({"binding": {"manifest_static_identity": "m", "city_identity": "run", "end_s": DAY},
            "full": {"schema": "qim_access_full_v1", "end_s": DAY, "total_opportunities": 1000., "rows": rows}, "realized": {"d08_rows": d08},
            "snapshots": [{"t": SNAPSHOT_T, "blocks": [{"block": "x", "composite": [0., 0., 9.]}, {"block": "y", "composite": [0., 0., 5.]}]}]})
    }

    /// Survivor bias: block x completes 2 of 10 requested persons in 600 s (8 unfinished), block y
    /// completes 9 of 10 in 1,500 s. The legacy adapter sees x as the better and eligible block;
    /// the full-denominator adapter makes x ineligible (median undefined) and ranks y above x.
    #[test]
    fn controlled_placement_preserves_other_stocks_and_holds_unhoused_applicants() {
        let mut s = state(vec![("a", 10, 20), ("b", 12, 30)], "fixed-placement-v1");
        let j: Vec<_> = s.stocks.iter().map(|x| Judgement { block: x.id.clone(), eligible: true,
            no_observation: false, cost_s: Some(120.), score: 0.4, se: 0.01 }).collect();
        assert_eq!(fixed_placement(&s, &j, 12).unwrap().pending, 12);
        s.config.fixed_placements.insert("a".into(), 8);
        let p = fixed_placement(&s, &j, 12).unwrap();
        assert_eq!((p.placed, p.pending, p.projects), (vec![8, 0], 4, vec![]));
        assert!(fixed_placement(&s, &j, 7).is_err());
        s.config.fixed_placements.insert("a".into(), 11);
        assert!(fixed_placement(&s, &j, 12).is_err());
        s.config.fixed_placements.insert("absent".into(), 1);
        s.config.fixed_placements.remove("a");
        assert!(fixed_placement(&s, &j, 12).is_err());
    }

    #[test]
    fn survivor_mean_prefers_the_failing_block_full_denominator_does_not() {
        let st = state(vec![("x", 50, 100), ("y", 50, 100)], "A");
        let e = |c: f64, k: f64| k * (-c / 1200f64).exp();
        let rows = vec![
            json!({"block": "x", "no_observation": false, "requested": 10., "median_full_s": null, "impedance_mean": e(600., 2.) / 10., "impedance_se": 0.01}),
            json!({"block": "y", "no_observation": false, "requested": 10., "median_full_s": 1500., "impedance_mean": e(1500., 9.) / 10., "impedance_se": 0.01}),
        ];
        let d08 = vec![json!({"block": "x", "persons": 2., "mean_s": 600., "start_s": 0., "end_s": 3600.}),
            json!({"block": "y", "persons": 9., "mean_s": 1500., "start_s": 0., "end_s": 3600.})];
        let a = access(rows, d08);
        let mut legacy = st.clone();
        legacy.config.adapter = "legacy".into();
        let (j, _, _) = judge(&legacy, &a).unwrap();
        assert!(j[0].eligible && j[1].eligible && j[0].cost_s.unwrap() < j[1].cost_s.unwrap(), "legacy: x looks better");
        let (j, _, _) = judge(&st, &a).unwrap();
        assert!(!j[0].eligible && j[1].eligible, "full: x ineligible, y eligible");
        assert!(j[1].score > j[0].score, "full: y scores above x");
        // A record of another epoch's demand, or of an incomplete day, is refused.
        let mut b = a.clone();
        b["binding"]["manifest_static_identity"] = json!("other");
        assert!(judge(&st, &b).is_err());
        let mut b = a.clone();
        b["binding"]["end_s"] = json!(43200.);
        assert!(judge(&st, &b).is_err());
    }

    #[test]
    fn water_fill_respects_caps_and_is_proportional() {
        let y = water_fill(100, &[1., 1., 2.], &[10, 100, 100]);
        assert_eq!(y.iter().sum::<u64>(), 100);
        assert_eq!(y[0], 10);
        assert!((y[2] as i64 - 2 * y[1] as i64).abs() <= 1);
        let y = water_fill(1000, &[1., 1.], &[10, 20]);
        assert_eq!(y, vec![10, 20]);
    }

    /// Near tie: two blocks whose scores differ by much less than their standard errors swap
    /// their order under a tiny perturbation. Rule A moves a whole project and its residents
    /// between them; rule C keeps the same selection; rule B moves at most a few residents.
    #[test]
    fn near_tie_moves_rule_a_not_rule_c() {
        let mut stocks: Vec<(&str, u64, u64)> = ["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"].iter().map(|&a| (a, 100, 200)).collect();
        stocks.push(("p", 100, 100));
        stocks.push(("q", 100, 100));
        let mut st = state(stocks, "A");
        st.config.increment = 1000;
        let mk = |sp: f64, sq: f64| -> Vec<Judgement> {
            st.stocks.iter().map(|s| Judgement { block: s.id.clone(), eligible: true, no_observation: false, cost_s: Some(900.),
                score: match s.id.as_str() { "p" => sp, "q" => sq, _ => 10. + (s.id.as_bytes()[1] - b'0') as f64 }, se: 0.5 }).collect()
        };
        let acc = Accessibility { city_identity: "city".into(), stamp_s: DAY, costs: st.stocks.iter().map(|s| (s.id.clone(), 900.)).collect(), source_version: "v".into() };
        let (j1, j2) = (mk(5.001, 5.0), mk(5.0, 5.001));
        let dist = |a: &Plan, b: &Plan| a.placed.iter().zip(&b.placed).map(|(x, y)| (*x as i64 - *y as i64).unsigned_abs()).sum::<u64>();
        let (a1, a2) = (rule_a(&st, &j1, &acc, 1000).unwrap(), rule_a(&st, &j2, &acc, 1000).unwrap());
        let (c1, c2) = (rule_c(&st, &j1, 1000), rule_c(&st, &j2, 1000));
        let (d1, d2) = (rule_c2(&st, &j1, 1000), rule_c2(&st, &j2, 1000));
        assert_eq!(dist(&d1, &d2), 0, "rule C2: no change inside the band");
        let (b1, b2) = (rule_b(&st, &j1, 1000), rule_b(&st, &j2, 1000));
        for p in [&a1, &a2, &b1, &b2, &c1, &c2] {
            assert_eq!(p.placed.iter().sum::<u64>() + p.pending, 1000);
            assert!(p.projects.len() <= SITES_PER_EPOCH);
        }
        assert!(dist(&a1, &a2) > 0, "rule A: the tie decides who gets the tenth project");
        assert_eq!(dist(&c1, &c2), 0, "rule C: no change inside the band");
        assert!(dist(&b1, &b2) <= 4, "rule B: continuous up to rounding, got {}", dist(&b1, &b2));
        let (e1, e2) = (rule_c3(&st, &j1, 1000), rule_c3(&st, &j2, 1000));
        assert_eq!(dist(&e1, &e2), 0, "rule C3: no change inside the band");
    }

    /// The same 14 blocks under two labellings whose sort orders are reversed; all are tied with
    /// the 10th score. C3 gives every block the same placement under both labellings (up to one
    /// resident of rounding); C2 picks the 10 lowest labels, so the labelling decides.
    #[test]
    fn c3_is_label_invariant_c2_is_not() {
        let run = |label: &dyn Fn(usize) -> String, rule: &str| -> Vec<(usize, u64)> {
            let mut blocks: Vec<(String, usize)> = (0..14).map(|q| (label(q), q)).collect();
            blocks.sort();
            let names: Vec<String> = blocks.iter().map(|b| b.0.clone()).collect();
            let stocks: Vec<(&str, u64, u64)> = blocks.iter().zip(&names).map(|(b, nm)| (nm.as_str(), 100, 150 + 13 * b.1 as u64)).collect();
            let mut st = state(stocks, rule);
            st.config.increment = 600;
            let judg: Vec<Judgement> = blocks.iter().map(|b| Judgement { block: b.0.clone(), eligible: true, no_observation: false, cost_s: Some(900.),
                score: 10. + 0.01 * b.1 as f64, se: 1. }).collect();
            let p = if rule == "C3" { rule_c3(&st, &judg, 600) } else { rule_c2(&st, &judg, 600) };
            assert_eq!(p.placed.iter().sum::<u64>() + p.pending, 600);
            let mut out: Vec<(usize, u64)> = blocks.iter().enumerate().map(|(i, b)| (b.1, p.placed[i])).collect();
            out.sort();
            out
        };
        let la = |q: usize| format!("b{q:02}");
        let lb = |q: usize| format!("z{:02}", 13 - q);
        let (a, b) = (run(&la, "C3"), run(&lb, "C3"));
        assert!(a.iter().zip(&b).all(|(x, y)| x.1.abs_diff(y.1) <= 1), "C3 label invariant: {a:?} vs {b:?}");
        assert!(a.iter().all(|x| x.1 > 0), "C3 shares the band: {a:?}");
        let (c, d) = (run(&la, "C2"), run(&lb, "C2"));
        assert!(c.iter().zip(&d).map(|(x, y)| x.1.abs_diff(y.1)).sum::<u64>() > 100, "C2 decided by labels: {c:?} vs {d:?}");
        let mut cfg = state(vec![("x", 1, 2)], "C3").config;
        cfg.adapter = "legacy".into();
        assert!(cfg.check().is_err(), "tie-band rules refused with the legacy adapter");
        cfg.adapter = "full".into();
        cfg.service = "prior:load@x".into();
        assert!(cfg.check().is_err());
        cfg.service = "prior:load@1600".into();
        assert!(cfg.check().is_ok());
    }

    #[test]
    fn init_with_step_preserves_city_and_calendar_schedule_across_fine_grids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let (matrix, _) = Matrix::load(&root.join("scenarios/v1/release_matrix.json")).expect("release_matrix");
        let case = matrix.cases.iter().find(|c| c.id == "river_weekday_s17").expect("river_weekday_s17");
        let cfg = Config {
            case: "river_weekday_s17".into(),
            adapter: "full".into(),
            rule: "A".into(),
            fixed_placements: BTreeMap::new(),
            increment: 2000,
            service: "arterial-base".into(),
            bridge_urban: false,
            tie_z: 1.0,
            road_patch: None,
        };
        assert!(init_with_step(root, &matrix, case, cfg.clone(), 0.0).is_err());
        assert!(init_with_step(root, &matrix, case, cfg.clone(), -1.25).is_err());
        let (s1, snap1, m1) = init_with_step(root, &matrix, case, cfg.clone(), 1.25).expect("1.25");
        let (s2, _snap2, m2) = init_with_step(root, &matrix, case, cfg, 0.625).expect("0.625");
        assert!(step_with_step(&matrix, case, &s1, snap1.clone(), &json!({}), 0.0).is_err());
        assert!(step_with_step(&matrix, case, &s1, snap1, &json!({}), -0.625).is_err());
        assert_eq!(s1.city_identity, s2.city_identity);
        assert_eq!(m1["calendar"]["schedule_identity"], m2["calendar"]["schedule_identity"]);
        assert_eq!(m1["static"]["step_s"], 1.25);
        assert_eq!(m2["static"]["step_s"], 0.625);
        assert_ne!(m1["static"]["identity"], m2["static"]["identity"]);
    }
}
