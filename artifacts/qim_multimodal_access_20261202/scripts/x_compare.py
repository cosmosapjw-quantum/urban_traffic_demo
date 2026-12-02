"""qim-mm-v3 reruns (lane x) against qim-mm-v2 (lane w): key figures, stranded reasons, replans per
person, restart and car-only checks. Writes x_compare.json."""
import csv
import json
import os

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
labels = ["mm_none", "mm_original24", "mm_k12paired48", "mm_arterial-base", "mm_targeted1", "mm_arterial-high", "mm_arterial-base_bridge",
          "mm_arterial-high_bridge", "B_mm", "C_mm", "D2_mm", "CLfix_mm", "CLdyn_mm", "river_mm_none", "river_mm_original24", "river_mm_arterial-base",
          "river_mm_targeted2", "river_mm_arterial-high", "coastal_mm_none", "coastal_mm_original24", "coastal_mm_arterial-base",
          "coastal_mm_targeted5", "coastal_mm_arterial-high", "epoch1_mm_arterial-high"]


def fig(d, lab):
    r = json.load(open(f"{R}/{d}/{lab}.json"))
    t = r["multimodal"]["by_mode"]["transit"]
    p = r["persons"]
    req = sum(p["requested"])
    comp = sum(p["completed"])
    unr = sum(p.get("unreachable", [0]))
    rep8 = 0
    f = f"{R}/{d}/{lab}.mmtrips.csv"
    if os.path.exists(f):
        rep8 = sum(1 for x in csv.DictReader(open(f)) if x["mode"] == "transit" and int(x["replans"]) >= 8)
    return {"requested": req, "completed_share": comp / req, "supported_share": (req - unr) / req, "transit_completed": t["completed"],
            "transit_requested": t["requested"], "stranded": t["stranded"], "stranded_by_reason": t.get("stranded_by_reason"),
            "replanned": t["persons_replanned"], "replans_ge_8": rep8, "unreachable_reasons": t["unreachable_reasons"],
            "wait_mean": t["wait_s"].get("mean"), "wait_incl_unfinished_mean": (t.get("wait_incl_unfinished_s") or {}).get("mean"),
            "d2d_mean": t["door_to_door_s"].get("mean"), "denied": t["persons_denied_at_least_once"],
            "car_out_mean": r["car_travel_time_s"]["outward_release_to_completion"].get("mean"), "wall_s": r["wall_s"],
            "rss_gib": r["peak_rss_bytes"] / 2**30, "waiting_end": t["waiting"],
            "walk": [r["multimodal"]["by_mode"]["walk"]["completed"], r["multimodal"]["by_mode"]["walk"]["requested"]],
            "bike": [r["multimodal"]["by_mode"]["bike"]["completed"], r["multimodal"]["by_mode"]["bike"]["requested"]]}


res = {}
for lab in labels:
    if not os.path.exists(f"{R}/x/{lab}.json"):
        continue
    n = fig("x", lab)
    o = fig("w", lab) if os.path.exists(f"{R}/w/{lab}.json") else {}
    res[lab] = {"v3": n, "v2": o}
    print(f"{lab:<26} done {n['completed_share']*100:5.2f}% (v2 {o.get('completed_share', 0)*100:5.2f}) supp {n['supported_share']*100:5.2f}% | "
          f"transit {n['transit_completed']:>6}/{n['transit_requested']} (v2 {o.get('transit_completed')}) stranded {n['stranded']} (v2 {o.get('stranded')}) "
          f"{n['stranded_by_reason']} rep>=8 {n['replans_ge_8']} (v2 {o.get('replans_ge_8')}) replanned {n['replanned']} | wait {n['wait_mean'] or 0:.0f} "
          f"incl {n['wait_incl_unfinished_mean'] or 0:.0f} d2d {n['d2d_mean'] or 0:.0f} denied {n['denied']} | car {n['car_out_mean']:.1f} | {n['wall_s']:.1f}s")
d = lambda f: {x["time_s"]: x["sha256"] for x in json.load(open(f))["state_digests"]}
for lab, ref in [("RS_base", "mm_arterial-high"), ("RS_base_lowcap", "mm_arterial-base"), ("RS_closure", "CLdyn_mm")]:
    try:
        a = json.load(open(f"{R}/x/{lab}.resume.json"))
        da = {x["time_s"]: x["sha256"] for x in a["state_digests"]}
        db = d(f"{R}/x/{ref}.json")
        ok = all(db.get(k) == v for k, v in da.items() if k in db) and any(k in db for k in da)
        s = json.load(open(f"{R}/x/{lab}.save.json"))
        res[lab] = {"resume_equals_uninterrupted": ok, "census": s.get("state_census", {}).get("multimodal_persons_by_state")}
        print(lab, "resume == uninterrupted:", ok, res[lab]["census"])
    except Exception as ex:
        print(lab, "restart check:", ex)
try:
    res["A_ref_equals_v1"] = d(f"{R}/x/A_ref.json") == d(f"{R}/v1/A_ref.json")
    print("A_ref (car-only) equals v1:", res["A_ref_equals_v1"])
except Exception as ex:
    print("A_ref", ex)
json.dump(res, open(f"{R}/x_compare.json", "w"), indent=1)
