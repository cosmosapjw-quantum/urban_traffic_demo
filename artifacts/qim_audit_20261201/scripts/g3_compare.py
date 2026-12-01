"""G3: compare Valley network vehicle counts of QIM receipts with fluid runs of the original road law.

Fluid references: (a) committed receipts of research identities that keep the original bulk road law in fluid
form (born - sink from road_totals), (b) the trace runs R1/R2/R3 of the original engine (road_mass per tick).
QIM: atoms on road + pending from series_per_minute.
Usage: python3 -I g3_compare.py WORKTREE OUT_JSON label=receipt.json [label=receipt.json ...]
"""
import json
import os
import sys

WT, OUT = sys.argv[1], sys.argv[2]
RAW = os.path.dirname(os.path.abspath(__file__))
REC = [
    ("artifacts/v03_entry_quotient_20261127/S03_original_lean25750.json", "exact lane"),
    ("artifacts/v03_entry_quotient_20261127/S09_entry29400.json", "entry quotient"),
    ("artifacts/v03_entry_quotient_20261127/S09_entry29580.json", "entry quotient"),
    ("artifacts/v03_entry_quotient_20261127/S09_entry29940.json", "entry quotient"),
    ("artifacts/v03_delay_state_20261127/S09_delay30000.json", "delay state"),
    ("artifacts/v03_delay_state_20261127/S09_delay30180.json", "delay state"),
    ("artifacts/v03_delay_state_20261127/S09_delay30540.json", "delay state"),
    ("artifacts/v03_adaptive_rank_20261128/S07_adaptive32040.json", "adaptive rank"),
    ("artifacts/v03_adaptive_rank_20261128/S07_adaptive32220.json", "adaptive rank"),
    ("artifacts/v03_adaptive_rank_20261128/S07_adaptive32820.json", "adaptive rank"),
]
fluid = []
for p, kind in REC:
    d = json.load(open(os.path.join(WT, p)))
    rt = d["road_totals"]
    fluid.append({"t": d["time_s"], "fluid": rt[0] - rt[1], "source": p, "kind": kind})


def ticks(path):
    res = {}
    if not os.path.exists(path):
        return res
    for line in open(path, errors="replace"):
        if line.startswith("QIM_TICK "):
            x = json.loads(line[9:])
            res[x["end"]] = x["road_mass"]
    return res


trace = {k: ticks(os.path.join(RAW, f)) for k, f in (("R1", "r1_exact.stderr"), ("R2", "r2_noint.stderr"), ("R3", "r3_diag.stderr"))}
qims = {}
for arg in sys.argv[3:]:
    label, path = arg.split("=", 1)
    d = json.load(open(path))
    qims[label] = {row[0]: row[1] + row[2] for row in d["series_per_minute"]}
out = {"fluid_receipts": fluid, "qim": {}, "trace_times": {}}
for label, s in qims.items():
    rows = []
    for f in fluid:
        q = s.get(f["t"])
        rows.append({"t": f["t"], "fluid": f["fluid"], "qim": q, "rel": (q - f["fluid"]) / f["fluid"]})
    rels = [abs(r["rel"]) for r in rows]
    tr = []
    for t in range(25500, 36001, 300):
        ref = trace["R3"].get(t) or trace["R2"].get(t)
        if ref and s.get(float(t)) is not None and ref > 50:
            tr.append({"t": t, "fluid_trace": ref, "qim": s[float(t)], "rel": (s[float(t)] - ref) / ref})
    out["qim"][label] = {
        "vs_receipts": rows,
        "vs_receipts_mean_abs_rel": sum(rels) / len(rels),
        "vs_receipts_max_abs_rel": max(rels),
        "vs_trace": tr,
        "vs_trace_mean_abs_rel": (sum(abs(r["rel"]) for r in tr) / len(tr)) if tr else None,
        "vs_trace_max_abs_rel": max((abs(r["rel"]) for r in tr), default=None),
    }
json.dump(out, open(OUT, "w"), indent=1)
print("fluid", [(f["t"], round(f["fluid"], 1)) for f in fluid])
for label, v in out["qim"].items():
    print(label, "receipts mean/max", round(v["vs_receipts_mean_abs_rel"], 4), round(v["vs_receipts_max_abs_rel"], 4),
          "trace mean/max", v["vs_trace_mean_abs_rel"] and round(v["vs_trace_mean_abs_rel"], 4),
          v["vs_trace_max_abs_rel"] and round(v["vs_trace_max_abs_rel"], 4), "n_trace", len(v["vs_trace"]))
    print("   ", [(r["t"], r["qim"], round(r["rel"], 3)) for r in v["vs_receipts"]])
