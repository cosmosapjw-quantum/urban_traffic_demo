"""Compare control runs R1 (exact, intervals on) and R2 (intervals off) of the original engine.

Usage: python3 -I analyze_controls.py r1_summary.json r2_summary.json r1_exact.stderr r2_noint.stderr OUT_JSON
"""
import json
import sys

r1s, r2s, r1e, r2e, out = sys.argv[1:6]
r1, r2 = json.load(open(r1s)), json.load(open(r2s))


def ticks(path):
    res = {}
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        for line in fh:
            if line.startswith("QIM_TICK "):
                d = json.loads(line[9:])
                res[d["end"]] = d
    return res


t1, t2 = ticks(r1e), ticks(r2e)
common = sorted(set(t1) & set(t2))
mass_diff = max(abs(t1[e]["road_mass"] - t2[e]["road_mass"]) for e in common)
argmax = max(common, key=lambda e: abs(t1[e]["road_mass"] - t2[e]["road_mass"]))
res = {
    "common_window_end": [common[0], common[-1]],
    "max_abs_road_mass_diff_r1_r2": mass_diff,
    "argmax_end": argmax,
    "r1_at_argmax": t1[argmax]["road_mass"],
    "r2_at_argmax": t2[argmax]["road_mass"],
    "r1_r2_last_common": [t1[common[-1]]["road_mass"], t2[common[-1]]["road_mass"]],
    "growth": {
        "r1": {e: {k: t1[e][k] for k in ("cell_packets", "cell_parts", "events", "node_iter_max")} for e in (25500, 25600, 25700, 25750) if e in t1},
        "r2": {e: {k: t2[e][k] for k in ("cell_packets", "cell_parts", "events", "node_iter_max")} for e in (25500, 25600, 25700, 25750) if e in t2},
    },
}
cell_cmp = {}
for key in ("25500.0", "25600.0", "25700.0"):
    a, b = r1["cells"].get(key), r2["cells"].get(key)
    if a and b:
        dm = [abs(x - y) for x, y in zip(a["mass"], b["mass"])]
        cell_cmp[key] = {
            "n_cells": len(dm),
            "max_abs_cell_mass_diff": max(dm),
            "sum_abs_cell_mass_diff": sum(dm),
            "total_mass_r1": sum(a["mass"]),
            "total_mass_r2": sum(b["mass"]),
        }
res["cell_compare"] = cell_cmp
c27, c28 = r2["cells"].get("27000.0"), r2["cells"].get("28800.0")
if c27 and c28:
    dex = [y - x for x, y in zip(c27["exited"], c28["exited"])]
    den = [y - x for x, y in zip(c27["entered"], c28["entered"])]
    dm = [abs(y - x) for x, y in zip(c27["mass"], c28["mass"])]
    occupied = [i for i, m in enumerate(c28["mass"]) if m > 1e-9]
    stopped = [i for i in occupied if c28["speed"][i] < 1e-3]
    res["r2_freeze_27000_28800"] = {
        "sum_exited_delta": sum(dex),
        "sum_entered_delta": sum(den),
        "max_abs_cell_mass_change": max(dm),
        "occupied_cells": len(occupied),
        "occupied_cells_speed_lt_1e-3": len(stopped),
        "mass_in_stopped_cells": sum(c28["mass"][i] for i in stopped),
        "total_mass_28800": sum(c28["mass"]),
        "min_speed_occupied": min(c28["speed"][i] for i in occupied),
        "totals_27000": c27.get("totals"),
        "totals_28800": c28.get("totals"),
    }
json.dump(res, open(out, "w"), indent=1)
print(json.dumps(res, indent=1)[:4000])
