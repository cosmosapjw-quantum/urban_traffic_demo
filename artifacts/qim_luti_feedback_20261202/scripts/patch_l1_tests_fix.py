#!/usr/bin/env python3
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/v1_qim_road.rs"
t = p.read_text()
old = '''        // A hole arriving at the source cell at 15 s (KW, w = 5 m/s, 50 m cell storing one car):
        // offers at 12, 15 (same instant as the hole) and 17 enter at 15, 15 and 17.
        let tight = vec![vec![50.0, 10.0, 1.1, 1.1, 5.0, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];'''
new = '''        // A hole arriving inside a step at the source cell (KW, w = 5 m/s, 75 m cell storing one
        // car): the warm-up car admitted at 0 joins the queue at the step end and crosses at 10 s
        // (next step), its hole arrives at 25 s inside the step [20, 30). Offers at 22, 25 (same
        // instant as the hole) and 27 enter at 25, 25 and 27; the birth law enters all at 25.
        let tight = vec![vec![75.0, 10.0, 1.1, 1.1, 5.0, 1.0], vec![100.0, 14.0, 1.1, 1.1, 1e6, 1.0]];'''
assert t.count(old) == 1
t = t.replace(old, new)
old2 = '''        for (o, want) in [(12.0, 15.0), (15.0, 15.0), (17.0, 17.0)] {
            let (x, _, _, _) = offer_case(&road, &[(11.0, o)], true, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - want).abs() < 1e-9, "offer {o}: entry {} (hole at 15)", x[0]);
            let (x, _, _, _) = offer_case(&road, &[(11.0, o)], false, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - 15.0).abs() < 1e-9, "birth law: entry at the hole");'''
new2 = '''        for (o, want) in [(22.0, 25.0), (25.0, 25.0), (27.0, 27.0)] {
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], true, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - want).abs() < 1e-9, "offer {o}: entry {} (hole at 25)", x[0]);
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], false, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - 25.0).abs() < 1e-9, "birth law: entry at the hole, got {}", x[0]);'''
assert t.count(old2) == 1
t = t.replace(old2, new2)
p.write_text(t)
print("fixed")
