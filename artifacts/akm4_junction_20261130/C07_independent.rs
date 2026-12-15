// Independent receipt replay: event-calendar scheduler audit and Euler reconstruction.
// Reads only fixed-fixture inputs and recorded grant stamps; no production code imports.
use serde_json::{json, Value};
use std::fs;
fn n(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap()
}
fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn opt(v: &Value, k: &str) -> Option<u64> {
    v[k].as_u64()
}
fn gate(c: &str, l: usize, o: usize, t: u64, den: u64) -> bool {
    match c {
        "closed" => false,
        "blocked" => o == 1,
        "reopening" => !(l == 1 && t < 8 * den || o == 0 && t >= 12 * den && t < 35 * den),
        _ => true,
    }
}
fn main() {
    let p = std::env::args().nth(1).expect("matrix path");
    let r: Value = serde_json::from_slice(&fs::read(p).unwrap()).unwrap();
    let mut ticks = 0;
    let mut owner_steps = 0;
    let mut grants = 0;
    let mut reservations = 0;
    let mut checkpoints = 0;
    let mut max_pos = 0.0f64;
    let mut max_vel = 0.0f64;
    let mut max_ref_error = 0.0f64;
    let mut per = Vec::new();
    for run in r["runs"].as_array().unwrap() {
        let c = run["case"].as_str().unwrap();
        let den = n(run, "den");
        let h = n(run, "physical_horizon_s") * den;
        let os = run["physical"]["owners"].as_array().unwrap();
        let size = os.len();
        let dt = 1. / den as f64;
        let lens = [5., 8., 4., 6.];
        let us = [4., 3., 4., 3.];
        assert_eq!(size, if c == "diverge" { 4 } else { 8 });
        let mut x: Vec<f64> = (0..size)
            .map(|i| -lens[..i % 4].iter().sum::<f64>())
            .collect();
        let mut v = vec![0.; size];
        let mut front = vec![None; size];
        let mut clear = vec![None; size];
        let mut done = vec![None; size];
        let mut g = vec![None; size];
        let mut gx = vec![0.; size];
        let mut gv = vec![0.; size];
        let mut cursor = 0usize;
        let mut min = 0.0f64;
        let mut local_dx = 0.0f64;
        let mut local_dv = 0.0f64;
        for (i, o) in os.iter().enumerate() {
            assert_eq!(n(o, "id") as usize, i);
            assert_eq!(n(o, "lane") as usize, i / 4);
            assert_eq!(
                n(o, "out") as usize,
                if c == "merge" { 0 } else { (i / 4 + i % 4) % 2 }
            );
            assert_eq!(f(o, "length"), lens[i % 4]);
            assert_eq!(f(o, "u"), us[i % 4]);
        }
        let out: Vec<usize> = os.iter().map(|o| n(o, "out") as usize).collect();
        let mut last = 0;
        let mut peak = 0;
        for t in 0..h {
            ticks += 1;
            let live: Vec<usize> = (0..size)
                .filter(|&i| g[i].is_some() && done[i].is_none())
                .collect();
            let mut occupied = [false; 2];
            let mut conflict = false;
            for &i in &live {
                assert!(!occupied[out[i]]);
                occupied[out[i]] = true;
                if clear[i].is_none() {
                    assert!(!conflict);
                    conflict = true;
                }
            }
            let chosen = if conflict {
                None
            } else {
                [cursor, 1 - cursor].into_iter().find_map(|l| {
                    (0..size)
                        .find(|&i| i / 4 == l && g[i].is_none())
                        .filter(|&i| !occupied[out[i]] && gate(c, l, out[i], t, den))
                })
            };
            let actual: Vec<usize> = (0..size)
                .filter(|&i| os[i]["grant"]["tick"].as_u64() == Some(t))
                .collect();
            assert_eq!(
                actual,
                chosen.into_iter().collect::<Vec<_>>(),
                "grant {c}/{den}/{t}"
            );
            if let Some(i) = chosen {
                assert!(g[i].is_none());
                g[i] = Some(t);
                gx[i] = x[i];
                gv[i] = v[i];
                cursor = 1 - i / 4;
                grants += 1;
                assert!((gx[i] - f(&os[i]["grant"], "x")).abs() < 1e-11);
                assert!((gv[i] - f(&os[i]["grant"], "v")).abs() < 1e-12);
            }
            let ox = x.clone();
            let ov = v.clone();
            for i in 0..size {
                if done[i].is_some() {
                    continue;
                }
                owner_steps += 1;
                let u = us[i % 4];
                let mut desired = u;
                if g[i].is_none() {
                    let mut dist = -ox[i];
                    if i % 4 != 0 {
                        dist = dist.min(ox[i - 1] - lens[(i - 1) % 4] - ox[i]);
                    }
                    desired = u.min((dist / 4.).max(0.));
                }
                let acc = 2.0f64.min((-4.0f64).max(desired - ov[i]));
                x[i] = ox[i] + dt * ov[i];
                v[i] = ov[i] + dt * acc;
                assert!(v[i] >= -1e-12 && v[i] <= u + 1e-12 && x[i] >= ox[i]);
                if let Some(t0) = g[i] {
                    let elapsed = (t + 1 - t0) as f64 * dt;
                    let sat = ((u - gv[i] - 2.) / 2.).max(0.);
                    let ts = elapsed.min(sat);
                    let vs = gv[i] + 2. * ts;
                    let tail = elapsed - ts;
                    let xc =
                        gx[i] + gv[i] * ts + ts * ts + u * tail + (vs - u) * (1. - (-tail).exp());
                    let vc = u + (vs - u) * (-tail).exp();
                    local_dx = local_dx.max((x[i] - xc).abs());
                    local_dv = local_dv.max((v[i] - vc).abs());
                    if front[i].is_none() && x[i] > 0. {
                        front[i] = Some(t + 1);
                    }
                    if clear[i].is_none() && x[i] - lens[i % 4] >= 10. {
                        clear[i] = Some(t + 1);
                        reservations += 1;
                    }
                    let sink = if out[i] == 0 { 40. } else { 60. };
                    if x[i] - lens[i % 4] >= sink {
                        done[i] = Some(t + 1);
                        last = t + 1;
                    }
                }
            }
            for i in 0..size {
                if g[i].is_none() {
                    let mut h = -x[i];
                    if i % 4 != 0 {
                        h = h.min(x[i - 1] - lens[(i - 1) % 4] - x[i]);
                    }
                    min = min.min(h - 2. * v[i]);
                    assert!(h - 2. * v[i] >= -1e-10);
                }
            }
            let active = (0..size)
                .filter(|&i| g[i].is_some() && done[i].is_none())
                .count();
            peak = peak.max(active);
            if c == "reopening" && den == 16 && t + 1 == 18 * den {
                assert!(active > 0);
                checkpoints += 1;
            }
        }
        for i in 0..size {
            assert_eq!(front[i], opt(&os[i], "front"));
            assert_eq!(clear[i], opt(&os[i], "clear"));
            assert_eq!(done[i], opt(&os[i], "done"));
            max_pos = max_pos.max((x[i] - f(&os[i], "x")).abs());
            max_vel = max_vel.max((v[i] - f(&os[i], "v")).abs());
            assert!((x[i] - f(&os[i], "x")).abs() < 1e-10);
            assert!((v[i] - f(&os[i], "v")).abs() < 1e-12);
        }
        assert_eq!(peak, n(&run["physical"], "peak_live") as usize);
        assert!((min - f(&run["physical"], "min_cone_m")).abs() < 1e-10);
        max_ref_error = max_ref_error
            .max((local_dx - f(&run["physical"], "max_grant_x_error_m")).abs())
            .max((local_dv - f(&run["physical"], "max_grant_v_error_mps")).abs());
        assert!((local_dx - f(&run["physical"], "max_grant_x_error_m")).abs() < 1e-10);
        assert!((local_dv - f(&run["physical"], "max_grant_v_error_mps")).abs() < 1e-10);
        let completed = done.iter().filter(|d| d.is_some()).count();
        assert_eq!(completed, n(run, "completed") as usize);
        if completed == size {
            assert_eq!(last as f64 * dt, f(run, "drain_s"));
        }
        per.push(json!({"case":c,"den":den,"completed":completed,"peak_live":peak,"max_x_error_vs_analytic":local_dx,"max_v_error_vs_analytic":local_dv}));
    }
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"independent Rust calendar and physical replay of frozen finite matrix; not independent researcher or general geometry", "ticks":ticks,"owner_steps":owner_steps,"grants":grants,"rear_conflict_clearances":reservations,"active_checkpoint_cuts":checkpoints,"max_terminal_position_delta_m":max_pos,"max_terminal_velocity_delta_mps":max_vel,"max_analytic_diagnostic_delta":max_ref_error,"runs":per})).unwrap());
}
