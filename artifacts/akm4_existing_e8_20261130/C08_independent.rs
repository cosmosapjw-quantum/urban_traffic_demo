//! Independent arithmetic and receipt audit for E8.
//! BigUint scales each binary64 exactly to units of 2^-1074;
//! it does not use the production normalized u128 product algorithm.
use num_bigint::BigUint;
use num_traits::{One, ToPrimitive, Zero};
use serde_json::{json, Value};
use std::{env, fs};
include!("C08_product_extract.rs");
fn z(b: u64) -> BigUint {
    let e = ((b >> 52) & 2047) as usize;
    let frac = b & ((1u64 << 52) - 1);
    assert!(e < 2047 && (b >> 63 == 0 || b == 1 << 63));
    if e == 0 {
        BigUint::from(frac)
    } else {
        BigUint::from(frac | (1 << 52)) << (e - 1)
    }
}
fn rounded(x: BigUint) -> u64 {
    let bits = x.bits() as usize;
    if bits <= 52 {
        return x.to_u64().unwrap();
    }
    let mut shift = bits - 53;
    let mut hi = (&x >> shift).to_u64().unwrap();
    if shift > 0 {
        let rem = &x - (BigUint::from(hi) << shift);
        let half = BigUint::one() << (shift - 1);
        if rem > half || (rem == half && hi % 2 == 1) {
            hi += 1;
        }
    }
    if hi == (1 << 53) {
        hi >>= 1;
        shift += 1;
    }
    if shift + 1 >= 2047 {
        return 0x7ff0000000000000;
    }
    ((shift as u64 + 1) << 52) | (hi - (1 << 52))
}
fn sum_bits(v: impl Iterator<Item = u64>) -> u64 {
    rounded(v.map(z).fold(BigUint::zero(), |a, b| a + b))
}
fn exact(a: u64, b: u64, c: u64, d: u64) -> bool {
    z(a) * z(b) == z(c) * z(d)
}
fn gen(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed & 0x7fefffffffffffff
}
fn numeric_audit() -> Value {
    let mut seed = 0x98c96ce52984d991u64;
    let mut n = 0u64;
    let mut equal = 0u64;
    let mut check = |a: u64, b: u64, c: u64, d: u64| {
        let truth = exact(a, b, c, d);
        assert_eq!(
            same_product(
                f64::from_bits(a),
                f64::from_bits(b),
                f64::from_bits(c),
                f64::from_bits(d)
            ),
            truth
        );
        n += 1;
        equal += u64::from(truth);
    };
    let edge = [
        0,
        1,
        2,
        3,
        0x000fffffffffffff,
        0x0010000000000000,
        0x3fe0000000000000,
        0x3ff0000000000000,
        0x4000000000000000,
        0x7fefffffffffffff,
    ];
    for &a in &edge {
        for &b in &edge {
            for &c in &edge {
                for &d in &edge {
                    check(a, b, c, d);
                }
            }
        }
    }
    for _ in 0..16384 {
        let a = gen(&mut seed);
        let b = gen(&mut seed);
        let c = gen(&mut seed);
        let d = gen(&mut seed);
        check(a, b, c, d);
        check(a, b, b, a);
        // Nontrivial exact equalities over normal binary64 values.
        let a = (a & ((1 << 52) - 1)) | (1023 << 52);
        let b = (b & ((1 << 52) - 1)) | (1023 << 52);
        check(a, b, a + (1 << 52), b - (1 << 52));
    }
    json!({"binary64_product_cases":n,"exact_equal":equal,"independent_method":"BigUint integer units 2^-1074"})
}
fn n(x: &Value) -> u64 {
    x.as_u64().unwrap()
}
fn ar(x: &Value) -> &Vec<Value> {
    x.as_array().unwrap()
}
fn rows(x: &Value) -> Vec<[u64; 6]> {
    ar(x)
        .iter()
        .map(|r| std::array::from_fn(|i| n(&r[i])))
        .collect()
}
fn check_witness(w: &Value) -> Value {
    if w.is_null() {
        return Value::Null;
    }
    let a = rows(&w["first_rows"]);
    let b = rows(&w["second_rows"]);
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len() as u64, n(&w["row_count"]));
    assert!(!a.is_empty() && a.len() <= 1024);
    let mut masses = true;
    let mut births = true;
    let mut merged = vec![];
    for (p, q) in a.iter().zip(&b) {
        assert_eq!(p[..2], q[..2]);
        assert_ne!(p[2], 0);
        assert_ne!(q[2], 0);
        masses &= exact(p[2], b[0][2], q[2], a[0][2]);
        births &= exact(p[3], b[0][2], q[3], a[0][2]);
        let mut r = *p;
        r[2] = sum_bits([p[2], q[2]].into_iter());
        r[3] = sum_bits([p[3], q[3]].into_iter());
        merged.push(r);
    }
    let kind = if !masses {
        "Mass"
    } else if !births {
        "Birth"
    } else {
        "Proportional"
    };
    assert_eq!(w["class"], kind);
    let m = sum_bits(a.iter().map(|r| r[2]));
    let mm = sum_bits(merged.iter().map(|r| r[2]));
    assert_eq!(n(&w["first_head_mass_bits"]), m);
    assert_eq!(n(&w["merged_mass_bits"]), mm);
    let mut f = (f64::from_bits(m) / f64::from_bits(mm)).min(1.);
    if 1. - f < 1e-14 {
        f = 1.;
    }
    assert_eq!(f.to_bits(), n(&w["fraction_bits"]));
    let want = merged
        .into_iter()
        .filter_map(|mut r| {
            let m = f64::from_bits(r[2]) * f;
            if m > 0. {
                r[2] = m.to_bits();
                r[3] = (f64::from_bits(r[3]) * f).to_bits();
                Some(r)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(rows(&w["first_served"]), a);
    assert_eq!(rows(&w["collapsed_served"]), want);
    let mismatch = a
        .iter()
        .zip(&want)
        .filter(|(p, q)| p[..4] != q[..4])
        .count()
        + a.len().abs_diff(want.len());
    assert_eq!(n(&w["bit_moment_mismatch_rows"]), mismatch as u64);
    let b0 = sum_bits(a.iter().map(|r| r[3]));
    let b1 = sum_bits(want.iter().map(|r| r[3]));
    assert_eq!(n(&w["first_birth_sum_bits"]), b0);
    assert_eq!(n(&w["collapsed_birth_sum_bits"]), b1);
    assert_eq!(n(&w["two_full_head_event_rows"]), 2 * a.len() as u64);
    assert_eq!(n(&w["one_collapsed_full_head_event_rows"]), a.len() as u64);
    json!({"cell":w["cell"],"packet_index":w["packet_index"],"class":kind,"rows":a.len(),"bit_moment_mismatch_rows":mismatch,"birth_sum_equal":b0==b1,"full_event_rows":[2*a.len(),a.len()]})
}
fn read(p: &str) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn main() {
    let args = env::args().collect::<Vec<_>>();
    let p = read(&args[1]);
    let old = read(&args[2]);
    let result = read(&args[3]);
    let baseline = read(&args[4]);
    assert_eq!(p["accepted"], false);
    assert_eq!(p["status"], "REJECTED_PREFIX_DIAGNOSTIC_ONLY");
    assert_eq!(result["status"], "BLOCKED");
    assert_eq!(result["failure"]["message"], "packet state budget");
    assert_eq!(result["failure"]["kind"], "Resource");
    for k in [
        "time_s",
        "native_identity",
        "canonical_logical_sha256",
        "canonical_logical_bytes",
        "checkpoint_sha256",
        "ledger",
        "road_totals",
        "road_class_ledgers",
    ] {
        assert_eq!(result[k], baseline[k], "{k}")
    }
    assert_eq!(p["record_limit"], old["record_limit"]);
    let limit = n(&p["record_limit"]);
    let keys = [
        "packets",
        "rows",
        "nonempty_queues",
        "adjacent",
        "raw_equal_target",
        "effective_ready_equal",
        "overdue_distinct_target",
        "route_equal_pairs",
        "route_equal_rows",
        "full_key_equal_pairs",
        "readiness_mismatch",
        "key_mismatch",
        "mass_mismatch",
        "birth_mismatch",
        "proportional_pairs",
        "ideal_removable_rows",
        "max_run_packets",
    ];
    let mut output = vec![];
    for (side, adj) in [
        ("before", "before_adjacent"),
        ("rejected", "rejected_adjacent"),
    ] {
        let s = &p[side];
        let all = &s["total"];
        let q = &old[side];
        let old_adj = &old[adj];
        let by = ar(&s["by_cell"]);
        let old_by = ar(&old_adj["by_cell"]);
        assert_eq!(by.len(), old_by.len());
        let mut top = vec![];
        for (i, (v, w)) in by.iter().zip(old_by).enumerate() {
            assert_eq!(n(&w[0]), i as u64);
            assert_eq!(n(&v["rows"]), n(&w[2]) + n(&w[4]));
            assert_eq!(n(&v["packets"]), n(&w[1]) + n(&w[3]));
            assert_eq!(
                n(&v["adjacent"]),
                n(&v["packets"]) - n(&v["nonempty_queues"])
            );
            assert_eq!(
                n(&v["adjacent"]),
                [
                    "readiness_mismatch",
                    "key_mismatch",
                    "mass_mismatch",
                    "birth_mismatch",
                    "proportional_pairs"
                ]
                .iter()
                .map(|k| n(&v[*k]))
                .sum::<u64>()
            );
            assert_eq!(
                n(&v["effective_ready_equal"]),
                n(&v["raw_equal_target"]) + n(&v["overdue_distinct_target"])
            );
            assert!(n(&v["ideal_removable_rows"]) <= n(&v["route_equal_rows"]));
            top.push((n(&v["ideal_removable_rows"]), i));
        }
        for k in keys {
            let v = if k == "max_run_packets" {
                by.iter().map(|x| n(&x[k])).max().unwrap()
            } else {
                by.iter().map(|x| n(&x[k])).sum()
            };
            assert_eq!(v, n(&all[k]), "{side} {k}")
        }
        assert_eq!(n(&all["rows"]), n(&q["rows"]));
        assert_eq!(n(&all["packets"]), n(&q["packets"]));
        assert_eq!(
            n(&all["route_equal_pairs"]),
            n(&old_adj["equal_ordered_route_key_pairs"])
        );
        assert_eq!(
            n(&all["route_equal_rows"]),
            n(&old_adj["equal_ordered_route_key_rows"])
        );
        assert_eq!(
            n(&all["full_key_equal_pairs"]),
            n(&old_adj["equal_ordered_exact_key_pairs"])
        );
        assert_eq!(n(&q["duplicate_bit_key_rows"]), 0);
        top.sort_unstable_by(|a, b| b.cmp(a));
        top.truncate(10);
        let rem = n(&all["ideal_removable_rows"]);
        output.push(json!({"side":side,"total":all,"ideal_rows_after":n(&all["rows"])-rem,"ideal_remaining_over_limit":(n(&all["rows"])-rem).saturating_sub(limit),"top_ideal_reductions":top,"nonproportional_witness":check_witness(&s["nonproportional_witness"]),"proportional_witness":check_witness(&s["proportional_witness"])}));
    }
    println!(
        "{}",
        json!({"scope":"independent BigUint product/witness arithmetic and per-cell receipt crosswalk; full rejected candidate not serialized, no independent full row rescan or solver","finite_product_audit":numeric_audit(),"actual_sides":output,"unchanged_original_failure":true,"logical_reduction_proved":false})
    );
}
