#!/usr/bin/env python3
"""Separate the remaining block-density gap (generated vs measured towns) without generator builds.

usage:
  fabric_density_gap_split.py FAB2_DIR ABLATION_JSON OUT_JSON [--builds trace,both] [NAME=CITIES_DIR ...]
  fabric_density_gap_split.py FAB2_DIR --towns-only OUT_JSON

Part 1 (towns only, build-free from FAB2_DIR/*.json):
  For each mapped town h, compares its own tile-mixture expectations (from its kept 1 km tiles'
  10-level face_q and area) against its measured block count N_h = town.blocks.n:
    * own_mask_weighted_face_over_measured: F_h * (sum_t M_t / mu_q_t) / (sum_t M_t) / N_h,
      where F_h = mask.km2 * 1e6 * face_share_of_mask is the town's measured total block-face
      area, M_t = tile.mask_share * 1e6, and mu_q_t = mean(tile.face_q). Split multiplicatively:
        1) town_tail_over_q20        = (F_h / mean(town.face_q)) / N_h
        2) q20_over_tile_block_mean  = mean(town.face_q) / (sum_t n_t * mu_q_t / sum_t n_t)
           (product 1 x 2 = own_block_weighted_face_over_measured)
        3) tile_spatial_weighting    = (sum_t n_t * mu_q_t / sum_t n_t) * (sum_t M_t / mu_q_t) / (sum_t M_t)
    * own_band_use_face_over_measured: the generator's band x built-land-use tile mixture rule
      applied to town h's own tiles on F_h, over N_h.
    * own_mask_area_over_measured: the mask-weighted density applied to full mask area M_h
      instead of block-face area F_h (and tile_within_mask_over_measured within kept tiles alone).

Part 2 (exact 5-factor multiplicative split of LOTO density gap, for builds in ABLATION_JSON):
  For every held-out generated city (town h, seed) of each selected build:
    gen.per_km2 / town.per_km2
      = own_tile_over_town                [E_own_h / N_h]
      x heldout_mix_over_own_tile         [(E_mix / A_ring) / (E_own_h / F_h)]
      x made_over_mixture                 [made / E_mix]
      x measured_over_refined_density     [(N_g / F_g) / (made / A_ring)]
      x face_share_ratio                  [s_face_g / s_face_h]
  (recorded on both the mask-weighted own-tile basis and the band-x-use own-tile basis).
  Where city_<seed>.json is present beside fab_<seed>.json, measured_over_refined_density is
  further split into footprint_over_refined_density x raster_over_footprint_density.
Aggregates only; no raw OSM extract is read.
"""
import glob
import hashlib
import json
import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402

BUILT_SKIP = {"open", "forest", "farm", "water"}
DEFAULT_BANDS = (0.0, 1.0 / math.sqrt(3.0), math.sqrt(2.0 / 3.0), math.inf)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def band_of(r, bands):
    if r < bands[1]:
        return 0
    if r < bands[2]:
        return 1
    return 2


def town_row(d):
    """Build-free tile-mixture expectations of one mapped town against its measured block count."""
    tb = d["town"]["blocks"]
    m_km2 = float(d["mask"]["km2"])
    m_h = m_km2 * 1e6
    n_h = int(tb["n"])
    s_face = float(tb["face_share_of_mask"])
    f_h = s_face * m_h
    q20 = np.asarray(tb["face_q"], float)
    mu_q20 = float(np.mean(q20))
    assert n_h > 0 and m_h > 0 and f_h > 0 and mu_q20 > 0, d.get("key")

    tls = [t for t in d.get("tiles", []) if t.get("face_q")]
    assert tls, f"town {d.get('key')} has no tiles with face_q"
    nt = np.array([t["n_blocks"] for t in tls], float)
    mt = np.array([t["mask_share"] * 1e6 for t in tls], float)
    muq = np.array([float(np.mean(t["face_q"])) for t in tls], float)
    assert np.all(muq > 0) and nt.sum() > 0 and mt.sum() > 0, d.get("key")

    tile_block_share = float(nt.sum() / n_h)
    tile_mask_share = float(mt.sum() / m_h)
    dens_mask = float(np.sum(mt / muq) / mt.sum())
    e_own_mask = f_h * dens_mask
    own_mask_over_n = e_own_mask / n_h

    town_tail_over_q20 = (f_h / mu_q20) / n_h
    mu_tile_n = float(np.sum(nt * muq) / nt.sum())
    q20_over_tile_block_mean = mu_q20 / mu_tile_n
    own_block_over_n = (f_h / mu_tile_n) / n_h
    tile_spatial_weighting = mu_tile_n * dens_mask

    assert abs(town_tail_over_q20 * q20_over_tile_block_mean - own_block_over_n) <= 1e-12 * own_block_over_n
    assert abs(town_tail_over_q20 * q20_over_tile_block_mean * tile_spatial_weighting - own_mask_over_n) <= 1e-12 * own_mask_over_n

    # Generator's band x built-landuse tile mixture rule applied to the town's own tiles on F_h
    bands_lim = d.get("bands_r_over_R") or list(DEFAULT_BANDS)
    by_b = [[], [], []]
    for t in tls:
        by_b[band_of(float(t["r"]), bands_lim)].append(t)
    dom_by_b = d["town"].get("landuse", {}).get("district_dominant_by_band", [{}, {}, {}])
    dens_blu = 0.0
    for b in range(3):
        pool = by_b[b] or next(p for p in by_b if p)
        dom_raw = dom_by_b[b] if b < len(dom_by_b) else {}
        dom = {c: float(v) for c, v in dom_raw.items() if c not in BUILT_SKIP and v > 0}
        if not dom:
            dom = {"residential": 1.0}
        s_dom = sum(dom.values())
        pool_mu = np.array([float(np.mean(t["face_q"])) for t in pool], float)
        for cls, v in dom.items():
            p_cls = v / s_dom
            wt = np.array([float((t.get("landuse") or {}).get(cls, 0.0)) for t in pool], float)
            wt = wt / wt.sum() if wt.sum() > 0 else np.ones(len(pool)) / len(pool)
            dens_blu += (1.0 / 3.0) * p_cls * float(np.sum(wt / pool_mu))
    e_own_blu = f_h * dens_blu
    own_blu_over_n = e_own_blu / n_h

    own_mask_area_over_n = (m_h * dens_mask) / n_h
    tile_within_mask_over_n = float(np.sum(mt / muq) / nt.sum())

    return {
        "town": d["key"],
        "family": fc.family_of(d["key"]),
        "mask_km2": m_km2,
        "measured_blocks": n_h,
        "blocks_per_km2": float(tb["per_km2"]),
        "face_share_of_mask": s_face,
        "face_area_m2": f_h,
        "true_mean_face_m2": f_h / n_h,
        "town_q20_mean_m2": mu_q20,
        "tile_count": len(tls),
        "tile_face_levels": sorted({len(t["face_q"]) for t in tls}),
        "tile_block_share": tile_block_share,
        "tile_mask_share": tile_mask_share,
        "tile_density_over_town_density": tile_block_share / tile_mask_share,
        "tile_block_weighted_mean_m2": mu_tile_n,
        "expected_own_mask_face": e_own_mask,
        "expected_own_band_use_face": e_own_blu,
        "town_tail_over_q20": town_tail_over_q20,
        "q20_over_tile_block_mean": q20_over_tile_block_mean,
        "own_block_weighted_face_over_measured": own_block_over_n,
        "tile_spatial_weighting": tile_spatial_weighting,
        "own_mask_weighted_face_over_measured": own_mask_over_n,
        "own_band_use_face_over_measured": own_blu_over_n,
        "own_mask_area_over_measured": own_mask_area_over_n,
        "tile_within_mask_over_measured": tile_within_mask_over_n,
    }


def city_split_row(ab_row, town_info, cities_dir):
    """Exact 5-factor (and 6-factor with city_<seed>.json) split of gen.per_km2 / town.per_km2."""
    tkey, seed = ab_row["town"], int(ab_row["seed"])
    d = os.path.join(cities_dir, tkey)
    fab = json.load(open(os.path.join(d, f"fab_{seed}.json")))
    assert fab.get("identity") == ab_row["identity"], (tkey, seed, fab.get("identity"), ab_row["identity"])

    gb = fab["town"]["blocks"]
    g_m_km2 = float(fab["mask"]["km2"])
    g_fs = float(gb["face_share_of_mask"])
    g_f = g_fs * g_m_km2 * 1e6
    g_n = int(gb["n"])
    g_per_km2 = float(gb["per_km2"])

    t_per_km2 = town_info["blocks_per_km2"]
    t_fs = town_info["face_share_of_mask"]
    t_f = town_info["face_area_m2"]
    t_n = town_info["measured_blocks"]

    ratio_tot = g_per_km2 / t_per_km2
    assert abs(ratio_tot - ab_row["blocks_per_km2_ratio"]) <= 1e-9 * ratio_tot, (tkey, seed)

    made = float(ab_row["made"])
    e_mix = float(ab_row["expected_mixture"])
    a_ring = float(ab_row["ring_area"])
    assert made > 0 and e_mix > 0 and a_ring > 0 and g_n > 0 and g_f > 0, (tkey, seed)

    f_own_mask = town_info["own_mask_weighted_face_over_measured"]
    f_held_mask = (e_mix / a_ring) / (town_info["expected_own_mask_face"] / t_f)
    f_made_mix = made / e_mix
    f_meas_ref = (g_n / g_f) / (made / a_ring)
    f_face_share = g_fs / t_fs
    assert abs(ratio_tot - f_own_mask * f_held_mask * f_made_mix * f_meas_ref * f_face_share) <= 1e-9 * ratio_tot

    f_own_blu = town_info["own_band_use_face_over_measured"]
    f_held_blu = (e_mix / a_ring) / (town_info["expected_own_band_use_face"] / t_f)
    assert abs(ratio_tot - f_own_blu * f_held_blu * f_made_mix * f_meas_ref * f_face_share) <= 1e-9 * ratio_tot

    row = {
        "town": tkey,
        "family": ab_row["family"],
        "seed": seed,
        "identity": ab_row["identity"],
        "blocks_per_km2_ratio": ratio_tot,
        "gen_face_share_of_mask": g_fs,
        "town_face_share_of_mask": t_fs,
        "own_tile_over_town": f_own_mask,
        "heldout_mix_over_own_tile": f_held_mask,
        "own_band_use_over_town": f_own_blu,
        "heldout_mix_over_own_band_use": f_held_blu,
        "made_over_mixture": f_made_mix,
        "measured_over_refined_density": f_meas_ref,
        "face_share_ratio": f_face_share,
    }

    city_path = os.path.join(d, f"city_{seed}.json")
    if os.path.exists(city_path):
        city = json.load(open(city_path))
        assert city.get("identity") == ab_row["identity"], (tkey, seed)
        c_n = float(len(city["blocks"]))
        c_a = float(sum(b["area_m2"] for b in city["blocks"]))
        assert c_n > 0 and c_a > 0, (tkey, seed)
        f_foot_ref = (c_n / c_a) / (made / a_ring)
        f_rast_foot = (g_n / g_f) / (c_n / c_a)
        f_rast_n_ratio = g_n / c_n
        f_rast_area_ratio = g_f / c_a
        assert abs(f_meas_ref - f_foot_ref * f_rast_foot) <= 1e-9 * f_meas_ref
        assert abs(f_rast_foot - f_rast_n_ratio / f_rast_area_ratio) <= 1e-9 * f_rast_foot
        row.update({
            "footprint_over_refined_density": f_foot_ref,
            "raster_over_footprint_density": f_rast_foot,
            "raster_blocks_over_city_blocks": f_rast_n_ratio,
            "raster_face_area_over_city_area": f_rast_area_ratio,
        })
    return row


def summarize(rows, keys):
    out = {"count": len(rows), "towns": len({r["town"] for r in rows})}
    for k in keys:
        vals = [r[k] for r in rows if k in r and r[k] is not None]
        if len(vals) != len(rows) or not vals:
            continue
        arr = np.asarray(vals, float)
        out[k + "_median"] = float(np.median(arr))
        out[k + "_quartiles"] = [float(np.percentile(arr, 25)), float(np.percentile(arr, 75))]
        if np.all(arr > 0):
            out[k + "_geometric_mean"] = float(np.exp(np.mean(np.log(arr))))
    return out


TOWN_SUMMARY_KEYS = (
    "face_share_of_mask",
    "tile_block_share",
    "tile_mask_share",
    "tile_density_over_town_density",
    "town_tail_over_q20",
    "q20_over_tile_block_mean",
    "own_block_weighted_face_over_measured",
    "tile_spatial_weighting",
    "own_mask_weighted_face_over_measured",
    "own_band_use_face_over_measured",
    "own_mask_area_over_measured",
    "tile_within_mask_over_measured",
)

CITY_SUMMARY_KEYS = (
    "blocks_per_km2_ratio",
    "gen_face_share_of_mask",
    "town_face_share_of_mask",
    "own_tile_over_town",
    "heldout_mix_over_own_tile",
    "own_band_use_over_town",
    "heldout_mix_over_own_band_use",
    "made_over_mixture",
    "measured_over_refined_density",
    "footprint_over_refined_density",
    "raster_over_footprint_density",
    "raster_blocks_over_city_blocks",
    "raster_face_area_over_city_area",
    "face_share_ratio",
)


def main(argv):
    args = argv[1:]
    towns_only = "--towns-only" in args
    args = [a for a in args if a != "--towns-only"]
    builds_opt = None
    overrides = {}
    pos = []
    i = 0
    while i < len(args):
        a = args[i]
        if a == "--builds":
            builds_opt = args[i + 1].split(",")
            i += 2
        elif "=" in a and not a.startswith("--"):
            k, v = a.split("=", 1)
            overrides[k] = v
            i += 1
        else:
            pos.append(a)
            i += 1

    if towns_only:
        fab_dir, target = pos[0], pos[1]
        ablation_path = None
    else:
        fab_dir, ablation_path, target = pos[0], pos[1], pos[2]

    town_rows = {}
    fp_digest = hashlib.sha256()
    for p in sorted(glob.glob(os.path.join(fab_dir, "*.json"))):
        d = json.load(open(p))
        if d.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(d["key"]):
            fp_digest.update(os.path.basename(p).encode() + bytes.fromhex(sha256_file(p)))
            town_rows[d["key"]] = town_row(d)

    fams = list(fc.FAMILIES)
    out = {
        "schema": "metroflow_fabric_density_gap_split_v1",
        "note": (
            "Build-free town own-tile comparison and exact 5-factor (6-factor with city polygons) "
            "multiplicative decomposition of gen.blocks.per_km2 / town.blocks.per_km2. "
            "Medians and geometric means over towns (Part 1) and over held-out cities of seeds 11 and 12 (Part 2); "
            "geometric means multiply exactly across the factors."
        ),
        "provenance": {
            "tool_sha256": sha256_file(__file__),
            "fingerprints": os.path.abspath(fab_dir),
            "fingerprints_sha256": fp_digest.hexdigest(),
        },
        "towns": {
            "families": {fam: summarize([r for r in town_rows.values() if r["family"] == fam], TOWN_SUMMARY_KEYS) for fam in fams},
            "per_town": [town_rows[k] for k in sorted(town_rows)],
        },
    }

    if ablation_path is not None:
        ab = json.load(open(ablation_path))
        build_names = builds_opt or [b for b in ("trace", "both") if b in ab["per_city"]]
        out["provenance"]["ablation_json"] = os.path.abspath(ablation_path)
        out["provenance"]["ablation_sha256"] = sha256_file(ablation_path)
        out["provenance"]["builds"] = {}
        out["builds"] = {}
        for b in build_names:
            cdir = os.path.abspath(overrides.get(b, ab["provenance"]["builds"][b]["cities_dir"]))
            out["provenance"]["builds"][b] = {
                "cities_dir": cdir,
                "binary_sha256": ab["provenance"]["builds"][b]["binary_sha256"],
                "cache_key": ab["provenance"]["builds"][b]["cache_key"],
            }
            crows = [city_split_row(r, town_rows[r["town"]], cdir) for r in ab["per_city"][b]]
            out["builds"][b] = {
                "families": {fam: summarize([r for r in crows if r["family"] == fam], CITY_SUMMARY_KEYS) for fam in fams},
                "per_city": crows,
            }

    with open(target, "w") as fh:
        json.dump(out, fh, indent=1)

    print("=== Part 1: Towns (own tiles vs measured block count) ===")
    for fam in fams:
        s = out["towns"]["families"][fam]
        if s["count"] == 0:
            continue
        print(
            f"  {fam:10s} n={s['count']:2d} | tail_q20={s['town_tail_over_q20_median']:.3f}"
            f" | block_w={s['own_block_weighted_face_over_measured_median']:.3f}"
            f" | mask_w_face={s['own_mask_weighted_face_over_measured_median']:.3f}"
            f" | band_use_face={s['own_band_use_face_over_measured_median']:.3f}"
            f" | full_mask={s['own_mask_area_over_measured_median']:.3f}"
            f" | face_share={s['face_share_of_mask_median']:.3f}"
        )
    if "builds" in out:
        for b, bd in out["builds"].items():
            print(f"=== Part 2: Build {b} (5-factor split, medians / geometric means) ===")
            for fam in fams:
                s = bd["families"][fam]
                if s["count"] == 0:
                    continue
                print(
                    f"  {fam:10s} n={s['count']:2d} | per_km2={s['blocks_per_km2_ratio_median']:.3f} (gm {s['blocks_per_km2_ratio_geometric_mean']:.3f})"
                    f" = own({s['own_tile_over_town_geometric_mean']:.3f})"
                    f" * mix/own({s['heldout_mix_over_own_tile_geometric_mean']:.3f})"
                    f" * made/mix({s['made_over_mixture_geometric_mean']:.3f})"
                    f" * meas/ref({s['measured_over_refined_density_geometric_mean']:.3f})"
                    f" * fshare({s['face_share_ratio_geometric_mean']:.3f})"
                )


if __name__ == "__main__":
    main(sys.argv)
