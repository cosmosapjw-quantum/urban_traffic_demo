"""Node-first source admission: source queue delay (first-cell entry minus atom birth) against the
road delay after entry, by vehicle mode, river bank of the origin and hour. Usage:
source_wait.py MM_INPUT MANIFEST DIR LABEL..."""
import csv
import json
import statistics as st
import sys
from collections import defaultdict

inp = json.load(open(sys.argv[1]))
man = json.load(open(sys.argv[2]))
d = sys.argv[3]
nodes = inp["nodes"]
ix = {n: i for i, n in enumerate(nodes)}
# river banks = connected components of the legal walking graph
par = list(range(len(nodes)))


def find(a):
    while par[a] != a:
        par[a] = par[par[a]]
        a = par[a]
    return a


for a, b, _, _ in inp["walk"]:
    par[find(a)] = find(b)
size = defaultdict(int)
for i in range(len(nodes)):
    size[find(i)] += 1
big = sorted(size, key=lambda r: -size[r])[:2]
bank = {r: k for k, r in enumerate(big)}
links = man["static"]["link_ids"]
tail = {a[0]: a[1] for a in man["static"]["route_arcs"]}
cell_bank = []
for l in links:
    t = tail.get(l)
    cell_bank.append(bank.get(find(ix[t]), -1) if t in ix else -1)


def q(xs, p):
    xs = sorted(xs)
    return xs[int(p * (len(xs) - 1))] if xs else float("nan")


res = {}
for lab in sys.argv[4:]:
    rows = list(csv.DictReader(open(f"{d}/{lab}.trips.csv")))
    out = {}
    for mode, name in [("0", "car"), ("1", "freight"), ("2", "bus_leg")]:
        sel = [r for r in rows if r["mode"] == mode and r.get("entered") not in (None, "", "NaN", "nan")]
        if not sel:
            continue
        # queue wait at the source = first-cell entry minus the offer time (end of the access walk);
        # a car's atom carries the person release as birth, so it may enter from the step start,
        # up to one step before its offer time (early entry, reported separately)
        dif = [float(r["entered"]) - float(r["offered"]) for r in sel]
        sw = [max(0., x) for x in dif]
        early = [max(0., -x) for x in dif]
        done = [r for r in sel if r["exit"] not in ("NaN", "nan", "inf")]
        rd = [float(r["exit"]) - float(r["entered"]) - float(r["final_free_s"]) for r in done]
        o = {"n": len(sel), "source_wait_mean_s": st.mean(sw), "source_wait_p90_s": q(sw, 0.9), "source_wait_p99_s": q(sw, 0.99),
             "source_wait_max_s": max(sw), "early_entry_mean_s": st.mean(early), "early_entry_max_s": max(early),
             "road_delay_after_entry_mean_s": st.mean(rd) if rd else None,
             "share_of_delay_at_source": sum(sw) / (sum(sw) + sum(rd)) if rd and (sum(sw) + sum(rd)) > 0 else None}
        if name == "car":
            by = defaultdict(list)
            for r, w in zip(sel, sw):
                b = cell_bank[int(r["first_cell"])]
                h = int(float(r["offered"]) // 3600)
                by[f"bank{b}"].append(w)
                by[f"h{h:02d}"].append(w)
            o["by"] = {k: {"n": len(v), "mean": st.mean(v), "max": max(v)} for k, v in sorted(by.items()) if len(v) >= 50}
        out[name] = o
    res[lab] = out
    print("==", lab)
    for name, o in out.items():
        print(f"   {name:<8} n {o['n']:>6} src mean {o['source_wait_mean_s']:8.1f} p90 {o['source_wait_p90_s']:8.1f} p99 {o['source_wait_p99_s']:8.1f} max {o['source_wait_max_s']:8.1f}"
              f" | early mean {o['early_entry_mean_s']:4.2f} max {o['early_entry_max_s']:4.2f}"
              f" | road delay after entry mean {o['road_delay_after_entry_mean_s'] or 0:8.1f} | share at source {o['share_of_delay_at_source'] or 0:.2f}")
        if "by" in o:
            print("      ", {k: (v["n"], round(v["mean"], 1), round(v["max"], 1)) for k, v in o["by"].items() if k.startswith("bank") or v["mean"] > 30})
json.dump(res, open(f"{d}/source_wait_summary.json", "w"), indent=1)
