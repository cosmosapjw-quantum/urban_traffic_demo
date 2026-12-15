"""qim-mm-v3 reruns: realized accessibility (conditional, unconditional) and expected composite at
08:00, resident-weighted, Valley runs of lane y; LUTI step summary."""
import json
import os

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
out = {}
for lab in ["mm_none", "mm_original24", "mm_k12paired48", "mm_arterial-base", "mm_targeted1", "mm_arterial-high", "mm_arterial-base_bridge",
            "mm_arterial-high_bridge", "B_mm", "C_mm", "D2_mm", "CLfix_mm", "CLdyn_mm", "epoch1_mm_arterial-high"]:
    f = f"{R}/y/{lab}.access.json"
    if not os.path.exists(f):
        continue
    a = json.load(open(f))
    rb = a["realized"]["blocks"]
    res = sum(x["residents"] for x in rb)
    cond = [sum(x["residents"] * x["realized"][i] for x in rb) / res for i in range(3)]
    unc = [sum(x["residents"] * x["realized_unconditional"][i] for x in rb) / res for i in range(2)]
    cov = sum(x["residents"] * x["observed_opportunity_share"] for x in rb) / res
    s = {x["t"]: x["resident_weighted_mean"] for x in a["snapshots"]}
    comp = s[28800.0]["composite"]
    out[lab] = {"unconditional": unc, "conditional": cond, "coverage": cov, "expected_composite_0800": comp, "transit_0800": s[28800.0]["transit"]}
    print(f"{lab:<26} unc {unc[0]:8.0f} {unc[1]:8.0f} | cond {cond[0]:8.0f} {cond[1]:8.0f} cov {cov:.2f} | exp comp {comp[0]:8.0f} {comp[1]:8.0f} {comp[2]:8.0f}")
lu = f"{R}/luti_y_valley_high/summary.json"
if os.path.exists(lu):
    s = json.load(open(lu))
    old = json.load(open(f"{R}/luti_w_valley_high/summary.json"))
    out["luti"] = {k: s[k] for k in ("next_city_identity", "built_sites", "placed", "status", "observations", "eligible_blocks")}
    out["luti"]["changed_blocks"] = [(b["block"], b["residents_before"], b["residents_after"], round(b["realized_cost_s"], 1), b["priority"]) for b in s["changed_blocks"]]
    out["luti"]["same_blocks_as_v2"] = sorted(b["block"] for b in s["changed_blocks"]) == sorted(b["block"] for b in old["changed_blocks"])
    out["luti"]["same_next_city_as_v2"] = s["next_city_identity"] == old["next_city_identity"]
    print("LUTI", out["luti"])
json.dump(out, open(f"{R}/y_access.json", "w"), indent=1)
