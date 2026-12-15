//! Native bounded G04 experiments; OVM and passive AKM response are distinct.
use metroflow_headless::{
    active_kinetic::{Mobility, Rates},
    gap_clock::gap_hazard,
    pair_dynamics::{
        self as pair, Diagnostics, Eigenmode, Leader, Params, Result, Scenario, State, SCENARIOS,
        STEPS,
    },
};
use serde_json::{json, Value};

fn diagnostic(nu: f64) -> Mobility {
    let p = 0.4 / (0.4 + nu);
    Mobility { p, u: p }
}
fn rates(nu: f64) -> Rates {
    Rates {
        alpha: 0.4,
        nu,
        tau: 2.,
        target: 1.,
    }
}
fn sample(
    y: &State,
    p: Params,
    leader: Leader,
    t: f64,
    driven: Mobility,
    frozen: Mobility,
) -> Result<Value> {
    Ok(
        json!({"time_s":t,"state":y,"observables":pair::observables(y,p,leader)?,
        "first_gap_mode":pair::first_mode(&y.h_m),"passive_dynamic":driven,"passive_frozen":frozen}),
    )
}
fn run_case(s: Scenario, leader: Leader, dt: f64, p: Params) -> Result<Value> {
    let mut y = s.initial();
    let expected = y.h_m.iter().sum();
    let mut check = Diagnostics::from_state(&y, p, expected)?;
    let mut o = pair::observables(&y, p, leader)?;
    let eta = o.gap_variance_m2.sqrt() / o.g_m;
    let phi = p.ell_m / (p.ell_m + o.g_m);
    let static_nu = gap_hazard(phi, eta, 0., 0.8).map_err(|e| e.to_string())?;
    let mut driven = diagnostic(o.hazard_per_s);
    let mut frozen = diagnostic(static_nu);
    let mut samples = vec![sample(&y, p, leader, 0., driven, frozen)?];
    let steps = (20. / dt) as usize;
    let stride = (1. / dt) as usize;
    for i in 1..=steps {
        let (next, c) = pair::ssprk2(&y, p, leader, dt, expected)?;
        check.include(c);
        let new_o = pair::observables(&next, p, leader)?;
        driven = driven
            .advance(rates((o.hazard_per_s + new_o.hazard_per_s) / 2.), dt)
            .map_err(|e| e.to_string())?;
        frozen = frozen
            .advance(rates(static_nu), dt)
            .map_err(|e| e.to_string())?;
        y = next;
        o = new_o;
        if i % stride == 0 {
            samples.push(sample(&y, p, leader, i as f64 * dt, driven, frozen)?);
        }
    }
    Ok(
        json!({"status":"EXECUTED_FOR_RESEARCH","scenario":s,"leader":leader,"dt_s":dt,"n":y.h_m.len(),
        "time_s":20.,"initial_eta":eta,"static_hazard_per_s":static_nu,"expected_gap_sum_m":expected,
        "diagnostics":check,"samples":samples}),
    )
}
fn run_mode(m: usize, dt: f64, p: Params) -> Result<Value> {
    let e = Eigenmode::new(p, 32, m)?;
    let mut y = e.state(p, 0.);
    let expected = y.h_m.iter().sum();
    let mut d = Diagnostics::from_state(&y, p, expected)?;
    for _ in 0..(8. / dt) as usize {
        let (next, c) = pair::ssprk2(&y, p, Leader::Ordered, dt, expected)?;
        y = next;
        d.include(c);
    }
    let exact = e.state(p, 8.);
    let eh = y
        .h_m
        .iter()
        .zip(&exact.h_m)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max);
    let ev = y
        .v_mps
        .iter()
        .zip(&exact.v_mps)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max);
    Ok(
        json!({"status":"EXECUTED_FOR_RESEARCH","mode":m,"dt_s":dt,"time_s":8.,"eigenmode":e,
        "max_h_error_m":eh,"max_v_error_mps":ev,"scaled_max_error":eh.max(ev),"diagnostics":d,
        "final_state":y,"exact_final_state":exact}),
    )
}
fn run() -> Result<Value> {
    let p = Params::default();
    let mut cases = Vec::new();
    for s in SCENARIOS {
        for leader in [Leader::Ordered, Leader::Annealed] {
            for dt in STEPS {
                cases.push(run_case(s,leader,dt,p).unwrap_or_else(|err|json!({"status":"BLOCKED","scenario":s,"leader":leader,"dt_s":dt,"error":err})));
            }
        }
    }
    let mut modes = Vec::new();
    for m in [1, 4, 8] {
        for dt in STEPS {
            modes.push(
                run_mode(m, dt, p).unwrap_or_else(
                    |err| json!({"status":"BLOCKED","mode":m,"dt_s":dt,"error":err}),
                ),
            );
        }
    }
    let count = cases
        .iter()
        .chain(&modes)
        .filter(|x| x["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    let summary = if count == 52 {
        summarize(&cases, &modes)?
    } else {
        Value::Null
    };
    Ok(
        json!({"schema":"metroflow_akm2_g04_v0","model_identity":"akm2-g04-ordered-pair-v0",
        "scope":"finite source-free periodic OVM and noncausal annealed comparator; passive AKM hazard response, not coupled city or release",
        "status":if count==52{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "params":p,"reached_cases":count,"trajectories":cases,"mode_cases":modes,
        "long_wave_speed_mps":-p.ell_m/p.target_s,"summary":summary}),
    )
}
fn main() -> std::result::Result<(), String> {
    println!(
        "{}",
        serde_json::to_string(&run()?).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn number(x: &Value, p: &str) -> Result<f64> {
    x.pointer(p)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("missing metric {p}"))
}
fn state_gap(a: &Value, b: &Value, key: &str) -> Result<f64> {
    let a = a
        .pointer(key)
        .and_then(Value::as_array)
        .ok_or("missing state array")?;
    let b = b
        .pointer(key)
        .and_then(Value::as_array)
        .ok_or("missing state array")?;
    if a.len() != b.len() || a.is_empty() {
        return Err("incomparable state shape".into());
    }
    let mut e = 0f64;
    for (x, y) in a.iter().zip(b) {
        let x = x.as_f64().ok_or("bad state coordinate")?;
        let y = y.as_f64().ok_or("bad state coordinate")?;
        if !x.is_finite() || !y.is_finite() {
            return Err("nonfinite state coordinate".into());
        }
        e = e.max((x - y).abs());
    }
    Ok(e)
}
fn summarize(cases: &[Value], modes: &[Value]) -> Result<Value> {
    let mut refinements = Vec::new();
    let mut mode_orders = Vec::new();
    let mut endpoints = Vec::new();
    let mut witnesses = Vec::new();
    let mut fine_error = 0f64;
    let mut min_order = f64::INFINITY;
    let find = |s: &str, l: &str, h: f64| -> Result<&Value> {
        let x = cases
            .iter()
            .filter(|r| r["scenario"] == s && r["leader"] == l && r["dt_s"].as_f64() == Some(h))
            .collect::<Vec<_>>();
        if x.len() != 1 {
            return Err("ambiguous trajectory scope".into());
        }
        Ok(x[0])
    };
    for s in ["Alternating", "Clustered", "Swapped", "Cosine", "Pulse"] {
        for l in ["Ordered", "Annealed"] {
            let c = find(s, l, 0.125)?;
            let f = find(s, l, 0.0625)?;
            let cs = c["samples"].as_array().ok_or("coarse samples")?;
            let fs = f["samples"].as_array().ok_or("fine samples")?;
            if cs.len() != 21 || fs.len() != 21 {
                return Err("incomparable samples".into());
            }
            let (mut eh, mut ev) = (0f64, 0f64);
            for (a, b) in cs.iter().zip(fs) {
                if a["time_s"] != b["time_s"] {
                    return Err("sample clock mismatch".into());
                }
                eh = eh.max(state_gap(a, b, "/state/h_m")?);
                ev = ev.max(state_gap(a, b, "/state/v_mps")?);
            }
            refinements.push(json!({"scenario":s,"leader":l,"dt_s":[0.125,0.0625],"max_sampled_gap_difference_m":eh,"max_sampled_velocity_difference_mps":ev}));
            let a = &fs[0];
            let b = &fs[20];
            endpoints.push(json!({"scenario":s,"leader":l,
                "initial_variance_m2":number(a,"/observables/gap_variance_m2")?,
                "final_variance_m2":number(b,"/observables/gap_variance_m2")?,
                "initial_empirical_hazard_per_s":number(a,"/observables/hazard_per_s")?,
                "final_empirical_hazard_per_s":number(b,"/observables/hazard_per_s")?,
                "fixed_eta_hazard_per_s":number(f,"/static_hazard_per_s")?,
                "initial_passive_dynamic_u":number(a,"/passive_dynamic/u")?,
                "final_passive_dynamic_u":number(b,"/passive_dynamic/u")?,
                "final_passive_frozen_u":number(b,"/passive_frozen/u")?,
                "initial_density_veh_per_m":number(a,"/observables/density_veh_per_m")?,
                "final_density_veh_per_m":number(b,"/observables/density_veh_per_m")?,
                "mode_at_8s":fs[8]["first_gap_mode"]}));
            if s != "Cosine" && s != "Pulse" {
                witnesses.push(json!({"scenario":s,"leader":l,"initial_variance_rate_m2_per_s":number(a,"/observables/gap_variance_rate_m2_per_s")?,
                    "initial_hazard_rate_per_s2":number(a,"/observables/hazard_rate_per_s2")?,"initial_neighbor_gap_cov_m2":a["observables"]["neighbor_gap_cov_m2"]}));
            }
        }
    }
    for m in [1, 4, 8] {
        let mut errors = Vec::new();
        let mut phase = 0.;
        for h in STEPS {
            let xs = modes
                .iter()
                .filter(|r| r["mode"] == m && r["dt_s"].as_f64() == Some(h))
                .collect::<Vec<_>>();
            if xs.len() != 1 {
                return Err("mode scope mismatch".into());
            }
            errors.push(number(xs[0], "/scaled_max_error")?);
            phase = number(xs[0], "/eigenmode/phase_speed_mps")?;
        }
        let a = errors[2];
        let b = errors[3];
        if a < 1e-12 || b < 1e-12 {
            return Err("error floor in predeclared mode fixture".into());
        }
        let order = (a / b).log2();
        fine_error = fine_error.max(b);
        min_order = min_order.min(order);
        mode_orders.push(json!({"mode":m,"dt_s":STEPS,"scaled_errors":errors,"finest_order":order,"phase_speed_mps":phase}));
    }
    let mut min_gap = f64::INFINITY;
    let mut min_slack = f64::INFINITY;
    let mut max_gap_err = 0f64;
    let mut max_accel = 0f64;
    for r in cases.iter().chain(modes) {
        min_gap = min_gap.min(number(r, "/diagnostics/min_gap_m")?);
        min_slack = min_slack.min(number(r, "/diagnostics/min_slack_m")?);
        max_gap_err = max_gap_err.max(number(r, "/diagnostics/max_gap_sum_error_m")?);
        max_accel = max_accel.max(number(r, "/diagnostics/max_abs_accel_mps2")?);
    }
    let cos_o = find("Cosine", "Ordered", 0.0625)?;
    let cos_a = find("Cosine", "Annealed", 0.0625)?;
    let sine_o = number(cos_o, "/samples/8/first_gap_mode/1")?;
    let sine_a = number(cos_a, "/samples/8/first_gap_mode/1")?;
    Ok(
        json!({"scope":"finite time-step experiment, not hydrodynamic limit",
        "mode_orders":mode_orders,"refinements":refinements,"endpoints":endpoints,"witnesses":witnesses,
        "max_fine_exact_scaled_error":fine_error,"min_fine_observed_order":min_order,
        "max_gap_sum_residual_m":max_gap_err,"min_gap_m":min_gap,"min_cone_slack_m":min_slack,"max_abs_accel_mps2":max_accel,
        "cosine_sine_projection_at_8s_m":[sine_o,sine_a],
        "predeclared_mode_check":fine_error<=0.002&&min_order>=1.8,
        "predeclared_phase_check":sine_o.abs()>0.1&&sine_a.abs()<=1e-10}),
    )
}
