#!/usr/bin/env python3
"""Daily vehicle entries per directed link of one QIM day, with link end coordinates.
usage: qim_link_volumes.py CITY_JSON MANIFEST RECEIPT OUT_CSV
Needs a receipt written with METROFLOW_QIM_CELL_FLAGS (cell_entered_end, one entry per link cell)."""
import csv, json, sys

city_path, man_path, rec_path, out = sys.argv[1:5]
city = json.load(open(city_path))
static = json.load(open(man_path))["static"]
rec = json.load(open(rec_path))
xy = {n["id"]: n["xyz"][:2] for n in city["roadmap"]["nodes"]}
hier = {}
for s in city["roadmap"]["sections"]:
    hier[(s["start"], s["end"])] = hier[(s["end"], s["start"])] = (s.get("hierarchy", "local"), s.get("facility", "surface"), s["id"])
links, arcs = static["link_ids"], static["route_arcs"]
entered = rec["cell_entered_end"]
if len(entered) != len(links):
    raise SystemExit(f"{len(entered)} cells against {len(links)} links: no one-to-one map")
with open(out, "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["link", "section", "hierarchy", "facility", "x0", "y0", "x1", "y1", "entered_per_day"])
    for k, (link, arc) in enumerate(zip(links, arcs)):
        if arc[0] != link:
            raise SystemExit("route_arcs and link_ids disagree")
        tail, head = arc[-2], arc[-1]
        h, fac, sec = hier.get((tail, head), ("?", "?", "?"))
        (x0, y0), (x1, y1) = xy[tail], xy[head]
        w.writerow([link, sec, h, fac, round(x0, 1), round(y0, 1), round(x1, 1), round(y1, 1), entered[k]])
print(json.dumps({"links": len(links), "total_entries": sum(entered), "max": max(entered)}))
