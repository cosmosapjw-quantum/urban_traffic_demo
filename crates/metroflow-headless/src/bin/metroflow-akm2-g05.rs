//! G05 discrete scientific comparison; exact/approximate physical models remain separate.
use metroflow_headless::marked_transport::{
    self as mt, Backend, Config, Geometry, SpeedModel, Work, Q, TICKS,
};
use serde_json::{json, Value};

fn case(cfg: Config) -> Result<Value, String> {
    let (a, wa) = mt::simulate(cfg, Backend::Direct)?;
    let (b, wb) = mt::simulate(cfg, Backend::Certified)?;
    if a != b {
        return Err("direct/certified physical mismatch".into());
    }
    let mean = if a.completed == a.released && a.completed > 0 {
        Some(a.completed_age_tick_quanta as f64 / (a.completed * TICKS) as f64)
    } else {
        None
    };
    let conditional = if a.completed > 0 {
        Some(a.completed_age_tick_quanta as f64 / (a.completed * TICKS) as f64)
    } else {
        None
    };
    Ok(
        json!({"status":"EXECUTED_FOR_RESEARCH","config":cfg,"same_discrete_physics":true,
        "physical":a,"direct_work":wa,"certified_work":wb,"full_mean_age_s":mean,"conditional_completed_age_s":conditional}),
    )
}
fn probes() -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for n in [64, 256] {
        for length in [100, 150] {
            for step in [8, 1] {
                for name in ["uniform", "narrow", "mixed", "heterogeneous"] {
                    let v: Vec<u64> = (0..n)
                        .map(|i| match name {
                            "uniform" => 10,
                            "narrow" => 40 + i % 2,
                            "mixed" => {
                                if i % 2 == 0 {
                                    5
                                } else {
                                    15
                                }
                            }
                            _ => 1 + i % 31,
                        })
                        .collect();
                    let mut a = Work::default();
                    let mut b = Work::default();
                    let x = mt::schedule(&v, length * TICKS, step, Backend::Direct, &mut a)?;
                    let y = mt::schedule(&v, length * TICKS, step, Backend::Certified, &mut b)?;
                    if x != y || b.divisions > n + 8 || b.probe_divisions > 8 || b.output_rows != n
                    {
                        return Err("probe certificate or budget mismatch".into());
                    }
                    out.push(json!({"n":n,"length_m":length,"step_ticks":step,"family":name,"speeds":v,"ready_steps":x,
            "direct":a,"certified":b,"same":true}));
                }
            }
        }
    }
    Ok(out)
}
fn run() -> Result<Value, String> {
    let mut cases = Vec::new();
    for geometry in [Geometry::Pulse, Geometry::Merge] {
        for step_ticks in [8, 4, 2, 1] {
            for segments in [1, 2, 4] {
                for model in [
                    SpeedModel::Exact,
                    SpeedModel::Bin2,
                    SpeedModel::Bin4,
                    SpeedModel::Mean,
                ] {
                    let cfg = Config {
                        geometry,
                        step_ticks,
                        segments,
                        model,
                    };
                    cases
                        .push(case(cfg).unwrap_or_else(
                            |e| json!({"status":"BLOCKED","config":cfg,"error":e}),
                        ));
                }
            }
        }
    }
    let n = cases
        .iter()
        .filter(|c| c["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g05_v0","model_identity":"akm2-g05-marked-credit-v0",
        "scope":"positive finite marked velocity calendar, quantized comparison models, delayed footprint credits; no full GCM, LWR equivalence, city or release",
        "status":if n==96{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "case_pairs_reached":n,"quantum_per_vehicle":Q,"ticks_per_second":TICKS,"cases":cases,"probes":probes()?}),
    )
}
fn main() -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string(&run()?).map_err(|e| e.to_string())?
    );
    Ok(())
}
