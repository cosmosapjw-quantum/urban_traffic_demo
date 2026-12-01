#!/usr/bin/env python3
"""Exploratory statistics of the frozen source cities (read-only; not a runtime component)."""
import json, lzma, collections, sys, math
ROOT = "/home/cosmosapjw/metroflow_qim_multimodal_20261202"
def load(idx):
    a = json.load(open(f"{ROOT}/artifacts/v1_portal_resolution_20261027/{idx:02d}.audit.json"))
    p = json.loads(lzma.open(f"{ROOT}/artifacts/v1_portal_resolution_20261027/{a['patch']}").read())
    src = p["base_source"].split("/")[-1]
    c = json.loads(lzma.open(f"{ROOT}/artifacts/v1/map_audit/{src}").read())
    c["portals"] = p["portals"]
    return a, c
for idx in [12, 4, 11]:
    a, c = load(idx)
    rm = c["roadmap"]
    secs = rm["sections"]
    nodes = {n["id"]: n for n in rm["nodes"]}
    print("==", idx, a["case"], "nodes", len(nodes), "sections", len(secs), "blocks", len(c["blocks"]), "portals", len(c["portals"]))
    cnt = collections.Counter((s["facility"], s["hierarchy"]) for s in secs)
    for k, v in sorted(cnt.items()):
        L = sum(s["length_m"] for s in secs if (s["facility"], s["hierarchy"]) == k)
        g = max(s["max_grade"] for s in secs if (s["facility"], s["hierarchy"]) == k)
        oneway = sum(1 for s in secs if (s["facility"], s["hierarchy"]) == k and s["backward_lanes"] == 0)
        print("  ", k, v, "len_km %.1f" % (L / 1000), "maxgrade %.3f" % g, "oneway", oneway)
    xs = [n["xyz"][0] for n in nodes.values()]; ys = [n["xyz"][1] for n in nodes.values()]
    print("  extent x %.0f..%.0f y %.0f..%.0f" % (min(xs), max(xs), min(ys), max(ys)))
    print("  layers", collections.Counter(n["layer"] for n in nodes.values()))
    pb = collections.Counter(p["block_id"] for p in c["portals"])
    print("  blocks with portals", len(pb), "multi", sum(1 for v in pb.values() if v > 1),
          "residents", sum(b["residents"] for b in c["blocks"]), "jobs", sum(b["jobs"] for b in c["blocks"]))
    print("  section keys", list(secs[0].keys()))
