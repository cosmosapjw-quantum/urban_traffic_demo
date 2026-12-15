#!/usr/bin/env python3
"""Block counts of the refine step under scratch ablations of the fabric generator (a diagnosis,
not a repair: the ablated rules are never put into the generator).

usage: fabric_block_count_ablation.py FAB2_DIR OUT_JSON NAME=REPORT_JSON:WORK_DIR [NAME=...] [--base NAME]

Each NAME is a build whose held-out cities fabric_validate.py made (REPORT_JSON its report,
WORK_DIR the WORK_DIR it was given; the cities are under WORK_DIR/<cache key>/<town>/). Builds from
the scratch patch (tools of the raw side) write "ablation_trace" into the receipt: one record per
refined district with its area (of the mesh cell that refine cuts), the mean of its donor tile's
face quantiles (mu_q; a tile holds 10 mid-mass levels, a family and a town 20) and of the
distribution the generator draws from (mu_draw, exact), and refine's counters (plans made by
plan_row, planned blocks, strip re-plans and the planned blocks they dropped, cells finished, cuts
that failed and the planned blocks they kept as one).

Per city (refined districts only, as the tile-mixture script of the third review):
  made / mixture      blocks made per block expected from the tile mixture of the districts: each
                      district's area over the mean of each tile's face quantiles, tiles of its
                      band weighted by their share of its use (the script of block_count_vs_tile_mixture.json);
  made / actual_q     the same with the tile each district drew;
  made / actual_draw  the same with the mean of the distribution the generator draws from;
  yardsticks          made / mixture over made / actual_draw, split into three factors: the tiles
                      drawn against the mixture's expectation over tiles (at the receipt's ring
                      areas), refine's cell areas against those ring areas, and mu_q / mu_draw;
  made / ring_draw    blocks made over the ring areas of the districts over the drawn means. A fork
                      (Mesh::fork) may move a new junction into the cell being cut, in refine and
                      in the dead ends laid after each district's refine, so a district refined
                      later can be planned for a cell that holds area moved out of its refined
                      neighbours: cell / ring of the first district refined and of the later ones,
                      cell / ring summed over a city, and cell / ring of the later districts that
                      touch an earlier refined district (a vertex of either ring within 1 m of the
                      other ring) and of those that do not, pooled over the districts of a family;
  shared              of paired cities: the same zone layout, the same tile for the first refined
                      district, and the share of later districts that draw the same tile;
  per plan            (planned blocks - sum of area / mu_draw) / plans, over the plans plan_row made;
  blocks per km2, largest-10% share, 47.5% and 97.5% levels of block area against the held-out
  town (as fabric_block_diagnosis.py).
Medians by family over the cities (both seeds) and over seed 11 alone; paired changes against the
base build by (town, seed) with a bootstrap over towns; the held-out ratios of each report.
Aggregates only; no OSM extract is read.
"""
import collections
import glob
import hashlib
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fabric_calibration as fc  # noqa: E402

BUILT_SKIP = {"open", "forest", "farm", "water"}
TRACE_SUMS = ("area", "plans_created", "planned_created", "expected_created_draw", "strip_replans", "planned_dropped",
              "done", "failed", "planned_in_failed", "strip_cuts", "dealt_cuts")
VALIDATION_STATS = ("block_face_m2", "block_elongation", "segment_length_m", "dead_end_share", "four_way_share",
                    "junctions_per_km2", "street_km_per_km2", "block_face_m2_band0", "block_face_m2_band1", "block_face_m2_band2")
BOOTSTRAP = 2000
TOUCH_M = 1.0  # diagnostic: two districts touch where a vertex of either ring lies within 1 m of the other ring (rings are kept to 0.1 m)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def shoelace(r):
    a = np.asarray(r, float)
    x, y = a[:, 0], a[:, 1]
    return abs(0.5 * np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y))


def point_segment(p, a, b):
    ax, ay, bx, by = a[0], a[1], b[0], b[1]
    dx, dy = bx - ax, by - ay
    t = ((p[0] - ax) * dx + (p[1] - ay) * dy) / (dx * dx + dy * dy) if dx or dy else 0.0
    t = min(1.0, max(0.0, t))
    return float(np.hypot(p[0] - ax - t * dx, p[1] - ay - t * dy))


class Rings:
    """Rings on a 50 m grid; near(ring): whether a vertex of either ring lies within TOUCH_M of the
    other's boundary (rings that share part of an edge have such a vertex at its ends)."""
    G = 50.0

    def __init__(self):
        self.segs, self.verts = collections.defaultdict(list), collections.defaultdict(list)

    def _cells(self, a, b):
        lo = [int(np.floor((min(a[k], b[k]) - TOUCH_M) / self.G)) for k in (0, 1)]
        hi = [int(np.floor((max(a[k], b[k]) + TOUCH_M) / self.G)) for k in (0, 1)]
        return [(i, j) for i in range(lo[0], hi[0] + 1) for j in range(lo[1], hi[1] + 1)]

    def near(self, ring):
        n = len(ring)
        for v in ring:
            if any(point_segment(v, a, b) <= TOUCH_M for c in self._cells(v, v) for a, b in self.segs[c]):
                return True
        for k in range(n):
            a, b = ring[k], ring[(k + 1) % n]
            if any(point_segment(v, a, b) <= TOUCH_M for c in self._cells(a, b) for v in self.verts[c]):
                return True
        return False

    def add(self, ring):
        n = len(ring)
        for k in range(n):
            a, b = ring[k], ring[(k + 1) % n]
            for c in self._cells(a, b):
                self.segs[c].append((a, b))
            self.verts[(int(np.floor(a[0] / self.G)), int(np.floor(a[1] / self.G)))].append(a)  # the cell that holds it


def top10(q):
    q = np.asarray(q, float)
    return float(q[-2:].sum() / q.sum())


def mixture(rc, fam):
    """Blocks made in the refined districts and blocks expected from their tile mixture."""
    area_by = collections.defaultdict(float)
    made, counted = 0, []
    bands = fam["tiles_by_band"]
    for i, z in enumerate(rc["zones"]):
        if z["class"] in BUILT_SKIP or not z.get("donor_town"):
            continue
        area_by[(min(z["band"], len(bands) - 1), z["class"])] += shoelace(z["ring"])
        made += z["blocks"]
        counted.append(i)
    expected, filled, levels = 0.0, 0, set()
    for (b, cls), area in area_by.items():
        pool = bands[b] or next(p for p in bands if p)
        wt = np.array([t["landuse"].get(cls, 0.0) for t in pool])
        if wt.sum() <= 0:
            wt = np.ones(len(pool))
        wt = wt / wt.sum()
        for t, p in zip(pool, wt):
            if p <= 0:
                continue
            q = t["face_q"] or fam["face_q"]
            filled += not t["face_q"]
            levels.add(len(q))
            expected += p * area / float(np.mean(q))
    return made, expected, filled, sorted(levels), counted


def city_row(d, seed, town_fp, fam_name):
    rc = json.load(open(os.path.join(d, f"receipt_{seed}.json")))
    cal = json.load(open(os.path.join(d, "calibration.json")))["families"][fam_name]
    g = json.load(open(os.path.join(d, f"fab_{seed}.json")))["town"]
    made, expected, filled, levels, counted = mixture(rc, cal)
    tq, gq = np.asarray(town_fp["blocks"]["face_q"], float), np.asarray(g["blocks"]["face_q"], float)
    row = {"seed": seed, "identity": rc["identity"], "made": made, "expected_mixture": expected, "tiles_without_face_q": filled,
           "tile_face_levels": levels,
           "made_over_mixture": made / expected,
           "blocks_per_km2_ratio": g["blocks"]["per_km2"] / town_fp["blocks"]["per_km2"],
           "top10_area_share": top10(gq), "top10_area_share_town": top10(tq),
           "level_47_5_ratio": float(gq[9] / tq[9]), "level_97_5_ratio": float(gq[19] / tq[19])}
    tr = rc.get("ablation_trace")
    if tr is None:
        return row
    s = {k: 0.0 for k in TRACE_SUMS}
    s["expected_actual_q"] = s["expected_actual_draw"] = s["ring_area"] = s["expected_ring_q"] = s["expected_ring_draw"] = 0.0
    # the refined districts of the trace are the districts the mixture counts
    assert sorted(t["zone"] for t in tr["zones"]) == counted, (d, seed)
    bands = cal["tiles_by_band"]
    cell_over_ring, tiles_drawn, touching, apart = [], {}, [], []
    refined = Rings()  # the rings of the districts refined so far
    for t in tr["zones"]:
        z = rc["zones"][t["zone"]]
        if cell_over_ring:
            (touching if refined.near(z["ring"]) else apart).append(t["area"] / shoelace(z["ring"]))
        refined.add(z["ring"])
        # the trace and the receipt agree, and refine's planned blocks are conserved
        assert z["blocks"] == t["blocks"] == t["done"], (d, seed, t["zone"])
        assert abs((t["planned_created"] - t["planned_dropped"]) - (t["done"] - t["failed"] + t["planned_in_failed"])) < 1e-9, (d, seed, t["zone"])
        # mu_q is the mean face area of a tile of the district's band pool from its donor town
        pool = bands[min(z["band"], len(bands) - 1)] or next(p for p in bands if p)
        assert any(u["town"] == z["donor_town"] and abs(float(np.mean(u["face_q"] or cal["face_q"])) - t["mu_q"]) <= 1e-9 * t["mu_q"] for u in pool), (d, seed, t["zone"])
        for k in TRACE_SUMS:
            s[k] += t[k]
        s["expected_actual_q"] += t["area"] / t["mu_q"]
        s["expected_actual_draw"] += t["area"] / t["mu_draw"]
        ring = shoelace(z["ring"])
        s["ring_area"] += ring
        s["expected_ring_q"] += ring / t["mu_q"]
        s["expected_ring_draw"] += ring / t["mu_draw"]
        cell_over_ring.append(t["area"] / ring)
        tiles_drawn[t["zone"]] = [z["donor_town"], t["mu_q"], t["mu_draw"]]
    assert int(s["done"]) == made, (d, seed, s["done"], made)
    assert len(cell_over_ring) > 1, (d, seed)
    # made / mixture over made / actual_draw = tiles drawn x cell areas x levels
    tiles, cells, lv = s["expected_ring_q"] / expected, s["expected_actual_q"] / s["expected_ring_q"], s["expected_actual_draw"] / s["expected_actual_q"]
    planned_final = s["planned_created"] - s["planned_dropped"]
    row.update({"ring_area": s["ring_area"], "expected_ring_q": s["expected_ring_q"], "yardstick_tiles": tiles, "yardstick_area": cells,
                "yardstick_levels": lv, "yardstick_ratio": s["expected_actual_draw"] / expected,
                # refine plans each district for the area of its cell when its turn comes (refine order is trace order)
                "expected_ring_draw": s["expected_ring_draw"], "made_over_ring_draw": made / s["expected_ring_draw"],
                "planned_final_over_ring_draw": planned_final / s["expected_ring_draw"],
                "area_first_over_ring": cell_over_ring[0], "area_later_over_ring_median": float(np.median(cell_over_ring[1:])),
                "area_over_ring": s["area"] / s["ring_area"], "_touching": touching, "_apart": apart,
                # for the paired comparison only; dropped before the report is written
                "_layout": hashlib.sha256(json.dumps([[z["class"], z["band"], z["ring"]] for z in rc["zones"]]).encode()).hexdigest(),
                "_first_zone": tr["zones"][0]["zone"], "_tiles": tiles_drawn})
    row.update({"variant": tr["variant"], "districts": len(tr["zones"]), **{k: s[k] for k in TRACE_SUMS},
                "expected_actual_q": s["expected_actual_q"], "expected_actual_draw": s["expected_actual_draw"],
                "made_over_actual_q": made / s["expected_actual_q"], "made_over_actual_draw": made / s["expected_actual_draw"],
                "mu_draw_over_mu_q": s["expected_actual_q"] / s["expected_actual_draw"],
                "planned_final_over_actual_draw": planned_final / s["expected_actual_draw"],
                "made_over_planned_final": made / planned_final,
                "excess_per_plan": (s["planned_created"] - s["expected_created_draw"]) / s["plans_created"],
                "plans_per_expected_block": s["plans_created"] / s["expected_actual_draw"],
                "strip_replans_per_expected_block": s["strip_replans"] / s["expected_actual_draw"]})
    return row


def summary(rows):
    out = {"cities": len(rows), "towns": len({r["town"] for r in rows})}
    med = lambda k, rs: float(np.median([r[k] for r in rs])) if rs and all(k in r for r in rs) else None
    seed11 = [r for r in rows if r["seed"] == 11]
    for k in ("made_over_mixture", "made_over_actual_q", "made_over_actual_draw", "mu_draw_over_mu_q", "planned_final_over_actual_draw",
              "made_over_planned_final", "excess_per_plan", "plans_per_expected_block", "strip_replans_per_expected_block",
              "blocks_per_km2_ratio", "top10_area_share", "top10_area_share_town",
              "yardstick_tiles", "yardstick_area", "yardstick_levels", "yardstick_ratio",
              "made_over_ring_draw", "planned_final_over_ring_draw", "area_first_over_ring", "area_later_over_ring_median", "area_over_ring"):
        v = med(k, rows)
        if v is not None:
            out[k + "_median"] = v
            out[k + "_median_seed11"] = med(k, seed11)
            out[k + "_quartiles"] = [float(np.percentile([r[k] for r in rows], 25)), float(np.percentile([r[k] for r in rows], 75))]
    if rows and "plans_created" in rows[0]:
        tot = lambda k: sum(r[k] for r in rows)
        out["excess_per_plan_pooled"] = (tot("planned_created") - tot("expected_created_draw")) / tot("plans_created")
    for k in ("level_47_5_ratio", "level_97_5_ratio"):
        out[k + "_geometric_mean"] = float(np.exp(np.mean([np.log(r[k]) for r in rows])))
    out["tile_face_levels"] = sorted({n for r in rows for n in r["tile_face_levels"]})
    return out


def sharing(base, other):
    """What the paired cities (town, seed) of two traced builds share: the zone layout, the tile of
    the first refined district, and the tiles of the later ones (same donor town and tile means)."""
    b = {(r["town"], r["seed"]): r for r in base}
    out = {"pairs": 0, "same_layout": 0, "first_district_same_tile": 0, "later_districts": 0, "later_districts_same_tile": 0}
    for r in other:
        q = b.get((r["town"], r["seed"]))
        if q is None or "_tiles" not in r or "_tiles" not in q:
            continue
        out["pairs"] += 1
        if r["_layout"] != q["_layout"]:
            continue  # zones of different layouts are not the same districts
        out["same_layout"] += 1
        out["first_district_same_tile"] += r["_first_zone"] == q["_first_zone"] and r["_tiles"][r["_first_zone"]] == q["_tiles"][q["_first_zone"]]
        for zone, tile in r["_tiles"].items():
            if zone != r["_first_zone"] and zone in q["_tiles"]:
                out["later_districts"] += 1
                out["later_districts_same_tile"] += tile == q["_tiles"][zone]
    return out


def paired(base, other, key, rng):
    """Change of log(key) from the base build, pair by pair (town, seed): median, bootstrap over towns."""
    # a ratio that is not finite and positive has no logarithm: refuse it rather than pass a NaN on
    assert all(np.isfinite(r[key]) and r[key] > 0 for r in [*base, *other]), key
    b = {(r["town"], r["seed"]): r[key] for r in base}
    pairs = [(r["town"], np.log(r[key]) - np.log(b[(r["town"], r["seed"])])) for r in other if (r["town"], r["seed"]) in b]
    if not pairs:
        return None
    towns = sorted({t for t, _ in pairs})
    by_town = {t: [x for u, x in pairs if u == t] for t in towns}
    meds = []
    for _ in range(BOOTSTRAP):
        pick = rng.integers(0, len(towns), len(towns))
        meds.append(np.median([x for i in pick for x in by_town[towns[i]]]))
    xs = [x for _, x in pairs]
    return {"pairs": len(xs), "towns": len(towns), "median_ratio_change": float(np.exp(np.median(xs))),
            "bootstrap_95": [float(np.exp(np.percentile(meds, 2.5))), float(np.exp(np.percentile(meds, 97.5)))],
            "pairs_lower": int(sum(x < 0 for x in xs)), "pairs_higher": int(sum(x > 0 for x in xs))}


def main(argv):
    fab_dir, target = argv[1], argv[2]
    opt = {a[2:]: argv[i + 1] for i, a in enumerate(argv) if a.startswith("--")}
    specs = [a for a in argv[3:] if "=" in a and not a.startswith("--") and a not in opt.values()]
    base = opt.get("base", specs[0].split("=")[0])
    towns = {}
    for p in sorted(glob.glob(os.path.join(fab_dir, "*.json"))):
        f = json.load(open(p))
        if f.get("schema") == "metroflow_street_fabric_v2" and fc.family_of(f["key"]):
            towns[f["key"]] = f["town"]
    builds, rows = {}, {}
    for spec in specs:
        name, rest = spec.split("=", 1)
        report_path, work = rest.split(":", 1)
        rep = json.load(open(report_path))
        d0 = os.path.join(work, rep["provenance"]["cache_key"])
        builds[name] = {"report": os.path.abspath(report_path), "report_sha256": sha256_file(report_path), "cities_dir": os.path.abspath(d0),
                        "binary_sha256": rep["provenance"]["binary_sha256"], "cache_key": rep["provenance"]["cache_key"],
                        "validation_ratio": {fam: {s: F["summary"].get(s, {}).get("ratio_generated_to_spread") for s in VALIDATION_STATS}
                                             for fam, F in rep["families"].items()},
                        "held_out_without_city": {fam: F["held_out_without_city"] for fam, F in rep["families"].items()},
                        "failed_steps": {fam: F["failed_steps"] for fam, F in rep["families"].items()},
                        # each failed step with the last error line of its log
                        "failures": [{"family": fam, "town": town, "seed": f.get("seed"), "step": f.get("step"),
                                      "error": ([x for x in f.get("log_tail", []) if "Error" in x] or f.get("log_tail", [""]) or [""])[-1]}
                                     for fam, F in rep["families"].items() for town, row in F["per_town"].items()
                                     for f in (row.get("run") or {}).get("failures", [])]}
        rs = []
        for fam, F in rep["families"].items():
            for town, row in F["per_town"].items():
                for seed, ident in sorted(((row.get("run") or {}).get("identities") or {}).items()):
                    r = city_row(os.path.join(d0, town), int(seed), towns[town], fam)
                    assert r["identity"] == ident, (name, town, seed)
                    r.update({"town": town, "family": fam})
                    rs.append(r)
        rows[name] = rs
    rng = np.random.default_rng(20261208)
    rng_draw = np.random.default_rng(20261209)
    rng_ring = np.random.default_rng(20261210)
    fams = list(fc.FAMILIES)
    out = {"schema": "metroflow_fabric_block_count_ablation_v1", "base": base,
           "note": "scratch builds for a diagnosis; no ablated rule is in the generator. Medians over the held-out cities of a family "
                   "(seeds 11 and 12; _seed11 for seed 11 alone); paired changes against the base build by (town, seed), median of the "
                   f"ratio with a {BOOTSTRAP}-draw bootstrap over towns (generator seed 20261208; 20261209 for made_over_actual_draw; "
                   "20261210 for made_over_ring_draw and area_over_ring). "
                   "Medians are over the cities each build made; the builds refuse different cities (provenance: failures).",
           "provenance": {"tool_sha256": sha256_file(__file__), "fingerprints": os.path.abspath(fab_dir), "builds": builds},
           "families": {}}
    for fam in fams:
        F = {"by_build": {n: summary([r for r in rows[n] if r["family"] == fam]) for n in rows}, "paired_against_base": {}}
        # cell / ring of the later districts, pooled over the districts of the family's cities
        for n in rows:
            rs = [r for r in rows[n] if r["family"] == fam and "_touching" in r]
            if rs:
                pool = {"touching": [x for r in rs for x in r["_touching"]], "apart": [x for r in rs for x in r["_apart"]]}
                F["by_build"][n]["later_districts_cell_over_ring"] = {
                    k: {"districts": len(v), "median": float(np.median(v)) if v else None, "mean": float(np.mean(v)) if v else None} for k, v in pool.items()}
        for n in rows:
            if n == base:
                continue
            br, orr = [r for r in rows[base] if r["family"] == fam], [r for r in rows[n] if r["family"] == fam]
            F["paired_against_base"][n] = {k: paired(br, orr, k, rng) for k in ("made_over_mixture", "blocks_per_km2_ratio", "level_47_5_ratio", "level_97_5_ratio")}
            # against the drawn means (traced builds only), with its own bootstrap generator so that
            # the draws of the four statistics above stay as they were
            if br and orr and all("made_over_actual_draw" in r for r in [*br, *orr]):
                F["paired_against_base"][n]["made_over_actual_draw"] = paired(br, orr, "made_over_actual_draw", rng_draw)
                F["paired_against_base"][n]["made_over_ring_draw"] = paired(br, orr, "made_over_ring_draw", rng_ring)
                F["paired_against_base"][n]["area_over_ring"] = paired(br, orr, "area_over_ring", rng_ring)
                F.setdefault("shared_with_base", {})[n] = sharing(br, orr)
        out["families"][fam] = F
    out["per_city"] = {n: [{k: v for k, v in r.items() if not k.startswith("_")} for r in rs] for n, rs in rows.items()}
    with open(target, "w") as fh:
        json.dump(out, fh, indent=1)
    for fam in fams:
        print(fam)
        for n, S in out["families"][fam]["by_build"].items():
            g = lambda k: S.get(k)
            print(f"  {n:8s} n {S['cities']:3d} made/mix {g('made_over_mixture_median'):.3f} (s11 {g('made_over_mixture_median_seed11'):.3f})"
                  + (f" made/draw {g('made_over_actual_draw_median'):.3f} mu_d/mu_q {g('mu_draw_over_mu_q_median'):.3f} per-plan {g('excess_per_plan_pooled'):+.3f}"
                     f" plans/exp {g('plans_per_expected_block_median'):.3f}" if g('made_over_actual_draw_median') is not None else "")
                  + f" blocks/km2 x{g('blocks_per_km2_ratio_median'):.2f} L47.5 {g('level_47_5_ratio_geometric_mean'):.2f} L97.5 {g('level_97_5_ratio_geometric_mean'):.2f}")


if __name__ == "__main__":
    main(sys.argv)
