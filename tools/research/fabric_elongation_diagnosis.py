#!/usr/bin/env python3
"""Block-shape (elongation) diagnosis and non-regression comparison across fabric generator builds.

usage: fabric_elongation_diagnosis.py FAB2_DIR OUT_JSON NAME=REPORT_JSON:WORK_DIR [NAME=...] [--base NAME]

Uses only metrics and held-out validation ratios already defined in fabric_validate.py and
docs/research/CITY_MORPHOLOGY_20261207.md (no new acceptance criteria):
  - Held-out block_elongation ratio (generated / spread), per-seed ratios keyed by seed from
    run.identities, all 15 validation ratios (12 core + 3 block-area bands), and the 60-ratio
    geometric mean across 5 families x 12 core statistics (and per seed).
  - All 20 mid-mass levels ((k + 0.5)/20, k=0..19) of blocks.face_elong_q for family towns vs
    held-out generated cities (both seeds and seed 11 alone), below_towns indices, exact 47.5%
    level (k=9), true 50% median 0.5*(q[9]+q[10]), 92.5% level (k=18), and 1-Wasserstein
    distances (log-scale matching fabric_validate.py, and linear).
  - Area-binned elongation (town.face_elong_by_area: 6 area bins x 10 mid-mass levels) at the
    45% level (k=4) and true 50% level 0.5*(q[4]+q[5]).
  - Block-count and block-size non-regression metrics (made_over_mixture, blocks_per_km2_ratio,
    top10_area_share, block-area 47.5% and 97.5% ratios).
  - Paired (town, seed) ratio changes against --base with a 2,000-draw bootstrap over towns
    (generator seed 20261211).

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
import fabric_block_count_ablation as ab  # noqa: E402
import fabric_calibration as fc  # noqa: E402
import fabric_validate as fv  # noqa: E402

STATS_12 = (
    "block_face_m2",
    "block_elongation",
    "segment_length_m",
    "dead_end_length_m",
    "main_cell_face_ha",
    "stem_off_perpendicular_deg",
    "through_deflection_deg",
    "dead_end_share",
    "four_way_share",
    "junctions_per_km2",
    "street_km_per_km2",
    "psi4",
)
STATS_15 = STATS_12 + ("block_face_m2_band0", "block_face_m2_band1", "block_face_m2_band2")
SEEDS = (11, 12)
PAIRED_KEYS = (
    "elong_w1_log_to_heldout",
    "elong_47_5",
    "elong_50",
    "elong_92_5",
    "made_over_mixture",
    "blocks_per_km2_ratio",
    "block_area_level_47_5_ratio",
    "block_area_level_97_5_ratio",
)
BOOTSTRAP = 2000


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def summarize_by_area(town_dicts, count_key):
    """Aggregate the 6 area bins of face_elong_by_area across towns or generated cities."""
    bins = []
    n_bins = max((len(t.get("face_elong_by_area") or []) for t in town_dicts), default=0)
    for idx in range(n_bins):
        l45, m50, bounds = [], [], None
        for t in town_dicts:
            arr = t.get("face_elong_by_area") or []
            if idx >= len(arr):
                continue
            b = arr[idx]
            if bounds is None and b.get("face_m2") is not None:
                bounds = b["face_m2"]
            q = b.get("face_elong_q") or []
            if len(q) >= 10:
                l45.append(float(q[4]))
                m50.append(0.5 * (float(q[4]) + float(q[5])))
        bins.append({
            "bin_index": idx,
            "face_m2": bounds,
            count_key: len(l45),
            "level_45": float(np.median(l45)) if l45 else None,
            "median_50": float(np.median(m50)) if m50 else None,
        })
    return bins


def per_seed_validation(rep, fams):
    """Per-seed ratios keyed by seed from run.identities (matching review3_analysis.py)."""
    out = {}
    comb_logs = []
    seed_logs = {s: [] for s in SEEDS}
    for fam in fams:
        F = rep["families"].get(fam)
        if not F:
            continue
        rows = F["per_town"]
        keyed = {}
        for town, row in rows.items():
            run = row.get("run") or {}
            ids = run.get("identities") or {}
            ok = [int(s) for s in ids]
            assert len(ok) == len(row["generated"]), (fam, town, ok, len(row["generated"]))
            keyed[town] = dict(zip(ok, row["generated"]))
        fam_out = {"all_ratios": {}, "all_per_seed": {}}
        for s in STATS_15:
            summ = F["summary"].get(s)
            fam_out["all_ratios"][s] = summ.get("ratio_generated_to_spread") if summ else None
        for s in STATS_12:
            sp_vals = [r["spread"][s] for r in rows.values() if r["spread"].get(s) is not None]
            sp_med = float(np.median(sp_vals)) if sp_vals else None
            ratio = fam_out["all_ratios"].get(s)
            if ratio is not None and ratio > 0:
                comb_logs.append(float(np.log(ratio)))
            ps = {}
            for seed in SEEDS:
                vals = [keyed[t][seed][s] for t in rows if seed in keyed[t] and keyed[t][seed].get(s) is not None]
                r_seed = float(np.median(vals) / sp_med) if vals and sp_med and sp_med > 0 else None
                ps[str(seed)] = r_seed
                if r_seed is not None and r_seed > 0:
                    seed_logs[seed].append(float(np.log(r_seed)))
            fam_out["all_per_seed"][s] = ps
        el_summ = F["summary"].get("block_elongation") or {}
        fam_out["block_elongation"] = {
            "ratio_generated_to_spread": el_summ.get("ratio_generated_to_spread"),
            "generated_median": el_summ.get("generated_median"),
            "spread_median": el_summ.get("spread_median"),
            "fidelity_median": el_summ.get("fidelity_median"),
            "towns": el_summ.get("towns"),
            "towns_generated": el_summ.get("towns_generated"),
            "per_seed": fam_out["all_per_seed"].get("block_elongation", {}),
        }
        out[fam] = fam_out
    gm60 = float(np.exp(np.mean(comb_logs))) if comb_logs else None
    gm60_seed = {str(s): (float(np.exp(np.mean(seed_logs[s]))) if seed_logs[s] else None) for s in SEEDS}
    return out, gm60, gm60_seed


def city_row(city_dir, seed, town_fp, fam_name):
    rc = json.load(open(os.path.join(city_dir, f"receipt_{seed}.json")))
    cal = json.load(open(os.path.join(city_dir, "calibration.json")))["families"][fam_name]
    g = json.load(open(os.path.join(city_dir, f"fab_{seed}.json")))["town"]
    made, expected, filled, levels, _ = ab.mixture(rc, cal)
    tq_area = np.asarray(town_fp["blocks"]["face_q"], float)
    gq_area = np.asarray(g["blocks"]["face_q"], float)
    tq_el_list = town_fp["blocks"]["face_elong_q"]
    gq_el_list = g["blocks"]["face_elong_q"]
    gq_el = np.asarray(gq_el_list, float)
    return {
        "seed": seed,
        "identity": rc["identity"],
        "made": made,
        "expected_mixture": expected,
        "made_over_mixture": made / expected,
        "blocks_per_km2_ratio": g["blocks"]["per_km2"] / town_fp["blocks"]["per_km2"],
        "top10_area_share": ab.top10(gq_area),
        "top10_area_share_town": ab.top10(tq_area),
        "block_area_level_47_5_ratio": float(gq_area[9] / tq_area[9]),
        "block_area_level_97_5_ratio": float(gq_area[19] / tq_area[19]),
        "elong_w1_log_to_heldout": fv.w1(gq_el_list, tq_el_list, "log"),
        "elong_w1_lin_to_heldout": fv.w1(gq_el_list, tq_el_list, "lin"),
        "elong_47_5": float(gq_el[9]),
        "elong_50": 0.5 * (float(gq_el[9]) + float(gq_el[10])),
        "elong_92_5": float(gq_el[18]),
        "_elong_q": [float(x) for x in gq_el],
        "_town_dict": g,
    }


def summarize_build_family(rows, town_levels_20, val_fam):
    out = {
        "cities": len(rows),
        "towns": len({r["town"] for r in rows}),
        "validation": val_fam,
    }
    if not rows:
        return out
    seed11 = [r for r in rows if r["seed"] == 11]
    qs = np.asarray([r["_elong_q"] for r in rows], float)
    med_20 = [float(x) for x in np.median(qs, axis=0)]
    out["levels_20"] = med_20
    if seed11:
        out["levels_20_seed11"] = [float(x) for x in np.median(np.asarray([r["_elong_q"] for r in seed11], float), axis=0)]
    else:
        out["levels_20_seed11"] = None
    below = [k for k in range(20) if med_20[k] < town_levels_20[k]]
    out["below_towns"] = below
    out["below_towns_count"] = len(below)
    out["curve_w1_log_to_town_median"] = fv.w1(med_20, town_levels_20, "log")
    out["curve_w1_lin_to_town_median"] = fv.w1(med_20, town_levels_20, "lin")
    out["face_elong_by_area"] = summarize_by_area([r["_town_dict"] for r in rows], "cities")

    for k in (
        "elong_w1_log_to_heldout",
        "elong_w1_lin_to_heldout",
        "elong_47_5",
        "elong_50",
        "elong_92_5",
        "made_over_mixture",
        "blocks_per_km2_ratio",
        "top10_area_share",
        "top10_area_share_town",
    ):
        vals = [r[k] for r in rows if r[k] is not None]
        vals11 = [r[k] for r in seed11 if r[k] is not None]
        out[k + "_median"] = float(np.median(vals)) if vals else None
        out[k + "_median_seed11"] = float(np.median(vals11)) if vals11 else None
        out[k + "_quartiles"] = [float(np.percentile(vals, 25)), float(np.percentile(vals, 75))] if vals else None
    for k in ("block_area_level_47_5_ratio", "block_area_level_97_5_ratio"):
        vals = [r[k] for r in rows if r[k] is not None and r[k] > 0]
        out[k + "_geometric_mean"] = float(np.exp(np.mean(np.log(vals)))) if vals else None
    return out


def main(argv):
    fab_dir, target = argv[1], argv[2]
    opt = {a[2:]: argv[i + 1] for i, a in enumerate(argv) if a.startswith("--")}
    specs = [a for a in argv[3:] if "=" in a and not a.startswith("--") and a not in opt.values()]
    base = opt.get("base", specs[0].split("=")[0])

    towns = {}
    fp_digest = hashlib.sha256()
    for p in sorted(glob.glob(os.path.join(fab_dir, "*.json"))):
        f = json.load(open(p))
        if f.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(f["key"]):
            fp_digest.update(os.path.basename(p).encode() + bytes.fromhex(sha256_file(p)))
            towns[f["key"]] = f["town"]

    fams = list(fc.FAMILIES)
    builds_prov, rows_by_build, val_by_build = {}, {}, {}
    for spec in specs:
        name, rest = spec.split("=", 1)
        report_path, work = rest.split(":", 1)
        rep = json.load(open(report_path))
        d0 = os.path.join(work, rep["provenance"]["cache_key"])
        val_fams, gm60, gm60_seed = per_seed_validation(rep, fams)
        val_by_build[name] = val_fams
        builds_prov[name] = {
            "report": os.path.abspath(report_path),
            "report_sha256": sha256_file(report_path),
            "cities_dir": os.path.abspath(d0),
            "binary_sha256": rep["provenance"]["binary_sha256"],
            "cache_key": rep["provenance"]["cache_key"],
            "git": rep["provenance"].get("git"),
            "geometric_mean_60": gm60,
            "geometric_mean_60_per_seed": gm60_seed,
            "held_out_without_city": {fam: F["held_out_without_city"] for fam, F in rep["families"].items()},
            "failed_steps": {fam: F["failed_steps"] for fam, F in rep["families"].items()},
            "failures": [
                {
                    "family": fam,
                    "town": town,
                    "seed": fl.get("seed"),
                    "step": fl.get("step"),
                    "error": ([x for x in fl.get("log_tail", []) if "Error" in x] or fl.get("log_tail", [""]) or [""])[-1],
                }
                for fam, F in rep["families"].items()
                for town, row in F["per_town"].items()
                for fl in (row.get("run") or {}).get("failures", [])
            ],
        }
        rs = []
        for fam, F in rep["families"].items():
            for town, row in F["per_town"].items():
                for seed, ident in sorted(((row.get("run") or {}).get("identities") or {}).items()):
                    r = city_row(os.path.join(d0, town), int(seed), towns[town], fam)
                    assert r["identity"] == ident, (name, town, seed)
                    r.update({"town": town, "family": fam})
                    rs.append(r)
        rows_by_build[name] = rs

    rng = np.random.default_rng(20261211)
    out = {
        "schema": "metroflow_fabric_elongation_diagnosis_v1",
        "base": base,
        "levels": "mid-mass levels (k + 0.5) / 20, k = 0..19; true 50% median is 0.5 * (q[9] + q[10])",
        "note": (
            "Held-out block-elongation diagnosis and block-count/block-size non-regression comparison "
            "using the validation metrics of fabric_validate.py. Paired changes against --base match "
            f"by (town, seed) with a {BOOTSTRAP}-draw bootstrap over towns (generator seed 20261211)."
        ),
        "provenance": {
            "tool_sha256": sha256_file(__file__),
            "fingerprints": os.path.abspath(fab_dir),
            "fingerprints_sha256": fp_digest.hexdigest(),
            "builds": builds_prov,
        },
        "families": {},
    }

    for fam in fams:
        fam_towns = [towns[k] for k in sorted(towns) if fc.family_of(k) == fam]
        if fam_towns:
            t_qs = np.asarray([t["blocks"]["face_elong_q"] for t in fam_towns], float)
            t_med_20 = [float(x) for x in np.median(t_qs, axis=0)]
            t_med_50 = float(np.median([0.5 * (q[9] + q[10]) for q in t_qs]))
        else:
            t_med_20, t_med_50 = [0.0] * 20, None
        F = {
            "towns": {
                "count": len(fam_towns),
                "levels_20": t_med_20 if fam_towns else None,
                "level_47_5": t_med_20[9] if fam_towns else None,
                "median_50": t_med_50,
                "level_92_5": t_med_20[18] if fam_towns else None,
                "face_elong_by_area": summarize_by_area(fam_towns, "towns") if fam_towns else [],
            },
            "by_build": {},
            "paired_against_base": {},
        }
        for n in rows_by_build:
            rs = [r for r in rows_by_build[n] if r["family"] == fam]
            F["by_build"][n] = summarize_build_family(rs, t_med_20, val_by_build[n].get(fam))
        for n in rows_by_build:
            if n == base:
                continue
            br = [r for r in rows_by_build[base] if r["family"] == fam]
            orr = [r for r in rows_by_build[n] if r["family"] == fam]
            F["paired_against_base"][n] = {k: ab.paired(br, orr, k, rng) for k in PAIRED_KEYS}
        out["families"][fam] = F

    out["per_city"] = {
        n: [{k: v for k, v in r.items() if not k.startswith("_")} for r in rs]
        for n, rs in rows_by_build.items()
    }
    with open(target, "w") as fh:
        json.dump(out, fh, indent=1)

    for n, bp in builds_prov.items():
        gm = bp["geometric_mean_60"]
        gm_s = f"{gm:.3f}" if gm is not None else "n/a"
        print(f"build {n}: 60-ratio GM={gm_s}, per_seed={bp['geometric_mean_60_per_seed']}, failed_steps={bp['failed_steps']}")
    for fam in fams:
        tf = out["families"][fam]["towns"]
        if tf["count"] == 0:
            continue
        print(f"{fam} (towns n={tf['count']} L47.5={tf['level_47_5']:.3f} med50={tf['median_50']:.3f} L92.5={tf['level_92_5']:.3f})")
        for n, s in out["families"][fam]["by_build"].items():
            if s["cities"] == 0:
                continue
            el_r = (s["validation"] or {}).get("block_elongation", {}).get("ratio_generated_to_spread")
            el_rs = f"{el_r:.3f}" if el_r is not None else "n/a"
            print(
                f"  {n:10s} n={s['cities']:2d} | elong_ratio={el_rs} below={s['below_towns_count']:2d}/20"
                f" | L47.5={s['elong_47_5_median']:.3f} med50={s['elong_50_median']:.3f} L92.5={s['elong_92_5_median']:.3f}"
                f" | made/mix={s['made_over_mixture_median']:.3f} km2={s['blocks_per_km2_ratio_median']:.3f}"
            )


if __name__ == "__main__":
    main(sys.argv)
