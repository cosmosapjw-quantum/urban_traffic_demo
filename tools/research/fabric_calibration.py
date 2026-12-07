#!/usr/bin/env python3
"""Calibration table of the v2 generator (atlas_fabric) from the v2 street-fabric fingerprints.

usage: fabric_calibration.py FAB2_DIR OUT_JSON [--exclude KEY ...] [--summary]

A town belongs to the family of its country code (the town key prefix), as in fabric_envelope.py:
  compact kr es uy, finegrain jp np tn, estates gb, gridiron us, mixed de nl ee lu fr.
For every family the table holds
  * barycentres: the mean, level by level, of the towns' quantile functions (the 1-D Wasserstein
    barycentre: a typical town of the family, not the pooled mixture of its blocks);
  * means of the towns' scalar statistics and the per-town values they come from;
  * the pool of 1 km tiles of the family's towns, by equal-area band of the nominal disc;
  * land use of all towns, blocks without mapped land use counted as residential (as in
    street_fabric_v2.py), with the mean share of mapped block area beside it.
--exclude drops towns (a held-out fold). Every number is an aggregate of OpenStreetMap data.
"""
import glob
import json
import math
import os
import sys

import numpy as np

FAMILIES = {"compact": ("kr", "es", "uy"), "finegrain": ("jp", "np", "tn"), "estates": ("gb",), "gridiron": ("us",),
            "mixed": ("de", "nl", "ee", "lu", "fr")}
USES = ("farm", "forest", "residential", "commercial", "industrial", "civic", "open", "water")


def family_of(key):
    for name, codes in FAMILIES.items():
        if key.split("_")[0] in codes:
            return name
    return None


def bary(rows):
    rows = [r for r in rows if r]
    if not rows:
        return []
    k = min(len(r) for r in rows)
    return [float(x) for x in np.mean([r[:k] for r in rows], axis=0)]


def mean(xs):
    xs = [x for x in xs if x is not None and np.isfinite(x)]
    return float(np.mean(xs)) if xs else None


def median(xs):
    xs = [x for x in xs if x is not None and np.isfinite(x)]
    return float(np.median(xs)) if xs else None


def r4(x):
    if isinstance(x, float):
        return float(f"{x:.5g}")
    if isinstance(x, list):
        return [r4(v) for v in x]
    if isinstance(x, dict):
        return {k: r4(v) for k, v in x.items()}
    return x


def mix_mean(dicts):
    dicts = [d for d in dicts if d]
    if not dicts:
        return {}
    out = {u: float(np.mean([d.get(u, 0.0) for d in dicts])) for u in USES}
    s = sum(out.values())
    return {u: v / s for u, v in out.items() if v > 0} if s > 0 else {}


def tile_row(key, t):
    three, four = t["three_way_share"], t["four_way_share"]
    return {"town": key, "r": t["r"], "face_q": t["face_q"], "face_elong_q": t["face_elong_q"],
            "dead_ends_per_km2": t["dead_ends_per_km2"], "four_way_ratio": four / (three + four) if three + four > 0 else 0.0,
            "through_within_15": t["through_within_15"] if np.isfinite(t["through_within_15"]) else None,
            "stem_q": t["stem_off_perpendicular_q"], "sinuosity_q": t["sinuosity_q"], "dead_end_length_q": t["dead_end_length_q"],
            "psi4": t["psi4"] if np.isfinite(t["psi4"]) else None, "axis_deg": t["axis_deg"] if np.isfinite(t["axis_deg"]) else None,
            "landuse": t.get("landuse") or {}, "landuse_cover": t.get("landuse_cover", 0.0)}


def axis_alignment(tiles):
    w = [(t["n_blocks"], t["axis_deg"]) for t in tiles if t.get("axis_deg") is not None and np.isfinite(t["axis_deg"])]
    if not w:
        return None
    z = sum(n * np.exp(4j * math.radians(a)) for n, a in w) / sum(n for n, _ in w)
    return float(abs(z))


def calibrate(fabs):
    out = {"schema": "metroflow_fabric_calibration_v2", "source": "OpenStreetMap contributors, ODbL 1.0; aggregates only",
           "families": {}, "unmapped_blocks_counted_as": "residential"}
    any_fab = next(iter(fabs.values()))
    out["K"] = any_fab["K"]
    out["bands_r_over_R"] = any_fab["bands_r_over_R"][:3]
    lu_all = [f for f in fabs.values() if "landuse" in f["town"]]
    for fam in FAMILIES:
        towns = {k: f for k, f in fabs.items() if family_of(k) == fam}
        if not towns:
            continue
        T = [f["town"] for f in towns.values()]
        lu = [f for f in towns.values() if "landuse" in f["town"]]
        lu_src = lu if lu else lu_all
        dens = {k: f.get("population_per_mask_km2") for k, f in towns.items()}
        res_share = [f["town"]["landuse"]["shares"].get("residential", 0.0) for f in lu_src]
        F = {"towns": sorted(towns), "landuse_towns": sorted(f["key"] for f in lu_src), "landuse_pooled": not lu,
             "density_per_km2": median(list(dens.values())), "density_by_town": dens,
             "face_share_of_mask": mean([t["blocks"]["face_share_of_mask"] for t in T]),
             "residential_face_share": mean(res_share),
             "mapped_block_area_share": mean([f["town"]["landuse"]["mapped_block_area_share"] for f in lu_src]),
             "arterial_crossings_R": mean([t["main_crossings"]["arterial_R"] for t in T]),
             "arterial_crossings_half_R": mean([t["main_crossings"]["arterial_half_R"] for t in T]),
             "face_q": bary([t["blocks"]["face_q"] for t in T]),
             "face_elong_q": bary([t["blocks"]["face_elong_q"] for t in T]),
             "face_q_by_band": [bary([t["blocks_by_band"][b]["face_q"] for t in T]) for b in range(3)],
             "main_length_q": bary([t["segments"]["main_length_q"] for t in T]),
             "main_sinuosity_q": bary([t["segments"]["main_sinuosity_q"] for t in T]),
             "sinuosity_q": bary([t["segments"]["sinuosity_q"] for t in T]),
             "through_deflection_q": bary([t["junction"]["through_deflection_q"] for t in T]),
             "stem_q": bary([t["junction"]["stem_off_perpendicular_q"] for t in T]),
             "dead_end_length_q": bary([t["segments"]["dead_end_length_q"] for t in T]),
             "main_cell_face_ha_by_band": [bary([t["main_cells"]["area_ha_by_band"][b].get("face_ha_q", []) for t in T if "main_cells" in t]) for b in range(3)],
             "main_cell_face_ha_q": bary([t["main_cells"].get("face_ha_q", []) for t in T if "main_cells" in t]),
             "main_cell_elong_q": bary([t["main_cells"].get("elong_q", []) for t in T if "main_cells" in t]),
             "through_within_15": mean([t["junction"]["share_through_within_15"] for t in T]),
             "axis_alignment": mean([axis_alignment(f["tiles"]) for f in towns.values()]),
             "district_use_by_band": [mix_mean([f["town"]["landuse"]["district_dominant_by_band"][b] for f in lu_src]) for b in range(3)],
             "block_mix": {u: mix_mean([f["town"]["landuse"]["block_mix_by_district_class"].get(u, {}) for f in lu_src])
                           for u in USES if any(u in f["town"]["landuse"]["block_mix_by_district_class"] for f in lu_src)},
             "targets": {"dead_end_share": mean([t["degree"]["dead_end_share"] for t in T]),
                         "three_way_share": mean([t["degree"]["three_way_share"] for t in T]),
                         "four_way_share": mean([t["degree"]["four_way_share"] for t in T]),
                         "junctions_per_km2": mean([t["degree"]["junctions_per_km2"] for t in T]),
                         "main_km_per_km2": mean([t["segments"]["main_km_per_km2"] for t in T]),
                         "street_km_per_km2": mean([t["segments"]["street_km_per_km2"] for t in T]),
                         "psi4": mean([t["orientation"]["psi4"] for t in T])},
             "tiles_by_band": [[], [], []]}
        for k, f in towns.items():
            for t in f["tiles"]:
                b = 0 if t["r"] < out["bands_r_over_R"][1] else (1 if t["r"] < out["bands_r_over_R"][2] else 2)
                F["tiles_by_band"][b].append(tile_row(k, t))
        out["families"][fam] = F
    return r4(out)


def main(argv):
    src, target = argv[1], argv[2]
    exclude = set()
    if "--exclude" in argv:
        i = argv.index("--exclude")
        exclude = {x for x in argv[i + 1:] if not x.startswith("--")}
    fabs = {}
    for p in sorted(glob.glob(os.path.join(src, "*.json"))):
        f = json.load(open(p))
        if f.get("schema") != "metroflow_street_fabric_v2" or f["key"] in exclude or family_of(f["key"]) is None:
            continue
        fabs[f["key"]] = f
    cal = calibrate(fabs)
    cal["excluded"] = sorted(exclude)
    with open(target, "w") as fh:
        json.dump(cal, fh, separators=(",", ":"), ensure_ascii=False)
    if "--summary" in argv:
        for fam, F in cal["families"].items():
            print(fam, len(F["towns"]), "towns;", "landuse", len(F["landuse_towns"]), "(pooled)" if F["landuse_pooled"] else "",
                  "density", F["density_per_km2"], "arterials@R", F["arterial_crossings_R"], "tiles", [len(x) for x in F["tiles_by_band"]],
                  "face p50", F["face_q"][len(F["face_q"]) // 2] if F["face_q"] else None, "align", F["axis_alignment"])


if __name__ == "__main__":
    main(sys.argv)
