"""Small collections for the report: restart costs, River/Coastal accessibility, run costs."""
import glob
import json
import os

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
print("== restart saves/resumes (v2)")
for f in sorted(glob.glob(f"{R}/v2/RS_*.json")):
    try:
        x = json.load(open(f))
    except Exception:
        continue
    keys = {k: x[k] for k in x if not isinstance(x[k], (dict, list)) and k in ("sha256", "bytes", "wall_s", "at_s", "time_s", "state_bytes", "digest_equal", "equal")}
    print(os.path.basename(f), keys, {k: v for k, v in x.items() if isinstance(v, (int, float)) and "wall" in k})
print("== River/Coastal expected accessibility 08:00 (v3)")
for lab in ["river_mm_none", "river_mm_original24", "river_mm_arterial-base", "river_mm_arterial-high",
            "coastal_mm_none", "coastal_mm_original24", "coastal_mm_arterial-base", "coastal_mm_arterial-high"]:
    f = f"{R}/v3/{lab}.access.json"
    if not os.path.exists(f):
        print(lab, "no access file")
        continue
    a = json.load(open(f))
    s = {x["t"]: x["resident_weighted_mean"] for x in a["snapshots"]}
    t = 28800.0 if 28800.0 in s else sorted(s)[0]
    print(lab, t, {k: [round(v / 1000, 1) for v in s[t][k]] for k in ("car", "transit", "walk", "bike", "composite")})
print("== costs (time files)")
for d in ["v1", "v2", "v3", "v4", "v5", "v6"]:
    walls, rss = [], []
    for f in glob.glob(f"{R}/{d}/*.time"):
        txt = open(f).read()
        for line in txt.splitlines():
            if "Elapsed" in line:
                v = line.split()[-1]
                p = [float(q) for q in v.split(":")]
                walls.append(p[0] * 60 + p[1] if len(p) == 2 else p[0] * 3600 + p[1] * 60 + p[2])
            if "Maximum resident" in line:
                rss.append(int(line.split()[-1]) / 2**20)
    if walls:
        print(d, "runs", len(walls), "wall total %.0f s max %.1f s" % (sum(walls), max(walls)), "max rss %.2f GiB" % max(rss))
