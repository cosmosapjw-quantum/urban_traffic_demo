#!/usr/bin/env python3
"""Block sizes of held-out generated cities against their towns (diagnosis of the block-size gap).

usage: fabric_block_diagnosis.py FAB2_DIR VALIDATION_WORK_DIR OUT_JSON [--seeds 11,12]

VALIDATION_WORK_DIR is the keyed directory that fabric_validate.py fills (WORK/<key>/<town>/ with
fab_<seed>.json and city_<seed>.json). For every held-out town and seed, against the town's own
fingerprint: blocks per km2 (ratio), the share of block area in the largest 10% of blocks (two top
mid-mass levels of the face quantiles: an approximation), the share of block area that is unbuilt land, and the
ratio of generated to town block-area quantiles at the mid-mass levels. Medians by family.
Aggregates only; no OSM extract is read.
"""
import glob
import hashlib
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402

UNBUILT_TOWN = ("open", "farm", "forest", "water")
UNBUILT_CITY = ("open_space", "forest", "farm", "water")
LEVELS = (0, 4, 9, 14, 18, 19)


def top10(q):
    q = np.asarray(q, float)
    return float(q[-2:].sum() / q.sum())


def main(fab_dir, work, target, seeds=None):
    towns = {}
    digest = hashlib.sha256()
    for p in sorted(glob.glob(os.path.join(fab_dir, "*.json"))):
        f = json.load(open(p))
        if f.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(f["key"]):
            towns[f["key"]] = f
    rows = {}
    for key, f in towns.items():
        d = os.path.join(work, key)
        t = f["town"]
        tq = np.asarray(t["blocks"]["face_q"], float)
        shares = t.get("landuse", {}).get("shares", {})
        for fab in sorted(glob.glob(os.path.join(d, "fab_*.json"))):
            seed = fab.rsplit("_", 1)[1].split(".")[0]
            if seeds and int(seed) not in seeds:
                continue
            digest.update(open(fab, "rb").read())
            g = json.load(open(fab))["town"]
            city = json.load(open(os.path.join(d, f"city_{seed}.json")))
            area = sum(b["area_m2"] for b in city["blocks"])
            gq = np.asarray(g["blocks"]["face_q"], float)
            rows.setdefault(fc.family_of(key), []).append({
                "town": key, "seed": int(seed),
                "blocks_per_km2_ratio": g["blocks"]["per_km2"] / t["blocks"]["per_km2"],
                "top10_area_share": [top10(gq), top10(tq)],
                "unbuilt_share": [sum(b["area_m2"] for b in city["blocks"] if b["use"] in UNBUILT_CITY) / area,
                                  sum(shares.get(u, 0.0) for u in UNBUILT_TOWN)],
                "face_q_ratio": [float(x) for x in gq / tq],
            })
    out = {"schema": "metroflow_fabric_block_diagnosis_v1", "levels_shown": list(LEVELS),
           "level_meaning": "mid-mass level k of 20: (k + 1/2) / 20",
           "top10_note": "share of block area in the largest 10% of blocks, approximated by the two highest of 20 mid-mass levels of the face quantiles",
           "provenance": {"work_dir": os.path.abspath(work), "seeds": sorted(seeds) if seeds else "all",
                          "measured_files_sha256": digest.hexdigest(), "tool_sha256": hashlib.sha256(open(__file__, "rb").read()).hexdigest()},
           "families": {}}
    for fam, rs in rows.items():
        med = lambda xs: float(np.median(xs))
        out["families"][fam] = {
            "cities": len(rs),
            "blocks_per_km2_ratio_median": med([r["blocks_per_km2_ratio"] for r in rs]),
            "top10_area_share_median": {"generated": med([r["top10_area_share"][0] for r in rs]), "town": med([r["top10_area_share"][1] for r in rs])},
            "unbuilt_share_median": {"generated": med([r["unbuilt_share"][0] for r in rs]), "town": med([r["unbuilt_share"][1] for r in rs])},
            "face_q_ratio_geometric_mean": {str(k): float(np.exp(np.mean([np.log(r["face_q_ratio"][k]) for r in rs]))) for k in LEVELS},
            "per_city": rs,
        }
    with open(target, "w") as fh:
        json.dump(out, fh, indent=1)
    for fam, F in out["families"].items():
        print(f"{fam:10s} cities {F['cities']:3d} blocks/km2 x{F['blocks_per_km2_ratio_median']:.2f} "
              f"top10% {F['top10_area_share_median']['generated']:.2f}/{F['top10_area_share_median']['town']:.2f} "
              f"unbuilt {F['unbuilt_share_median']['generated']:.2f}/{F['unbuilt_share_median']['town']:.2f} "
              f"face_q ratio {[round(v, 2) for v in F['face_q_ratio_geometric_mean'].values()]}")


if __name__ == "__main__":
    opt = {a[2:]: sys.argv[i + 1] for i, a in enumerate(sys.argv) if a.startswith("--")}
    main(*sys.argv[1:4], seeds={int(x) for x in opt["seeds"].split(",")} if "seeds" in opt else None)
