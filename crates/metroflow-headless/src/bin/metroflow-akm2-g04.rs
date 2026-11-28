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
fn run() -> Value {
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
    json!({"schema":"metroflow_akm2_g04_v0","model_identity":"akm2-g04-ordered-pair-v0",
        "scope":"finite source-free periodic OVM and noncausal annealed comparator; passive AKM hazard response, not coupled city or release",
        "status":if count==52{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "params":p,"reached_cases":count,"trajectories":cases,"mode_cases":modes,
        "long_wave_speed_mps":-p.ell_m/p.target_s})
}
fn main() -> std::result::Result<(), String> {
    println!(
        "{}",
        serde_json::to_string(&run()).map_err(|e| e.to_string())?
    );
    Ok(())
}
