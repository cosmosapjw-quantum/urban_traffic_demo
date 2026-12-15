"""Markdown tables of the qim-mm-v3 reruns (lane x) from x_compare.json and the run reports."""
import json

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
c = json.load(open(f"{R}/x_compare.json"))
pct = lambda x: f"{x*100:.1f} %"
fmt = lambda x: "" if x is None or x == 0 else f"{x:,.0f}"


def row(lab, name):
    n, v = c[lab]["v3"], c[lab]["v2"] or {}
    return (f"| {name} | {pct(n['supported_share'])} | {pct(n['completed_share'])} ({pct(v.get('completed_share', 0))}) | "
            f"{n['transit_completed']:,} / {n['transit_requested']:,} | {n['stranded']:,} | {fmt(n['wait_mean'])} | "
            f"{fmt(n['wait_incl_unfinished_mean'])} | {fmt(n['d2d_mean'])} | {n['denied']:,} | {n['car_out_mean']:,.1f} |")


hdr = ("| Run | Supported | Completed (v2) | Transit completed / requested | Stranded after the last run | Transit wait mean s, completed | "
       "Transit wait mean s, incl. unfinished | Transit door to door mean s | Persons denied | Car outward mean s |\n"
       "|---|---|---|---|---|---|---|---|---|---|")
groups = [("Valley", [("mm_none", "walk + bike, no lines"), ("mm_original24", "original24"), ("mm_k12paired48", "k12paired48"),
                      ("mm_arterial-base", "arterial-base"), ("mm_targeted1", "targeted (chain 1)"), ("mm_arterial-high", "arterial-high"),
                      ("mm_arterial-base_bridge", "arterial-base, bridge sidewalks"), ("mm_arterial-high_bridge", "arterial-high, bridge sidewalks"),
                      ("B_mm", "bottleneck, fixed (arterial-high)"), ("C_mm", "bottleneck, dynamic"), ("D2_mm", "bottleneck + second crossing, dynamic"),
                      ("CLfix_mm", "closure, fixed"), ("CLdyn_mm", "closure, dynamic"), ("epoch1_mm_arterial-high", "epoch 1 (v3 growth step), arterial-high")]),
          ("River and Coastal", [("river_mm_none", "River walk + bike"), ("river_mm_original24", "River original24"), ("river_mm_arterial-base", "River arterial-base"),
                                 ("river_mm_targeted2", "River targeted (chain 2)"), ("river_mm_arterial-high", "River arterial-high"),
                                 ("coastal_mm_none", "Coastal walk + bike"), ("coastal_mm_original24", "Coastal original24"),
                                 ("coastal_mm_arterial-base", "Coastal arterial-base"), ("coastal_mm_targeted5", "Coastal targeted (chain 5)"),
                                 ("coastal_mm_arterial-high", "Coastal arterial-high")])]
for g, rows in groups:
    print(f"\n{g}:\n\n{hdr}")
    for lab, name in rows:
        if lab in c:
            print(row(lab, name))
print("\nUnmet transit causes (v3):\n\n| Run | no stop within 900 s walk | no line connection | no run after the release | stranded after the last run (no itinerary left) | returns of unreachable outward legs |\n|---|---|---|---|---|---|")
for lab in ["mm_original24", "mm_k12paired48", "mm_arterial-base", "mm_targeted1", "mm_arterial-high", "river_mm_arterial-base", "river_mm_arterial-high",
            "coastal_mm_arterial-base", "coastal_mm_targeted5", "coastal_mm_arterial-high"]:
    if lab not in c:
        continue
    t = json.load(open(f"{R}/x/{lab}.json"))["multimodal"]["by_mode"]["transit"]
    rs = t["unreachable_reasons"]
    print(f"| {lab} | {rs.get('no_stop_within_access', 0):,} | {rs.get('no_line_connection', 0):,} | {rs.get('no_service_after_release', 0):,} | "
          f"{t['stranded']:,} | {t['returns_of_unreachable_outward']:,} |")
lim = sum((c[k]["v3"]["stranded_by_reason"] or {}).get("replan_limit", 0) for k in c if isinstance(c[k], dict) and "v3" in c[k])
r8 = sum(c[k]["v3"]["replans_ge_8"] for k in c if isinstance(c[k], dict) and "v3" in c[k])
print(f"\nreplan_limit total {lim}; persons with >= 8 replans {r8}")
for k in ["RS_base", "RS_base_lowcap", "RS_closure", "A_ref_equals_v1"]:
    print(k, c.get(k))
