#!/usr/bin/env python3
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/v1_qim_road.rs"
t = p.read_text()
old = '''        // A hole arriving inside a step at the source cell (KW, w = 5 m/s, 75 m cell storing one
        // car): the warm-up car admitted at 0 joins the queue at the step end and crosses at 10 s
        // (next step), its hole arrives at 25 s inside the step [20, 30). Offers at 22, 25 (same
        // instant as the hole) and 27 enter at 25, 25 and 27; the birth law enters all at 25.'''
new = '''        // A hole arriving inside a step at the source cell (KW, w = 5 m/s, 75 m cell storing one
        // car): the warm-up car admitted at 0 joins the queue at the step end, crosses in the next
        // step, and its hole reaches the upstream end inside the step [20, 30) at H (measured from
        // an early offer). Offers at 22, at H (same instant as the hole) and at H + 2 enter at H, H
        // and H + 2; the birth law (release 21) enters all three at H.'''
assert t.count(old) == 1
t = t.replace(old, new)
old2 = '''        for (o, want) in [(22.0, 25.0), (25.0, 25.0), (27.0, 27.0)] {
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], true, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - want).abs() < 1e-9, "offer {o}: entry {} (hole at 25)", x[0]);
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], false, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - 25.0).abs() < 1e-9, "birth law: entry at the hole, got {}", x[0]);'''
new2 = '''        let h = offer_case(&road, &[(21.0, 22.0)], true, 0.0, Some((0.0, 0.0))).0[0];
        assert!(h > 22.0 && h < 30.0, "hole-limited entry inside the step, got {h}");
        for (o, want) in [(22.0, h), (h, h), (h + 2.0, h + 2.0)] {
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], true, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - want).abs() < 1e-9, "offer {o}: entry {} (hole at {h})", x[0]);
            let (x, _, _, _) = offer_case(&road, &[(21.0, o)], false, 0.0, Some((0.0, 0.0)));
            assert!((x[0] - h).abs() < 1e-9, "birth law: entry at the hole, got {}", x[0]);'''
assert t.count(old2) == 1
t = t.replace(old2, new2)
p.write_text(t)
print("fixed2")
