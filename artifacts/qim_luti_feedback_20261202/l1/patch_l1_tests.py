#!/usr/bin/env python3
"""L1 tests: road-level admit=offer contract."""
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/v1_qim_road.rs"
txt = p.read_text()
assert txt.endswith("    }\n}\n"), "unexpected file tail"
test = r'''

    /// qim-offer-v1 (admit=offer): one source scenario at the road level.
    /// Returns first-cell entry instants (offer order), source wait, inherited time, birth moment.
    fn offer_case(road: &V1Road, cases: &[(f64, f64)], admit: bool, t0: f64, warm: Option<(f64, f64)>) -> (Vec<f64>, f64, f64, f64) {
        let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
        c.admit_offer = admit;
        let mut q = road.qim_blank_config(t0, &c).unwrap();
        let mut entered = std::collections::BTreeMap::new();
        let mut id = 0u32;
        let mut pending: Vec<QimAtom> = cases.iter().map(|&(b, o)| { id += 1; QimAtom { id, tag: 0, offset: 0, mass: 1.0, birth: b, target: o, enter: 0. } }).collect();
        for step in 0..40 {
            let t = q.t;
            let mut os = Vec::new();
            if step == 0 {
                if let Some((b, o)) = warm {
                    os.push(QimAtom { id: 1000, tag: 0, offset: 0, mass: 1.0, birth: b, target: o, enter: 0. });
                }
            }
            let (now, later): (Vec<QimAtom>, Vec<QimAtom>) = pending.into_iter().partition(|a| a.target < t + 10.0 - 1e-9);
            pending = later;
            os.extend(now);
            road.qim_step(&mut q, 10.0, os, &mut |e| { if e.atom.offset == 0 { entered.insert(e.atom.id, e.atom.enter); } }).unwrap();
        }
        let xs = (1..=cases.len() as u32).map(|k| entered[&k]).collect();
        (xs, q.ledger[0][2], q.totals[6], q.totals[2])
    }

    /// Offer/entry contract: release <= offer <= entry for every source vehicle under admit=offer,
    /// with the release kept as the ledger's birth, the release-to-offer time inherited and the
    /// source wait measured from the offer; the birth law enters up to one step early. Covers a
    /// release inside the step with an access walk, a release in the previous step, a congested
    /// source queue, and a hole arriving at the same instant as the offer.
    #[test]
    fn admit_offer_never_enters_before_the_offer() {
        let free = vec![vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-offer".into(), 10.0, free, vec![None; 2], vec![vec![0, 1]], vec![(0, 0)],
            vec![car_class()], vec![vec![0], vec![1]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        // Released inside the step (walk 3 s) and in the previous step (walk 10 s).
        for (b, o) in [(11.0, 14.0), (6.0, 16.0)] {
            let (x, w, inh, bm) = offer_case(&road, &[(b, o)], true, 10.0, None);
            assert_eq!(x[0], o, "admit=offer enters at the offer");
            assert!(w.abs() < 1e-12 && (inh - (o - b)).abs() < 1e-12 && (bm - b).abs() < 1e-12);
            let (x, w, inh, _) = offer_case(&road, &[(b, o)], false, 10.0, None);
            assert_eq!(x[0], b.max(10.0), "birth law enters at max(release, step start)");
            assert!(x[0] < o - 1e-9, "birth law enters before the offer");
            assert!((w - (x[0] - b.max(10.0))).abs() < 1e-12 && (inh - (10.0 - b).max(0.)).abs() < 1e-12);
        }
        // Congested source queue, offers in time order (as the engine pushes them): FIFO, entries
        // spaced by the receiving rate, never before the own offer; wait = sum(entry - offer).
        let cases = vec![(12.0, 12.5), (12.0, 12.5), (12.0, 12.5), (12.0, 12.5), (11.0, 14.0), (6.0, 16.0)];
        let (x, w, inh, bm) = offer_case(&road, &cases, true, 10.0, None);
        let mut last = f64::NEG_INFINITY;
        for (k, &(b, o)) in cases.iter().enumerate() {
            assert!(x[k] >= o - 1e-9 && x[k] >= last + 1.0 / 1.1 - 1e-9 || k == 0 && x[k] >= o - 1e-9, "entry {} offer {o}", x[k]);
            assert!(x[k] >= b);
            last = x[k];
        }
        assert!((w - cases.iter().zip(&x).map(|(c, x)| x - c.1).sum::<f64>()).abs() < 1e-9, "source wait from the offer");
        assert!((inh - cases.iter().map(|c| c.1 - c.0).sum::<f64>()).abs() < 1e-9, "release-to-offer inherited");
        assert!((bm - cases.iter().map(|c| c.0).sum::<f64>()).abs() < 1e-9, "birth moment kept");
        // A hole arriving at the source cell at 15 s (KW, w = 5 m/s, 50 m cell storing one car):
        // offers at 12, 15 (same instant as the hole) and 17 enter at 15, 15 and 17.
        let tight = vec![vec![50.0, 10.0, 1.1, 1.1, 5.0, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];
        let road = V1Road::new_shared_routes("qim-offer-hole".into(), 10.0, tight, vec![None; 2], vec![vec![0, 1]], vec![(0, 0)],
            vec![car_class()], vec![vec![0], vec![1]], vec![], 10_000_000, Some(10_000_000), true).unwrap();
        for (o, want) in [(12.0, 15.0), (15.0, 15.0), (17.0, 17.0)] {
            let (x, _, _, _) = offer_case(&road, &[(11.0, o)], true, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - want).abs() < 1e-9, "offer {o}: entry {} (hole at 15)", x[0]);
            let (x, _, _, _) = offer_case(&road, &[(11.0, o)], false, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - 15.0).abs() < 1e-9, "birth law: entry at the hole");
        }
        // An offer after the step end, or before its release, is refused.
        let mut c = cfg(QimLaw::KinematicWave, QimAdmission::WholeFootprint);
        c.admit_offer = true;
        let mut q = road.qim_blank_config(0.0, &c).unwrap();
        assert!(road.qim_step(&mut q, 10.0, vec![QimAtom { id: 1, tag: 0, offset: 0, mass: 1.0, birth: 1., target: 12., enter: 0. }], &mut |_| {}).is_err());
        let mut q = road.qim_blank_config(0.0, &c).unwrap();
        assert!(road.qim_step(&mut q, 10.0, vec![QimAtom { id: 1, tag: 0, offset: 0, mass: 1.0, birth: 5., target: 3., enter: 0. }], &mut |_| {}).is_err());
    }
}
'''
txt = txt[: -len("}\n")] + test.lstrip("\n").rstrip("\n").replace("\n}\n", "\n", 0) + "\n"
p.write_text(txt)
print("tests added")
