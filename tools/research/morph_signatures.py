#!/usr/bin/env python3
"""Type signatures of a generated city.

The tests are those the independent city audit of 2026-12-07 wrote down before the generator
existed (audit section 4.2, criterion D4): a declared city type must show the street-network
signature of that type. Every signature is evaluated for every city, so that a type can also
be shown NOT to carry another type's signature.

usage: morph_signatures.py CITY_JSON RECEIPT_JSON   -> one JSON object on stdout
"""
import json
import math
import sys
from collections import defaultdict


def faces(xy, edges):
    """Bounded faces (node cycles with positive area) of a planar straight-line graph."""
    adj = defaultdict(list)
    for a, b in edges:
        adj[a].append(b)
        adj[b].append(a)
    for u in adj:
        adj[u].sort(key=lambda v: math.atan2(xy[v][1] - xy[u][1], xy[v][0] - xy[u][0]))
    at = {(u, v): k for u in adj for k, v in enumerate(adj[u])}
    seen, out = set(), []
    for a in adj:
        for b in adj[a]:
            if (a, b) in seen:
                continue
            u, v, cycle = a, b, []
            while (u, v) not in seen:
                seen.add((u, v))
                cycle.append(u)
                ring = adj[v]
                u, v = v, ring[(at[(v, u)] - 1) % len(ring)]
            area = 0.5 * sum(xy[p][0] * xy[q][1] - xy[q][0] * xy[p][1] for p, q in zip(cycle, cycle[1:] + cycle[:1]))
            if area > 1.0:
                out.append((cycle, area))
    return out


def inside(p, poly):
    hit = False
    for (x1, y1), (x2, y2) in zip(poly, poly[1:] + poly[:1]):
        if (y1 > p[1]) != (y2 > p[1]) and p[0] < (x2 - x1) * (p[1] - y1) / (y2 - y1) + x1:
            hit = not hit
    return hit


def signatures(city, receipt):
    street = receipt["morphology"]["street"]
    xy = {n["id"]: (n["xyz"][0], n["xyz"][1]) for n in city["roadmap"]["nodes"]}
    sections = city["roadmap"]["sections"]
    blocks = city["blocks"]
    centre = receipt["centre"]
    developed = [b for b in blocks if b["housing_capacity"] + b["job_capacity"] > 0]

    # Radial-concentric: street length within 15 degrees of the radial or the tangential direction.
    aligned = total = 0.0
    for s in sections:
        (x1, y1), (x2, y2) = xy[s["start"]], xy[s["end"]]
        mid = ((x1 + x2) / 2 - centre[0], (y1 + y2) / 2 - centre[1])
        if math.hypot(*mid) < 1.0:
            continue
        angle = abs(math.degrees(math.atan2(y2 - y1, x2 - x1) - math.atan2(mid[1], mid[0]))) % 90.0
        total += s["length_m"]
        if min(angle, 90.0 - angle) <= 15.0:
            aligned += s["length_m"]
    radial_share = aligned / total

    # Linear: elongation of the developed footprint and arterial length along its principal axis.
    weight = sum(b["area_m2"] for b in developed)
    mx = sum(b["xy"][0] * b["area_m2"] for b in developed) / weight
    my = sum(b["xy"][1] * b["area_m2"] for b in developed) / weight
    sxx = sum((b["xy"][0] - mx) ** 2 * b["area_m2"] for b in developed) / weight
    syy = sum((b["xy"][1] - my) ** 2 * b["area_m2"] for b in developed) / weight
    sxy = sum((b["xy"][0] - mx) * (b["xy"][1] - my) * b["area_m2"] for b in developed) / weight
    spread = math.hypot((sxx - syy) / 2, sxy)
    major, minor = (sxx + syy) / 2 + spread, (sxx + syy) / 2 - spread
    axis = 0.5 * math.atan2(2 * sxy, sxx - syy)
    along = arterial = 0.0
    for s in sections:
        if s["hierarchy"] != "arterial":
            continue
        (x1, y1), (x2, y2) = xy[s["start"]], xy[s["end"]]
        angle = abs(math.degrees(math.atan2(y2 - y1, x2 - x1) - axis)) % 180.0
        arterial += s["length_m"]
        if min(angle, 180.0 - angle) <= 20.0:
            along += s["length_m"]

    # Polycentric: job peaks round the declared centres.
    centres = [centre] + receipt.get("sub_centres", [])
    jobs = sum(b["jobs"] for b in blocks)
    peaks = [sum(b["jobs"] for b in blocks if math.hypot(b["xy"][0] - c[0], b["xy"][1] - c[1]) <= 600.0) / jobs for c in centres]
    apart = min((math.hypot(a[0] - b[0], a[1] - b[1]) for i, a in enumerate(centres) for b in centres[i + 1:]), default=0.0)

    # Superblock: cells of the arterial network and the developed blocks inside each.
    cells = faces(xy, [(s["start"], s["end"]) for s in sections if s["hierarchy"] == "arterial"])
    counts = []
    for cycle, area in cells:
        poly = [xy[n] for n in cycle]
        counts.append((area / 1e4, sum(1 for b in developed if inside(b["xy"], poly))))
    sized = [c for c in counts if 16.0 <= c[0] <= 100.0]
    good = [c for c in sized if c[1] >= 4]

    measure = {
        "orientation_order": street["orientation_order"],
        "four_way_share": street["four_way_share"],
        "dead_end_share": street["dead_end_share"],
        "mean_node_degree": street["mean_node_degree"],
        "circuity": street["circuity"],
        "median_segment_length_m": street["median_segment_length_m"],
        "radial_or_tangential_length_share": radial_share,
        "footprint_elongation": math.sqrt(major / minor),
        "arterial_length_share_along_axis": along / arterial if arterial else float("nan"),
        "job_share_within_600_m_of_each_centre": peaks,
        "smallest_centre_distance_m": apart,
        "arterial_cells": len(counts),
        "arterial_cells_16_to_100_ha": len(sized),
        "arterial_cells_16_to_100_ha_with_4_blocks": len(good),
    }
    passed = {
        "gridiron": measure["orientation_order"] >= 0.6 and measure["four_way_share"] >= 0.40,
        "organic": measure["orientation_order"] <= 0.1 and measure["four_way_share"] <= 0.25 and measure["median_segment_length_m"] <= 80.0,
        "culdesac_suburban": measure["dead_end_share"] >= 0.25 and measure["mean_node_degree"] <= 2.7 and measure["circuity"] >= 1.06,
        "radial_concentric": radial_share >= 0.70,
        "linear": measure["footprint_elongation"] >= 3.0 and measure["arterial_length_share_along_axis"] >= 0.60,
        "polycentric": len([p for p in peaks if p >= 0.10]) >= 3 and apart >= 1500.0,
        "superblock": len(sized) > 0 and len(good) >= 0.8 * len(sized) and len(sized) >= 0.5 * len(counts),
    }
    return {"style": receipt["style"], "terrain": receipt["terrain"], "seed": receipt["seed"], "identity": receipt["identity"],
            "measure": measure, "signature": passed}


if __name__ == "__main__":
    print(json.dumps(signatures(json.load(open(sys.argv[1])), json.load(open(sys.argv[2])))))
