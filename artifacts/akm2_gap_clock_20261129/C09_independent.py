"""Independent checks of lab artifacts; scientific simulation and summary remain Rust-owned."""
import json,math
from fractions import Fraction as F
from pathlib import Path
a=Path(__file__).parent
def load(name):return json.loads((a/name).read_text())
d=load("C09_lab.json");old=load("C08_lab.json");first=load("C07_lab.json")
assert d["cases"]==old["cases"] and d["local_response"]==old["local_response"]
assert len(d["cases"])==d["reached_cases"]==32
assert sum(x["status"]=="EXECUTED_FOR_RESEARCH" for x in first["cases"])==31
assert sum(x["status"]=="BLOCKED" for x in first["cases"])==1
for a0,b in zip(first["cases"],d["cases"]):
 if a0["status"]=="EXECUTED_FOR_RESEARCH":
  a0=dict(a0);b=dict(b)
  am=a0.pop("metrics");bm=b.pop("metrics")
  assert a0==b and all(bm[k]==v for k,v in am.items())
for x in d["gap_law"]:
 p=F(str(x["phi"]));e=F(4,5);q=(1-p)*e
 pred=F(4,5)*p*p*((1-q)**-2+(1+q)**-2)/2
 assert math.isclose(float(pred),x["nu_spread"],abs_tol=1e-14)
 assert math.isclose(float(F(4,5)*p*p),x["nu_equal"],abs_tol=1e-14)
for x in d["free_flow_pulses"]:assert x["dynamic"]==x["frozen"]==[10.,13.]
assert math.isclose(d["kinetics_oracle"]["mean_first_passage_s"],40/3)
count=0
for r in d["cases"]+[d["overload"]]:
 cfg=r["config"];h=cfg["h"];m=cfg["source_rate"]*300
 assert r["time_s"]==900 and math.isclose(r["released"],m,abs_tol=1e-9)
 assert math.isclose(r["released"],r["completed"]+r["pending"]+r["active"],abs_tol=1e-8)
 assert math.isclose(r["released_birth_veh_s"],m*(300-h)/2,abs_tol=1e-7)
 if r["active"]==r["pending"]==0:assert math.isclose(r["completed_birth_veh_s"],r["released_birth_veh_s"],abs_tol=1e-7)
 prev=0
 for s in r["samples"]:
  assert s["completed"]>=prev-1e-9 and math.isclose(s["released"],s["completed"]+s["pending"]+s["active"],abs_tol=1e-8)
  assert all(0<=x<=k+1e-9 for x,k in zip(s["stock"],[20,30,16]))
  assert all(0<=u<=1 for u in s["u"])
  prev=s["completed"];count+=1
 for c in r["choices"]:
  assert c["cutoff"]==c["stamp"]-40 and (c["latest"] is None or c["latest"]<=c["cutoff"])
  assert 0<=c["share0"]<=1
for r in d["local_response"]:
 eta=r["eta"];phi=.5;x=(1-phi)*eta;k=.4+.8*phi**2*(1+x*x)/(1-x*x)**2
 # Different derivative formula from the direct normalized-ratio derivative in Rust.
 f=(1+x*x)/(1-x*x)**2
 fprime=2*x*(3+x*x)/(1-x*x)**3
 dn=.8*(2*phi*f-phi*phi*eta*fprime)
 chi=-(.4/k)*dn/((k+1j*r["omega_rad_s"])*(1+2j*r["omega_rad_s"]))
 assert abs(chi-complex(*r["expected_linear"]))<1e-12
 if r["amplitude"]==.0001 and r["steps_per_period"]==1024:assert r["relative_to_linear"]<=.005
for s in d["summary"]["refinement"]:
 rows=sorted([r for r in d["cases"] if all(r["config"][k]==s[k] for k in ("eta","mode","adaptive"))],key=lambda r:-r["config"]["h"])
 assert len(rows)==4
 ms=[r["conditional_mean_s"] for r in rows];assert ms==s["mean_s"]
 assert math.isclose(abs(ms[-1]-ms[-2])/ms[-2],s["finest_adjacent_mean_relative_gap"])
 gap=max(abs(x["completed"]-y["completed"]) for x,y in zip(rows[-1]["samples"],rows[-2]["samples"]))/300
 assert math.isclose(gap,s["sampled_completion_max_gap_fraction"])
print(json.dumps({"status":"VERIFIED_SCOPED","network_cases":32,"overload_cases":1,"sampled_ledger_checks":count,
 "local_response_cases":len(d["local_response"]),"prior_successful_cases_unchanged":31,
 "limits":"independent arithmetic and sampled ledgers, not independent generation of network trajectories or per-tick birth decode"}))
