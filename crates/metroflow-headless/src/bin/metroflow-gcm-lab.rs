use metroflow_headless::{
    active_kinetic::{Mobility, Rates},
    gap_clock::{advance_clock, free_flow_pulses, gap_hazard, ClockMode, Config, State},
    kinetics::Kinetics,
};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn response(eta: f64, omega: f64, amp: f64, n: usize) -> Result<Value, String> {
    let phi0 = 0.5;
    let alpha = 0.4;
    let beta = 0.8;
    let tau = 2.;
    let nu = gap_hazard(phi0, eta, 0., beta)?;
    let k = alpha + nu;
    let p = alpha / k;
    let x = (1. - phi0) * eta;
    let dn = beta * (phi0 * (1. - eta) / (1. - x).powi(3) + phi0 * (1. + eta) / (1. + x).powi(3));
    let a = k - omega * omega * tau;
    let b = omega * (1. + k * tau);
    let den = a * a + b * b;
    let expected = [-p * dn * a / den, p * dn * b / den];
    let h = 2. * PI / (omega * n as f64);
    let mut m = Mobility { p, u: p };
    let mut re = 0.;
    let mut im = 0.;
    let mut area = 0.;
    for cycle in 0..16 {
        for i in 0..n {
            let s = 2. * PI * i as f64 / n as f64;
            let ds = 2. * PI / n as f64;
            let phi = phi0 + amp * (s + ds / 2.).cos();
            let r = Rates {
                alpha,
                nu: gap_hazard(phi, eta, 0., beta)?,
                tau,
                target: 1.,
            };
            let old = m;
            m = advance_clock(m, r, 10., h)?.0;
            if cycle == 15 {
                re += old.u * s.cos();
                im -= old.u * s.sin();
                area += 0.5 * (old.u + m.u) * amp * ((s + ds).cos() - s.cos());
            }
        }
    }
    let observed = [2. * re / (n as f64 * amp), 2. * im / (n as f64 * amp)];
    let rel = (observed[0] - expected[0]).hypot(observed[1] - expected[1])
        / expected[0].hypot(expected[1]);
    Ok(
        json!({"eta":eta,"omega_rad_s":omega,"amplitude":amp,"steps_per_period":n,
       "expected_linear":expected,"observed_fundamental":observed,"relative_to_linear":rel,
       "oriented_loop_area":area,"linear_loop_area":PI*amp*amp*expected[1]}),
    )
}
fn main() -> Result<(), String> {
    let mut gaps = Vec::new();
    for phi in [0., 0.1, 0.25, 0.5, 0.75, 1.] {
        let a = gap_hazard(phi, 0., 0., 0.8)?;
        let b = gap_hazard(phi, 0.8, 0., 0.8)?;
        gaps.push(json!({"phi":phi,"nu_equal":a,"nu_spread":b,"u_equal":0.4/(0.4+a),"u_spread":0.4/(0.4+b)}));
    }
    let mut pulses = Vec::new();
    for h in [1., 0.5, 0.25] {
        pulses.push(json!({"h":h,"dynamic":free_flow_pulses(h,ClockMode::Dynamic)?,"frozen":free_flow_pulses(h,ClockMode::FrozenEntry)?}));
    }
    let kin = Kinetics {
        preferred_mps: 15.,
        response_s: 2.,
        accel_mps2: 2.,
        brake_mps2: 4.,
        entry_mps: 0.,
    };
    let t1 = kin.passage(5., 5., 100.).map_err(|e| e.to_string())?.0;
    let t2 = kin.passage(15., 15., 100.).map_err(|e| e.to_string())?.0;
    let mut local = Vec::new();
    for eta in [0., 0.8] {
        for w in [0.05, 0.2, 1.] {
            for amp in [0.0001, 0.2] {
                for n in [512, 1024] {
                    local.push(response(eta, w, amp, n)?);
                }
            }
        }
    }
    let mut cases = Vec::new();
    for h in [2., 1., 0.5, 0.25] {
        for eta in [0., 0.8] {
            for mode in [ClockMode::Dynamic, ClockMode::FrozenEntry] {
                for adaptive in [false, true] {
                    let cfg = Config {
                        h,
                        eta,
                        mode,
                        adaptive,
                        incident: true,
                        source_rate: 1.,
                    };
                    let mut s = State::new(cfg)?;
                    match s.run_until(900.) {
                        Ok(()) => cases.push(s.receipt()),
                        Err(e) => cases.push(json!({"status":"BLOCKED","config":cfg,"error":e})),
                    }
                }
            }
        }
    }
    let mut over = State::new(Config {
        h: 1.,
        eta: 0.8,
        mode: ClockMode::Dynamic,
        adaptive: true,
        incident: true,
        source_rate: 4.,
    })?;
    over.run_until(900.)?;
    let data = json!({"schema":"metroflow_gcm_lab_v0","model_identity":"gcm-gap-clock-lab-v0",
        "scope":"synthetic gap-conditioned shared mean-clock; no city acceptance or general kinetic closure",
        "gap_law":gaps,"free_flow_pulses":pulses,"kinetics_oracle":{"passages_s":[t1,t2],"mean_first_passage_s":(t1+t2)/2.,"inverse_mean_speed_s":10.},
        "local_response":local,"cases":cases,"overload":over.receipt()});
    println!(
        "{}",
        serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
    );
    Ok(())
}
