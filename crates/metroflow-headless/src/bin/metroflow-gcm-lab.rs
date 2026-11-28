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
    let reached = cases
        .iter()
        .filter(|c| c["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    let summary = if reached == 32 {
        summarize(&cases, &local)?
    } else {
        Value::Null
    };
    let data = json!({"schema":"metroflow_gcm_lab_v0","model_identity":"gcm-gap-clock-lab-v0",
        "status":if reached==32{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "reached_cases":reached,"summary":summary,
        "scope":"synthetic gap-conditioned shared mean-clock; no city acceptance or general kinetic closure",
        "gap_law":gaps,"free_flow_pulses":pulses,"kinetics_oracle":{"passages_s":[t1,t2],"mean_first_passage_s":(t1+t2)/2.,"inverse_mean_speed_s":10.},
        "local_response":local,"cases":cases,"overload":over.receipt()});
    println!(
        "{}",
        serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn metric(x: &Value, key: &str) -> Result<f64, String> {
    x.pointer(key)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("missing metric {key}"))
}
fn summarize(cases: &[Value], local: &[Value]) -> Result<Value, String> {
    let find = |mode: &str, eta: f64, adaptive: bool, h: f64| -> Result<&Value, String> {
        let found = cases
            .iter()
            .filter(|c| {
                c["config"]["mode"] == mode
                    && c["config"]["eta"].as_f64() == Some(eta)
                    && c["config"]["adaptive"] == adaptive
                    && c["config"]["h"].as_f64() == Some(h)
            })
            .collect::<Vec<_>>();
        if found.len() != 1 {
            return Err("ambiguous comparison scope".into());
        }
        Ok(found[0])
    };
    let mut refinement = Vec::new();
    let mut gap_effect = Vec::new();
    let mut dynamic_effect = Vec::new();
    for mode in ["Dynamic", "FrozenEntry"] {
        for adaptive in [false, true] {
            let x = metric(find(mode, 0., adaptive, 0.25)?, "/conditional_mean_s")?;
            let y = metric(find(mode, 0.8, adaptive, 0.25)?, "/conditional_mean_s")?;
            gap_effect.push(json!({"mode":mode,"adaptive":adaptive,"mean_difference_s":y-x}));
            for eta in [0., 0.8] {
                let means = [2., 1., 0.5, 0.25]
                    .into_iter()
                    .map(|h| metric(find(mode, eta, adaptive, h)?, "/conditional_mean_s"))
                    .collect::<Result<Vec<_>, _>>()?;
                let c = find(mode, eta, adaptive, 0.5)?;
                let f = find(mode, eta, adaptive, 0.25)?;
                let cs = c["samples"].as_array().ok_or("coarse samples")?;
                let fs = f["samples"].as_array().ok_or("fine samples")?;
                if cs.len() != fs.len() || cs.is_empty() {
                    return Err("incomparable samples".into());
                }
                let mut gap = 0f64;
                for (a, b) in cs.iter().zip(fs) {
                    if a["time_s"] != b["time_s"] {
                        return Err("incomparable clocks".into());
                    }
                    gap =
                        gap.max((metric(a, "/completed")? - metric(b, "/completed")?).abs() / 300.);
                }
                refinement.push(json!({"mode":mode,"eta":eta,"adaptive":adaptive,"h_s":[2.,1.,0.5,0.25],
                "mean_s":means,"finest_adjacent_mean_relative_gap":(means[3]-means[2]).abs()/means[2],
                "sampled_completion_max_gap_fraction":gap}));
            }
        }
    }
    for eta in [0., 0.8] {
        for adaptive in [false, true] {
            let a = metric(find("Dynamic", eta, adaptive, 0.25)?, "/conditional_mean_s")?;
            let b = metric(
                find("FrozenEntry", eta, adaptive, 0.25)?,
                "/conditional_mean_s",
            )?;
            dynamic_effect
                .push(json!({"eta":eta,"adaptive":adaptive,"dynamic_minus_frozen_s":a-b}));
        }
    }
    let mut max_linear = 0f64;
    for r in local {
        if r["amplitude"].as_f64() == Some(0.0001) && r["steps_per_period"] == 1024 {
            max_linear = max_linear.max(metric(r, "/relative_to_linear")?);
        }
    }
    let max = |key| -> Result<f64, String> {
        cases
            .iter()
            .try_fold(0f64, |a, r| Ok(a.max(metric(r, key)?)))
    };
    Ok(
        json!({"refinement":refinement,"gap_effect":gap_effect,"dynamic_effect":dynamic_effect,
        "max_fine_linear_response_relative_error":max_linear,
        "max_mass_residual_veh":max("/metrics/max_mass_error")?,
        "max_birth_residual_veh_s":max("/metrics/max_birth_error")?,
        "max_quota_excess_veh":max("/metrics/max_quota_excess_veh")?,
        "scope":"paired synthetic diagnostics, not convergence theorem or release acceptance"}),
    )
}
