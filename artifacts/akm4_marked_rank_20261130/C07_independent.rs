//! Independent rational rank scan and actual dense ordered Euler dynamics.
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use serde_json::{json, Value};
const Q: i64 = 1920;
fn n(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap()
}
fn i(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap()
}
fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn d(u: f64, v: f64, t: f64) -> f64 {
    u * t + (v - u) * (-(-t).exp_m1())
}
fn rank(q: f64, offset: i64, k: i64) -> u64 {
    let z = BigRational::from_float(q).unwrap() * BigInt::from(Q);
    (z.to_integer().to_i64().unwrap() - offset).clamp(0, k) as u64
}
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    let mut samples = 0u64;
    let mut visits = 0u64;
    let mut blocks_checked = 0u64;
    for arm in v["scale"].as_array().unwrap() {
        let bs = arm["blocks"].as_array().unwrap();
        for (j, ss) in arm["samples"].as_array().unwrap().iter().enumerate() {
            let t = 86400. * j as f64 / 256.;
            let mut sa = 0;
            let mut sb = 0;
            let mut complete = 0;
            for (b, r) in bs.iter().zip(ss.as_array().unwrap()) {
                blocks_checked += 1;
                let q = d(f(b, "u"), f(b, "v0"), t);
                let rq = (BigRational::from_float(q).unwrap() * BigInt::from(Q))
                    .to_integer()
                    .to_i64()
                    .unwrap();
                let k = i(b, "ell") * Q;
                let mut a = 0;
                let mut e = 0;
                let mut fa = 0;
                let mut fb = 0;
                for z in 0..n(b, "n") {
                    let x = i(b, "x") - z as i64 * i(b, "p");
                    let ra = (rq + Q * x).clamp(0, k);
                    let rb = (rq - Q * (100 - x)).clamp(0, k);
                    a += ra as u64;
                    e += rb as u64;
                    fa += u64::from(ra == k);
                    fb += u64::from(rb == k);
                    visits += 1;
                }
                assert_eq!(
                    (a, e, fa, fb),
                    (n(r, "a"), n(r, "b"), n(r, "full_a"), n(r, "full_b"))
                );
                sa += a;
                sb += e;
                complete += fb;
            }
            assert!(sb <= sa && sa - sb <= 100 * Q as u64);
            samples += 1;
            if j == 256 {
                assert_eq!(complete, n(arm, "completed"));
                assert_eq!(sb, n(arm, "exit_rank"));
            }
        }
    }
    // Independent full ordered dense Euler, no use of free-branch override.
    let n0 = 64usize;
    let counts = [21, 21, 22];
    let ell = [4., 8., 10.];
    let us = [4., 3., 2.];
    let vs = [2., 1., 0.];
    let mut x0 = vec![];
    let mut lens = vec![];
    let mut u = vec![];
    let mut vel0 = vec![];
    for j in 0..3 {
        let head = if j == 0 {
            0.
        } else {
            x0.last().unwrap() - ell[j - 1] - 4. * us[j] - 1.
        };
        for k in 0..counts[j] {
            x0.push(head - k as f64 * (ell[j] + 4. * us[j] + 1.));
            lens.push(ell[j]);
            u.push(us[j]);
            vel0.push(vs[j]);
        }
    }
    assert_eq!(x0.len(), n0);
    let refs = v["refinement"]["analytic_root_upper_s"].as_array().unwrap();
    let mut root_res = 0.0f64;
    for k in 0..n0 {
        let r = refs[k].as_f64().unwrap();
        let target = 100. + lens[k] - x0[k];
        let error = (d(u[k], vel0[k], r) - target).abs();
        root_res = root_res.max(error);
        assert!(error < 1e-6);
    }
    let mut steps = 0u64;
    let mut updates = 0u64;
    let mut max_pos = 0.0f64;
    let mut max_v = 0.0f64;
    let mut max_t = 0.0f64;
    let mut min_gap = 1e9f64;
    for den in [4u64, 8, 16] {
        let dt = 1. / den as f64;
        let mut x = x0.clone();
        let mut vel = vel0.clone();
        let mut arrivals = vec![None; n0];
        let mut ends = vec![None; n0];
        let row = v["refinement"]["comparisons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| n(r, "den") == den)
            .unwrap();
        for t in 0..1200 * den {
            steps += 1;
            let ox = x.clone();
            let ov = vel.clone();
            for k in 0..n0 {
                let w = if k == 0 {
                    u[k]
                } else {
                    let h = ox[k - 1] - lens[k - 1] - ox[k];
                    min_gap = min_gap.min(h - 4. * u[k]);
                    assert!(h >= 4. * u[k] - 1e-9);
                    u[k].min((h / 4.).max(0.))
                };
                x[k] = ox[k] + dt * ov[k];
                vel[k] = ov[k] + dt * (w - ov[k]).clamp(-4., 2.);
                updates += 1;
                let t1 = (t + 1) as f64 * dt;
                let z = (1. - dt).powf((t + 1) as f64);
                let exactx = x0[k] + u[k] * t1 + (vel0[k] - u[k]) * (1. - z);
                let exactv = u[k] + (vel0[k] - u[k]) * z;
                max_pos = max_pos.max((x[k] - exactx).abs());
                max_v = max_v.max((vel[k] - exactv).abs());
                assert!((x[k] - exactx).abs() < 1e-7 && (vel[k] - exactv).abs() < 1e-12);
                let target = 100. + lens[k];
                if arrivals[k].is_none() && x[k] >= target {
                    arrivals[k] = Some(t as f64 * dt + dt * (target - ox[k]) / (x[k] - ox[k]));
                    ends[k] = Some(t1);
                }
            }
        }
        for k in 0..n0 {
            let a = arrivals[k].unwrap();
            let b = row["linear_arrivals"][k].as_f64().unwrap();
            max_t = max_t.max((a - b).abs());
            assert!((a - b).abs() < 1e-7);
            // Dense arithmetic may move an exactly-grid-aligned crossing by one endpoint tick.
            assert!(
                (ends[k].unwrap() - row["right_arrivals"][k].as_f64().unwrap()).abs() <= dt + 1e-12
            );
        }
    }
    // independent quantization check on exactly representable partial value
    assert_eq!(rank(0.125, 0, 4 * Q), 240);
    println!(
        "{}",
        json!({"scope":"independent BigRational displacement projection at all scale sample times; dense full ordered Euler and closed-form Euler recurrence for 64 owners; not independent scientific referee","scale_samples":samples,"scale_block_checks":blocks_checked,"rank_owner_visits":visits,"dense_euler_steps":steps,"dense_euler_owner_updates":updates,"max_euler_vs_exact_discrete_position_m":max_pos,"max_euler_vs_exact_discrete_velocity_mps":max_v,"max_dense_vs_block_linear_arrival_s":max_t,"minimum_free_gap_margin_m":min_gap,"max_analytic_root_distance_residual_m":root_res})
    );
}
