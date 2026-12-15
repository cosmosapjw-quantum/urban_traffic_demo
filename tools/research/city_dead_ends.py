"""Clearance of the dead-end tips of a native city: for every node of degree one, the planar
distance to the nearest section it does not belong to. Prints one JSON line.
Usage: city_dead_ends.py CITY.json [LABEL]"""
import json, math, sys
from collections import defaultdict

city = json.load(open(sys.argv[1]))
label = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]
xy = {n["id"]: n["xyz"][:2] for n in city["roadmap"]["nodes"]}
sections = city["roadmap"]["sections"]
degree = defaultdict(int)
for s in sections:
    degree[s["start"]] += 1
    degree[s["end"]] += 1


def seg_dist(p, a, b):
    ax, ay = a; bx, by = b; px, py = p
    dx, dy = bx - ax, by - ay
    L = dx * dx + dy * dy
    t = 0.0 if L == 0 else max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / L))
    return math.hypot(px - ax - t * dx, py - ay - t * dy)


# grid of section pieces (polyline segments) for the near search
cell = 50.0
grid = defaultdict(list)
for k, s in enumerate(sections):
    pts = [p[:2] for p in s["points"]]
    for a, b in zip(pts, pts[1:]):
        x0, x1 = sorted((a[0], b[0])); y0, y1 = sorted((a[1], b[1]))
        for i in range(int(x0 // cell) - 1, int(x1 // cell) + 2):
            for j in range(int(y0 // cell) - 1, int(y1 // cell) + 2):
                grid[(i, j)].append((k, a, b))
tips = [n for n, d in degree.items() if d == 1]
worst = []
hier = {}
for s in sections:
    for e in (s["start"], s["end"]):
        if degree[e] == 1:
            hier[e] = (s["hierarchy"], round(s["length_m"], 1), s["id"])
for t in tips:
    p = xy[t]
    best = (math.inf, None)
    seen = set()
    for k, a, b in grid[(int(p[0] // cell), int(p[1] // cell))]:
        s = sections[k]
        if t in (s["start"], s["end"]):
            continue
        d = seg_dist(p, a, b)
        if d < best[0]:
            best = (d, s["id"])
    worst.append((best[0], t, best[1]))
worst.sort()
shortest = min(s["length_m"] for s in sections)
out = {"city": label, "identity": city["identity"][:16], "tips": len(tips), "min_tip_clearance_m": round(worst[0][0], 2) if worst else None,
       "tips_under_9_m": sum(1 for w in worst if w[0] < 9.0), "tips_under_12_5_m": sum(1 for w in worst if w[0] < 12.5),
       "worst": [{"tip": t, "m": round(d, 2), "near": s, "tip_section": hier.get(t)} for d, t, s in worst[:4]], "shortest_section_m": round(shortest, 3)}
print(json.dumps(out))
