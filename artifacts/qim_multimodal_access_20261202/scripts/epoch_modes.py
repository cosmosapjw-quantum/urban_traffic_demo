"""Outward multimodal person legs by mode, grown blocks vs the rest, epoch 0 vs epoch 1."""
import csv
import json
from collections import Counter

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
grown = {b["block"] for b in json.load(open(f"{R}/luti_valley_high/summary.json"))["changed_blocks"]}
for lab, inp, trips in [("epoch0", "inputs_exp/base.arterial-high.mm.json", "v5/mm_arterial-high.mmtrips.csv"),
                        ("epoch1", "inputs_exp/epoch1.arterial-high.mm.json", "v6/epoch1_mm_arterial-high.mmtrips.csv")]:
    doors = [d[0] for d in json.load(open(f"{R}/{inp}"))["doors"]]
    c = Counter()
    for r in csv.DictReader(open(f"{R}/{trips}")):
        if r["parent"] != "-1":
            continue
        g = "grown" if r["origin"] in grown else "other"  # origin column = block id
        c[(g, r["mode"])] += 1
    print(lab, dict(sorted(c.items())))
