"""Lane v5 (binary m4): state digests equal lanes v1/v2 (m2); realized accessibility, conditional and
unconditional, resident-weighted means."""
import json

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
pairs = {"mm_none": "v1/mm_none", "mm_original24": "v1/mm_original24", "mm_k12paired48": "v1/mm_k12paired48",
         "mm_arterial-base": "v1/mm_arterial-base", "mm_arterial-high": "v1/mm_arterial-high",
         "mm_arterial-base_bridge": "v1/mm_arterial-base_bridge", "mm_arterial-high_bridge": "v1/mm_arterial-high_bridge",
         "B_mm": "v2/B_mm", "C_mm": "v2/C_mm", "D2_mm": "v2/D2_mm", "CLfix_mm": "v2/CLfix_mm", "CLdyn_mm": "v2/CLdyn_mm"}
out = {}
for lab, old in pairs.items():
    a = json.load(open(f"{R}/v5/{lab}.json"))
    try:
        b = json.load(open(f"{R}/{old}.json"))
        eq = {x["time_s"]: x["sha256"] for x in a["state_digests"]} == {x["time_s"]: x["sha256"] for x in b["state_digests"]}
    except FileNotFoundError:
        eq = None
    acc = json.load(open(f"{R}/v5/{lab}.access.json"))
    rb = acc["realized"]["blocks"]
    res = sum(x["residents"] for x in rb)
    cond = [sum(x["residents"] * x["realized"][i] for x in rb) / res for i in range(3)]
    unc = [sum(x["residents"] * x["realized_unconditional"][i] for x in rb) / res for i in range(2)]
    cov = sum(x["residents"] * x["observed_opportunity_share"] for x in rb) / res
    out[lab] = {"digests_equal_earlier_lane": eq, "wall_s": a["wall_s"], "rss_gib": a["peak_rss_bytes"] / 2**30,
                "realized_conditional_cum30_cum45_exp": cond, "realized_unconditional_cum30_cum45": unc, "coverage": cov}
    print(f"{lab:<26} eq {eq} wall {a['wall_s']:5.1f} | realized cond {cond[0]/1e3:5.1f}/{cond[1]/1e3:5.1f}/{cond[2]/1e3:5.1f} k"
          f" cov {cov:.2f} | unconditional {unc[0]/1e3:5.1f}/{unc[1]/1e3:5.1f} k")
json.dump(out, open(f"{R}/v5_summary.json", "w"), indent=1)
