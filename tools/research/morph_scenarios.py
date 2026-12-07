#!/usr/bin/env python3
"""Derived manifests for scenario runs on a generated city. Only `static.signals` or
`static.windows` and `static.identity` change (the identity rule is the one used by the
routing round: sha256(old identity + ':<field>+' + JSON of the addition)).

usage:
  morph_scenarios.py signals CITY_JSON MANIFEST OUT [CYCLE_S GREEN_S]
      Fixed-time two-phase signals at every junction where main streets (arterial or
      collector) meet with at least three main approaches. Incoming links whose bearing is
      within 45 degrees (modulo 180) of the highest-class approach are phase A, the others
      phase B, half a cycle later; the junction offset is a hash of the node id on the
      2.5 s grid. Default cycle 60 s, green 27.5 s (2.5 s all-red per phase change).
      An engineering prior: not calibrated to any observed junction.
  morph_scenarios.py closure CITY_JSON MANIFEST OUT START_S END_S FACTOR BRIDGE_RANK...
      Capacity window on both directions of the bridges with the given ranks (0 = nearest
      to the centroid of the developed blocks, 1 = next, ...). FACTOR 0 is a closure.
"""
import hashlib
import json
import math
import sys


def load(city_path, manifest_path):
    city = json.load(open(city_path))
    raw = open(manifest_path, "rb").read()
    return city, json.loads(raw), hashlib.sha256(raw).hexdigest()


def seal(manifest, field, addition, out, source_sha, note):
    static = manifest["static"]
    old = static["identity"]
    static["identity"] = hashlib.sha256((old + f":{field}+" + json.dumps(addition)).encode()).hexdigest()
    data = json.dumps(manifest, separators=(",", ":")).encode()
    open(out, "wb").write(data)
    print(json.dumps({"field": field, "source_sha256": source_sha, "old_identity": old, "new_identity": static["identity"],
                      "output_sha256": hashlib.sha256(data).hexdigest(), **note}))


def signals(city, manifest, cycle, green):
    xy = {n["id"]: n["xyz"][:2] for n in city["roadmap"]["nodes"]}
    rank = {"local": 0, "collector": 1, "arterial": 2, "expressway": 3}
    hierarchy = {s["id"]: rank[s["hierarchy"]] for s in city["roadmap"]["sections"]}
    main = {}
    for s in city["roadmap"]["sections"]:
        if hierarchy[s["id"]] >= 1:
            for n in (s["start"], s["end"]):
                main[n] = main.get(n, 0) + 1
    static = manifest["static"]
    incoming = {}
    for k, (link, arc) in enumerate(zip(static["link_ids"], static["route_arcs"])):
        tail, head = arc[-2], arc[-1]  # rows are (link id, tail node, head node)
        if arc[0] != link:
            raise SystemExit("route_arcs and link_ids disagree")
        incoming.setdefault(head, []).append((k, link, tail))
    plan = [None] * len(static["link_ids"])
    junctions = 0
    for node in sorted(n for n, c in main.items() if c >= 3):
        links = incoming.get(node, [])
        if len(links) < 3:
            continue
        junctions += 1

        def bearing(tail):
            return math.degrees(math.atan2(xy[node][1] - xy[tail][1], xy[node][0] - xy[tail][0]))

        lead = max(links, key=lambda x: (hierarchy[x[1].rsplit("|", 1)[0]], x[1]))
        offset = 2.5 * (hashlib.sha256(node.encode()).digest()[0] % int(cycle / 2.5))
        for k, link, tail in links:
            turn = abs(bearing(tail) - bearing(lead[2])) % 180.0
            phase_a = min(turn, 180.0 - turn) <= 45.0
            plan[k] = [cycle, green, offset if phase_a else (offset + cycle / 2) % cycle]
    return plan, junctions


def main_cli(argv):
    mode = argv[1]
    city, manifest, sha = load(argv[2], argv[3])
    out = argv[4]
    if mode == "signals":
        cycle, green = (float(argv[5]), float(argv[6])) if len(argv) > 6 else (60.0, 27.5)
        if any((x / 2.5) % 1 for x in (cycle, green, cycle / 2)) or green >= cycle / 2 + 1e-9:
            raise SystemExit("cycle, green and the half cycle must lie on the 2.5 s grid; green at most half a cycle")
        if any(s is not None for s in manifest["static"]["signals"]):
            raise SystemExit("manifest already has signals")
        plan, junctions = signals(city, manifest, cycle, green)
        manifest["static"]["signals"] = plan
        seal(manifest, "signals", {"rule": "two-phase fixed-time at main junctions", "cycle_s": cycle, "green_s": green}, out, sha,
             {"signalised_junctions": junctions, "signalised_links": sum(p is not None for p in plan)})
    elif mode == "closure":
        start, end, factor = float(argv[5]), float(argv[6]), float(argv[7])
        blocks = [b for b in city["blocks"] if b["housing_capacity"] + b["job_capacity"] > 0]
        cx = sum(b["xy"][0] * b["area_m2"] for b in blocks) / sum(b["area_m2"] for b in blocks)
        cy = sum(b["xy"][1] * b["area_m2"] for b in blocks) / sum(b["area_m2"] for b in blocks)
        xy = {n["id"]: n["xyz"][:2] for n in city["roadmap"]["nodes"]}
        bridges = sorted((s for s in city["roadmap"]["sections"] if s["facility"] == "bridge"),
                         key=lambda s: math.hypot((xy[s["start"]][0] + xy[s["end"]][0]) / 2 - cx, (xy[s["start"]][1] + xy[s["end"]][1]) / 2 - cy))
        chosen = [bridges[int(r)]["id"] for r in argv[8:]]
        index = {link: k for k, link in enumerate(manifest["static"]["link_ids"])}
        add = [[index[f"{b}|{d}"], start, end, factor] for b in chosen for d in (0, 1)]
        manifest["static"]["windows"] = manifest["static"]["windows"] + add
        seal(manifest, "windows", add, out, sha, {"bridges": chosen, "all_bridges_by_distance": [b["id"] for b in bridges]})
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main_cli(sys.argv)
