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
    let args: Vec<_> = std::env::args().skip(1).collect();
    let out = match args.as_slice() {
        [] => run()?,
        [flag, path] if flag == "--summary" => summarize(path)?,
        [flag] if flag == "--bench" => bench()?,
        _ => return Err("usage: metroflow-akm2-g05 [--summary receipt | --bench]".into()),
    };
    println!(
        "{}",
        serde_json::to_string(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}

use metroflow_headless::marked_transport::Physical;
use sha2::{Digest, Sha256};
fn summarize(path: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let data: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if data["schema"] != "metroflow_akm2_g05_v0" || data["case_pairs_reached"] != 96 {
        return Err("invalid summary source".into());
    }
    let raw = data["cases"].as_array().ok_or("missing cases")?;
    let mut cases = Vec::new();
    for x in raw {
        if x["status"] != "EXECUTED_FOR_RESEARCH" || x["same_discrete_physics"] != true {
            return Err("unmatched cases".into());
        }
        let p: Physical =
            serde_json::from_value(x["physical"].clone()).map_err(|e| e.to_string())?;
        let d: Work =
            serde_json::from_value(x["direct_work"].clone()).map_err(|e| e.to_string())?;
        let c: Work =
            serde_json::from_value(x["certified_work"].clone()).map_err(|e| e.to_string())?;
        cases.push((p, d, c));
    }
    let lookup = |g, k, j, m| -> Result<&Physical, String> {
        let a: Vec<_> = cases
            .iter()
            .filter(|(p, _, _)| {
                p.config
                    == Config {
                        geometry: g,
                        segments: k,
                        step_ticks: j,
                        model: m,
                    }
            })
            .collect();
        if a.len() != 1 {
            return Err("missing or ambiguous case".into());
        }
        Ok(&a[0].0)
    };
    let mean = |p: &Physical| {
        if p.completed == p.released && p.completed > 0 {
            Some(p.completed_age_tick_quanta as f64 / (p.completed * TICKS) as f64)
        } else {
            None
        }
    };
    let compare = |a: &Physical, b: &Physical| {
        json!({"reference":a.config,"comparison":b.config,"reference_completed_veh":a.completed as f64/Q as f64,
            "comparison_completed_veh":b.completed as f64/Q as f64,"reference_full_mean_s":mean(a),"comparison_full_mean_s":mean(b),
            "arrival_w1_s":mt::arrival_w1(a,b),"marked_w1_s":mt::marked_w1(a,b)})
    };
    let mut physical = Vec::new();
    let mut time = Vec::new();
    let mut space = Vec::new();
    for g in [Geometry::Pulse, Geometry::Merge] {
        for k in [1, 2, 4] {
            for j in [8, 4, 2, 1] {
                let a = lookup(g, k, j, SpeedModel::Exact)?;
                for m in [SpeedModel::Bin2, SpeedModel::Bin4, SpeedModel::Mean] {
                    physical.push(compare(a, lookup(g, k, j, m)?));
                }
            }
        }
        for k in [1, 2, 4] {
            for m in [
                SpeedModel::Exact,
                SpeedModel::Bin2,
                SpeedModel::Bin4,
                SpeedModel::Mean,
            ] {
                let a = lookup(g, k, 1, m)?;
                for j in [8, 4, 2] {
                    time.push(compare(a, lookup(g, k, j, m)?));
                }
            }
        }
        for j in [8, 4, 2, 1] {
            for m in [
                SpeedModel::Exact,
                SpeedModel::Bin2,
                SpeedModel::Bin4,
                SpeedModel::Mean,
            ] {
                let a = lookup(g, 4, j, m)?;
                for k in [1, 2] {
                    space.push(compare(a, lookup(g, k, j, m)?));
                }
            }
        }
    }
    let drained = cases
        .iter()
        .filter(|(p, _, _)| p.completed == p.released)
        .count();
    let mut net = Vec::new();
    for g in [Geometry::Pulse, Geometry::Merge] {
        let mut rows = Vec::new();
        for m in [
            SpeedModel::Exact,
            SpeedModel::Bin2,
            SpeedModel::Bin4,
            SpeedModel::Mean,
        ] {
            let x: Vec<_> = cases
                .iter()
                .filter(|(p, _, _)| p.config.geometry == g && p.config.model == m)
                .collect();
            rows.push(json!({"model":m,"direct_divisions":x.iter().map(|(_,d,_)|d.divisions).sum::<u64>(),
                "certified_divisions":x.iter().map(|(_,_,c)|c.divisions).sum::<u64>(),
                "certified_scan_visits":x.iter().map(|(_,_,c)|c.scan_visits).sum::<u64>(),
                "certified_partition_moves":x.iter().map(|(_,_,c)|c.partition_moves).sum::<u64>(),
                "certified_probe_divisions":x.iter().map(|(_,_,c)|c.probe_divisions).sum::<u64>(),
                "certified_rows":x.iter().map(|(_,_,c)|c.certified_rows).sum::<u64>(),
                "direct_better_count":x.iter().filter(|(_,d,c)|d.divisions<c.divisions).count(),
                "certified_better_count":x.iter().filter(|(_,d,c)|d.divisions>c.divisions).count()}));
        }
        net.push(json!({"geometry":g,"rows":rows}));
    }
    let probes = data["probes"].as_array().ok_or("missing probes")?;
    let mut probe_summary = Vec::new();
    for family in ["uniform", "narrow", "mixed", "heterogeneous"] {
        let x: Vec<_> = probes.iter().filter(|p| p["family"] == family).collect();
        let count = |side: &str, key: &str| -> u64 {
            x.iter().map(|r| r[side][key].as_u64().unwrap()).sum()
        };
        probe_summary.push(json!({"family":family,"cases":x.len(),"direct_divisions":count("direct","divisions"),"certified_divisions":count("certified","divisions"),
            "scan_visits":count("certified","scan_visits"),"partition_moves":count("certified","partition_moves"),"certified_rows":count("certified","certified_rows"),
            "stop_blocks":count("certified","stop_blocks"),"focus_blocks":count("certified","focus_blocks"),"fallback_rows":count("certified","fallback_rows")}));
    }
    Ok(
        json!({"schema":"metroflow_akm2_g05_summary_v0","source_sha256":digest,"scope":"conditional finite comparison; time/space differences are not convergence proof",
        "paired_case_count":cases.len(),"drained_case_count":drained,"checked_ticks_per_backend":cases.iter().map(|(p,_,_)|p.checked_ticks).sum::<u64>(),
        "physical_comparisons":physical,"time_comparisons":time,"space_comparisons":space,"network_work":net,"probe_work":probe_summary,
        "max_peak_rows":cases.iter().map(|(p,_,_)|p.peak_rows).max()}),
    )
}
fn bench() -> Result<Value, String> {
    use std::time::Instant;
    let mut out = Vec::new();
    for (j, k, m) in [
        (1, 1, SpeedModel::Exact),
        (1, 1, SpeedModel::Mean),
        (4, 4, SpeedModel::Exact),
        (4, 4, SpeedModel::Mean),
    ] {
        let cfg = Config {
            geometry: Geometry::Merge,
            step_ticks: j,
            segments: k,
            model: m,
        };
        // One unmeasured warmup of each, then paired alternating order.
        let (a, _) = mt::simulate(cfg, Backend::Direct)?;
        let (b, _) = mt::simulate(cfg, Backend::Certified)?;
        if a != b {
            return Err("benchmark warmup parity".into());
        }
        let (mut times_d, mut times_c) = (Vec::new(), Vec::new());
        for i in 0..7 {
            let modes = if i % 2 == 0 {
                [Backend::Direct, Backend::Certified]
            } else {
                [Backend::Certified, Backend::Direct]
            };
            let mut actual = Vec::new();
            for mode in modes {
                let start = Instant::now();
                let x = std::hint::black_box(mt::simulate(cfg, mode)?);
                let elapsed = start.elapsed().as_nanos();
                match mode {
                    Backend::Direct => times_d.push(elapsed),
                    Backend::Certified => times_c.push(elapsed),
                }
                actual.push(x.0);
            }
            if actual[0] != actual[1] {
                return Err("benchmark parity".into());
            }
        }
        let med = |x: &[u128]| {
            let mut z = x.to_vec();
            z.sort_unstable();
            z[z.len() / 2]
        };
        out.push(
            json!({"config":cfg,"repeats":7,"direct_ns":times_d,"certified_ns":times_c,
            "direct_median_ns":med(&times_d),"certified_median_ns":med(&times_c)}),
        );
    }
    Ok(
        json!({"scope":"same physical simulation, includes allocation, input validation, scheduling, checks and result construction; excludes JSON serialization/build; one host; not general speed claim",
        "runs":out}),
    )
}
