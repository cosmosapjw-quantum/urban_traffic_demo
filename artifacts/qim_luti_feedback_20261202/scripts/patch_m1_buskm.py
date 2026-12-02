#!/usr/bin/env python3
"""Report fix: actual bus-km counts a detoured leg at the length of the detour it drove (the road
length of its route tag), not at the scheduled leg length. Report-only; dynamics and state unchanged.
usage: patch_m1_buskm.py WORKTREE"""
import pathlib, sys

W = pathlib.Path(sys.argv[1]) / 'crates/metroflow-rust/src'


def sub(path, old, new, count=1):
    p = W / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f'{path}: expected {count} of {old[:70]!r}, found {n}')
    p.write_text(t.replace(old, new))


M = 'v1_qim_mm.rs'
sub(M, """        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {""", """        // Driven length of the detoured legs that left the road: the detour route's road length
        // replaces the scheduled leg length in the actual bus-km.
        let ext = self.road_state.extra_routes.clone();
        let mut detour_extra_m = vec![0f64; mm.net.lines.len()];
        for v in self.vtrips.iter().filter(|v| v.mode == 2 && v.exit.is_finite()) {
            let li = mm.net.run_line[v.run as usize] as usize;
            let l = &mm.net.lines[li];
            if l.detour.get(v.leg as usize).copied().flatten() == Some(v.tag) {
                let len: f64 = self.road.qim_path_ext(&ext, v.tag).iter().map(|&c| self.road.qim_cell_length(c)).sum();
                detour_extra_m[li] += len - l.leg_m[v.leg as usize];
            }
        }
        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {""")
sub(M, """                "actual_bus_km": rs.iter().map(|r| if r.done { len_m } else { l.leg_m.iter().take((r.next as usize).saturating_sub(1)).sum::<f64>() }).sum::<f64>() / 1000.,""",
    """                "actual_bus_km": (rs.iter().map(|r| if r.done { len_m } else { l.leg_m.iter().take((r.next as usize).saturating_sub(1)).sum::<f64>() }).sum::<f64>()
                    + detour_extra_m[li]) / 1000.,
                "detour_extra_bus_km": detour_extra_m[li] / 1000.,""")
print('bus-km patched')
