#!/usr/bin/env python3
"""L3 tests: weighted sources share a jammed cell; rings with sources on ring cells never deadlock."""
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/v1_qim_road.rs"
txt = p.read_text()
assert txt.endswith("    }\n}\n")
test = r'''

    /// Weighted sources (qim-source-weighted-v1). A through approach (cell 0) and the source of the
    /// next cell (cell 1, five cars of storage) both feed cell 1, which spills back from a slow
    /// exit (cell 2). Node-first: the source takes only what the approach leaves; weighted: the two
    /// share the scarce storage by their equal node weights. Both drain (finite demand).
    #[test]
    fn weighted_source_shares_a_jammed_cell() {
        let groups = vec![vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0], vec![50.0, 14.0, 1.1, 1.1, 25.0, 1.0], vec![100.0, 14.0, 0.2, 0.2, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-wsrc".into(), 10.0, groups, vec![None; 3], vec![vec![0, 1, 2], vec![1, 2]], vec![(0, 0), (1, 0)],
            vec![car_class()], vec![vec![0], vec![1], vec![2]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        let mut shares = Vec::new();
        for weighted in [false, true] {
            let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
            c.source_weighted = weighted;
            let mut q = road.qim_blank_config(0.0, &c).unwrap();
            let mut order: Vec<u32> = Vec::new();
            let mut exits = 0;
            for step in 0..3000 {
                let os: Vec<QimAtom> = if step == 0 {
                    (0..120u32).map(|k| QimAtom { id: k + 1, tag: k % 2, offset: 0, mass: 1.0, birth: 0., target: 0., enter: 0. }).collect()
                } else {
                    vec![]
                };
                road.qim_step(&mut q, 10.0, os, &mut |e| {
                    if e.from == 1 {
                        order.push(e.atom.tag);
                    }
                    if e.to.is_none() {
                        exits += 1;
                    }
                })
                .unwrap();
                road.qim_check(&q).unwrap();
            }
            assert_eq!(exits, 120, "finite demand drains (weighted = {weighted})");
            let src_first40 = order.iter().take(40).filter(|&&g| g == 1).count();
            shares.push(src_first40);
        }
        println!("WEIGHTED_SOURCE first 40 leaving the jammed cell from the source: node-first {}, weighted {}", shares[0], shares[1]);
        assert!(shares[1] >= 15 && shares[1] <= 25, "weighted: about half, got {}", shares[1]);
        assert!(shares[0] < shares[1], "node-first gives the source less");
    }

    /// Rings with sources on the ring cells (each ring cell is fed by the previous ring cell and a
    /// feeder; its own source competes at that node under source=weighted). Whole-footprint
    /// admission must end drained or in a physical gridlock cycle, never in a reservation deadlock.
    #[test]
    fn g0_ring_weighted_sources_have_no_reservation_deadlock() {
        let seeds: u64 = std::env::var("QIM_G0_SEEDS").ok().and_then(|x| x.parse().ok()).unwrap_or(200);
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for seed in 0..seeds {
            let mut st = 0x9e37_79b9_7f4a_7c15u64 ^ seed.wrapping_mul(0x2545_f491_4f6c_dd1d);
            let r = 2 + lcg_next(&mut st, 3) as usize;
            let classes = if lcg_next(&mut st, 2) == 1 { vec![car_class(), truck_class()] } else { vec![car_class()] };
            let fpmax = if classes.len() == 2 { 12.0 } else { 5.0 };
            let ring_storage = fpmax + 2.5 * lcg_next(&mut st, 9) as f64;
            let len = 40.0 + 20.0 * lcg_next(&mut st, 4) as f64;
            let hops = 1 + lcg_next(&mut st, r as u64) as usize;
            let n = 3 * r;
            let groups: Vec<Vec<f64>> = (0..n).map(|i| vec![len, 14.0, 1.1, 1.1, if i < r { ring_storage } else { 1e6 }, 1.0 + lcg_next(&mut st, 3) as f64]).collect();
            let mut paths = Vec::new();
            for k in 0..r {
                for d in 1..=hops {
                    let mut f = vec![r + k];
                    let mut g = Vec::new();
                    for h in 0..d {
                        f.push((k + h) % r);
                        g.push((k + h) % r);
                    }
                    f.push(2 * r + (k + d) % r);
                    g.push(2 * r + (k + d) % r);
                    paths.push(f);
                    paths.push(g);
                }
            }
            let nk = classes.len();
            let routes: Vec<(usize, usize)> = (0..paths.len()).flat_map(|p| (0..nk).map(move |c| (p, c))).collect();
            let mut incoming = Vec::new();
            for k in 0..r {
                incoming.push(vec![(k + r - 1) % r, r + k]);
            }
            for k in 0..r {
                incoming.push(vec![2 * r + k]);
            }
            let nroutes = routes.len();
            let road = V1Road::new_shared_routes("qim-ring-src".into(), 10.0, groups, vec![None; n], paths, routes, classes, incoming, vec![],
                10_000_000, Some(10_000_000), true).unwrap();
            let on = 3 + lcg_next(&mut st, 30) as usize;
            let rate = 1 + lcg_next(&mut st, 4);
            let mut offers = Vec::new();
            for step in 0..on {
                for _ in 0..lcg_next(&mut st, rate + 1) {
                    offers.push((step, lcg_next(&mut st, nroutes as u64) as u32));
                }
            }
            if offers.is_empty() {
                continue;
            }
            for law in [QimLaw::SpatialQueue, QimLaw::KinematicWave] {
                for weighted in [false, true] {
                    let mut c = ring_cfg(law, QimAdmission::WholeFootprint);
                    c.source_weighted = weighted;
                    let o = run_case(&road, &c, &offers, 4000, 1800.);
                    let class = o.class();
                    *counts.entry(format!("{}|{}|{}", law.id(), if weighted { "weighted" } else { "node-first" }, class)).or_default() += 1;
                    assert!(class == "drained" || class == "physical-gridlock", "seed {seed} {} weighted={weighted}: {class}", law.id());
                }
            }
        }
        println!("G0_RING_WEIGHTED_SOURCES {}", serde_json::json!(counts));
    }
}
'''
txt = txt[: -len("}\n")] + test.lstrip("\n")
p.write_text(txt)
print("l3 tests added")
