//! Independent array / rational observer and cumulative K04 reference; no traffic crate imports.
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use serde_json::{json, Value};
const Q: u64 = 1920;
const L: [f64; 4] = [5., 8., 4., 6.];
const U: [f64; 4] = [4., 3., 4., 3.];
const S: [f64; 2] = [40., 60.];
fn n(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap()
}
fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn opt(v: &Value, k: &str) -> Option<u64> {
    v[k].as_u64()
}
fn rank(x: f64, b: f64, l: f64) -> u64 {
    if x <= b {
        return 0;
    }
    if x >= b + l {
        return l as u64 * Q;
    }
    // Independent exact conversion of both binary64 operands to arbitrary-precision rationals.
    let z = (BigRational::from_float(x).unwrap() - BigRational::from_float(b).unwrap())
        * BigInt::from(Q);
    z.to_integer().to_u64().unwrap()
}
fn allowed(case: &str, l: usize, o: usize, t: u64, d: u64) -> bool {
    match case {
        "closed" => false,
        "blocked" => o == 1,
        "reopening" => !(l == 1 && t < 8 * d || o == 0 && t >= 12 * d && t < 35 * d),
        _ => true,
    }
}
fn main() {
    let v: Value =
        serde_json::from_slice(&std::fs::read(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    let mut ticks = 0u64;
    let mut owner_steps = 0u64;
    let mut events = 0u64;
    let mut grants = 0u64;
    let mut handoffs = 0u64;
    let mut exits = 0u64;
    let mut maxdx = 0.0f64;
    let mut maxdv = 0.0f64;
    let mut mincone = 0.0f64;
    let mut k04_steps = 0u64;
    for r in v["runs"].as_array().unwrap() {
        let case = r["case"].as_str().unwrap();
        let partial = r["policy"] == "partial";
        let d = n(r, "den");
        let dt = 1. / d as f64;
        let end = 600 * d;
        let os = r["physical"]["owners"].as_array().unwrap();
        let m = os.len();
        let out: Vec<_> = (0..m)
            .map(|i| {
                if case == "merge" {
                    0
                } else {
                    (i / 4 + i % 4) % 2
                }
            })
            .collect();
        let mut x: Vec<_> = (0..m).map(|i| -L[..i % 4].iter().sum::<f64>()).collect();
        let mut vel = vec![0.; m];
        let mut g = vec![None; m];
        let mut front = vec![None; m];
        let mut clear = vec![None; m];
        let mut done = vec![None; m];
        let mut leader = vec![None; m];
        let mut rr = 0usize;
        let mut order: [Vec<usize>; 2] = [vec![], vec![]];
        let mut a = vec![0u64; m];
        let mut b = vec![0u64; m];
        let er = r["events"].as_array().unwrap();
        let mut eidx = 0;
        for t in 0..end {
            ticks += 1;
            let token = (0..m).any(|i| g[i].is_some() && clear[i].is_none());
            let tail: [Option<usize>; 2] = std::array::from_fn(|j| {
                order[j].iter().rev().copied().find(|&i| done[i].is_none())
            });
            let selected = if token {
                None
            } else {
                [rr, 1 - rr].into_iter().find_map(|lane| {
                    (0..m)
                        .find(|&i| i / 4 == lane && g[i].is_none())
                        .filter(|&i| {
                            let j = out[i];
                            let rear = tail[j].map(|p| x[p] - L[p % 4]);
                            allowed(case, lane, j, t, d)
                                && if partial {
                                    rear.unwrap_or(S[j]) >= 10. + L[i % 4] + 2. * U[i % 4] + 1.
                                } else {
                                    rear.is_none()
                                }
                        })
                })
            };
            let actual: Vec<_> = (0..m)
                .filter(|&i| opt(&os[i]["grant"], "tick") == Some(t))
                .collect();
            assert_eq!(
                actual,
                selected.into_iter().collect::<Vec<_>>(),
                "grant {case} {d} {t}"
            );
            if let Some(i) = selected {
                g[i] = Some(t);
                leader[i] = tail[out[i]];
                rr = 1 - i / 4;
                order[out[i]].push(i);
                grants += 1;
                assert_eq!(opt(&os[i], "leader"), leader[i].map(|x| x as u64));
                assert_eq!(f(&os[i]["grant"], "x"), x[i]);
                assert_eq!(f(&os[i]["grant"], "v"), vel[i]);
                if let Some(p) = leader[i] {
                    handoffs += 1;
                    assert_eq!(f(&os[i], "grant_tail_rear"), x[p] - L[p % 4]);
                    assert!(x[p] - L[p % 4] - x[i] - 2. * vel[i] >= -1e-10);
                }
            }
            let ox = x.clone();
            let ov = vel.clone();
            let oa = a.clone();
            let ob = b.clone();
            let old_done = done.clone();
            for i in 0..m {
                if old_done[i].is_some() {
                    continue;
                }
                owner_steps += 1;
                let u = U[i % 4];
                let desired = if g[i].is_none() {
                    let mut h = -ox[i];
                    if i % 4 != 0 {
                        h = h.min(ox[i - 1] - L[(i - 1) % 4] - ox[i]);
                    }
                    u.min((h / 4.).max(0.))
                } else if let Some(p) = leader[i].filter(|&p| old_done[p].is_none()) {
                    u.min(((ox[p] - L[p % 4] - ox[i]) / 4.).max(0.))
                } else {
                    u
                };
                x[i] = ox[i] + dt * ov[i];
                vel[i] = ov[i] + dt * 2.0f64.min((-4.0f64).max(desired - ov[i]));
                assert!(x[i] >= ox[i] && vel[i] >= -1e-12 && vel[i] <= u + 1e-12);
                if g[i].is_some() {
                    if x[i] > 0. && front[i].is_none() {
                        front[i] = Some(t + 1);
                    }
                    if x[i] - L[i % 4] >= 10. && clear[i].is_none() {
                        clear[i] = Some(t + 1);
                    }
                    if x[i] - L[i % 4] >= S[out[i]] {
                        done[i] = Some(t + 1);
                        exits += 1;
                    }
                }
                a[i] = rank(x[i], 10., L[i % 4]);
                b[i] = rank(x[i], S[out[i]], L[i % 4]);
                assert!(a[i] >= oa[i] && b[i] >= ob[i] && b[i] <= oa[i]);
                assert_eq!(done[i].is_some(), b[i] == L[i % 4] as u64 * Q);
            }
            for i in 0..m {
                if g[i].is_none() {
                    let mut h = -x[i];
                    if i % 4 != 0 {
                        h = h.min(x[i - 1] - L[(i - 1) % 4] - x[i]);
                    }
                    let h = h - 2. * vel[i];
                    mincone = mincone.min(h);
                    assert!(h >= -1e-10);
                } else if old_done[i].is_none() {
                    if let Some(p) = leader[i].filter(|&p| old_done[p].is_none()) {
                        let h = x[p] - L[p % 4] - x[i] - 2. * vel[i];
                        mincone = mincone.min(h);
                        assert!(h >= -1e-10);
                    }
                }
            }
            for j in 0..2 {
                let a_sum = order[j].iter().map(|&i| a[i]).sum::<u64>();
                let b_sum = order[j].iter().map(|&i| b[i]).sum::<u64>();
                assert!(b_sum <= a_sum && a_sum - b_sum <= (S[j] - 10.) as u64 * Q);
                let mut offset = 0;
                for &i in &order[j] {
                    let len = L[i % 4] as u64 * Q;
                    assert_eq!(a[i], a_sum.saturating_sub(offset).min(len));
                    assert_eq!(b[i], b_sum.saturating_sub(offset).min(len));
                    offset += len;
                    if a[i] != oa[i] || b[i] != ob[i] {
                        let e = &er[eidx];
                        assert_eq!(
                            (
                                n(e, "tick"),
                                n(e, "owner"),
                                n(e, "out"),
                                n(e, "enter"),
                                n(e, "leave")
                            ),
                            (t + 1, i as u64, j as u64, a[i] - oa[i], b[i] - ob[i])
                        );
                        eidx += 1;
                        events += 1;
                    }
                }
            }
        }
        assert_eq!(eidx, er.len());
        for i in 0..m {
            assert_eq!(front[i], opt(&os[i], "front"));
            assert_eq!(clear[i], opt(&os[i], "clear"));
            assert_eq!(done[i], opt(&os[i], "done"));
            assert_eq!((a[i], b[i]), (n(&os[i], "a"), n(&os[i], "b")));
            maxdx = maxdx.max((x[i] - f(&os[i], "x")).abs());
            maxdv = maxdv.max((vel[i] - f(&os[i], "v")).abs());
            assert_eq!(x[i].to_bits(), f(&os[i], "x").to_bits());
            assert_eq!(vel[i].to_bits(), f(&os[i], "v").to_bits());
        }
        if partial && d == 16 {
            let k04 = v["k04_conditional"]
                .as_array()
                .unwrap()
                .iter()
                .find(|z| z["case"] == case)
                .unwrap();
            let mut arr = vec![None; m];
            let mut offered = [0u64; 2];
            let mut ep = 0;
            let mut aa = [vec![0u64; 9601], vec![0u64; 9601]];
            let mut bb = aa.clone();
            for t in 1..=9600usize {
                k04_steps += 2;
                for j in 0..2 {
                    let lm = (S[j] - 10.) as usize;
                    let forward = lm * 16 / 10;
                    let back = lm * 16 / 5;
                    let cap = 400;
                    let capacity = lm as u64 * Q;
                    let olda = aa[j][t - 1];
                    let oldb = bb[j][t - 1];
                    let send = cap.min(aa[j][t.saturating_sub(forward)] - oldb);
                    let recv = cap.min(capacity + bb[j][t.saturating_sub(back)] - olda);
                    aa[j][t] = olda + recv.min(offered[j] - olda);
                    bb[j][t] = oldb + send;
                    let mut off = 0;
                    for &i in &order[j] {
                        off += L[i % 4] as u64 * Q;
                        if arr[i].is_none() && bb[j][t] >= off {
                            arr[i] = Some(t as u64);
                        }
                    }
                }
                while ep < er.len() && n(&er[ep], "tick") == t as u64 {
                    offered[n(&er[ep], "out") as usize] += n(&er[ep], "enter");
                    ep += 1;
                }
                for j in 0..2 {
                    assert!(bb[j][t] <= aa[j][t] && aa[j][t] <= offered[j]);
                }
            }
            assert_eq!(ep, er.len());
            assert_eq!(json!(arr), k04["arrival_tick16"]);
            assert_eq!(offered.iter().sum::<u64>(), n(k04, "offered_rank"));
            assert_eq!(
                bb.iter().map(|x| x[9600]).sum::<u64>(),
                n(k04, "delivered_rank")
            );
        }
    }
    println!(
        "{}",
        json!({"scope":"independent array dynamics and arbitrary-precision rational rank observer; independent full-history K04 cumulative recurrence; finite matrix only","runs":36,"ticks":ticks,"owner_steps":owner_steps,"grants":grants,"handoffs":handoffs,"completed_owner_events":exits,"rank_events":events,"k04_link_steps":k04_steps,"max_terminal_position_delta_m":maxdx,"max_terminal_velocity_delta_mps":maxdv,"min_cone_m":mincone})
    );
}
