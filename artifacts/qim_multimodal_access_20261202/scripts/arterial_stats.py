#!/usr/bin/env python3
"""Exploratory: bridges and arterial orientation of the frozen source cities (read-only)."""
import json, lzma, collections
ROOT = "/home/cosmosapjw/metroflow_qim_multimodal_20261202"
for idx in [12, 4, 11]:
    a = json.load(open(f"{ROOT}/artifacts/v1_portal_resolution_20261027/{idx:02d}.audit.json"))
    p = json.loads(lzma.open(f"{ROOT}/artifacts/v1_portal_resolution_20261027/{a['patch']}").read())
    c = json.loads(lzma.open(f"{ROOT}/artifacts/v1/map_audit/" + p["base_source"]).read())
    S = c["roadmap"]["sections"]
    N = {n["id"]: n["xyz"] for n in c["roadmap"]["nodes"]}
    print("==", idx, [(s["id"], s["hierarchy"], round(s["length_m"])) for s in S if s["facility"] == "bridge"])
    for h in ["arterial", "collector"]:
        art = [s for s in S if s["hierarchy"] == h]
        deg = collections.Counter()
        for s in art:
            deg[s["start"]] += 1
            deg[s["end"]] += 1
        ori = collections.Counter("EW" if abs(N[s["end"]][0] - N[s["start"]][0]) > abs(N[s["end"]][1] - N[s["start"]][1]) else "NS" for s in art)
        print(" ", h, "nodes", len(deg), "deg", dict(collections.Counter(deg.values())), "orientation", dict(ori))
