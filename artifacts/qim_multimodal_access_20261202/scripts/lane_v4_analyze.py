"""Lane v4: movement delays at the bridge head (single FIFO vs turn pocket), car-only, Valley dt 5 s."""
import csv
import json
import statistics as st

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/v4"
RT = "/home/cosmosapjw/metroflow_qim_routing_raw_20261202/exp4"
ref = {"D_fifo_dyn": "D_dt5", "D_fifo_fix": "Dfixed_dt5"}
out = {}
for lab in ["D_fifo_dyn", "D_fifo_fix", "D_pocket_dyn", "D_pocket_fix", "A_pocket_fix", "A_bypass_fix"]:
    try:
        r = json.load(open(f"{R}/{lab}.json"))
    except FileNotFoundError:
        continue
    dg = {str(x["time_s"]): x["sha256"] for x in r["state_digests"]}
    row = {"wall_s": r["wall_s"], "rss_gib": r["peak_rss_bytes"] / 2**30, "digests": dg}
    if lab in ref:
        rr = json.load(open(f"{RT}/{ref[lab]}.json"))
        rd = {str(x["time_s"]): x["sha256"] for x in rr["state_digests"]}
        row["equals_routing_round"] = all(rd.get(k) == v for k, v in dg.items() if k in rd) and any(k in rd for k in dg)
    rc = r.get("route_choice") or {}
    row["movement_delays"] = rc.get("movement_delays")
    # trip table: car outward, through the watched cells (bits: 0:cell0 1:cell44 2:cell1586 3:cell1587 4:cell1588)
    trips = list(csv.DictReader(open(f"{R}/{lab}.trips.csv")))
    cars = [t for t in trips if t["mode"] == "0" and t["complete"] not in ("NaN", "nan", "inf")]
    road = [float(t["exit"]) - float(t["offered"]) for t in cars]
    row["car_trips"] = len(cars)
    row["car_road_mean_s"] = st.mean(road)
    groups = {"via_bridge_to_bypass": lambda m: m & 1 and m & 4, "via_bridge_through_bottleneck": lambda m: m & 1 and m & 2,
              "via_bridge_other": lambda m: m & 1 and not (m & 2) and not (m & 4), "not_via_bridge": lambda m: not (m & 1)}
    g = {}
    for name, f in groups.items():
        sel = [t for t in cars if f(int(t["final_mask"]))]
        if not sel:
            continue
        d = [float(t["exit"]) - float(t["offered"]) - float(t["final_free_s"]) for t in sel]
        # source queue wait: first-cell entry minus the offer time (end of the access walk), >= 0
        # (cars may enter up to one step early, see the routing report M.3)
        sw = [max(0., float(t["entered"]) - float(t["offered"])) for t in sel if t.get("entered") not in (None, "", "NaN", "nan")]
        g[name] = {"n": len(sel), "delay_mean_s": st.mean(d), "delay_p90_s": sorted(d)[int(0.9 * (len(d) - 1))],
                   "source_wait_mean_s": st.mean(sw) if sw else None, "source_wait_max_s": max(sw) if sw else None}
    row["groups"] = g
    out[lab] = row
json.dump(out, open("/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/v4_summary.json", "w"), indent=1)
for k, v in out.items():
    print(k, "wall %.1f rss %.2f" % (v["wall_s"], v["rss_gib"]), "eq_routing", v.get("equals_routing_round"), "car road mean %.1f" % v["car_road_mean_s"])
    for gname, gv in v["groups"].items():
        print("   ", gname, {a: (round(b, 1) if isinstance(b, float) else b) for a, b in gv.items()})
    for m in (v["movement_delays"] or []):
        print("    mov", m)
