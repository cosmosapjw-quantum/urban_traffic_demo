"""Summarize the QIM C2 benchmark directory into one JSON (stdlib only).

Usage: python3 -I bench_summary.py BENCH_DIR OUT_JSON
"""
import json
import os
import statistics
import sys

B, OUT = sys.argv[1], sys.argv[2]
CITIES = ["valley_weekday_s7", "river_weekday_s17", "coastal_weekend_s41"]


def gnu_time(name):
    res = {}
    p = os.path.join(B, name + ".time")
    if not os.path.exists(p):
        return None
    for line in open(p):
        line = line.strip()
        if line.startswith("Elapsed (wall clock) time"):
            v = line.split(": ", 1)[1].strip()
            parts = [float(x) for x in v.split(":")]
            sec = 0.0
            for x in parts:
                sec = sec * 60 + x
            res["wall_s"] = sec
        elif line.startswith("Maximum resident set size"):
            res["max_rss_bytes"] = int(line.split(": ", 1)[1]) * 1024
        elif line.startswith("User time"):
            res["user_s"] = float(line.split(": ", 1)[1])
        elif line.startswith("System time"):
            res["sys_s"] = float(line.split(": ", 1)[1])
        elif line.startswith("Exit status"):
            res["exit"] = int(line.split(": ", 1)[1])
    lp = os.path.join(B, name + ".load")
    if os.path.exists(lp):
        res["loadavg_before"] = open(lp).read().split()[:3]
    return res


def receipt(name):
    p = os.path.join(B, name + ".json")
    if not os.path.exists(p):
        return None
    return json.load(open(p))


def digests(r):
    return {str(e["time_s"]): e["sha256"] for e in r.get("state_digests", [])}


def stats(xs):
    xs = [x for x in xs if x is not None]
    if not xs:
        return None
    return {"n": len(xs), "median": statistics.median(xs), "min": min(xs), "max": max(xs)}


def core(r):
    return {
        "model_identity": r.get("model_identity"),
        "vehicles": r.get("vehicles"),
        "persons": r.get("persons"),
        "max_atoms_on_road": r.get("max_atoms_on_road"),
        "max_node_iterations_per_step": r.get("max_node_iterations_per_step"),
        "car_travel_time_s": r.get("car_travel_time_s"),
        "cargo_kg": r.get("cargo_kg"),
        "timing_s": r.get("timing_s"),
        "wall_s_receipt": r.get("wall_s"),
        "peak_rss_bytes_receipt": r.get("peak_rss_bytes"),
        "steps": r.get("steps"),
        "step_s": r.get("step_s"),
        "executable_sha256": r.get("executable_sha256"),
        "manifest_sha256": r.get("manifest_sha256"),
        "digests": digests(r),
    }


out = {"bench_dir": B, "sq": {}, "bulk": {}, "dt5": {}, "restart": {}}
for c in CITIES:
    runs = []
    for rep in (1, 2, 3):
        n = f"sq_{c}_r{rep}"
        t, r = gnu_time(n), receipt(n)
        runs.append({"name": n, "time": t, "receipt": core(r) if r else None})
    ok = [x for x in runs if x["receipt"] and x["time"] and x["time"].get("exit") == 0]
    dg = [x["receipt"]["digests"] for x in ok]
    out["sq"][c] = {
        "runs": runs,
        "end_to_end_wall_s": stats([x["time"]["wall_s"] for x in ok]),
        "max_rss_bytes": stats([x["time"]["max_rss_bytes"] for x in ok]),
        "solver_simulation_s": stats([x["receipt"]["timing_s"]["simulation"] for x in ok]),
        "registry_build_s": stats([x["receipt"]["timing_s"]["original_registry_build"] for x in ok]),
        "integerize_s": stats([x["receipt"]["timing_s"]["qim_integerize"] for x in ok]),
        "digests_identical_across_repeats": len(ok) == 3 and all(d == dg[0] for d in dg),
    }
    for kind, pref in (("bulk", "bulk_"), ("dt5", "sq5_")):
        n = pref + c
        t, r = gnu_time(n), receipt(n)
        entry = {"time": t, "receipt": core(r) if r else None}
        if kind == "bulk" and r:
            entry["cells_at"] = {
                str(e["time_s"]): {"mass_sum": sum(e["cells"]["mass"]), "n": len(e["cells"]["mass"])}
                for e in r.get("state_digests", []) if "cells" in e
            }
        out[kind][c] = entry
    ts, rs = gnu_time("save_" + c), receipt("save_" + c)
    tr, rr = gnu_time("resume_" + c), receipt("resume_" + c)
    cont = runs[0]["receipt"]["digests"] if runs[0]["receipt"] else {}
    res_d = digests(rr) if rr else {}
    out["restart"][c] = {
        "save_time": ts,
        "resume_time": tr,
        "save_receipt_keys": sorted(rs.keys()) if rs else None,
        "save_state_sha256": (rs or {}).get("state_sha256") or (rs or {}).get("sha256"),
        "resumed_state_sha256": (rr or {}).get("resumed_state_sha256"),
        "continuous_digest_43200": cont.get("43200.0"),
        "continuous_digest_86400": cont.get("86400.0"),
        "resumed_digest_86400": res_d.get("86400.0"),
        "resume_equals_continuous_86400": bool(res_d.get("86400.0")) and res_d.get("86400.0") == cont.get("86400.0"),
    }
json.dump(out, open(OUT, "w"), indent=1)
for c in CITIES:
    s = out["sq"][c]
    print(c, "SQ wall", s["end_to_end_wall_s"], "sim", s["solver_simulation_s"], "rss", s["max_rss_bytes"], "det", s["digests_identical_across_repeats"])
    print(c, "restart", out["restart"][c]["resume_equals_continuous_86400"])
