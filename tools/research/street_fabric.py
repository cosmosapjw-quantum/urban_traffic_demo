#!/usr/bin/env python3
"""Street-fabric fingerprint of a street map: one measurement code for mapped and generated cities.

usage: street_fabric.py osm WINDOW_JSON_GZ OUT_JSON      (a window cut by osm_extract.py)
       street_fabric.py city CITY_JSON OUT_JSON          (a metroflow_city_v1 snapshot)

For a mapped window three nested networks are measured:
  drive   motorway .. tertiary, unclassified, residential, living_street, road
  street  drive + pedestrian streets + service alleys            (the public street fabric)
  access  street + other service roads except parking aisles, driveways and private ones
A generated snapshot has one network; its arterial sections play the role of the main roads.

Every statistic is an aggregate (count, share, quantile, histogram). No geometry is written.

Method, in order:
  1. topology from shared node identifiers; ways split at shared nodes;
  2. chains through degree-2 nodes merged into segments (junction to junction);
  3. roundabouts and segments shorter than 12 m contracted to one junction, twin carriageways merged;
  4. an urban mask: Gaussian density (sigma 300 m) of junctions of the street network at least 25 per km2;
  5. vector statistics on segments and junctions inside the mask;
  6. raster statistics at 2 m: distance of land to the nearest centreline, blocks as the connected
     pieces of land farther than 5 m from every centreline.
"""
import gzip
import json
import math
import sys
from collections import defaultdict

import numpy as np
from scipy import ndimage

MAIN = {"motorway", "trunk", "primary", "secondary", "tertiary"}
DRIVE = MAIN | {"unclassified", "residential", "living_street", "road"}
SERVICE_NO = {"parking_aisle", "driveway", "drive-through", "emergency_access", "slipway", "bus"}
CONTRACT_M = 12.0
CELL_M = 2.0
STREET_HALF_M = 5.0
MASK_SIGMA_M = 300.0
MASK_MIN_PER_KM2 = 25.0
QUANTILES = (0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.99)


def quantiles(values, weights=None):
    v = np.asarray(values, float)
    if v.size == 0:
        return {"n": 0}
    out = {"n": int(v.size), "mean": float(v.mean() if weights is None else np.average(v, weights=weights))}
    if weights is None:
        qs = np.quantile(v, QUANTILES)
        out["cv"] = float(v.std() / v.mean()) if v.mean() > 0 else 0.0
    else:
        order = np.argsort(v)
        c = np.cumsum(np.asarray(weights, float)[order])
        qs = v[order][np.minimum(np.searchsorted(c, np.array(QUANTILES) * c[-1]), v.size - 1)]
    for q, x in zip(QUANTILES, qs):
        out[f"p{round(q * 100):02d}"] = float(x)
    out["max"] = float(v.max())
    return out


def gini(values):
    v = np.sort(np.asarray(values, float))
    if v.size == 0 or v.sum() == 0:
        return 0.0
    n = v.size
    return float((2 * np.arange(1, n + 1) - n - 1).dot(v) / (n * v.sum()))


def highway_class(tags):
    h = tags.get("highway")
    if h is None or tags.get("area") == "yes":
        return None
    if h.endswith("_link"):
        h = h[:-5]
    return h


def member(tags, network):
    """Whether a mapped way belongs to a network; private and forbidden ways belong to none."""
    h = highway_class(tags)
    if h is None or tags.get("access") in ("private", "no") or tags.get("motor_vehicle") == "private":
        return False
    if h in DRIVE:
        return True
    if network == "drive":
        return False
    if h == "pedestrian":
        return True
    if h == "service":
        kind = tags.get("service")
        if kind == "alley":
            return True
        return network == "access" and kind not in SERVICE_NO
    return False


def load_osm(path):
    with gzip.open(path, "rb") as f:
        w = json.load(f)
    ways = []
    for x in w["ways"]:
        t = x["t"]
        if "highway" not in t:
            continue
        xy = np.asarray(x["xy"], float).reshape(-1, 2)
        ways.append({"tags": t, "cls": highway_class(t), "nodes": x["n"], "xy": xy,
                     "layer": t.get("bridge", "no") != "no" or t.get("tunnel", "no") != "no",
                     "ring": t.get("junction") in ("roundabout", "circular"), "oneway": t.get("oneway") in ("yes", "-1", "1")})
    meta = {"key": w["key"], "source": "openstreetmap", "extract": w["extract"], "extract_timestamp": w["extract_timestamp"],
            "place": w["place"], "attribution": w["attribution"],
            "signals": sum(p[0] == "traffic_signals" for p in w["points"]),
            "signal_xy": [[p[2], p[3]] for p in w["points"] if p[0] == "traffic_signals"]}
    return ways, float(w["half_m"]), meta


def load_city(path):
    c = json.load(open(path))
    r = c["roadmap"]
    xs = [n["xyz"][0] for n in r["nodes"]]
    ys = [n["xyz"][1] for n in r["nodes"]]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    half = math.ceil((max(max(xs) - min(xs), max(ys) - min(ys)) / 2 + 300.0) / 50.0) * 50.0
    ident = {n["id"]: i for i, n in enumerate(r["nodes"])}
    ways, serial = [], len(ident)
    for s in r["sections"]:
        pts = np.asarray([[p[0] - cx, p[1] - cy] for p in s["points"]], float)
        ids = [ident[s["start"]]] + list(range(serial, serial + len(pts) - 2)) + [ident[s["end"]]]
        serial += len(pts) - 2
        cls = {"arterial": "primary", "collector": "tertiary"}.get(s.get("hierarchy"), "residential")
        ways.append({"tags": {}, "cls": cls, "nodes": ids, "xy": pts,
                     "layer": s.get("facility") == "bridge", "ring": False, "oneway": False})
    meta = {"key": c["identity"][:16], "source": "generated", "style": r.get("style"), "identity": c["identity"],
            "residents": sum(b["residents"] for b in c["blocks"]), "signals": 0, "signal_xy": []}
    return ways, half, meta


def polyline_length(xy):
    d = np.diff(xy, axis=0)
    return float(np.hypot(d[:, 0], d[:, 1]).sum())


def chains(edges):
    """Merge chains through degree-2 vertices. edges: dicts with u, v, xy, length, main_m, layer, ring_m, oneway_m."""
    inc = defaultdict(list)
    for k, e in enumerate(edges):
        inc[e["u"]].append((k, 0))
        inc[e["v"]].append((k, 1))

    def through(v):
        a = inc[v]
        return len(a) == 2 and a[0][0] != a[1][0]

    used = [False] * len(edges)
    out = []

    def walk(k, end):
        """Follow edge k leaving from its `end` side vertex; returns the merged edge."""
        e = edges[k]
        start = e["v"] if end == 1 else e["u"]
        parts, total = [], defaultdict(float)
        layer = False
        while True:
            used[k] = True
            e = edges[k]
            xy = e["xy"] if end == 0 else e["xy"][::-1]
            parts.append(xy if not parts else xy[1:])
            for name in ("length", "main_m", "ring_m", "oneway_m"):
                total[name] += e[name]
            layer = layer or e["layer"]
            far = e["v"] if end == 0 else e["u"]
            if far == start or not through(far):
                break
            a = inc[far]
            k2, end2 = a[0] if a[0][0] != k else a[1]
            if used[k2]:
                break
            k, end = k2, end2
        return {"u": start, "v": far, "xy": np.concatenate(parts), "layer": layer, **total}

    for v, a in inc.items():
        if through(v):
            continue
        for k, end in a:
            if not used[k]:
                out.append(walk(k, end))
    for k in range(len(edges)):  # closed chains without any junction
        if not used[k]:
            out.append(walk(k, 0))
    return out


def build_graph(ways, half):
    """Segments between junctions inside the window (plus the pieces that cross its edge)."""
    use = defaultdict(int)
    for w in ways:
        ids = w["nodes"]
        for i, n in enumerate(ids):
            use[n] += 2 if i in (0, len(ids) - 1) else 1
    edges, pos = [], {}
    for w in ways:
        ids, xy = w["nodes"], w["xy"]
        cut = [i for i, n in enumerate(ids) if use[n] >= 2]
        for a, b in zip(cut, cut[1:]):
            piece = xy[a:b + 1]
            if (np.abs(piece) > half).any(axis=1).all():  # every point outside the window
                continue
            length = polyline_length(piece)
            pos[ids[a]], pos[ids[b]] = piece[0], piece[-1]
            edges.append({"u": ids[a], "v": ids[b], "xy": piece, "length": length, "layer": w["layer"],
                          "main_m": length if w["cls"] in MAIN else 0.0, "ring_m": length if w["ring"] else 0.0,
                          "oneway_m": length if w["oneway"] else 0.0})
    edges = chains(edges)
    # roundabouts and very short segments become one junction
    parent = {}

    def find(v):
        root = v
        while parent.get(root, root) != root:
            root = parent[root]
        while parent.get(v, v) != root:
            parent[v], v = root, parent[v]
        return root

    keep = []
    for e in edges:
        short = e["length"] < CONTRACT_M or e["ring_m"] > 0.5 * e["length"]
        if short and e["u"] != e["v"]:
            parent[find(e["u"])] = find(e["v"])
        elif not (short and e["length"] < 60.0):
            keep.append(e)
    groups = defaultdict(list)
    for e in edges:
        for v in (e["u"], e["v"]):
            groups[find(v)].append(pos[v])
    centre = {v: np.mean(p, axis=0) for v, p in groups.items()}
    merged, twins = [], defaultdict(list)
    for e in keep:
        u, v = find(e["u"]), find(e["v"])
        if u == v and e["length"] < 60.0:
            continue
        xy = e["xy"].copy()
        xy[0], xy[-1] = centre[u], centre[v]
        e = dict(e, u=u, v=v, xy=xy, length=polyline_length(xy))
        if u != v and e["oneway_m"] > 0.5 * e["length"]:
            twins[(min(u, v), max(u, v))].append(e)
        else:
            merged.append(e)
    for pair in twins.values():  # twin carriageways of one road
        pair.sort(key=lambda e: e["length"])
        while pair:
            e = pair.pop(0)
            if pair and pair[0]["length"] <= 1.2 * e["length"]:
                pair.pop(0)
            merged.append(e)
    segments = chains(merged)
    degree = defaultdict(int)
    for s in segments:
        degree[s["u"]] += 1
        degree[s["v"]] += 1
        centre[s["u"]], centre[s["v"]] = s["xy"][0], s["xy"][-1]
    return {"segments": segments, "degree": dict(degree), "pos": {v: centre[v] for v in degree}}


def end_direction(xy, at_start, reach=15.0):
    """Unit vector leaving the end of a polyline, taken over the first `reach` metres."""
    p = xy if at_start else xy[::-1]
    d = np.hypot(*(p[1:] - p[0]).T)
    k = int(np.searchsorted(d, reach))
    q = p[min(max(k, 1), len(p) - 1)]
    v = q - p[0]
    n = math.hypot(v[0], v[1])
    return v / n if n > 0 else np.array([1.0, 0.0])


GRID_M = 50.0


def lookup(mask, half, xy):
    xy = np.asarray(xy, float).reshape(-1, 2)
    n = mask.shape[0]
    ix = np.floor((xy[:, 0] + half) / GRID_M).astype(int)
    iy = np.floor((xy[:, 1] + half) / GRID_M).astype(int)
    ok = (ix >= 0) & (ix < n) & (iy >= 0) & (iy < n)
    out = np.zeros(len(xy), bool)
    out[ok] = mask[iy[ok], ix[ok]]
    return out


def junction_density(graph, half, sigma_m):
    n = int(round(2 * half / GRID_M))
    pts = np.array([graph["pos"][v] for v, d in graph["degree"].items() if d >= 3]).reshape(-1, 2)
    h, _, _ = np.histogram2d(pts[:, 1], pts[:, 0], bins=n, range=[[-half, half], [-half, half]])
    return ndimage.gaussian_filter(h, sigma_m / GRID_M, mode="constant") / (GRID_M * GRID_M * 1e-6)


def orientation(theta, weight):
    """Boeing's entropy and order over 36 bins (both directions), and the four-fold order parameter."""
    if theta.size == 0:
        return {"n": 0}
    deg = np.degrees(np.concatenate([theta, theta + math.pi]))
    counts = np.bincount((np.floor(((deg + 5.0) % 360.0) / 10.0)).astype(int), minlength=36).astype(float)
    p = counts[counts > 0] / counts.sum()
    h = float(-(p * np.log(p)).sum())
    z4 = (weight * np.exp(4j * theta)).sum() / weight.sum()
    u4 = np.exp(4j * theta).mean()
    return {"n": int(theta.size), "entropy": h, "order": 1.0 - ((h - math.log(4)) / (math.log(36) - math.log(4))) ** 2,
            "psi4_length_weighted": float(abs(z4)), "psi4": float(abs(u4)), "axis_deg": float(np.degrees(np.angle(z4)) / 4.0)}


def vector_stats(graph, mask, half, centre):
    segs = graph["segments"]
    deg, pos = graph["degree"], graph["pos"]
    mid = np.array([s["xy"][len(s["xy"]) // 2] for s in segs]).reshape(-1, 2)
    inside = lookup(mask, half, mid)
    S = [s for s, ok in zip(segs, inside) if ok]
    area_km2 = float(mask.sum()) * GRID_M * GRID_M * 1e-6
    out = {}
    lengths = np.array([s["length"] for s in S])
    ids = list(deg)
    P = np.array([pos[v] for v in ids]).reshape(-1, 2)
    D = np.array([deg[v] for v in ids])
    node_in = lookup(mask, half, P)
    counted = node_in & (D != 2)
    n1, n3, n4, n5 = [int((counted & m).sum()) for m in (D == 1, D == 3, D == 4, D >= 5)]
    nodes = max(n1 + n3 + n4 + n5, 1)
    out["size"] = {"mask_km2": area_km2, "street_km": float(lengths.sum() / 1000), "segments": len(S), "nodes": nodes,
                   "junctions": n3 + n4 + n5, "dead_ends": n1,
                   "street_km_per_km2": float(lengths.sum() / 1000 / area_km2), "junctions_per_km2": (n3 + n4 + n5) / area_km2,
                   "dead_ends_per_km2": n1 / area_km2, "segments_per_km2": len(S) / area_km2}
    out["degree"] = {"dead_end_share": n1 / nodes, "three_way_share": n3 / nodes, "four_way_share": n4 / nodes,
                     "more_way_share": n5 / nodes, "mean_degree": float(D[counted].mean()) if counted.any() else 0.0}
    out["segment_length_m"] = dict(quantiles(lengths), share_under_13=float((lengths < 13).mean()), share_under_26=float((lengths < 26).mean()),
                                   share_under_50=float((lengths < 50).mean()), share_over_200=float((lengths > 200).mean()))
    main = np.array([s["main_m"] > 0.5 * s["length"] for s in S])
    out["main"] = {"length_share": float(lengths[main].sum() / max(lengths.sum(), 1e-9)), "km_per_km2": float(lengths[main].sum() / 1000 / area_km2),
                   "segment_share": float(main.mean()) if len(S) else 0.0}
    chord = np.array([s["xy"][-1] - s["xy"][0] for s in S]).reshape(-1, 2)
    clen = np.hypot(chord[:, 0], chord[:, 1])
    open_ = clen > 5.0
    sinuosity = lengths[open_] / clen[open_]
    out["sinuosity"] = {"share_over_1.02": float((sinuosity > 1.02).mean()), "share_over_1.05": float((sinuosity > 1.05).mean()),
                        "share_over_1.10": float((sinuosity > 1.10).mean()), "length_weighted_mean": float(np.average(sinuosity, weights=lengths[open_]))} if open_.any() else {}
    theta = np.arctan2(chord[open_, 1], chord[open_, 0]) % math.pi
    out["orientation"] = orientation(theta, lengths[open_])
    tiles = defaultdict(list)
    for k in np.nonzero(open_)[0]:
        m = S[k]["xy"][len(S[k]["xy"]) // 2]
        tiles[(int((m[0] + half) // 1000), int((m[1] + half) // 1000))].append(k)
    local = []
    lookup_theta = np.full(len(S), np.nan)
    lookup_theta[open_] = theta
    for ks in tiles.values():
        if len(ks) >= 25:
            ks = np.array(ks)
            o = orientation(lookup_theta[ks], lengths[ks])
            local.append((len(ks), o["order"], o["psi4_length_weighted"], o["axis_deg"]))
    if local:
        a = np.array(local)
        out["orientation_local_1km"] = {"tiles": len(local), "order_mean": float(np.average(a[:, 1], weights=a[:, 0])),
                                        "psi4_mean": float(np.average(a[:, 2], weights=a[:, 0])),
                                        "axis_alignment": float(abs((a[:, 0] * np.exp(4j * np.radians(a[:, 3]))).sum()) / a[:, 0].sum())}
    # continuity: pair segment ends at every vertex by smallest deflection, at most 45 degrees
    ends = defaultdict(list)
    for k, s in enumerate(S):
        ends[s["u"]].append((k, end_direction(s["xy"], True)))
        ends[s["v"]].append((k, end_direction(s["xy"], False)))
    parent = list(range(len(S)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    limit = -math.cos(math.radians(45.0))
    for v, e in ends.items():
        if len(e) < 2:
            continue
        cand = sorted((float(e[i][1] @ e[j][1]), i, j) for i in range(len(e)) for j in range(i + 1, len(e)) if e[i][0] != e[j][0])
        taken = set()
        for dot, i, j in cand:
            if dot > limit:
                break
            if i in taken or j in taken:
                continue
            taken.update((i, j))
            parent[find(e[i][0])] = find(e[j][0])
    stroke_len, stroke_n = defaultdict(float), defaultdict(int)
    for k, s in enumerate(S):
        r = find(k)
        stroke_len[r] += s["length"]
        stroke_n[r] += 1
    sl = np.array(list(stroke_len.values()))
    total = max(sl.sum(), 1e-9)
    out["strokes"] = dict(quantiles(sl), gini=gini(sl), segments_per_stroke=float(np.mean(list(stroke_n.values()))) if stroke_n else 0.0,
                          length_share_over_500=float(sl[sl >= 500].sum() / total), length_share_over_1000=float(sl[sl >= 1000].sum() / total),
                          length_share_over_2000=float(sl[sl >= 2000].sum() / total), per_km2=float(sl.size / area_km2))
    # junction geometry on the whole window graph, for junctions inside the mask
    arms = defaultdict(list)
    for s in segs:
        arms[s["u"]].append(end_direction(s["xy"], True))
        arms[s["v"]].append(end_direction(s["xy"], False))
    inside_node = dict(zip(ids, node_in))
    deflect, stem, cross_dev, sectors = [], [], [], []
    for v, a in arms.items():
        if len(a) < 3 or not inside_node.get(v, False):
            continue
        bearing = np.sort(np.degrees(np.arctan2([x[1] for x in a], [x[0] for x in a])) % 360.0)
        sector = np.diff(np.concatenate([bearing, bearing[:1] + 360.0]))
        sectors.extend(sector.tolist())
        if len(a) == 3:
            ang = [math.degrees(math.acos(max(-1.0, min(1.0, float(a[i] @ a[j]))))) for i, j in ((0, 1), (0, 2), (1, 2))]
            k = int(np.argmax(ang))
            deflect.append(180.0 - ang[k])
            stem.append(abs(90.0 - min(ang[m] for m in range(3) if m != k)))
        elif len(a) == 4:
            cross_dev.append(float(np.abs(sector - 90.0).max()))
    deflect, stem, cross_dev, sectors = map(np.array, (deflect, stem, cross_dev, sectors))
    out["junction_geometry"] = {
        "three_way": {"n": int(deflect.size), "through_deflection_deg": quantiles(deflect), "share_through_within_15": float((deflect <= 15).mean()) if deflect.size else 0.0,
                      "share_y_over_30": float((deflect > 30).mean()) if deflect.size else 0.0, "stem_off_perpendicular_deg": quantiles(stem),
                      "share_stem_within_15": float((stem <= 15).mean()) if stem.size else 0.0},
        "four_way": {"n": int(cross_dev.size), "largest_off_90_deg": quantiles(cross_dev), "share_square_within_20": float((cross_dev <= 20).mean()) if cross_dev.size else 0.0},
        "share_corners_under_45": float((sectors < 45).mean()) if sectors.size else 0.0, "share_corners_under_60": float((sectors < 60).mean()) if sectors.size else 0.0}
    stub = np.array([s["length"] for s in S if deg[s["u"]] == 1 or deg[s["v"]] == 1])
    out["dead_end_segment_length_m"] = quantiles(stub)
    # radial profile of junction density around the densest point
    J = P[(D >= 3)]
    r = np.hypot(J[:, 0] - centre[0], J[:, 1] - centre[1])
    n = mask.shape[0]
    gx = (np.arange(n) + 0.5) * GRID_M - half
    gr = np.hypot(gx[None, :] - centre[0], gx[:, None] - centre[1])
    profile = []
    for lo in np.arange(0.0, 4000.0, 500.0):
        cells = ((gr >= lo) & (gr < lo + 500.0)).sum()
        if cells:
            profile.append([float(lo + 250.0), float(((r >= lo) & (r < lo + 500.0)).sum() / (cells * GRID_M * GRID_M * 1e-6))])
    out["junctions_per_km2_by_ring_500m"] = profile
    return out


def rasterize(segments, half):
    n = int(round(2 * half / CELL_M))
    grid = np.zeros((n, n), bool)
    a = np.concatenate([s["xy"][:-1] for s in segments]) if segments else np.zeros((0, 2))
    b = np.concatenate([s["xy"][1:] for s in segments]) if segments else np.zeros((0, 2))
    steps = np.maximum(np.ceil(np.hypot(*(b - a).T) / (CELL_M / 2)).astype(int), 1)
    for count in np.unique(steps):
        rows = steps == count
        t = np.linspace(0.0, 1.0, count + 1)[None, :, None]
        p = a[rows][:, None, :] * (1 - t) + b[rows][:, None, :] * t
        ix = np.floor((p[..., 0] + half) / CELL_M).astype(int).ravel()
        iy = np.floor((p[..., 1] + half) / CELL_M).astype(int).ravel()
        ok = (ix >= 0) & (ix < n) & (iy >= 0) & (iy < n)
        grid[iy[ok], ix[ok]] = True
    return grid


def components(land, dist, mask_hi, half, low_m2, high_m2):
    """Connected pieces of land: [area_m2, depth_m, elongation, rectangularity, cx, cy] and their labels."""
    labels, count = ndimage.label(land)
    border = set(np.unique(np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]])).tolist())
    size = np.bincount(labels.ravel(), minlength=count + 1) * CELL_M * CELL_M
    rows, kept = [], []
    slices = ndimage.find_objects(labels)
    for k in range(1, count + 1):
        if k in border or not (low_m2 <= size[k] <= high_m2):
            continue
        sl = slices[k - 1]
        sub = labels[sl] == k
        ys, xs = np.nonzero(sub)
        cy, cx = ys.mean() + sl[0].start, xs.mean() + sl[1].start
        if not mask_hi[int(cy), int(cx)]:
            continue
        cov = np.cov(np.vstack([xs, ys]).astype(float)) * CELL_M * CELL_M + np.eye(2) * CELL_M * CELL_M / 12
        lam = np.sort(np.linalg.eigvalsh(cov))
        rows.append([size[k], float(dist[sl][sub].max()), float(math.sqrt(lam[1] / lam[0])), float(size[k] / (12.0 * math.sqrt(lam[0] * lam[1]))),
                     (cx + 0.5) * CELL_M - half, (cy + 0.5) * CELL_M - half])
        kept.append(k)
    return np.array(rows).reshape(-1, 6), labels, np.array(kept, int)


def raster_stats(graph, mask, half):
    segs = graph["segments"]
    area_km2 = float(mask.sum()) * GRID_M * GRID_M * 1e-6
    factor = int(round(GRID_M / CELL_M))
    mask_hi = np.repeat(np.repeat(mask, factor, 0), factor, 1)
    dist = (ndimage.distance_transform_edt(~rasterize(segs, half)) * CELL_M).astype(np.float32)
    d = dist[::3, ::3][mask_hi[::3, ::3]]
    out = {"land_distance_to_street_m": dict(quantiles(d), share_over_30=float((d > 30).mean()), share_over_50=float((d > 50).mean()),
                                              share_over_100=float((d > 100).mean()))}
    blocks, labels, kept = components(dist > STREET_HALF_M, dist, mask_hi, half, 200.0, 500000.0)
    if len(blocks):
        a = blocks[:, 0]
        out["blocks"] = {"n": int(len(a)), "per_km2": float(len(a) / area_km2), "net_area_m2": quantiles(a), "gini": gini(a),
                         "net_area_m2_by_land": quantiles(a, a), "depth_m": quantiles(blocks[:, 1]), "depth_m_by_land": quantiles(blocks[:, 1], a),
                         "elongation": quantiles(blocks[:, 2]), "rectangularity": quantiles(blocks[:, 3]),
                         "share_under_2500": float((a < 2500).mean()), "share_under_5000": float((a < 5000).mean()),
                         "share_over_20000": float((a > 20000).mean()), "share_over_50000": float((a > 50000).mean()),
                         "land_share_of_mask": float(a.sum() / (area_km2 * 1e6))}
        small = kept[a <= 200000.0]
        inside = np.isin(labels[::3, ::3], small)
        d2 = dist[::3, ::3][inside]
        out["block_land_distance_to_street_m"] = dict(quantiles(d2), share_over_30=float((d2 > 30).mean()), share_over_50=float((d2 > 50).mean()))
    mains = [s for s in segs if s["main_m"] > 0.5 * s["length"]]
    if mains:
        dist_main = (ndimage.distance_transform_edt(~rasterize(mains, half)) * CELL_M).astype(np.float32)
        cells, labels, kept = components(dist_main > 10.0, dist_main, mask_hi, half, 10000.0, 2.0e7)
        if len(cells):
            n = labels.shape[0]
            J = np.array([graph["pos"][v] for v, k in graph["degree"].items() if k >= 3]).reshape(-1, 2)
            ix = np.floor((J[:, 0] + half) / CELL_M).astype(int)
            iy = np.floor((J[:, 1] + half) / CELL_M).astype(int)
            ok = (ix >= 0) & (ix < n) & (iy >= 0) & (iy < n)
            per = np.bincount(labels[iy[ok], ix[ok]], minlength=labels.max() + 1)[kept]
            out["main_road_cells"] = {"n": int(len(cells)), "area_ha": quantiles(cells[:, 0] / 1e4), "area_ha_by_land": quantiles(cells[:, 0] / 1e4, cells[:, 0]),
                                      "junctions_inside": quantiles(per), "elongation": quantiles(cells[:, 2])}
    return out


def fingerprint(ways, half, meta, networks):
    graphs = {name: build_graph([w for w in ways if rule(w)], half) for name, rule in networks.items()}
    base = graphs["street"]
    density = junction_density(base, half, MASK_SIGMA_M)
    mask = density >= MASK_MIN_PER_KM2
    if not mask.any():
        raise SystemExit("no urban area in the window")
    broad = junction_density(base, half, 500.0)
    iy, ix = np.unravel_index(int(np.argmax(broad)), broad.shape)
    centre = ((ix + 0.5) * GRID_M - half, (iy + 0.5) * GRID_M - half)
    patches, count = ndimage.label(mask)
    sizes = np.bincount(patches.ravel())[1:]
    out = dict(meta)
    signal_xy = np.array(out.pop("signal_xy", [])).reshape(-1, 2)
    area = float(mask.sum()) * GRID_M * GRID_M * 1e-6
    out.update({"schema": "metroflow_street_fabric_v1", "window_half_m": half,
                "mask": {"km2": area, "largest_patch_share": float(sizes.max() / sizes.sum()), "patches": int(count),
                         "core_km2_over_80_per_km2": float((density >= 80.0).sum() * GRID_M * GRID_M * 1e-6),
                         "peak_junctions_per_km2": float(density.max()), "centre_offset_m": [float(centre[0]), float(centre[1])],
                         "touches_window_edge": bool(mask[0].any() or mask[-1].any() or mask[:, 0].any() or mask[:, -1].any())},
                "signals_in_mask": int(lookup(mask, half, signal_xy).sum()) if len(signal_xy) else 0, "networks": {}})
    for name, g in graphs.items():
        stats = vector_stats(g, mask, half, centre)
        stats.update(raster_stats(g, mask, half))
        out["networks"][name] = stats
    return out, mask


def class_lengths(ways, mask, half):
    table = defaultdict(float)
    for w in ways:
        xy = w["xy"]
        mid = (xy[:-1] + xy[1:]) / 2
        seg = np.hypot(*(xy[1:] - xy[:-1]).T)
        inside = lookup(mask, half, mid)
        cls = w["cls"] or "area"
        if cls == "service":
            cls = "service:" + w["tags"].get("service", "unspecified")
        if cls == "footway" and w["tags"].get("footway") in ("sidewalk", "crossing"):
            cls = "footway:sidewalk"
        if w["tags"].get("access") in ("private", "no"):
            cls += "|private"
        table[cls] += float(seg[inside].sum()) / 1000.0
    return dict(sorted(table.items(), key=lambda kv: -kv[1]))


def selftest():
    """A 10 by 10 square lattice of 100 m streets has known statistics."""
    half, ways, serial = 1000.0, [], 0
    ident = {}
    for i in range(10):
        for j in range(10):
            ident[(i, j)] = serial
            serial += 1
    for i in range(10):
        for line in ([(i, j) for j in range(10)], [(j, i) for j in range(10)]):
            xy = np.array([[a * 100.0 - 450.0, b * 100.0 - 450.0] for a, b in line])
            ways.append({"tags": {}, "cls": "residential", "nodes": [ident[p] for p in line], "xy": xy, "layer": False, "ring": False, "oneway": False})
    out, _ = fingerprint(ways, half, {"key": "lattice", "source": "selftest", "signal_xy": []}, {"street": lambda w: True})
    s = out["networks"]["street"]
    # the four corners have degree 2 and vanish into L-shaped segments, which chain the rim into one stroke
    assert s["size"]["junctions"] == 96 and s["size"]["dead_ends"] == 0 and s["size"]["segments"] == 176, s["size"]
    assert abs(s["segment_length_m"]["p50"] - 100.0) < 1e-9 and abs(s["size"]["street_km"] - 18.0) < 1e-9
    assert abs(s["orientation"]["psi4"] - 168.0 / 176.0) < 1e-9, s["orientation"]  # four corner chords lie at 45 degrees
    assert s["strokes"]["n"] == 17 and abs(s["strokes"]["p50"] - 900.0) < 1e-6 and abs(s["strokes"]["max"] - 3600.0) < 1e-6, s["strokes"]
    assert s["blocks"]["n"] == 81 and abs(s["blocks"]["net_area_m2"]["p50"] - 90.0 ** 2) < 0.06 * 8100, s["blocks"]
    assert abs(s["blocks"]["depth_m"]["p50"] - 50.0) < 3.0 and abs(s["blocks"]["elongation"]["p50"] - 1.0) < 0.02
    assert s["junction_geometry"]["four_way"]["n"] == 64 and s["junction_geometry"]["four_way"]["share_square_within_20"] == 1.0
    assert s["junction_geometry"]["three_way"]["n"] == 32 and s["junction_geometry"]["three_way"]["share_through_within_15"] == 1.0
    print("selftest ok", json.dumps({"blocks_p50": s["blocks"]["net_area_m2"]["p50"], "depth_p50": s["blocks"]["depth_m"]["p50"],
                                     "rectangularity_p50": s["blocks"]["rectangularity"]["p50"], "mask_km2": out["mask"]["km2"]}))


def main(argv):
    if argv[1] == "selftest":
        return selftest()
    kind, source, target = argv[1:4]
    if kind == "osm":
        ways, half, meta = load_osm(source)
        networks = {name: (lambda w, name=name: member(w["tags"], name)) for name in ("drive", "street", "access")}
    elif kind == "city":
        ways, half, meta = load_city(source)
        networks = {"street": lambda w: True}
    else:
        raise SystemExit(__doc__)
    out, mask = fingerprint(ways, half, meta, networks)
    if kind == "osm":
        out["class_km_in_mask"] = class_lengths(ways, mask, half)
    json.dump(out, open(target, "w"), separators=(",", ":"), ensure_ascii=False)
    s = out["networks"]["street"]
    print(json.dumps({"key": out["key"], "mask_km2": round(out["mask"]["km2"], 2), "junctions_per_km2": round(s["size"]["junctions_per_km2"], 1),
                      "segment_p50": round(s["segment_length_m"]["p50"], 1), "block_p50": round(s["blocks"]["net_area_m2"]["p50"]) if "blocks" in s else None}))


if __name__ == "__main__":
    main(sys.argv)
