"""qim-mm-v2 reruns (lane w) against the qim-mm-v1 runs: key figures side by side, restart check,
car-only regression. Writes w_compare.json."""
import json
import os

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
old = {"mm_none": "v5/mm_none", "mm_original24": "v5/mm_original24", "mm_k12paired48": "v5/mm_k12paired48",
       "mm_arterial-base": "v5/mm_arterial-base", "mm_arterial-high": "v5/mm_arterial-high",
       "mm_arterial-base_bridge": "v5/mm_arterial-base_bridge", "mm_arterial-high_bridge": "v5/mm_arterial-high_bridge",
       "mm_targeted1": "v7/valley_mm_targeted1", "B_mm": "v5/B_mm", "C_mm": "v5/C_mm", "D2_mm": "v5/D2_mm",
       "CLfix_mm": "v5/CLfix_mm", "CLdyn_mm": "v5/CLdyn_mm",
       "river_mm_none": "v3/river_mm_none", "river_mm_original24": "v3/river_mm_original24",
       "river_mm_arterial-base": "v3/river_mm_arterial-base", "river_mm_arterial-high": "v3/river_mm_arterial-high",
       "river_mm_targeted2": "v7/river_mm_targeted2", "coastal_mm_none": "v3/coastal_mm_none",
       "coastal_mm_original24": "v3/coastal_mm_original24", "coastal_mm_arterial-base": "v3/coastal_mm_arterial-base",
       "coastal_mm_arterial-high": "v3/coastal_mm_arterial-high", "coastal_mm_targeted5": "v7/coastal_mm_targeted5",
       "epoch1_mm_arterial-high": "v6/epoch1_mm_arterial-high"}


def fig(path):
    r = json.load(open(f"{R}/{path}.json"))
    mm = r["multimodal"]
    t = mm["by_mode"]["transit"]
    w, b = mm["by_mode"]["walk"], mm["by_mode"]["bike"]
    p = r["persons"]
    req = sum(p["requested"])
    comp = sum(p["completed"][:3]) + (p["completed"][3] if len(p["completed"]) > 3 and "unreachable" in p else 0)
    if "unreachable" not in p:  # v1 reports: multimodal completions are only in the mm section
        comp = sum(p["completed"][:3]) + t["completed"] + w["completed"] + b["completed"]
    sup = req - (p.get("unreachable", [0, 0, 0, 0])[3] if "unreachable" in p else (t["unreachable"] + w["unreachable"] + b["unreachable"]))
    out = {"requested": req, "completed_share": comp / req, "supported_share": sup / req,
           "transit_completed": t["completed"], "transit_requested": t["requested"], "transit_unreachable": t["unreachable"],
           "transit_stranded": t["stranded"], "transit_waiting_end": t["waiting"],
           "wait_mean": t["wait_s"].get("mean"), "wait_p90": t["wait_s"].get("p90"),
           "wait_incl_unfinished_mean": (t.get("wait_incl_unfinished_s") or {}).get("mean"),
           "d2d_mean": t["door_to_door_s"].get("mean"), "denied": t["persons_denied_at_least_once"],
           "replanned": t["persons_replanned"], "reasons": t["unreachable_reasons"],
           "walk": [w["completed"], w["requested"]], "bike": [b["completed"], b["requested"]],
           "car_out_mean": r["car_travel_time_s"]["outward_release_to_completion"].get("mean"),
           "wall_s": r["wall_s"], "rss_gib": r["peak_rss_bytes"] / 2**30,
           "runs": mm.get("runs") if not isinstance(mm.get("runs"), list) else len(mm["runs"]), "peak_runs": mm.get("peak_active_runs")}
    return out


res = {}
for lab, o in old.items():
    if not os.path.exists(f"{R}/w/{lab}.json"):
        continue
    new = fig(f"w/{lab}")
    prev = fig(o) if os.path.exists(f"{R}/{o}.json") else None
    res[lab] = {"v2": new, "v1": prev}
    n, v = new, prev or {}
    print(f"{lab:<26} done {n['completed_share']*100:5.1f}% (v1 {v.get('completed_share', 0)*100:5.1f}) supp {n['supported_share']*100:5.1f}% "
          f"| transit {n['transit_completed']:>6}/{n['transit_requested']} (v1 {v.get('transit_completed')}) strand {n['transit_stranded']} wait_end {n['transit_waiting_end']} "
          f"| wait {n['wait_mean'] or 0:7.0f} (v1 {v.get('wait_mean') or 0:7.0f}) incl {n['wait_incl_unfinished_mean'] or 0:7.0f} d2d {n['d2d_mean'] or 0:7.0f} (v1 {v.get('d2d_mean') or 0:7.0f}) "
          f"denied {n['denied']} replanned {n['replanned']} | car {n['car_out_mean']:.1f} | {n['wall_s']:.1f}s")
# restart
d = lambda f: {x["time_s"]: x["sha256"] for x in json.load(open(f))["state_digests"]}
for lab, ref in [("RS_base", "mm_arterial-high"), ("RS_base_lowcap", "mm_arterial-base"), ("RS_closure", "CLdyn_mm")]:
    try:
        a = json.load(open(f"{R}/w/{lab}.resume.json"))
        da = {x["time_s"]: x["sha256"] for x in a["state_digests"]} if "state_digests" in a else {86400.0: a.get("sha256")}
        db = d(f"{R}/w/{ref}.json")
        ok = all(db.get(k) == v for k, v in da.items() if k in db) and any(k in db for k in da)
        s = json.load(open(f"{R}/w/{lab}.save.json"))
        res[lab] = {"resume_equals_uninterrupted": ok, "census": s.get("state_census", {}).get("multimodal_persons_by_state")}
        print(lab, "resume == uninterrupted:", ok, res[lab]["census"])
    except Exception as ex:
        print(lab, "restart check error", ex)
try:
    eq = d(f"{R}/w/A_ref.json") == d(f"{R}/v1/A_ref.json")
    res["A_ref_equals_v1"] = eq
    print("A_ref (car-only) equals v1:", eq)
except Exception as ex:
    print("A_ref", ex)
json.dump(res, open(f"{R}/w_compare.json", "w"), indent=1)
