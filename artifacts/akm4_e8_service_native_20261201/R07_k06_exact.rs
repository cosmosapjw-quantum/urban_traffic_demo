// Standalone R7 finite theorem checks; rustc only, no MetroFlow/library imports.
// Domain and statements: R3.md, R5.md T3--T6 in this artifact directory.
// Original R07_exact.py remains immutable. This program adds actual prefix and
// strict-lag assertions; the old strict_lag literal is not evidence for them.
use std::convert::TryFrom;

fn digits<const N: usize>(mut code: u32, base: u32) -> [u32; N] {
    let mut out = [0; N];
    for i in (0..N).rev() {
        out[i] = code % base;
        code /= base;
    }
    assert_eq!(code, 0);
    out
}

fn readiness(home_tick: u64, out_end: u64, dwell_s: u64, access_s: u64) -> Option<u64> {
    let dwell_tick = dwell_s.checked_mul(32)?.max(1);
    let access_tick = access_s.checked_mul(32)?;
    home_tick
        .max(out_end.checked_add(dwell_tick)?)
        .checked_add(access_tick)
}

fn main() {
    let mut chain_cases = 0u64;
    let mut allocation_candidates = 0u64;
    let mut feasible_allocations = 0u64;
    let mut feasible_prefix_checks = 0u64;
    let mut prefix_maximum_checks = 0u64;
    let mut cap_minimum_counts = [0u64; 4];

    // Retain every original mass, eligibility, and four-capacity tuple.
    // The independent brute force is deliberately recomputed for every capacity.
    for mass_code in 0..64 {
        let masses = digits::<3>(mass_code, 4);
        for mask_code in 0..8 {
            let mask = digits::<3>(mask_code, 2);
            let v: [u32; 3] = std::array::from_fn(|i| masses[i] * mask[i]);
            for capacity_code in 0..256 {
                let capacities = digits::<4>(capacity_code, 4);
                let c = *capacities.iter().min().unwrap();
                cap_minimum_counts[c as usize] += 1;
                let upper = v.iter().sum::<u32>().min(c);
                let mut remaining = c;
                let mut chosen = [0u32; 3];
                let mut greedy_prefix = [0u32; 3];
                for i in 0..3 {
                    chosen[i] = v[i].min(remaining);
                    remaining -= chosen[i];
                    greedy_prefix[i] = chosen[..=i].iter().sum();
                    assert!(chosen[i] <= v[i]);
                    assert!(greedy_prefix[i] <= c);
                }

                let mut optimum = 0u32;
                let mut brute_prefix = [0u32; 3];
                for x0 in 0..=v[0] {
                    for x1 in 0..=v[1] {
                        for x2 in 0..=v[2] {
                            allocation_candidates += 1;
                            let total = x0 + x1 + x2;
                            // Feasibility is checked against all four original
                            // capacities, independently of the computed minimum.
                            if capacities.iter().all(|cap| total <= *cap) {
                                feasible_allocations += 1;
                                optimum = optimum.max(total);
                                let prefixes = [x0, x0 + x1, total];
                                for i in 0..3 {
                                    assert!(prefixes[i] <= greedy_prefix[i]);
                                    brute_prefix[i] = brute_prefix[i].max(prefixes[i]);
                                    feasible_prefix_checks += 1;
                                }
                            }
                        }
                    }
                }
                assert_eq!(chosen.iter().sum::<u32>(), optimum);
                assert_eq!(optimum, upper);
                for i in 0..3 {
                    assert_eq!(greedy_prefix[i], brute_prefix[i]);
                    assert_eq!(greedy_prefix[i], c.min(v[..=i].iter().sum()));
                    prefix_maximum_checks += 1;
                }
                chain_cases += 1;
            }
        }
    }
    assert_eq!(chain_cases, 131_072);
    assert_eq!(allocation_candidates, 702_464);
    assert_eq!(cap_minimum_counts, [89_600, 33_280, 7_680, 512]);
    assert_eq!(prefix_maximum_checks, 393_216);
    assert_eq!(feasible_prefix_checks, 3 * feasible_allocations);

    let mut top_k_cases = 0u64;
    let mut subsets = 0u64;
    for vector_code in 0..1024 {
        let weights = digits::<5>(vector_code, 4);
        let mut sorted = weights;
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        for k in 0..=5usize {
            let mut optimum = None;
            // Bitmask enumeration supplies the independent optimization oracle;
            // no sorted prefix enters this loop.
            for mask in 0..32u32 {
                if usize::try_from(mask.count_ones()).unwrap() == k {
                    let sum = (0..5)
                        .filter(|i| (mask & (1 << i)) != 0)
                        .map(|i| weights[i])
                        .sum::<u32>();
                    optimum = Some(optimum.map_or(sum, |old: u32| old.max(sum)));
                    subsets += 1;
                }
            }
            assert_eq!(sorted[..k].iter().sum::<u32>(), optimum.unwrap());
            top_k_cases += 1;
        }
    }
    assert_eq!(top_k_cases, 6_144);
    assert_eq!(subsets, 32_768);

    let clear_delay = 270u64;
    let red_delay = 846u64;
    let change = 5 * 32u64;
    let tight_gap = 20 * 32u64;
    let robust_gap = 60 * 32u64;
    assert!(clear_delay + change <= tight_gap);
    assert!(tight_gap < red_delay + change);
    assert!(red_delay + change < robust_gap);

    let mut lag_states = 0u64;
    let mut departures_checked = 0u64;
    let mut eligible_departures = 0u64;
    let mut ineligible_departures = 0u64;
    let mut sharp_boundary_states = 0u64;
    let mut max_ready_tick = 0u64;
    let mut max_depart_tick = 0u64;
    // home and out_end are TICKS; dwell and access are SECONDS.
    for home in 0..64u64 {
        for out_end in 0..64u64 {
            for dwell_s in 0..4u64 {
                for access_s in 0..4u64 {
                    let ready = readiness(home, out_end, dwell_s, access_s).unwrap();
                    assert!(ready >= out_end.checked_add(1).unwrap());
                    if ready == out_end + 1 {
                        sharp_boundary_states += 1;
                        assert_eq!((dwell_s, access_s), (0, 0));
                        assert!(home <= out_end + 1);
                    }
                    max_ready_tick = max_ready_tick.max(ready);
                    // ready >= 1, so all three boundary probes exist here.
                    for depart in [
                        ready.checked_sub(1).unwrap(),
                        ready,
                        ready.checked_add(1).unwrap(),
                    ] {
                        let eligible = depart >= ready;
                        if eligible {
                            assert!(depart > out_end);
                            eligible_departures += 1;
                        } else {
                            assert_eq!(depart + 1, ready);
                            ineligible_departures += 1;
                        }
                        max_depart_tick = max_depart_tick.max(depart);
                        departures_checked += 1;
                    }
                    lag_states += 1;
                }
            }
        }
    }
    assert_eq!(lag_states, 65_536);
    assert_eq!(departures_checked, 196_608);
    assert_eq!(eligible_departures, 131_072);
    assert_eq!(ineligible_departures, 65_536);
    assert_eq!(sharp_boundary_states, 2_143);
    assert_eq!(max_ready_tick, 255);
    assert_eq!(max_depart_tick, 256);

    println!(
        concat!(
            "{{\"status\":\"FINITE_ASSERTIONS_VERIFIED\",",
            "\"compatibility\":{{\"chain_exhaustive_cases\":{},\"top_k_exhaustive_cases\":{},",
            "\"tight_clear_true_red_false\":true,\"strict_lag\":true}},",
            "\"allocation_candidates\":{},\"feasible_allocations\":{},",
            "\"feasible_prefix_checks\":{},\"prefix_maximum_checks\":{},",
            "\"capacity_minimum_counts\":[89600,33280,7680,512],",
            "\"top_k_subset_candidates\":{},",
            "\"strict_lag\":{{\"states\":{},\"departures_checked\":{},",
            "\"eligible_departures\":{},\"ineligible_departures\":{},",
            "\"sharp_boundary_states\":{},\"ticks_per_second\":32,",
            "\"home_out_end_tick_domain\":[0,63],\"dwell_access_second_domain\":[0,3],",
            "\"max_ready_tick\":{},\"max_depart_tick\":{}}}}}"
        ),
        chain_cases,
        top_k_cases,
        allocation_candidates,
        feasible_allocations,
        feasible_prefix_checks,
        prefix_maximum_checks,
        subsets,
        lag_states,
        departures_checked,
        eligible_departures,
        ineligible_departures,
        sharp_boundary_states,
        max_ready_tick,
        max_depart_tick
    );
}
