"""Markdown tables of the qim-mm-v2 reruns (lane w) from w_compare.json and the run reports."""
import json

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
c = json.load(open(f"{R}/w_compare.json"))


def row(lab, name):
    n, v = c[lab]["v2"], c[lab]["v1"] or {}
    pct = lambda x: f"{x*100:.1f} %"
    fmt = lambda x: "" if x is None else f"{x:,.0f}"
    return (f"| {name} | {pct(n['supported_share'])} | {pct(n['completed_share'])} ({pct(v.get('completed_share', 0))}) | "
            f"{n['transit_completed']:,} / {n['transit_requested']:,} | {n['transit_stranded']:,} | {fmt(n['wait_mean'])} | "
            f"{fmt(n['wait_incl_unfinished_mean'])} | {fmt(n['d2d_mean'])} | {n['denied']:,} | {n['car_out_mean']:.1f} |")


hdr = ("| Run | Supported | Completed (v1) | Transit completed / requested | Stranded after the last run | Transit wait mean s (completed) | "
       "Transit wait mean s (incl. unfinished) | Transit door to door mean s | Persons denied | Car outward mean s |\n"
       "|---|---|---|---|---|---|---|---|---|---|")
print("### Valley\n" + hdr)
for lab, name in [("mm_none", "walk + bike, no lines"), ("mm_original24", "original24"), ("mm_k12paired48", "k12paired48"),
                  ("mm_arterial-base", "arterial-base"), ("mm_targeted1", "targeted (chain 1)"), ("mm_arterial-high", "arterial-high"),
                  ("mm_arterial-base_bridge", "arterial-base, bridge sidewalks"), ("mm_arterial-high_bridge", "arterial-high, bridge sidewalks"),
                  ("B_mm", "bottleneck, fixed (arterial-high)"), ("C_mm", "bottleneck, dynamic"), ("D2_mm", "bottleneck + second crossing, dynamic"),
                  ("CLfix_mm", "closure, fixed"), ("CLdyn_mm", "closure, dynamic"), ("epoch1_mm_arterial-high", "epoch 1, arterial-high")]:
    if lab in c:
        print(row(lab, name))
print("\n### River and Coastal\n" + hdr)
for lab, name in [("river_mm_none", "River walk + bike"), ("river_mm_original24", "River original24"), ("river_mm_arterial-base", "River arterial-base"),
                  ("river_mm_targeted2", "River targeted (chain 2)"), ("river_mm_arterial-high", "River arterial-high"),
                  ("coastal_mm_none", "Coastal walk + bike"), ("coastal_mm_original24", "Coastal original24"), ("coastal_mm_arterial-base", "Coastal arterial-base"),
                  ("coastal_mm_targeted5", "Coastal targeted (chain 5)"), ("coastal_mm_arterial-high", "Coastal arterial-high")]:
    if lab in c:
        print(row(lab, name))
print("\n### Unmet transit causes (outward decisions; v2)")
print("| Run | no stop within access | no line connection | no service after release | stranded after the last run | returns of unreachable outward |")
print("|---|---|---|---|---|---|")
for lab in ["mm_original24", "mm_k12paired48", "mm_arterial-base", "mm_targeted1", "mm_arterial-high", "river_mm_arterial-high", "coastal_mm_targeted5", "coastal_mm_arterial-high"]:
    if lab not in c:
        continue
    r = json.load(open(f"{R}/w/{lab}.json"))["multimodal"]["by_mode"]["transit"]
    rs = r["unreachable_reasons"]
    print(f"| {lab} | {rs.get('no_stop_within_access', 0):,} | {rs.get('no_line_connection', 0):,} | {rs.get('no_service_after_release', 0):,} | "
          f"{r['stranded']:,} | {r['returns_of_unreachable_outward']:,} |")
for k in ["RS_base", "RS_base_lowcap", "RS_closure", "A_ref_equals_v1"]:
    print(k, c.get(k))
