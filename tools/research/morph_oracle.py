#!/usr/bin/env python3
"""Independent oracle for the morphology metrics of a metroflow_city_v1 snapshot.

Written from the metric definitions, not from the Rust source: simplified street graph
(degree-two nodes are interior points of a segment), Boeing (2019) orientation entropy
with 36 bins of 10 degrees centred on the compass directions, circuity as total segment
length over total endpoint distance, block statistics from the listed faces.

usage: morph_oracle.py CITY_JSON [RUST_METRICS_JSON]
With the second argument the oracle prints the largest relative difference and exits 1
if any shared metric differs by more than 1e-9 (relative) or any count differs.
"""
import json
import math
import sys
from collections import defaultdict


def simplify(sections):
    """Segments (u, v, length, contains_bridge) between nodes whose degree is not two."""
    incident = defaultdict(list)
    for k, s in enumerate(sections):
        incident[s["start"]].append(k)
        incident[s["end"]].append(k)
    degree = {n: len(v) for n, v in incident.items()}

    def far(k, n):
        s = sections[k]
        return s["end"] if s["start"] == n else s["start"]

    seen = set()
    segments = []
    for n in incident:
        if degree[n] == 2:
            continue
        for k in incident[n]:
            if k in seen:
                continue
            seen.add(k)
            total, cur, last = sections[k]["length_m"], far(k, n), k
            deck = sections[k]["facility"] == "bridge"
            while degree[cur] == 2 and cur != n:
                nxt = [x for x in incident[cur] if x != last]
                if not nxt or nxt[0] in seen:
                    break
                last = nxt[0]
                seen.add(last)
                total += sections[last]["length_m"]
                deck = deck or sections[last]["facility"] == "bridge"
                cur = far(last, cur)
            segments.append((n, cur, total, deck))
    for k in range(len(sections)):  # closed rings of degree-two nodes
        if k in seen:
            continue
        seen.add(k)
        start, cur, last, total = sections[k]["start"], sections[k]["end"], k, sections[k]["length_m"]
        deck = sections[k]["facility"] == "bridge"
        while cur != start:
            nxt = [x for x in incident[cur] if x != last and x not in seen]
            if not nxt:
                break
            last = nxt[0]
            seen.add(last)
            total += sections[last]["length_m"]
            deck = deck or sections[last]["facility"] == "bridge"
            cur = far(last, cur)
        segments.append((start, start, total, deck))
    return degree, segments


def quantile(values, q):
    if not values:
        return float("nan")
    values = sorted(values)
    x = q * (len(values) - 1)
    i = int(math.floor(x))
    j = min(i + 1, len(values) - 1)
    return values[i] + (x - i) * (values[j] - values[i])


def variation(values):
    """Coefficient of variation with the population standard deviation."""
    if not values:
        return float("nan")
    mean = math.fsum(values) / len(values)
    return math.sqrt(math.fsum((x - mean) ** 2 for x in values) / len(values)) / mean


def components(nodes, sections):
    parent = {n: n for n in nodes}

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    used = set()
    for s in sections:
        a, b = find(s["start"]), find(s["end"])
        used.update((s["start"], s["end"]))
        if a != b:
            parent[a] = b
    return len({find(n) for n in used})


def metrics(city):
    nodes = {n["id"]: (n["xyz"][0], n["xyz"][1]) for n in city["roadmap"]["nodes"]}
    sections = city["roadmap"]["sections"]
    blocks = city["blocks"]
    degree, segments = simplify(sections)
    true_nodes = [n for n, d in degree.items() if d != 2]
    lengths = sorted(s[2] for s in segments)
    along = straight = 0.0
    bins = [0] * 36
    curved = 0
    for u, v, length, _ in segments:
        dx, dy = nodes[v][0] - nodes[u][0], nodes[v][1] - nodes[u][1]
        chord = math.hypot(dx, dy)
        if u != v and length > 1.02 * chord:
            curved += 1
        if u == v or chord <= 0.0:
            continue
        along += length
        straight += chord
        bearing = math.degrees(math.atan2(dx, dy)) % 360.0
        for b in (bearing, (bearing + 180.0) % 360.0):
            bins[int(((b + 5.0) % 360.0) // 10.0) % 36] += 1
    total = sum(bins)
    entropy = -sum(c / total * math.log(c / total) for c in bins if c) if total else float("nan")
    order = 1.0 - ((entropy - math.log(4.0)) / (math.log(36.0) - math.log(4.0))) ** 2
    count = len(true_nodes)

    def share(test):
        return sum(1 for n in true_nodes if test(degree[n])) / max(count, 1)

    footprint = math.fsum(b["area_m2"] for b in blocks) / 1e6
    developed = [b for b in blocks if b["housing_capacity"] + b["job_capacity"] > 0]
    areas = [b["area_m2"] for b in developed]
    homes = sum(1 for b in blocks if b["residents"] > 0)
    works = sum(1 for b in blocks if b["jobs"] > 0)
    street_km = math.fsum(s["length_m"] for s in sections) / 1000.0
    arterial_km = math.fsum(s["length_m"] for s in sections if s["hierarchy"] == "arterial") / 1000.0
    residents = sum(b["residents"] for b in blocks)
    door = {p["block_id"]: nodes[p["node_id"]] for p in city.get("portals", [])}
    walk = weight = far = 0.0
    for b in blocks:
        if b["residents"] > 0 and b["id"] in door and "xy" in b:
            gap = math.hypot(b["xy"][0] - door[b["id"]][0], b["xy"][1] - door[b["id"]][1])
            walk += gap * b["residents"]
            weight += b["residents"]
            far = max(far, gap)
    return {
        "network": {
            "sections": len(sections),
            "directed_links": 2 * len(sections),
            "components": components(nodes, sections),
            "bridges": sum(1 for s in sections if s["facility"] == "bridge"),
            "true_nodes": count,
            "segments": len(segments),
            "length_km": street_km,
        },
        "street": {
            "mean_node_degree": sum(degree[n] for n in true_nodes) / max(count, 1),
            "dead_end_share": share(lambda d: d == 1),
            "three_way_share": share(lambda d: d == 3),
            "four_way_share": share(lambda d: d == 4),
            "more_way_share": share(lambda d: d >= 5),
            "median_segment_length_m": quantile(lengths, 0.5),
            "mean_segment_length_m": math.fsum(lengths) / max(len(lengths), 1),
            "segment_length_cv": variation(lengths),
            "curved_segment_share": curved / max(len(segments), 1),
            "min_section_length_m": min(s["length_m"] for s in sections),
            "p10_segment_length_m": quantile(lengths, 0.1),
            "p90_segment_length_m": quantile(lengths, 0.9),
            "max_segment_length_m": lengths[-1] if lengths else None,
            "max_bridge_free_segment_length_m": max((s[2] for s in segments if not s[3]), default=0.0),
            "circuity": along / straight if straight > 0 else float("nan"),
            "orientation_entropy": entropy,
            "orientation_order": order,
            "orientation_bins": bins,
        },
        "blocks": {
            "faces": len(blocks),
            "developed": len(developed),
            "median_area_m2": quantile(areas, 0.5),
            "p95_area_m2": quantile(areas, 0.95),
            "min_area_m2": min(areas) if areas else None,
            "max_area_m2": max(areas) if areas else None,
            "area_cv": variation(areas),
            "access_bound_m": max((2.0 * b["area_m2"] / b["perimeter_m"] for b in developed), default=0.0),
            "door_distance_mean_m": walk / weight if weight > 0 else float("nan"),
            "door_distance_max_m": far,
        },
        "city": {
            "residents": residents,
            "jobs": sum(b["jobs"] for b in blocks),
            "home_blocks": homes,
            "job_blocks": works,
            "footprint_km2": footprint,
            "gross_density_per_km2": residents / footprint if footprint else float("nan"),
            "intersection_density_per_km2": sum(1 for n in true_nodes if degree[n] >= 3) / footprint if footprint else float("nan"),
            "street_density_km_per_km2": street_km / footprint if footprint else float("nan"),
            "arterial_km_per_km2": arterial_km / footprint if footprint else float("nan"),
            "factorized_legs": 18 * homes * works + works,
        },
    }


def compare(mine, theirs):
    worst, failures = 0.0, []
    for group, values in mine.items():
        for name, value in values.items():
            other = theirs[group][name]
            if isinstance(value, list):
                if value != other:
                    failures.append(f"{group}.{name}")
            elif isinstance(value, int) or value is None or other is None:
                if not (isinstance(value, float) and math.isnan(value) and other is None) and value != other:
                    failures.append(f"{group}.{name}: {value} != {other}")
            else:
                error = abs(value - other) / max(abs(value), abs(other), 1e-300)
                worst = max(worst, error)
                if error > 1e-9:
                    failures.append(f"{group}.{name}: {value} != {other}")
    return worst, failures


if __name__ == "__main__":
    city = json.load(open(sys.argv[1]))
    result = metrics(city)
    if len(sys.argv) > 2:
        worst, failures = compare(result, json.load(open(sys.argv[2])))
        print(json.dumps({"largest_relative_difference": worst, "failures": failures}))
        sys.exit(1 if failures else 0)
    print(json.dumps(result, indent=1))
