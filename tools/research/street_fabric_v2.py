#!/usr/bin/env python3
"""Street-fabric statistics for the calibration of the v2 generator (atlas_fabric).

usage: street_fabric_v2.py osm WINDOW_JSON_GZ OUT_JSON   (window of osm_extract.py; the land use of
                                                         osm_landuse.py is read from beside it if present)
       street_fabric_v2.py city CITY_JSON OUT_JSON       (a metroflow_city_v1 snapshot; block use from the snapshot)

The graph, the urban mask, the 2 m raster and the blocks are those of street_fabric.py, on its
'street' network, unchanged. Added here:
  * quantile functions at the K mid-mass levels (k + 1/2) / K of the distributions the generator
    draws from (blocks, junction geometry, segments, main-road cells);
  * the same by equal-area band of the nominal disc of the mask (radius R = sqrt(mask area / pi);
    bands r/R < 1/sqrt(3), < sqrt(2/3), beyond);
  * block elongation by half-decade of block area (the shape fingerprint of Louf and Barthelemy);
  * a face-equivalent area and elongation of each block, its net raster rectangle grown by the
    measurement's own street half-width on every side;
  * 1 km tiles that are mostly urban: their blocks, junctions, segments and land use;
  * main roads: crossings of the circles r = R/2 and r = R, and the cells they enclose;
  * land use: the majority class of each block, mapping coverage, shares by band and the mix of
    block classes inside main-road cells by the dominant class of the cell.
Every number written is an aggregate; no geometry is written.
"""
import gzip
import json
import math
import os
import sys
from collections import defaultdict

import numpy as np
from scipy import ndimage

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import street_fabric as sf  # noqa: E402

K = 20
K_TILE = 10
BANDS = (0.0, 1.0 / math.sqrt(3.0), math.sqrt(2.0 / 3.0), math.inf)
AREA_BINS = (10 ** 2.5, 10 ** 3.0, 10 ** 3.5, 10 ** 4.0, 10 ** 4.5, 10 ** 5.0, 10 ** 5.7)
CLASSES = ("none", "farm", "forest", "residential", "commercial", "industrial", "civic", "open", "water")
TILE_M = 1000.0
SCHEMA = "metroflow_street_fabric_v2"


def qf(values, k=K):
    """Quantile function at the mid-mass levels (i + 1/2) / k; empty list for no values."""
    v = np.asarray(values, float)
    v = v[np.isfinite(v)]
    if v.size == 0:
        return []
    return [float(x) for x in np.quantile(v, (np.arange(k) + 0.5) / k)]


def band_of(r):
    return int(np.searchsorted(BANDS, r, side="right") - 1)


def junctions(graph, mask, half):
    """Per-node records inside the mask: x, y, degree, through deflection and stem angle (three-way),
    largest deviation from 90 degrees (four-way); NaN where not defined."""
    arms = defaultdict(list)
    for s in graph["segments"]:
        arms[s["u"]].append(sf.end_direction(s["xy"], True))
        arms[s["v"]].append(sf.end_direction(s["xy"], False))
    rows = []
    for v, d in graph["degree"].items():
        if d == 2:
            continue
        p = graph["pos"][v]
        if not sf.lookup(mask, half, p)[0]:
            continue
        defl = stem = cross = math.nan
        a = arms[v]
        if len(a) == 3:
            ang = [math.degrees(math.acos(max(-1.0, min(1.0, float(a[i] @ a[j]))))) for i, j in ((0, 1), (0, 2), (1, 2))]
            k = int(np.argmax(ang))
            defl = 180.0 - ang[k]
            stem = abs(90.0 - min(ang[m] for m in range(3) if m != k))
        elif len(a) == 4:
            bearing = np.sort(np.degrees(np.arctan2([x[1] for x in a], [x[0] for x in a])) % 360.0)
            sector = np.diff(np.concatenate([bearing, bearing[:1] + 360.0]))
            cross = float(np.abs(sector - 90.0).max())
        rows.append((float(p[0]), float(p[1]), d, defl, stem, cross))
    return np.array(rows, float).reshape(-1, 6)


def segments(graph, mask, half):
    """Per-segment records inside the mask: x, y (midpoint), length, sinuosity, main, dead end, bearing."""
    deg = graph["degree"]
    rows = []
    for s in graph["segments"]:
        xy = s["xy"]
        m = xy[len(xy) // 2]
        if not sf.lookup(mask, half, m)[0]:
            continue
        chord = xy[-1] - xy[0]
        c = math.hypot(chord[0], chord[1])
        sin = s["length"] / c if c > 5.0 else math.nan
        theta = math.atan2(chord[1], chord[0]) % math.pi if c > 5.0 else math.nan
        rows.append((float(m[0]), float(m[1]), s["length"], sin, float(s["main_m"] > 0.5 * s["length"]),
                     float(deg[s["u"]] == 1 or deg[s["v"]] == 1), theta))
    return np.array(rows, float).reshape(-1, 7)


def psi4(theta, weight):
    ok = np.isfinite(theta)
    if not ok.any():
        return math.nan, math.nan
    z = (weight[ok] * np.exp(4j * theta[ok])).sum() / weight[ok].sum()
    return float(abs(z)), float(np.degrees(np.angle(z)) / 4.0)


def landuse_raster(path, half, n):
    """Class index per 2 m cell (0 = none); classes painted in the order of osm_landuse.ORDER."""
    from PIL import Image, ImageDraw
    with gzip.open(path, "rb") as f:
        lu = json.load(f)
    order = lu["classes"]
    img = Image.new("L", (n, n), 0)
    draw = ImageDraw.Draw(img)
    grid = None
    for cls in order:
        value = CLASSES.index(cls)
        for a in (x for x in lu["areas"] if x["c"] == cls):
            outer = np.asarray(a["o"], float).reshape(-1, 2)
            px = (outer + half) / sf.CELL_M
            if px[:, 0].max() < 0 or px[:, 1].max() < 0 or px[:, 0].min() > n or px[:, 1].min() > n:
                continue
            if not a["i"]:
                draw.polygon([tuple(p) for p in px], fill=value)
                continue
            # an area with holes: drawn on its own small canvas, then copied where it is filled
            if grid is None:
                grid = np.asarray(img).copy()
            else:
                grid[:] = np.asarray(img)
            x0, y0 = max(int(px[:, 0].min()), 0), max(int(px[:, 1].min()), 0)
            x1, y1 = min(int(px[:, 0].max()) + 2, n), min(int(px[:, 1].max()) + 2, n)
            if x1 <= x0 or y1 <= y0:
                continue
            sub = Image.new("1", (x1 - x0, y1 - y0), 0)
            sd = ImageDraw.Draw(sub)
            sd.polygon([(p[0] - x0, p[1] - y0) for p in px], fill=1)
            for ring in a["i"]:
                r = (np.asarray(ring, float).reshape(-1, 2) + half) / sf.CELL_M
                sd.polygon([(p[0] - x0, p[1] - y0) for p in r], fill=0)
            filled = np.asarray(sub, bool)
            grid[y0:y1, x0:x1][filled] = value
            img = Image.fromarray(grid)
            draw = ImageDraw.Draw(img)
    return np.asarray(img, np.uint8)


def block_table(graph, mask, half):
    """Blocks of the street network (street_fabric.components) with face-equivalent size, the
    label raster and the distance raster."""
    factor = int(round(sf.GRID_M / sf.CELL_M))
    mask_hi = np.repeat(np.repeat(mask, factor, 0), factor, 1)
    dist = (ndimage.distance_transform_edt(~sf.rasterize(graph["segments"], half)) * sf.CELL_M).astype(np.float32)
    rows, labels, kept = sf.components(dist > sf.STREET_HALF_M, dist, mask_hi, half, 200.0, 500000.0)
    a, e = rows[:, 0], rows[:, 2]
    d = sf.STREET_HALF_M
    w, l = np.sqrt(a / e), np.sqrt(a * e)
    face = (w + 2 * d) * (l + 2 * d)
    face_e = (l + 2 * d) / (w + 2 * d)
    return {"area": a, "depth": rows[:, 1], "elong": e, "rect": rows[:, 3], "x": rows[:, 4], "y": rows[:, 5],
            "face": face, "face_elong": face_e, "label": kept}, labels, mask_hi


def main_cells(graph, mask_hi, half):
    mains = [s for s in graph["segments"] if s["main_m"] > 0.5 * s["length"]]
    if not mains:
        return None, None
    dist_main = (ndimage.distance_transform_edt(~sf.rasterize(mains, half)) * sf.CELL_M).astype(np.float32)
    cells, labels, kept = sf.components(dist_main > 10.0, dist_main, mask_hi, half, 10000.0, 2.0e7)
    return cells, (labels, kept)


def crossings(graph, centre, rho):
    """Main-road segments crossing the circle of radius rho about the centre (one count per crossing)."""
    n = 0
    for s in graph["segments"]:
        if s["main_m"] <= 0.5 * s["length"]:
            continue
        r = np.hypot(s["xy"][:, 0] - centre[0], s["xy"][:, 1] - centre[1]) - rho
        n += int(np.count_nonzero(np.signbit(r[1:]) != np.signbit(r[:-1])))
    return n


ARTERIAL = {"motorway", "trunk", "primary"}


def arterial_crossings(ways, centre, rho):
    """Crossings of the circle of radius rho by motorway, trunk and primary ways (and their links);
    a one-way carriageway counts one half, so a dual carriageway counts as one road."""
    n = 0.0
    for w in ways:
        if w["cls"] not in ARTERIAL or len(w["xy"]) < 2:
            continue
        r = np.hypot(w["xy"][:, 0] - centre[0], w["xy"][:, 1] - centre[1]) - rho
        n += (0.5 if w["oneway"] else 1.0) * int(np.count_nonzero(np.signbit(r[1:]) != np.signbit(r[:-1])))
    return n


def shares(values, weights, classes):
    tot = float(np.sum(weights))
    return {c: (float(np.sum(weights[values == i])) / tot if tot > 0 else 0.0) for i, c in enumerate(classes) if i > 0}


def fingerprint(ways, half, meta, rule, landuse_path, use_of_block=None):
    graph = sf.build_graph([w for w in ways if rule(w)], half)
    density = sf.junction_density(graph, half, sf.MASK_SIGMA_M)
    mask = density >= sf.MASK_MIN_PER_KM2
    if not mask.any():
        raise SystemExit("no urban area in the window")
    broad = sf.junction_density(graph, half, 500.0)
    iy, ix = np.unravel_index(int(np.argmax(broad)), broad.shape)
    centre = ((ix + 0.5) * sf.GRID_M - half, (iy + 0.5) * sf.GRID_M - half)
    mask_km2 = float(mask.sum()) * sf.GRID_M ** 2 * 1e-6
    R = math.sqrt(mask_km2 * 1e6 / math.pi)
    J = junctions(graph, mask, half)
    S = segments(graph, mask, half)
    B, labels, mask_hi = block_table(graph, mask, half)
    n = labels.shape[0]
    # land use of every block: majority class over its 2 m cells (every second cell), 'none' below half cover
    use = np.zeros(len(B["area"]), int)
    cover = np.zeros(len(B["area"]))
    lu = None
    if landuse_path and os.path.exists(landuse_path):
        lu = landuse_raster(landuse_path, half, n)
        lab = labels[::2, ::2].ravel().astype(np.int64)
        cls = lu[::2, ::2].ravel().astype(np.int64)
        index = {int(k): i for i, k in enumerate(B["label"])}
        keep = np.isin(lab, B["label"])
        hist = np.bincount(lab[keep] * len(CLASSES) + cls[keep], minlength=(labels.max() + 1) * len(CLASSES)).reshape(-1, len(CLASSES))
        for k, i in index.items():
            h = hist[k]
            tot = h.sum()
            if tot == 0:
                continue
            mapped = h[1:].sum()
            cover[i] = mapped / tot
            if mapped >= 0.5 * tot:
                use[i] = 1 + int(np.argmax(h[1:]))
    elif use_of_block is not None:
        use = use_of_block(B)
        cover[:] = 1.0
    rb = np.hypot(B["x"] - centre[0], B["y"] - centre[1]) / R
    bands = np.array([band_of(r) for r in rb], int)
    out = dict(meta)
    out.pop("signal_xy", None)
    population = None
    try:
        population = float(str(out.get("place", {}).get("population")).replace(",", "").split(";")[0])
    except (TypeError, ValueError, AttributeError):
        population = None
    out.update({"schema": SCHEMA, "window_half_m": half, "K": K, "bands_r_over_R": [0.0, BANDS[1], BANDS[2], None],
                "mask": {"km2": mask_km2, "R_m": R, "centre_offset_m": [float(centre[0]), float(centre[1])],
                         "touches_window_edge": bool(mask[0].any() or mask[-1].any() or mask[:, 0].any() or mask[:, -1].any())},
                "population": population, "population_per_mask_km2": (population / mask_km2) if population else None})
    town = {}
    town["blocks"] = {"n": int(len(B["area"])), "per_km2": len(B["area"]) / mask_km2, "net_q": qf(B["area"]), "face_q": qf(B["face"]),
                      "elong_q": qf(B["elong"]), "face_elong_q": qf(B["face_elong"]), "depth_q": qf(B["depth"]),
                      "land_share_of_mask": float(B["area"].sum() / (mask_km2 * 1e6)),
                      "face_share_of_mask": float(B["face"].sum() / (mask_km2 * 1e6))}
    town["blocks_by_band"] = [{"band": b, "n": int((bands == b).sum()), "face_q": qf(B["face"][bands == b]),
                               "face_elong_q": qf(B["face_elong"][bands == b])} for b in range(3)]
    town["face_elong_by_area"] = []
    for lo, hi in zip(AREA_BINS[:-1], AREA_BINS[1:]):
        sel = (B["face"] >= lo) & (B["face"] < hi)
        town["face_elong_by_area"].append({"face_m2": [lo, hi], "n": int(sel.sum()), "face_elong_q": qf(B["face_elong"][sel], 10)})
    deg = J[:, 2]
    nodes = max(len(J), 1)
    town["degree"] = {"nodes": int(len(J)), "dead_end_share": float((deg == 1).sum() / nodes), "three_way_share": float((deg == 3).sum() / nodes),
                      "four_way_share": float((deg == 4).sum() / nodes), "more_way_share": float((deg >= 5).sum() / nodes),
                      "dead_ends_per_km2": float((deg == 1).sum() / mask_km2), "junctions_per_km2": float((deg >= 3).sum() / mask_km2)}
    jr = np.hypot(J[:, 0] - centre[0], J[:, 1] - centre[1]) / R
    town["degree_by_band"] = []
    for b in range(3):
        sel = np.array([band_of(r) == b for r in jr], bool) if len(jr) else np.zeros(0, bool)
        nb = max(int(sel.sum()), 1)
        town["degree_by_band"].append({"band": b, "nodes": int(sel.sum()), "dead_end_share": float((deg[sel] == 1).sum() / nb),
                                       "four_way_share": float((deg[sel] == 4).sum() / nb), "three_way_share": float((deg[sel] == 3).sum() / nb)})
    three = deg == 3
    town["junction"] = {"through_deflection_q": qf(J[three, 3]), "stem_off_perpendicular_q": qf(J[three, 4]), "four_way_off_90_q": qf(J[deg == 4, 5]),
                        "share_through_within_15": float((J[three, 3] <= 15).mean()) if three.any() else math.nan}
    main = S[:, 4] > 0.5
    town["segments"] = {"n": int(len(S)), "length_q": qf(S[:, 2]), "sinuosity_q": qf(S[:, 3]), "dead_end_length_q": qf(S[S[:, 5] > 0.5, 2]),
                        "main_length_q": qf(S[main, 2]), "main_sinuosity_q": qf(S[main, 3]),
                        "main_km_per_km2": float(S[main, 2].sum() / 1000 / mask_km2), "street_km_per_km2": float(S[:, 2].sum() / 1000 / mask_km2)}
    ps, axis = psi4(S[:, 6], S[:, 2])
    town["orientation"] = {"psi4": ps, "axis_deg": axis}
    town["main_crossings"] = {"half_R": crossings(graph, centre, 0.5 * R), "R": crossings(graph, centre, R),
                              "arterial_half_R": arterial_crossings(ways, centre, 0.5 * R), "arterial_R": arterial_crossings(ways, centre, R)}
    cells, cl = main_cells(graph, mask_hi, half)
    district = np.full(len(B["area"]), -1)
    if cells is not None and len(cells):
        town["main_cells"] = {"n": int(len(cells)), "area_ha_q": qf(cells[:, 0] / 1e4), "elong_q": qf(cells[:, 2]),
                              "area_ha_by_band": []}
        cr = np.hypot(cells[:, 4] - centre[0], cells[:, 5] - centre[1]) / R
        cb = np.array([band_of(r) for r in cr], int)
        # face-equivalent cell: the net rectangle grown by the 10 m main-road buffer of the measurement
        cw, clen = np.sqrt(cells[:, 0] / cells[:, 2]), np.sqrt(cells[:, 0] * cells[:, 2])
        cface = (cw + 20.0) * (clen + 20.0) / 1e4
        town["main_cells"]["face_ha_q"] = qf(cface)
        for b in range(3):
            town["main_cells"]["area_ha_by_band"].append({"band": b, "n": int((cb == b).sum()), "area_ha_q": qf(cells[cb == b, 0] / 1e4),
                                                          "face_ha_q": qf(cface[cb == b])})
        mlabels, mkept = cl
        ix = np.clip(np.floor((B["x"] + half) / sf.CELL_M).astype(int), 0, n - 1)
        iy = np.clip(np.floor((B["y"] + half) / sf.CELL_M).astype(int), 0, n - 1)
        lab = mlabels[iy, ix]
        pos = {int(k): i for i, k in enumerate(mkept)}
        district = np.array([pos.get(int(x), -1) for x in lab], int)
    # land use: coverage, shares by band (area weighted, mapped blocks), district mixes
    if lu is not None or use_of_block is not None:
        mapped = use > 0
        # A block without mapped land use counts as residential: residential land is the class
        # most often left unmapped (it is almost never mapped in the Japanese towns), and the
        # share of mapped block area is kept beside the shares.
        use_f = np.where(mapped, use, CLASSES.index("residential"))
        every = np.ones(len(use), bool)
        lu_out = {"block_cover_mean": float(np.average(cover, weights=B["area"])) if len(cover) else 0.0,
                  "mapped_block_area_share": float(B["area"][mapped].sum() / max(B["area"].sum(), 1e-9)),
                  "unmapped_counted_as": "residential",
                  "shares": shares(use_f, B["face"], CLASSES),
                  "shares_mapped_only": shares(use[mapped], B["face"][mapped], CLASSES),
                  "shares_by_band": [shares(use_f[bands == b], B["face"][bands == b], CLASSES) for b in range(3)]}
        mix = {}
        dominant_by_band = [defaultdict(float) for _ in range(3)]
        for dkey in sorted(set(district[every].tolist()) - {-1}):
            sel = district == dkey
            w = np.bincount(use_f[sel], weights=B["face"][sel], minlength=len(CLASSES))
            dom = int(np.argmax(w[1:])) + 1
            b = band_of(float(np.average(rb[sel], weights=B["face"][sel])))
            dominant_by_band[b][CLASSES[dom]] += float(w.sum())
            m = mix.setdefault(CLASSES[dom], np.zeros(len(CLASSES)))
            m += w
        lu_out["district_dominant_by_band"] = [{c: v / max(sum(d.values()), 1e-9) for c, v in d.items()} for d in dominant_by_band]
        lu_out["block_mix_by_district_class"] = {c: {CLASSES[i]: float(m[i] / m[1:].sum()) for i in range(1, len(CLASSES)) if m[i] > 0}
                                                 for c, m in mix.items()}
        town["landuse"] = lu_out
    out["town"] = town
    # 1 km tiles that are mostly urban
    tiles = []
    ncell = int(round(TILE_M / sf.GRID_M))
    t = int(round(2 * half / TILE_M))
    bi = (np.floor((B["x"] + half) / TILE_M).astype(int), np.floor((B["y"] + half) / TILE_M).astype(int))
    ji = (np.floor((J[:, 0] + half) / TILE_M).astype(int), np.floor((J[:, 1] + half) / TILE_M).astype(int))
    si = (np.floor((S[:, 0] + half) / TILE_M).astype(int), np.floor((S[:, 1] + half) / TILE_M).astype(int))
    for tx in range(t):
        for ty in range(t):
            share = float(mask[ty * ncell:(ty + 1) * ncell, tx * ncell:(tx + 1) * ncell].mean())
            if share < 0.5:
                continue
            bsel = (bi[0] == tx) & (bi[1] == ty)
            if bsel.sum() < 8:
                continue
            jsel = (ji[0] == tx) & (ji[1] == ty)
            ssel = (si[0] == tx) & (si[1] == ty)
            km2 = share * TILE_M ** 2 * 1e-6
            d = J[jsel, 2]
            nn = max(len(d), 1)
            c = ((tx + 0.5) * TILE_M - half, (ty + 0.5) * TILE_M - half)
            tp, tax = psi4(S[ssel, 6], S[ssel, 2])
            th = jsel & (J[:, 2] == 3)
            row = {"r": float(math.hypot(c[0] - centre[0], c[1] - centre[1]) / R), "mask_share": share, "n_blocks": int(bsel.sum()),
                   "face_q": qf(B["face"][bsel], K_TILE), "face_elong_q": qf(B["face_elong"][bsel], K_TILE),
                   "dead_end_share": float((d == 1).sum() / nn), "three_way_share": float((d == 3).sum() / nn), "four_way_share": float((d == 4).sum() / nn),
                   "dead_ends_per_km2": float((d == 1).sum() / km2), "junctions_per_km2": float((d >= 3).sum() / km2),
                   "through_within_15": float((J[th, 3] <= 15).mean()) if th.any() else math.nan,
                   "stem_off_perpendicular_q": qf(J[th, 4], 5), "sinuosity_q": qf(S[ssel, 3], 5), "psi4": tp, "axis_deg": tax,
                   "main_km_per_km2": float(S[ssel & (S[:, 4] > 0.5), 2].sum() / 1000 / km2),
                   "dead_end_length_q": qf(S[ssel & (S[:, 5] > 0.5), 2], 5)}
            if lu is not None or use_of_block is not None:
                m = bsel & (use > 0)
                row["landuse_cover"] = float(m.sum() / bsel.sum())
                row["landuse"] = shares(np.where(use[bsel] > 0, use[bsel], CLASSES.index("residential")), B["face"][bsel], CLASSES)
            tiles.append(row)
    out["tiles"] = tiles
    return out


def main(argv):
    kind, source, target = argv[1:4]
    if kind == "osm":
        ways, half, meta = sf.load_osm(source)
        rule = lambda w: sf.member(w["tags"], "street")  # noqa: E731
        lpath = source.replace(".json.gz", ".landuse.json.gz")
        out = fingerprint(ways, half, meta, rule, lpath)
    elif kind == "city":
        ways, half, meta = sf.load_city(source)
        out = fingerprint(ways, half, meta, lambda w: True, None)
    else:
        raise SystemExit(__doc__)
    json.dump(out, open(target, "w"), separators=(",", ":"), ensure_ascii=False)
    b = out["town"]["blocks"]
    print(json.dumps({"key": out.get("key"), "mask_km2": round(out["mask"]["km2"], 2), "R_m": round(out["mask"]["R_m"]),
                      "blocks": b["n"], "face_p50": round(b["face_q"][K // 2]) if b["face_q"] else None, "tiles": len(out["tiles"]),
                      "landuse_cover": round(out["town"].get("landuse", {}).get("mapped_block_area_share", float("nan")), 3)}))


if __name__ == "__main__":
    main(sys.argv)
