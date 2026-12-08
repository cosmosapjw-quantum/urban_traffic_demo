//! Frozen full-Q04 response laws and finite response accounting.
//!
//! Contract: artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json,
//! frozen by R10 commit 0b7076e9a2a57f5e67bc54a7512c53d0cd05d27b.
//! R05/R06 distinguish synthetic target calibration, observed discrepancies,
//! arithmetic enclosures and whole-city claims. This module never emits Bounded.
//!
//! The finite forward solve is a small native adaptation of VigilODE
//! eb23798283e6723ba22e7a1a414b71e26b387934,
//! crates/rodas5p-integrators/src/causal_majorant.rs,
//! blob 464022bce219bb78aa8d0973c4a1959b12315b75. It uses the same
//! nonnegative strictly causal recurrence, not an imported ODE driver.

#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub type ResponseResult<T> = Result<T, String>;
pub const DAY_S: f64 = 86_400.;
pub const EPOCH_S: f64 = 604_800.;
pub const LAB_ANCHOR_S: f64 = 43_200.;
pub const TARGET_OFFSET_S: f64 = 7_200.;
pub const GROWTH_BASE: u64 = 1_000;
pub const GROWTH_MIN: u64 = 500;
pub const GROWTH_MAX: u64 = 1_500;
pub const RATE_ABS_TOL: f64 = 1e-12;
pub const TIME_ABS_TOL_S: f64 = 1e-8;
pub const TIME_REL_TOL: f64 = 1e-12;
pub const GROWTH_ABS_TOL_PERSONS: f64 = 1e-8;
// Existing full-denominator ledger permits this absolute completed-cost-sum
// roundoff (person-seconds), not a new physical travel-time allowance.
const LEDGER_SUM_TOL_PERSON_S: f64 = 1e-7;
const EXACT_COUNT_MAX: u64 = 1_u64 << 53;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub r0: f64,
    pub alpha: f64,
    pub theta_s: f64,
    pub theta_growth_s: f64,
    pub service_anchor_s: f64,
    pub work_anchor_s: f64,
}

impl Params {
    pub fn validate(&self) -> ResponseResult<()> {
        if self.r0 != 0.15 && self.r0 != 0.4 {
            return Err("r0 must be the declared weekday 0.15 or weekend 0.4".into());
        }
        alpha_ok(self.alpha)?;
        positive(self.theta_s, "theta_s")?;
        positive(self.theta_growth_s, "theta_growth_s")?;
        physical_cost(self.service_anchor_s, "service_anchor_s")?;
        physical_cost(self.work_anchor_s, "work_anchor_s")?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum EvidenceStatus {
    Estimated,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct MemoryBudget {
    pub status: EvidenceStatus,
    pub observation_mask: Vec<bool>,
    pub total_epochs: usize,
    pub n_eff: usize,
    pub alpha: f64,
    pub initial_weight: f64,
    pub initial_weight_upper: f64,
    pub predeclared_26_observation_premise: bool,
    pub whole_city_convergence_claim: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Majorant {
    pub status: EvidenceStatus,
    pub values: Vec<f64>,
    pub arithmetic: &'static str,
    pub scope: &'static str,
    pub donor_commit: &'static str,
    pub donor_blob: &'static str,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct RateBudget {
    pub status: EvidenceStatus,
    pub memory: MemoryBudget,
    pub envelope: Majorant,
    pub units: &'static str,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ErrorEstimate {
    pub status: EvidenceStatus,
    pub value: f64,
    pub units: &'static str,
}

fn nonnegative(x: f64, name: &str) -> ResponseResult<()> {
    if !x.is_finite() || x < 0. {
        return Err(format!("{name} must be finite and nonnegative"));
    }
    Ok(())
}

fn positive(x: f64, name: &str) -> ResponseResult<()> {
    if !x.is_finite() || x <= 0. {
        return Err(format!("{name} must be finite and positive"));
    }
    Ok(())
}

fn alpha_ok(alpha: f64) -> ResponseResult<()> {
    if !alpha.is_finite() || !(0. ..=1.).contains(&alpha) {
        return Err("alpha must be finite in [0,1]".into());
    }
    Ok(())
}

fn physical_cost(x: f64, name: &str) -> ResponseResult<()> {
    nonnegative(x, name)?;
    if x > DAY_S + LEDGER_SUM_TOL_PERSON_S {
        return Err(format!("{name} exceeds the completed full-day cost domain"));
    }
    Ok(())
}

fn numeric(v: &Value, name: &str) -> ResponseResult<f64> {
    let x = v
        .as_f64()
        .ok_or_else(|| format!("{name} must be numeric"))?;
    nonnegative(x, name)?;
    Ok(x)
}

fn count(v: &Value, name: &str) -> ResponseResult<u64> {
    // Inspect an integer JSON value before conversion: 2^53+1 must not round
    // down to an apparently exact 2^53 and pass.
    if let Some(n) = v.as_u64() {
        return if n <= EXACT_COUNT_MAX {
            Ok(n)
        } else {
            Err(format!("{name} exceeds exact binary64 integer range"))
        };
    }
    let x = numeric(v, name)?;
    if x.fract() != 0. || x > EXACT_COUNT_MAX as f64 {
        return Err(format!("{name} must be an exactly representable integer"));
    }
    Ok(x as u64)
}

fn label<'a>(v: &'a Value, name: &str) -> ResponseResult<&'a str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{name} must be a nonempty string"))
}

/// Accepts a complete access record, not a day report. The parent verifies its
/// full-day/source binding. Validate all OD rows before selecting a purpose.
pub fn purpose_cost(access: &Value, purpose: &str) -> ResponseResult<Option<f64>> {
    if purpose != "service" && purpose != "work" {
        return Err("response purpose must be service or work".into());
    }
    let rows = access
        .get("full")
        .and_then(|v| v.get("choice_by_purpose_od"))
        .and_then(Value::as_array)
        .ok_or("missing or malformed full.choice_by_purpose_od")?;
    let mut seen = BTreeSet::new();
    let mut requested = 0_u64;
    let mut completed = 0_u64;
    let mut sum_cost = 0.;
    for (index, row) in rows.iter().enumerate() {
        let row = row
            .as_array()
            .filter(|r| r.len() == 6)
            .ok_or_else(|| format!("OD row {index} must have exactly six fields"))?;
        let origin = label(&row[0], "OD origin")?;
        let destination = label(&row[1], "OD destination")?;
        // Native mm.purposes stores a JSON-encoded string, e.g. "\"service\"".
        let purpose_wire = label(&row[2], "OD purpose")?;
        let g: String = serde_json::from_str(purpose_wire)
            .map_err(|_| format!("OD row {index} purpose is not a JSON-encoded string"))?;
        if g.is_empty() || !seen.insert((origin.to_owned(), destination.to_owned(), g.clone())) {
            return Err(format!(
                "OD row {index} has empty purpose or duplicate identity"
            ));
        }
        let q = count(&row[3], "OD requested")?;
        let d = count(&row[4], "OD completed")?;
        let c = numeric(&row[5], "OD completed cost sum")?;
        if d > q || (d == 0 && c != 0.) || c > d as f64 * DAY_S + LEDGER_SUM_TOL_PERSON_S {
            return Err(format!("OD row {index} has invalid completed count/cost"));
        }
        if g != purpose {
            continue;
        }
        requested = requested
            .checked_add(q)
            .filter(|x| *x <= EXACT_COUNT_MAX)
            .ok_or("purpose requested sum exceeds exact integer range")?;
        completed = completed
            .checked_add(d)
            .ok_or("purpose completed sum overflow")?;
        // Same row order and full-denominator formula as transfer::service_cost.
        sum_cost += c + (q - d) as f64 * DAY_S;
        nonnegative(sum_cost, "purpose cost sum")?;
    }
    if requested == 0 {
        return Ok(None);
    }
    if completed == 0 {
        // All-failed is a genuine worst-cost observation, never missing.
        return Ok(Some(DAY_S));
    }
    let result = sum_cost / requested as f64;
    physical_cost(result, "full-denominator purpose cost")?;
    Ok(Some(result))
}

/// Translation-invariant laboratory fit; anchors are measured city baselines.
/// A missing baseline cannot be represented by this API.
pub fn fit_params(
    r0: f64,
    service_anchor_s: f64,
    work_anchor_s: f64,
    alpha: f64,
) -> ResponseResult<Params> {
    let theta = TARGET_OFFSET_S / 3_f64.ln();
    let p = Params {
        r0,
        alpha,
        theta_s: theta,
        theta_growth_s: theta,
        service_anchor_s,
        work_anchor_s,
    };
    p.validate()?;
    Ok(p)
}

// exp(-abs(z)) avoids overflow for any admitted positive temperature. Saturated
// binary64 endpoints are allowed; they do not establish latent identifiability.
fn logistic_fraction(cost: f64, anchor: f64, theta: f64) -> f64 {
    let z = (cost - anchor) / theta;
    if z >= 0. {
        let e = (-z).exp();
        e / (1. + e)
    } else {
        1. / (1. + z.exp())
    }
}

pub fn service_propensity(cost_s: f64, p: &Params) -> ResponseResult<f64> {
    p.validate()?;
    physical_cost(cost_s, "service cost")?;
    let phi = p.r0 / 2. + p.r0 * logistic_fraction(cost_s, p.service_anchor_s, p.theta_s);
    if !phi.is_finite() || phi < p.r0 / 2. || phi > 1.5 * p.r0 {
        return Err("service propensity escaped its declared interval".into());
    }
    Ok(phi)
}

pub fn growth_continuous(work_cost_s: f64, p: &Params) -> ResponseResult<f64> {
    p.validate()?;
    physical_cost(work_cost_s, "work cost")?;
    let growth = GROWTH_BASE as f64
        * (0.5 + logistic_fraction(work_cost_s, p.work_anchor_s, p.theta_growth_s));
    if !growth.is_finite() || !(GROWTH_MIN as f64..=GROWTH_MAX as f64).contains(&growth) {
        return Err("continuous growth escaped [500,1500] persons/epoch".into());
    }
    Ok(growth)
}

pub fn update_rate(prior: f64, cost: Option<f64>, p: &Params) -> ResponseResult<f64> {
    p.validate()?;
    if !prior.is_finite() || prior < p.r0 / 2. || prior > 1.5 * p.r0 {
        return Err("prior latent service rate is outside its declared interval".into());
    }
    let Some(cost) = cost else {
        return Ok(prior);
    };
    let target = service_propensity(cost, p)?;
    let next = (1. - p.alpha) * prior + p.alpha * target;
    if !next.is_finite() || next < p.r0 / 2. || next > 1.5 * p.r0 {
        return Err("updated latent service rate escaped its declared interval".into());
    }
    Ok(next)
}

pub fn update_growth(prior: u64, cost: Option<f64>, p: &Params) -> ResponseResult<u64> {
    p.validate()?;
    if !(GROWTH_MIN..=GROWTH_MAX).contains(&prior) {
        return Err("previous requested growth is outside [500,1500]".into());
    }
    let Some(cost) = cost else {
        return Ok(prior);
    };
    let next = growth_continuous(cost, p)?.round();
    if !(GROWTH_MIN as f64..=GROWTH_MAX as f64).contains(&next) {
        return Err("rounded growth is outside [500,1500]".into());
    }
    Ok(next as u64)
}

/// Identify alpha from an off-equilibrium latent anchor experiment.
pub fn recover_alpha(r0: f64, prior: f64, next: f64) -> ResponseResult<f64> {
    positive(r0, "r0")?;
    nonnegative(prior, "prior latent rate")?;
    nonnegative(next, "next latent rate")?;
    let denominator = r0 - prior;
    if denominator == 0. {
        return Err("alpha is unidentifiable at the anchor equilibrium".into());
    }
    let alpha = (next - prior) / denominator;
    alpha_ok(alpha)?;
    Ok(alpha)
}

/// Identify an anchored response temperature from an UNROUNDED continuous
/// inner response. baseline is r0 for service or 1000 persons/epoch for growth.
pub fn recover_theta(
    baseline: f64,
    cost_s: f64,
    anchor_s: f64,
    continuous_response: f64,
) -> ResponseResult<f64> {
    positive(baseline, "response baseline")?;
    physical_cost(cost_s, "identification cost")?;
    physical_cost(anchor_s, "identification anchor")?;
    nonnegative(continuous_response, "continuous response")?;
    if continuous_response <= baseline / 2. || continuous_response >= 1.5 * baseline {
        return Err("temperature needs a strictly interior unrounded response".into());
    }
    let fraction = (continuous_response - baseline / 2.) / baseline;
    if !(0. ..1.).contains(&fraction) || fraction == 0. {
        return Err("temperature needs an interior unrounded response".into());
    }
    let logit = ((1. - fraction) / fraction).ln();
    if logit == 0. || cost_s == anchor_s {
        return Err("temperature needs a nonzero cost offset and logit".into());
    }
    let theta = (cost_s - anchor_s) / logit;
    positive(theta, "recovered temperature")?;
    Ok(theta)
}

fn time_close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TIME_ABS_TOL_S + TIME_REL_TOL * b.abs()
}

/// Native synthetic calibration/readback report. PASS applies to nominal target
/// parameters, not deliberately perturbed sensitivity parameters.
pub fn calibration_report(p: &Params) -> ResponseResult<Value> {
    p.validate()?;
    let bytes = serde_json::to_vec(p).map_err(|e| e.to_string())?;
    let restored: Params = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    restored.validate()?;
    let readback_exact = restored == *p;
    let mut lab = p.clone();
    lab.service_anchor_s = LAB_ANCHOR_S;
    lab.work_anchor_s = LAB_ANCHOR_S;
    let low = LAB_ANCHOR_S - TARGET_OFFSET_S;
    let high = LAB_ANCHOR_S + TARGET_OFFSET_S;
    let phi_low = service_propensity(low, &lab)?;
    let phi_high = service_propensity(high, &lab)?;
    let growth_low = growth_continuous(low, &lab)?;
    let growth_high = growth_continuous(high, &lab)?;
    let target_rate_residuals = [phi_low - 1.25 * p.r0, phi_high - 0.75 * p.r0];
    let target_growth_residuals = [growth_low - 1250., growth_high - 750.];
    let initial = 0.75 * p.r0;
    let anchor_next = update_rate(initial, Some(LAB_ANCHOR_S), &lab)?;
    let alpha_recovered = recover_alpha(p.r0, initial, anchor_next)?;
    let theta_recovered = recover_theta(p.r0, high, LAB_ANCHOR_S, phi_high)?;
    let theta_growth_recovered =
        recover_theta(GROWTH_BASE as f64, high, LAB_ANCHOR_S, growth_high)?;
    let q = 3_f64.sqrt();
    let offsets = [-14400., -3600., 0., 3600., 14400.];
    let analytic_ratios = [1.4, 0.5 + q / (1. + q), 1., 0.5 + 1. / (1. + q), 0.6];
    let mut heldout = Vec::new();
    let mut heldout_pass = true;
    let mut prev_phi = f64::INFINITY;
    let mut prev_growth = f64::INFINITY;
    for (offset, ratio) in offsets.into_iter().zip(analytic_ratios) {
        let cost = LAB_ANCHOR_S + offset;
        let phi = service_propensity(cost, &lab)?;
        let growth = growth_continuous(cost, &lab)?;
        let rate_residual = phi - ratio * p.r0;
        let growth_residual = growth - ratio * GROWTH_BASE as f64;
        let monotone = phi <= prev_phi && growth <= prev_growth;
        heldout_pass &= monotone
            && rate_residual.abs() <= RATE_ABS_TOL
            && growth_residual.abs() <= GROWTH_ABS_TOL_PERSONS;
        heldout.push(json!({
            "cost_s":cost, "offset_s":offset, "propensity":phi,
            "analytic_propensity":ratio*p.r0, "rate_residual":rate_residual,
            "growth_continuous_persons":growth,
            "analytic_growth_persons":ratio*GROWTH_BASE as f64,
            "growth_residual_persons":growth_residual,
            "growth_requested":update_growth(GROWTH_BASE,Some(cost),&lab)?,
            "next_rate_from_r0":update_rate(p.r0,Some(cost),&lab)?,
            "monotone":monotone
        }));
        prev_phi = phi;
        prev_growth = growth;
    }
    let mut rounded_alternative = lab.clone();
    rounded_alternative.theta_growth_s *= 1.00001;
    let rounded_nonidentifiable = update_growth(GROWTH_BASE, Some(low), &lab)?
        == update_growth(GROWTH_BASE, Some(low), &rounded_alternative)?
        && update_growth(GROWTH_BASE, Some(high), &lab)?
            == update_growth(GROWTH_BASE, Some(high), &rounded_alternative)?
        && (growth_continuous(low, &rounded_alternative)? - growth_low).abs()
            > GROWTH_ABS_TOL_PERSONS;
    let cap = 80_f64;
    let capped_a = (1000_f64 * 0.1).round().min(cap);
    let capped_b = (1000_f64 * 0.2).round().min(cap);
    let cap_nonidentifiable = capped_a == capped_b;
    let pass = readback_exact
        && target_rate_residuals
            .iter()
            .all(|e| e.abs() <= RATE_ABS_TOL)
        && target_growth_residuals
            .iter()
            .all(|e| e.abs() <= GROWTH_ABS_TOL_PERSONS)
        && (p.alpha - 0.5).abs() <= RATE_ABS_TOL
        && (alpha_recovered - p.alpha).abs() <= RATE_ABS_TOL
        && time_close(theta_recovered, p.theta_s)
        && time_close(theta_growth_recovered, p.theta_growth_s)
        && heldout_pass
        && rounded_nonidentifiable
        && cap_nonidentifiable
        && update_growth(GROWTH_BASE, Some(low), &lab)? == 1250
        && update_growth(GROWTH_BASE, Some(high), &lab)? == 750;
    Ok(json!({
        "schema":"metroflow-full-q04-synthetic-calibration-v1",
        "status":if pass {"PASS_SYNTHETIC_TARGETS"} else {"FAIL_SYNTHETIC_TARGETS"},
        "pass":pass, "params":p, "params_readback":restored,
        "params_readback_exact":readback_exact,
        "laboratory_anchor_s":LAB_ANCHOR_S,
        "external_data_learning":false,
        "target_quantity":"continuous inner propensity and continuous growth; integers are realization checks",
        "target_rate_residuals":target_rate_residuals,
        "target_growth_residuals_persons":target_growth_residuals,
        "recovered":{"alpha":alpha_recovered,"theta_s":theta_recovered,
            "theta_growth_s":theta_growth_recovered},
        "heldout":heldout,
        "rounded_growth_nonidentifiability":rounded_nonidentifiable,
        "capped_service_nonidentifiability":cap_nonidentifiable,
        "tolerances":{"rate_absolute":RATE_ABS_TOL,"time_absolute_s":TIME_ABS_TOL_S,
            "time_relative":TIME_REL_TOL,
            "growth_continuous_absolute_persons":GROWTH_ABS_TOL_PERSONS,
            "integer_count":"exact"}
    }))
}

// These outward operations require ordinary IEEE-754 binary64 evaluation with
// gradual underflow and no fast-math. Seeds/gains are still external estimates.
fn next_up_nonnegative(x: f64) -> ResponseResult<f64> {
    nonnegative(x, "outward operand")?;
    let up = if x == 0. {
        f64::from_bits(1)
    } else {
        f64::from_bits(x.to_bits() + 1)
    };
    if !up.is_finite() {
        return Err("outward arithmetic overflow".into());
    }
    Ok(up)
}

fn add_up(a: f64, b: f64) -> ResponseResult<f64> {
    nonnegative(a, "add operand")?;
    nonnegative(b, "add operand")?;
    if a == 0. {
        return Ok(b);
    }
    if b == 0. {
        return Ok(a);
    }
    next_up_nonnegative(a + b)
}

fn mul_up(a: f64, b: f64) -> ResponseResult<f64> {
    nonnegative(a, "multiply operand")?;
    nonnegative(b, "multiply operand")?;
    if a == 0. || b == 0. {
        return Ok(0.);
    }
    next_up_nonnegative(a * b)
}

fn upper_beta(alpha: f64) -> ResponseResult<f64> {
    alpha_ok(alpha)?;
    if alpha == 0. {
        return Ok(1.);
    }
    if alpha == 1. {
        return Ok(0.);
    }
    Ok(next_up_nonnegative(1. - alpha)?.min(1.))
}

pub fn memory_budget(observation_mask: &[bool], alpha: f64) -> ResponseResult<MemoryBudget> {
    alpha_ok(alpha)?;
    let beta = 1. - alpha;
    let beta_upper = upper_beta(alpha)?;
    let mut weight = 1.;
    let mut weight_upper = 1.;
    let mut n_eff = 0;
    for &observed in observation_mask {
        if observed {
            n_eff += 1;
            weight *= beta;
            weight_upper = mul_up(weight_upper, beta_upper)?.min(1.);
        }
    }
    Ok(MemoryBudget {
        status: EvidenceStatus::Estimated,
        observation_mask: observation_mask.to_vec(),
        total_epochs: observation_mask.len(),
        n_eff,
        alpha,
        initial_weight: weight,
        initial_weight_upper: weight_upper,
        predeclared_26_observation_premise: n_eff >= 26 && alpha >= 0.25,
        whole_city_convergence_claim: false,
    })
}

/// Solve E_i = seed_i + sum_{j<i} H_ij E_j with outward nonnegative operations.
/// lower is a full square matrix; its diagonal and upper triangle must be zero.
/// Estimated is deliberate: this algebra cannot establish physical input bounds.
pub fn finite_causal_majorant(seed: &[f64], lower: &[Vec<f64>]) -> ResponseResult<Majorant> {
    let n = seed.len();
    if lower.len() != n || lower.iter().any(|r| r.len() != n) {
        return Err("causal matrix must be square and match seed length".into());
    }
    for (i, row) in lower.iter().enumerate() {
        nonnegative(seed[i], "causal seed")?;
        for (j, &h) in row.iter().enumerate() {
            nonnegative(h, "causal coefficient")?;
            if j >= i && h != 0. {
                return Err("causal matrix must be strictly lower triangular".into());
            }
        }
    }
    let mut values = Vec::with_capacity(n);
    for (i, row) in lower.iter().enumerate() {
        let mut total = seed[i];
        for j in 0..i {
            total = add_up(total, mul_up(row[j], values[j])?)?;
        }
        values.push(total);
    }
    Ok(Majorant {
        status: EvidenceStatus::Estimated,
        values,
        arithmetic: "nonnegative outward next-representable operations; IEEE binary64 premises",
        scope: "finite causal algebra; caller-supplied seeds/gains are not physical certificates",
        donor_commit: "eb23798283e6723ba22e7a1a414b71e26b387934",
        donor_blob: "464022bce219bb78aa8d0973c4a1959b12315b75",
    })
}

/// Paired rate envelope for identical parameters and observation masks.
/// None is a shared missing observation, whose copied value has zero defect.
/// A sampled cost discrepancy remains Estimated, even with outward arithmetic.
pub fn rate_error_budget(
    initial_error: f64,
    cost_discrepancies_s: &[Option<f64>],
    local_defects: &[f64],
    p: &Params,
) -> ResponseResult<RateBudget> {
    p.validate()?;
    nonnegative(initial_error, "initial rate error")?;
    if local_defects.len() != cost_discrepancies_s.len() {
        return Err("cost discrepancies and local defects must have equal length".into());
    }
    let n = cost_discrepancies_s.len() + 1;
    let mut seed = vec![0.; n];
    let mut lower = vec![vec![0.; n]; n];
    let mut mask = Vec::with_capacity(n - 1);
    seed[0] = initial_error;
    // The exact binary64 inputs define r0/theta; one upward step encloses the
    // division. Multiplication by four is exact unless it overflows.
    let denominator = 4. * p.theta_s;
    if !denominator.is_finite() || denominator == 0. {
        return Err("rate slope denominator cannot be represented".into());
    }
    let slope_upper = next_up_nonnegative(p.r0 / denominator)?;
    for (i, (&cost, &defect)) in cost_discrepancies_s.iter().zip(local_defects).enumerate() {
        nonnegative(defect, "local rate defect")?;
        if let Some(cost) = cost {
            nonnegative(cost, "cost discrepancy seconds")?;
            let forcing = mul_up(p.alpha, mul_up(slope_upper, cost)?)?;
            seed[i + 1] = add_up(forcing, defect)?;
            lower[i + 1][i] = upper_beta(p.alpha)?;
            mask.push(true);
        } else {
            if defect != 0. {
                return Err(
                    "missing observation is an exact copy and needs zero local defect".into(),
                );
            }
            lower[i + 1][i] = 1.;
            mask.push(false);
        }
    }
    Ok(RateBudget {
        status: EvidenceStatus::Estimated,
        memory: memory_budget(&mask, p.alpha)?,
        envelope: finite_causal_majorant(&seed, &lower)?,
        units: "dimensionless latent participation fraction",
    })
}

/// Same-mask observed-step rounded-growth discrepancy estimate. For a shared
/// missing work observation, propagate the previous integer discrepancy instead.
pub fn growth_error_bound(
    work_cost_difference_s: f64,
    arithmetic_error_sum_persons: f64,
    p: &Params,
) -> ResponseResult<ErrorEstimate> {
    p.validate()?;
    nonnegative(work_cost_difference_s, "work cost difference seconds")?;
    nonnegative(
        arithmetic_error_sum_persons,
        "growth arithmetic error persons",
    )?;
    let denominator = 4. * p.theta_growth_s;
    if !denominator.is_finite() || denominator == 0. {
        return Err("growth slope denominator cannot be represented".into());
    }
    let slope = next_up_nonnegative(GROWTH_BASE as f64 / denominator)?;
    let value = add_up(
        add_up(mul_up(slope, work_cost_difference_s)?, 1.)?,
        arithmetic_error_sum_persons,
    )?;
    Ok(ErrorEstimate {
        status: EvidenceStatus::Estimated,
        value,
        units: "persons per slow epoch",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Params {
        fit_params(0.15, LAB_ANCHOR_S, LAB_ANCHOR_S, 0.5).unwrap()
    }

    fn near_rate(a: f64, b: f64) {
        assert!(
            (a - b).abs() <= RATE_ABS_TOL,
            "{a} != {b} participation fraction"
        );
    }

    fn near_growth(a: f64, b: f64) {
        assert!(
            (a - b).abs() <= GROWTH_ABS_TOL_PERSONS,
            "{a} != {b} persons"
        );
    }

    fn access(rows: Value) -> Value {
        json!({"full":{"choice_by_purpose_od":rows}})
    }

    #[test]
    fn nominal_calibration_and_json_readback_have_dimensioned_tolerances() {
        for r0 in [0.15, 0.4] {
            let p = fit_params(r0, 3000., 9000., 0.5).unwrap();
            let report = calibration_report(&p).unwrap();
            assert_eq!(report["status"], "PASS_SYNTHETIC_TARGETS");
            assert_eq!(report["pass"], true);
            assert_eq!(report["params_readback_exact"], true);
            assert!(time_close(p.theta_s, 7200. / 3_f64.ln()));
            assert_eq!(p.theta_s, p.theta_growth_s);
            assert_eq!(report["heldout"].as_array().unwrap().len(), 5);
            let mut wire = serde_json::to_value(&p).unwrap();
            wire["unknown_parameter"] = json!(1);
            assert!(serde_json::from_value::<Params>(wire).is_err());
        }
    }

    #[test]
    fn heldout_responses_and_one_step_targets_are_distinct() {
        let p = params();
        near_rate(service_propensity(36000., &p).unwrap(), 1.25 * p.r0);
        near_rate(update_rate(p.r0, Some(36000.), &p).unwrap(), 1.125 * p.r0);
        near_rate(service_propensity(50400., &p).unwrap(), 0.75 * p.r0);
        near_rate(update_rate(p.r0, Some(50400.), &p).unwrap(), 0.875 * p.r0);
        near_growth(growth_continuous(36000., &p).unwrap(), 1250.);
        near_growth(growth_continuous(50400., &p).unwrap(), 750.);
        assert_eq!(update_growth(1000, Some(36000.), &p).unwrap(), 1250);
        assert_eq!(update_growth(1000, Some(50400.), &p).unwrap(), 750);
        let low = service_propensity(28800., &p).unwrap();
        let high = service_propensity(57600., &p).unwrap();
        near_rate(low, 1.4 * p.r0);
        near_rate(high, 0.6 * p.r0);
    }

    #[test]
    fn temperature_and_alpha_recovery_require_nondegenerate_latent_data() {
        let p = params();
        let prior = 0.75 * p.r0;
        let next = update_rate(prior, Some(LAB_ANCHOR_S), &p).unwrap();
        near_rate(recover_alpha(p.r0, prior, next).unwrap(), p.alpha);
        assert!(recover_alpha(p.r0, p.r0, p.r0).is_err());
        let phi = service_propensity(50400., &p).unwrap();
        assert!(time_close(
            recover_theta(p.r0, 50400., LAB_ANCHOR_S, phi).unwrap(),
            p.theta_s
        ));
        assert!(recover_theta(p.r0, LAB_ANCHOR_S, LAB_ANCHOR_S, p.r0).is_err());
        assert!(recover_theta(p.r0, 50400., LAB_ANCHOR_S, p.r0 / 2.).is_err());
        assert!(recover_theta(p.r0, 50400., LAB_ANCHOR_S, 1.5 * p.r0).is_err());
    }

    #[test]
    fn rounded_growth_targets_and_capped_service_do_not_identify_latent_parameters() {
        let p = params();
        let mut different = p.clone();
        different.theta_growth_s *= 1.00001;
        for cost in [36000., 50400.] {
            assert_eq!(
                update_growth(1000, Some(cost), &p).unwrap(),
                update_growth(1000, Some(cost), &different).unwrap()
            );
            assert!(
                (growth_continuous(cost, &p).unwrap()
                    - growth_continuous(cost, &different).unwrap())
                .abs()
                    > GROWTH_ABS_TOL_PERSONS
            );
        }
        let capped = |r: f64| (1000. * r).round().min(80.);
        assert_eq!(capped(0.1), capped(0.2));
        assert_ne!(0.1_f64.to_bits(), 0.2_f64.to_bits());
    }

    #[test]
    fn full_denominator_cost_matches_existing_service_formula() {
        let a = access(json!([
            ["a", "b", "\"service\"", 4., 2., 600.],
            ["c", "b", "\"service\"", 2., 2., 1000.],
            ["a", "b", "\"work\"", 5., 1., 300.]
        ]));
        let cost = purpose_cost(&a, "service").unwrap().unwrap();
        let existing = super::super::transfer::service_cost(&a).unwrap().unwrap();
        assert_eq!(cost.to_bits(), existing.to_bits());
        assert!((cost - (1600. + 2. * DAY_S) / 6.).abs() <= TIME_ABS_TOL_S);
        assert_eq!(
            purpose_cost(&a, "work").unwrap(),
            Some((300. + 4. * DAY_S) / 5.)
        );
    }

    #[test]
    fn all_failed_is_observed_while_zero_requests_are_missing() {
        let failed = access(json!([["a", "b", "\"service\"", 3, 0, 0.]]));
        assert_eq!(purpose_cost(&failed, "service").unwrap(), Some(DAY_S));
        assert_eq!(purpose_cost(&failed, "work").unwrap(), None);
        let empty = access(json!([]));
        assert_eq!(purpose_cost(&empty, "service").unwrap(), None);
        let zero = access(json!([["a", "b", "\"work\"", 0, 0, 0.]]));
        assert_eq!(purpose_cost(&zero, "work").unwrap(), None);
        let p = params();
        assert_eq!(
            update_rate(0.12, None, &p).unwrap().to_bits(),
            0.12_f64.to_bits()
        );
        assert_eq!(update_growth(875, None, &p).unwrap(), 875);
        assert_ne!(update_growth(1000, Some(DAY_S), &p).unwrap(), 1000);
    }

    #[test]
    fn malformed_or_nonphysical_ledger_never_becomes_missing() {
        for a in [
            json!({}),
            json!({"full":{}}),
            access(json!(null)),
            access(json!({})),
        ] {
            assert!(purpose_cost(&a, "service").is_err());
        }
        let good = json!(["a", "b", "\"service\"", 2, 1, 100.]);
        for (index, bad) in [
            (0, json!("")),
            (2, json!("service")),
            (3, json!(-1)),
            (3, json!(1.5)),
            (3, json!(9007199254740993_u64)),
            (4, json!(3)),
            (4, json!(-1)),
            (5, json!(-1.)),
            (5, json!(DAY_S + 1.)),
            (5, Value::Null),
        ] {
            let mut row = good.clone();
            row[index] = bad;
            assert!(purpose_cost(&access(json!([row])), "service").is_err());
        }
        assert!(purpose_cost(
            &access(json!([["a", "b", "\"service\"", 2, 0, 1e-9]])),
            "service"
        )
        .is_err());
        assert!(purpose_cost(&access(json!([good.clone(), good])), "service").is_err());
        assert!(purpose_cost(
            &access(json!([["a", "b", "\"work\"", 2, 1, -1.]])),
            "service"
        )
        .is_err());
        assert!(
            purpose_cost(&access(json!([["a", "b", "\"service\"", 1, 1]])), "service").is_err()
        );
        assert!(purpose_cost(&access(json!([])), "invalid").is_err());
    }

    #[test]
    fn response_validation_rejects_nonfinite_negative_and_invalid_domains() {
        let p = params();
        for cost in [f64::NAN, f64::INFINITY, -1., DAY_S + 1.] {
            assert!(service_propensity(cost, &p).is_err());
            assert!(growth_continuous(cost, &p).is_err());
        }
        assert!(fit_params(0.16, 1., 1., 0.5).is_err());
        assert!(fit_params(0.15, -1., 1., 0.5).is_err());
        assert!(fit_params(0.15, 1., f64::NAN, 0.5).is_err());
        for alpha in [-0.1, 1.1, f64::NAN] {
            assert!(fit_params(0.15, 1., 1., alpha).is_err());
        }
        for theta in [0., -1., f64::NAN, f64::INFINITY] {
            let mut q = p.clone();
            q.theta_s = theta;
            assert!(q.validate().is_err());
        }
        assert!(update_rate(0.01, None, &p).is_err());
        assert!(update_growth(499, None, &p).is_err());
        assert!(update_growth(1501, Some(1.), &p).is_err());
    }

    #[test]
    fn sensitivity_and_saturation_stay_bounded_without_nominal_fit_claims() {
        for r0 in [0.15, 0.4] {
            for alpha in [0., 0.25, 0.5, 0.75, 1.] {
                let p = fit_params(r0, 0., DAY_S, alpha).unwrap();
                for cost in [0., 3600., DAY_S] {
                    for prior in [r0 / 2., r0, 1.5 * r0] {
                        let next = update_rate(prior, Some(cost), &p).unwrap();
                        assert!((r0 / 2. ..=1.5 * r0).contains(&next));
                    }
                    assert!((500..=1500).contains(&update_growth(1000, Some(cost), &p).unwrap()));
                }
            }
        }
        let mut p = params();
        p.theta_s *= 2.;
        assert_eq!(calibration_report(&p).unwrap()["pass"], false);
        p.theta_s = f64::MIN_POSITIVE;
        p.theta_growth_s = f64::MIN_POSITIVE;
        assert!(service_propensity(0., &p).unwrap().is_finite());
        assert_eq!(update_growth(1000, Some(0.), &p).unwrap(), 1500);
        assert_eq!(update_growth(1000, Some(DAY_S), &p).unwrap(), 500);
    }

    #[test]
    fn held_input_trajectory_has_ordered_memory_and_missing_freezes() {
        let p = params();
        let target = service_propensity(36000., &p).unwrap();
        let start = 0.1;
        let mut r = start;
        for n in 1_i32..=12 {
            r = update_rate(r, Some(36000.), &p).unwrap();
            near_rate(r, target + 0.5_f64.powi(n) * (start - target));
        }
        let missing = update_rate(r, None, &p).unwrap();
        assert_eq!(missing.to_bits(), r.to_bits());
        let ab = update_rate(
            update_rate(p.r0, Some(36000.), &p).unwrap(),
            Some(50400.),
            &p,
        )
        .unwrap();
        let ba = update_rate(
            update_rate(p.r0, Some(50400.), &p).unwrap(),
            Some(36000.),
            &p,
        )
        .unwrap();
        assert!((ab - ba).abs() > RATE_ABS_TOL);
    }

    #[test]
    fn memory_counts_observations_and_preserves_declared_horizon_premise() {
        let m = memory_budget(&[true; 12], 0.5).unwrap();
        assert_eq!(m.initial_weight, 1. / 4096.);
        assert_eq!(m.n_eff, 12);
        assert!(m.initial_weight_upper >= m.initial_weight);
        let mut mask = vec![true; 26];
        let m26 = memory_budget(&mask, 0.25).unwrap();
        assert!(m26.initial_weight_upper < 1e-3);
        assert!(m26.predeclared_26_observation_premise);
        mask[3] = false;
        let missing = memory_budget(&mask, 0.25).unwrap();
        assert_eq!(missing.n_eff, 25);
        assert!(!missing.predeclared_26_observation_premise);
        let m0 = memory_budget(&[false; 26], 0.5).unwrap();
        assert_eq!(m0.initial_weight, 1.);
        assert_eq!(m0.n_eff, 0);
        assert!(!m0.whole_city_convergence_claim);
        assert_eq!(memory_budget(&[], 0.5).unwrap().initial_weight, 1.);
    }

    #[test]
    fn finite_causal_solve_encloses_exact_dyadic_fixture_without_contraction() {
        let h = vec![vec![0., 0., 0.], vec![2., 0., 0.], vec![0.25, 3., 0.]];
        let m = finite_causal_majorant(&[0.125, 0.0625, 0.03125], &h).unwrap();
        let exact = [0.125, 0.3125, 1.];
        for (&upper, &answer) in m.values.iter().zip(&exact) {
            assert!(upper >= answer);
            assert!(upper - answer < 1e-12);
        }
        assert_eq!(m.status, EvidenceStatus::Estimated);
        assert_eq!(serde_json::to_value(&m).unwrap()["status"], "Estimated");
        let zero = finite_causal_majorant(&[0., 0.], &[vec![0., 0.], vec![2., 0.]]).unwrap();
        assert_eq!(zero.values, vec![0., 0.]);
        assert!(finite_causal_majorant(&[], &[]).unwrap().values.is_empty());
    }

    #[test]
    fn causal_validation_rejects_future_edges_nan_negative_and_overflow() {
        assert!(finite_causal_majorant(&[1.], &[]).is_err());
        assert!(finite_causal_majorant(&[1.], &[vec![0., 0.]]).is_err());
        assert!(finite_causal_majorant(&[1.], &[vec![1.]]).is_err());
        assert!(finite_causal_majorant(&[1., 1.], &[vec![0., 1.], vec![0., 0.]]).is_err());
        for bad in [-1., f64::NAN, f64::INFINITY] {
            assert!(finite_causal_majorant(&[bad], &[vec![0.]]).is_err());
            assert!(finite_causal_majorant(&[1., 1.], &[vec![0., 0.], vec![bad, 0.]]).is_err());
        }
        assert!(finite_causal_majorant(&[f64::MAX, 1.], &[vec![0., 0.], vec![2., 0.]]).is_err());
        assert_eq!(mul_up(0., f64::MAX).unwrap(), 0.);
        assert!(mul_up(f64::from_bits(1), 0.5).unwrap() > 0.);
    }

    #[test]
    fn rate_budget_propagates_cost_and_roundoff_with_shared_missing_mask() {
        let mut p = params();
        p.theta_s = 7200.;
        let budget = rate_error_budget(0., &[Some(60.); 4], &[0.; 4], &p).unwrap();
        let exact = [0., 1. / 6400., 3. / 12800., 7. / 25600., 3. / 10240.];
        for (&upper, &answer) in budget.envelope.values.iter().zip(&exact) {
            assert!(upper >= answer);
            assert!(upper - answer < RATE_ABS_TOL);
        }
        let mixed =
            rate_error_budget(0.01, &[None, Some(60.), None], &[0., 1e-10, 0.], &p).unwrap();
        assert!(mixed.envelope.values[1] >= 0.01);
        assert_eq!(mixed.memory.n_eff, 1);
        assert!(mixed.envelope.values[3] >= mixed.envelope.values[2]);
        assert!(rate_error_budget(0., &[None], &[1e-10], &p).is_err());
        assert!(rate_error_budget(0., &[Some(1.)], &[], &p).is_err());
        assert!(rate_error_budget(-1., &[], &[], &p).is_err());
    }

    #[test]
    fn growth_discrepancy_includes_integerization_and_arithmetic_terms() {
        let p = params();
        let d = 60.;
        let bound = growth_error_bound(d, 0., &p).unwrap();
        let exact = GROWTH_BASE as f64 / (4. * p.theta_growth_s) * d + 1.;
        assert!(bound.value >= exact);
        assert!(bound.value - exact < GROWTH_ABS_TOL_PERSONS);
        let ga = update_growth(1000, Some(LAB_ANCHOR_S), &p).unwrap();
        let gb = update_growth(1000, Some(LAB_ANCHOR_S + d), &p).unwrap();
        assert!((ga.abs_diff(gb) as f64) <= bound.value);
        assert_eq!(bound.status, EvidenceStatus::Estimated);
        assert!(growth_error_bound(-1., 0., &p).is_err());
    }
}
