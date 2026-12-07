#!/usr/bin/env python3
"""Held-out validation of the v2 street generator (atlas_fabric): leave one town out.

usage: fabric_validate.py FAB2_DIR WORK_DIR OUT_JSON [--seeds 11,12] [--terrain flat] [--jobs 8]
       [--population 100000] [--families compact,finegrain,...]

For every town h of every family: the family is calibrated without h (fabric_calibration.py
--exclude h), cities are generated from that table (metroflow-morph-city generate-with) and measured
like the mapped towns (street_fabric_v2.py city). For each statistic the script reports, over the
towns of the family, the median of
  spread    D(h, B)   held-out town against the barycentre B of the other towns: how far a town lies
                      from a typical town of its family, the best a typical-town generator can do;
  generated D(G, h)   generated city G (mean over seeds) against the held-out town;
  fidelity  D(G, B)   generated city against the table it was generated from;
and the ratio generated / spread (1 for a generator that makes the typical town exactly). D is the
1-Wasserstein distance between quantile functions (of logarithms for positive scale quantities) or
the absolute difference of a scalar. Per band of r / R the same for block areas. Raw OSM extracts
are not read here; only the v2 fingerprints (aggregates) and generated cities.
"""
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402

WT = os.path.dirname(os.path.dirname(HERE))
BIN = os.path.join(WT, "target", "release", "metroflow-morph-city")
# (name, getter, scale): scale "log" compares logarithms of a positive quantity, "lin" the values
QUANTILES = [
    ("block_face_m2", lambda t: t["blocks"]["face_q"], "log"),
    ("block_elongation", lambda t: t["blocks"]["face_elong_q"], "log"),
    ("segment_length_m", lambda t: t["segments"]["length_q"], "log"),
    ("dead_end_length_m", lambda t: t["segments"]["dead_end_length_q"], "log"),
    ("main_cell_face_ha", lambda t: t.get("main_cells", {}).get("face_ha_q"), "log"),
    ("stem_off_perpendicular_deg", lambda t: t["junction"]["stem_off_perpendicular_q"], "lin"),
    ("through_deflection_deg", lambda t: t["junction"]["through_deflection_q"], "lin"),
]
SCALARS = [
    ("dead_end_share", lambda t: t["degree"]["dead_end_share"]),
    ("four_way_share", lambda t: t["degree"]["four_way_share"]),
    ("junctions_per_km2", lambda t: t["degree"]["junctions_per_km2"]),
    ("street_km_per_km2", lambda t: t["segments"]["street_km_per_km2"]),
    ("psi4", lambda t: t["orientation"]["psi4"]),
]


def w1(a, b, scale):
    if not a or not b:
        return None
    a, b = np.asarray(a, float), np.asarray(b, float)
    if len(a) != len(b):
        k = min(len(a), len(b))
        lv = (np.arange(k) + 0.5) / k
        a = np.interp(lv, (np.arange(len(a)) + 0.5) / len(a), a)
        b = np.interp(lv, (np.arange(len(b)) + 0.5) / len(b), b)
    if scale == "log":
        if (a <= 0).any() or (b <= 0).any():
            return None
        a, b = np.log(a), np.log(b)
    return float(np.mean(np.abs(a - b)))


def mean_q(rows):
    rows = [r for r in rows if r]
    if not rows:
        return None
    k = min(len(r) for r in rows)
    return [float(x) for x in np.mean([r[:k] for r in rows], axis=0)]


def distances(x, y):
    """Distances between two fingerprints (town dicts), statistic by statistic."""
    out = {}
    for name, get, scale in QUANTILES:
        try:
            out[name] = w1(get(x), get(y), scale)
        except (KeyError, TypeError):
            out[name] = None
    for name, get in SCALARS:
        try:
            a, b = get(x), get(y)
            out[name] = abs(a - b) if a is not None and b is not None and np.isfinite(a) and np.isfinite(b) else None
        except KeyError:
            out[name] = None
    for b in range(3):
        try:
            out[f"block_face_m2_band{b}"] = w1(x["blocks_by_band"][b]["face_q"], y["blocks_by_band"][b]["face_q"], "log")
        except (KeyError, IndexError, TypeError):
            out[f"block_face_m2_band{b}"] = None
    return out


def barycentre(towns):
    """Typical town of a list of fingerprints: quantile functions averaged level by level."""
    out = {"blocks": {}, "segments": {}, "junction": {}, "degree": {}, "orientation": {}, "main_cells": {}, "blocks_by_band": [{}, {}, {}]}
    out["blocks"]["face_q"] = mean_q([t["blocks"]["face_q"] for t in towns])
    out["blocks"]["face_elong_q"] = mean_q([t["blocks"]["face_elong_q"] for t in towns])
    out["segments"]["length_q"] = mean_q([t["segments"]["length_q"] for t in towns])
    out["segments"]["dead_end_length_q"] = mean_q([t["segments"]["dead_end_length_q"] for t in towns])
    out["main_cells"]["face_ha_q"] = mean_q([t.get("main_cells", {}).get("face_ha_q") for t in towns])
    out["junction"]["stem_off_perpendicular_q"] = mean_q([t["junction"]["stem_off_perpendicular_q"] for t in towns])
    out["junction"]["through_deflection_q"] = mean_q([t["junction"]["through_deflection_q"] for t in towns])
    for name, get in SCALARS:
        vals = [get(t) for t in towns]
        vals = [v for v in vals if v is not None and np.isfinite(v)]
        key = {"dead_end_share": "degree", "four_way_share": "degree", "junctions_per_km2": "degree", "street_km_per_km2": "segments", "psi4": "orientation"}[name]
        out[key][{"psi4": "psi4"}.get(name, name)] = float(np.mean(vals)) if vals else None
    for b in range(3):
        out["blocks_by_band"][b]["face_q"] = mean_q([t["blocks_by_band"][b].get("face_q") for t in towns if len(t.get("blocks_by_band", [])) > b])
    return out


def run(cmd, log):
    with open(log, "a") as fh:
        return subprocess.run(cmd, stdout=fh, stderr=fh).returncode


def one(job):
    """Calibrate without the held-out town, generate the seeds, measure them."""
    fab_dir, work, family, held, seeds, terrain, population = job
    d = os.path.join(work, held)
    os.makedirs(d, exist_ok=True)
    cal = os.path.join(d, "calibration.json")
    log = os.path.join(d, "log.txt")
    if not os.path.exists(cal):
        run([sys.executable, os.path.join(HERE, "fabric_calibration.py"), fab_dir, cal, "--exclude", held], log)
    made = []
    for seed in seeds:
        city, rec, fab = (os.path.join(d, f"{x}_{seed}.json") for x in ("city", "receipt", "fab"))
        if not os.path.exists(fab):
            if not os.path.exists(city) and run([BIN, "generate-with", cal, f"fabric-{family}", terrain, "12000", str(seed), str(population), city, rec], log) != 0:
                continue
            if run([sys.executable, os.path.join(HERE, "street_fabric_v2.py"), "city", city, fab], log) != 0:
                continue
        made.append(json.load(open(fab))["town"])
    return held, made


def main(argv):
    fab_dir, work, target = argv[1:4]
    opt = {a[2:]: argv[i + 1] for i, a in enumerate(argv) if a.startswith("--")}
    seeds = [int(x) for x in opt.get("seeds", "11,12").split(",")]
    terrain, jobs, population = opt.get("terrain", "flat"), int(opt.get("jobs", "8")), int(opt.get("population", "100000"))
    fabs = {}
    for name in sorted(os.listdir(fab_dir)):
        if name.endswith(".json"):
            f = json.load(open(os.path.join(fab_dir, name)))
            if f.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(f["key"]):
                fabs[f["key"]] = f
    families = opt.get("families", ",".join(fc.FAMILIES)).split(",")
    todo = [(fab_dir, work, fc.family_of(k), k, seeds, terrain, population) for k in sorted(fabs) if fc.family_of(k) in families]
    os.makedirs(work, exist_ok=True)
    with ThreadPoolExecutor(jobs) as pool:
        generated = dict(pool.map(one, todo))
    report = {"schema": "metroflow_fabric_validation_v1", "seeds": seeds, "terrain": terrain, "population": population,
              "distance": "1-Wasserstein between quantile functions (of logarithms for positive scale quantities); absolute difference for scalars",
              "families": {}}
    for family in families:
        keys = [k for k in sorted(fabs) if fc.family_of(k) == family]
        rows = {}
        for h in keys:
            rest = [fabs[k]["town"] for k in keys if k != h]
            bary = barycentre(rest)
            town = fabs[h]["town"]
            g = generated.get(h, [])
            per = {"spread": distances(town, bary), "generated": [], "fidelity": []}
            for city in g:
                per["generated"].append(distances(city, town))
                per["fidelity"].append(distances(city, bary))
            rows[h] = per
        summary = {}
        stats = list(next(iter(rows.values()))["spread"].keys()) if rows else []
        for s in stats:
            sp = [r["spread"][s] for r in rows.values() if r["spread"][s] is not None]
            ge = [float(np.mean(v)) for r in rows.values() for v in [[x[s] for x in r["generated"] if x[s] is not None]] if v]
            fi = [float(np.mean(v)) for r in rows.values() for v in [[x[s] for x in r["fidelity"] if x[s] is not None]] if v]
            if not sp or not ge:
                continue
            summary[s] = {"spread_median": float(np.median(sp)), "generated_median": float(np.median(ge)), "fidelity_median": float(np.median(fi)),
                          "ratio_generated_to_spread": float(np.median(ge) / np.median(sp)) if np.median(sp) > 0 else None,
                          "towns": len(sp), "towns_generated": len(ge)}
        failed = [h for h in keys if not generated.get(h)]
        report["families"][family] = {"towns": keys, "held_out_without_city": failed, "summary": summary, "per_town": rows}
    with open(target, "w") as fh:
        json.dump(report, fh, indent=1)
    for family, F in report["families"].items():
        print(family, len(F["towns"]), "towns; no city for", F["held_out_without_city"])
        for s, v in F["summary"].items():
            print(f"  {s:28s} spread {v['spread_median']:8.3f} generated {v['generated_median']:8.3f} fidelity {v['fidelity_median']:8.3f} ratio {v['ratio_generated_to_spread'] or float('nan'):5.2f}")


if __name__ == "__main__":
    main(sys.argv)
