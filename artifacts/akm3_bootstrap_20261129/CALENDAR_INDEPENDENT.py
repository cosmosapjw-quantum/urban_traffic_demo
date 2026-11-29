"""Independent exact-rational oracle for the frozen Valley request calendar."""
from fractions import Fraction as F
from pathlib import Path
import hashlib
import json
import math

root = Path(__file__).resolve().parents[2]
source = root / "artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json"
receipt = Path(__file__).with_name("CALENDAR_VALLEY.json")
m = json.loads(source.read_text(), parse_float=F)
r = json.loads(receipt.read_text())
assert hashlib.sha256(source.read_bytes()).hexdigest() == r["manifest_sha256"]
# Source-specific assumptions: all positive home/destination factors, no external targets.
pop, _, _, _, payload = m["calendar"]["config"]
c = m["calendar"]
profiles = c["profiles"]
amounts = [[F(0) for _ in range(3)] for _ in profiles]
home_mass = sum(F(h[1]) for h in c["homes"])
assert home_mass == pop and all(h[1] > 0 for h in c["homes"])
assert all(mode[2] > 0 and mode[3] > 0 for mode in c["modes"])
assert sum(F(mode[2]) for mode in c["modes"]) == 1
factor = sum(F(mode[2])/F(mode[3]) for mode in c["modes"] if not mode[4])
legs = len(c["freight"])
for _, out, back, total, support, external, dests in c["targets"]:
    assert not external and total > 0 and support > 0 and all(d[1] > 0 for d in dests)
    mass = F(total)*home_mass/F(pop)*sum(F(d[1]) for d in dests)/F(support)
    for p in (out, back):
        amounts[p][0] += mass
        amounts[p][1] += mass*factor
    legs += 2*len(c["homes"])*len(dests)*len(c["modes"])
assert all(f[2] > 0 for f in c["freight"])
cargo = sum(F(f[2]) for f in c["freight"])
amounts[c["freight_profile"]][1] += cargo/F(payload)
amounts[c["freight_profile"]][2] += cargo
assert legs == r["calendar_legs"]
assert len(profiles) == r["profile_count"]
units = ["persons","vehicle_equivalent","cargo_kg"]
checks = 0
max_delta = 0.0
def check(actual, expected):
    global checks, max_delta
    for k,v in zip(units,expected):
        delta = abs(actual[k]-float(v))
        assert math.isfinite(actual[k]) and delta <= 1e-9*max(1,abs(float(v))), (k, actual[k], str(v))
        max_delta = max(max_delta,delta)
        checks += 1
def interval(a,b):
    result = [F(0)]*3
    for p, mass in zip(profiles, amounts):
        weight = sum(F(w)*max(0,min(F(b),F(e))-max(F(a),F(s)))/(F(e)-F(s)) for s,e,w in p)
        for i in range(3):
            result[i] += weight*mass[i]
    return result
for p in r["profiles"]:
    check(p["amounts"],amounts[p["profile"]])
check(r["requested"],interval(0,86400))
check(r["morning_requested"],interval(21600,36000))
check(r["evening_requested"],interval(57600,72000))
bins = 0
for group in r["departure_integration"]:
    for i,b in enumerate(group["bins"]):
        assert b["start_s"] == i*group["step_s"] and b["end_s"] == (i+1)*group["step_s"]
        check(b["requested"],interval(b["start_s"],b["end_s"]))
        bins += 1
    assert group["bins"][-1]["end_s"] == 86400
for b in r["paired_reference_intervals"]:
    check(b["scalar"],interval(b["start_s"],b["end_s"]))
    check(b["grouped"],interval(b["start_s"],b["end_s"]))
print(json.dumps({"status":"VERIFIED_SCOPED","method":"Fraction marginal-product oracle, frozen Valley only","legs":legs,"profiles":len(profiles),"bins":bins,"scalar_checks":checks,"max_absolute_difference":max_delta,"manifest_sha256":r["manifest_sha256"],"transport_run":False},indent=2))
