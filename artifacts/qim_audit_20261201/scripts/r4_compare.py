"""Step-size refinement of the original law: R4 (step 5 s) against R2 (step 10 s), intervals off, Valley.
Compares total road mass at common tick ends every 50 s from 25,300 s to the last common time.
Usage: python3 -I r4_compare.py OUT_JSON
"""
import json
import os
import sys

RAW = os.path.dirname(os.path.abspath(__file__))


def ticks(name):
    res = {}
    for line in open(os.path.join(RAW, name), errors="replace"):
        if line.startswith("QIM_TICK "):
            x = json.loads(line[9:])
            res[float(x["end"])] = x
    return res


r2, r4 = ticks("r2_noint.stderr"), ticks("r4_dt5.stderr")
common = sorted(t for t in r2 if t in r4 and t >= 25300 and t % 50 == 0)
rows = [{"t": t, "r2_dt10": r2[t]["road_mass"], "r4_dt5": r4[t]["road_mass"],
         "rel": (r4[t]["road_mass"] - r2[t]["road_mass"]) / r2[t]["road_mass"],
         "parts_dt10": r2[t]["cell_parts"], "parts_dt5": r4[t]["cell_parts"]} for t in common if r2[t]["road_mass"] > 0]
exit_code = open(os.path.join(RAW, "r4_dt5.exit")).read().strip() if os.path.exists(os.path.join(RAW, "r4_dt5.exit")) else "running"
errors = [l.strip() for l in open(os.path.join(RAW, "r4_dt5.stderr"), errors="replace") if l.startswith("Error")]
out = {"last_r4_end": max(r4) if r4 else None, "exit": exit_code, "errors": errors, "rows": rows,
       "mean_rel": sum(r["rel"] for r in rows) / len(rows) if rows else None}
json.dump(out, open(sys.argv[1], "w"), indent=1)
print("last", out["last_r4_end"], "exit", exit_code, errors[:1])
for r in rows[::4]:
    print(r["t"], round(r["r2_dt10"], 1), round(r["r4_dt5"], 1), round(r["rel"], 4), r["parts_dt10"], r["parts_dt5"])
print("mean rel", out["mean_rel"])
