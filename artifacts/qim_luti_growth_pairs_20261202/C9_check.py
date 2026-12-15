"""Independent read-only receipt oracle for three completed Rust runs."""
import json
import math
import statistics
import sys
from pathlib import Path

root = Path(sys.argv[1])
def load(name):
    return json.loads((root / name).read_bytes())

baseline = load("baseline.day.json")
for arm in ("default", "clustered"):
    day = load(f"{arm}.day.json")
    for key in ("state_digests", "persons", "vehicles", "multimodal", "calendar_legs",
                "calendar_totals_fluid", "model_identity"):
        assert baseline[key] == day[key], (arm, key)
reference = load("default.access.json")
actual = load("clustered.access.json")
ratios = []
groups = shared = requests = 0
for row in actual["full"]["rows"]:
    if row["no_observation"]:
        assert "car_trip_cluster" not in row
        continue
    measure = row.pop("car_trip_cluster")
    count = int(row["requested"])
    assert 1 <= measure["groups"] <= count
    assert 0 <= measure["multi_occupant_car_trips"] <= min(measure["groups"], count - measure["groups"])
    independent = row["impedance_se"]
    clustered = measure["impedance_se_cr0"]
    assert math.isfinite(clustered) and clustered + 2e-12 >= independent
    if independent > 0:
        ratios.append(clustered / independent)
    groups += measure["groups"]
    shared += measure["multi_occupant_car_trips"]
    requests += count
assert reference == actual
print(json.dumps(dict(observed_positive_se_blocks=len(ratios), requests=requests,
    working_clusters=groups, multi_occupant_car_trips=shared,
    cluster_to_individual_se_ratio_unweighted_blocks=dict(
        minimum=min(ratios), median=statistics.median(ratios), maximum=max(ratios)),
    state_digests=[{k: d[k] for k in ("time_s", "sha256", "state_bytes")}
                   for d in baseline["state_digests"]], existing_access_fields_equal=True),
    indent=2, allow_nan=False))
