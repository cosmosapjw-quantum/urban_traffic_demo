// Independent brute owner replay; no MetroFlow imports.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fmt::Write, fs};
type Rod = (i64, i64, i64, i64); // front, speed, length, target
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap()
}
fn sha(x: &[u8]) -> String {
    format!("{:x}", Sha256::digest(x))
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let data: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut steps = 0u64;
    let mut samples = 0u64;
    let mut arms = 0;
    for arm in data["small"]
        .as_array()
        .unwrap()
        .iter()
        .chain(data["scale"].as_array().unwrap())
    {
        let case = arm["case"].as_str().unwrap();
        let count = n(&arm["n"]) as usize;
        let d = n(&arm["den"]);
        let h = n(&arm["horizon_s"]);
        let q = n(&arm["q"]);
        let z = q * d;
        let mut x = vec![];
        for i in 0..count {
            let (ell, u) = if case == "slow" && i < count / 4 {
                (8, 2)
            } else {
                (5, 4)
            };
            let pos = if i == 0 {
                -8 * z
            } else {
                let p: Rod = x[i - 1];
                p.0 - p.2
                    - if case == "slow" && i < count / 4 {
                        13 * z
                    } else {
                        17 * z
                    }
            };
            x.push((pos, 0, ell * z, u * q));
        }
        let mut y = x.clone();
        let mut ev = vec![None::<[i64; 3]>; count];
        let mut ss = vec![];
        let mut min = i64::MAX;
        for t in 0..=h * d {
            if t % d == 0 {
                let mut o = [0i64; 4];
                for &(p, _, l, _) in &x {
                    for (j, b) in [0, 100 * z].into_iter().enumerate() {
                        o[2 * j] += i64::from(p - l >= b);
                        o[2 * j + 1] += (p - b).max(0).min(l);
                    }
                }
                assert_eq!(json!(o), arm["samples"][ss.len()]);
                ss.push(o);
                samples += 1;
            }
            for (i, &(p, v, l, u)) in x.iter().enumerate() {
                let gap = if i > 0 {
                    Some(x[i - 1].0 - x[i - 1].2 - p)
                } else if case == "closed" || (case == "reopen" && t < 20 * d) {
                    Some(-p)
                } else {
                    None
                };
                assert!((0..=u).contains(&v));
                if let Some(g) = gap {
                    assert!(g >= 2 * d * v);
                    min = min.min(g - 2 * d * v);
                }
                if t == h * d {
                    continue;
                }
                let w = gap.map_or(u, |g| (g / (4 * d)).max(0).min(u));
                let acc = (w - v).max(-4 * q).min(2 * q);
                let rounded = acc / d - i64::from(acc % d < 0);
                let next = p + v;
                if p < 100 * z + l && next >= 100 * z + l {
                    assert!(ev[i].is_none());
                    ev[i] = Some([t, 100 * z + l - p, v]);
                }
                y[i] = (next, v + rounded, l, u);
                steps += 1;
            }
            if t < h * d {
                std::mem::swap(&mut x, &mut y);
            }
        }
        assert_eq!(min, n(&arm["min_cone_position_units"]));
        let mut raw = String::from("[");
        for (i, &(p, v, l, u)) in x.iter().enumerate() {
            if i > 0 {
                raw.push(',');
            }
            write!(
                &mut raw,
                "{{\"id\":{i},\"x\":{p},\"ell\":{l},\"u\":{u},\"v\":{v}}}"
            )
            .unwrap();
        }
        raw.push(']');
        assert_eq!(
            sha(raw.as_bytes()),
            arm["terminal_sha256"].as_str().unwrap()
        );
        assert_eq!(
            sha(&serde_json::to_vec(&ev).unwrap()),
            arm["events_sha256"].as_str().unwrap()
        );
        assert_eq!(
            sha(&serde_json::to_vec(&ss).unwrap()),
            arm["samples_sha256"].as_str().unwrap()
        );
        assert_eq!(
            ev.iter().filter(|x| x.is_some()).count() as i64,
            n(&arm["completed"])
        );
        arms += 1;
    }
    println!(
        "{}",
        json!({"scope":"independent dense integer replay from frozen marks, no traffic crate; exact terminal owner/event/sample digests, sampled ranks and cone","arms":arms,"owner_updates":steps,"rank_samples":samples})
    );
}
