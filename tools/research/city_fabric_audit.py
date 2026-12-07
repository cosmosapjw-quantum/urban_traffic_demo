#!/usr/bin/env python3
"""Geometry audit of a generated metroflow_city_v1 snapshot: the four open issues of the grown
generator (docs/research/CITY_MORPHOLOGY_20261207.md, section 9.1).

usage: city_fabric_audit.py CITY_JSON [LABEL]

  corners      smallest angle between two streets at a junction (first 15 m of each street);
               counts under 30 and 20 degrees (30 degrees is the subdivision engine's ANGLE)
  small_faces  blocks under 520 m2 (the engine's smallest face)
  open_spurs   dead-end sections inside the ring of an open-space block
  corridor     longest junction-free run of surface sections along the ground (frozen: 800 m)
Prints one JSON line.
"""
import json
import math
import sys
from collections import defaultdict


def direction(points, reach=15.0):
    x0, y0 = points[0][0], points[0][1]
    run = 0.0
    for p, q in zip(points, points[1:]):
        run += math.hypot(q[0] - p[0], q[1] - p[1])
        if run >= reach:
            return math.atan2(q[1] - y0, q[0] - x0)
    q = points[-1]
    return math.atan2(q[1] - y0, q[0] - x0)


def main(path, label=None):
    c = json.load(open(path))
    r = c["roadmap"]
    arms = defaultdict(list)
    degree = defaultdict(int)
    for s in r["sections"]:
        pts = s["points"]
        arms[s["start"]].append(direction(pts))
        arms[s["end"]].append(direction(pts[::-1]))
        degree[s["start"]] += 1
        degree[s["end"]] += 1
    smallest, under30, under20, worst = 180.0, 0, 0, None
    for n, a in arms.items():
        if len(a) < 2:
            continue
        b = sorted(math.degrees(x) % 360.0 for x in a)
        gaps = [b[i + 1] - b[i] for i in range(len(b) - 1)] + [b[0] + 360.0 - b[-1]]
        g = min(gaps)
        under30 += sum(x < 30.0 for x in gaps)
        under20 += sum(x < 20.0 for x in gaps)
        if g < smallest:
            smallest, worst = g, n
    small = [b["area_m2"] for b in c["blocks"] if b["area_m2"] < 520.0]
    tips = {n for n, d in degree.items() if d == 1}
    open_spurs = 0
    for b in c["blocks"]:
        if b["use"] != "open_space":
            continue
        ids = b["boundary"]
        k = len(ids)
        open_spurs += sum(1 for i in range(k) if ids[i] in tips and ids[(i - 1) % k] == ids[(i + 1) % k])
    # junction-free surface runs along the ground
    inc = defaultdict(list)
    for i, s in enumerate(r["sections"]):
        inc[s["start"]].append(i)
        inc[s["end"]].append(i)
    seen = set()
    longest = 0.0
    for n, ks in inc.items():
        if len(ks) == 2:
            continue
        for k in ks:
            if k in seen:
                continue
            seen.add(k)
            s = r["sections"][k]
            if s.get("facility") == "bridge":
                continue
            run, cur, last = s["length_m"], (s["end"] if s["start"] == n else s["start"]), k
            while len(inc[cur]) == 2:
                nxt = inc[cur][0] if inc[cur][1] == last else inc[cur][1]
                if nxt in seen:
                    break
                seen.add(nxt)
                t = r["sections"][nxt]
                if t.get("facility") == "bridge":
                    run = 0.0
                    break
                run += t["length_m"]
                cur = t["end"] if t["start"] == cur else t["start"]
                last = nxt
            longest = max(longest, run)
    print(json.dumps({"label": label or c["identity"][:16], "identity": c["identity"], "style": r.get("style"), "sections": len(r["sections"]), "blocks": len(c["blocks"]),
                      "corner_min_deg": round(smallest, 2), "corners_under_30": under30, "corners_under_20": under20, "worst_node": worst,
                      "small_faces": len(small), "smallest_face_m2": round(min(small), 1) if small else None, "open_spurs": open_spurs,
                      "corridor_ground_m": round(longest, 1)}))


if __name__ == "__main__":
    main(*sys.argv[1:3])
