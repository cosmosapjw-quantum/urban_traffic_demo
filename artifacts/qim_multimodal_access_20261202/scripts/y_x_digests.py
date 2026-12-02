"""Lane y (m9: one-to-all accessibility fix) against lane x (m8): the dynamics must be identical
(same state digests); only accessibility outputs may differ."""
import glob
import json
import os

R = "/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202"
d = lambda f: {x["time_s"]: x["sha256"] for x in json.load(open(f))["state_digests"]}
same, diff, missing = 0, [], []
for f in sorted(glob.glob(f"{R}/y/*.json")):
    b = os.path.basename(f)
    if b.endswith((".access.json", ".save.json", ".resume.json")) or b.startswith("epoch1"):
        continue
    g = f"{R}/x/{b}"
    if not os.path.exists(g):
        missing.append(b)
        continue
    if d(f) == d(g):
        same += 1
    else:
        diff.append(b)
print({"same_digests": same, "different": diff, "not_in_x": missing})
