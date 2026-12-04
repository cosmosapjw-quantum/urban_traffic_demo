"""Independent read-only oracle: legacy law must retain every scientific report field."""
from pathlib import Path
import hashlib,json,sys
root=Path("/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204")
old=Path("/home/cosmosapjw/metroflow_q04_gridrank_raw_20261204/checkpoint/pareto_16/day")
new=root/"legacy_control"
a=json.loads((old/"day.json").read_text());b=json.loads((new/"day.json").read_text())
allowed={"wall_s","peak_rss_bytes","executable_sha256","timing_s"}
diff=[]
def compare(x,y,p=""):
    if isinstance(x,dict) and isinstance(y,dict):
        if set(x)!=set(y):diff.append([p,"KEYS",sorted(set(x)^set(y))])
        for k in x.keys()&y.keys():
            if not p and k in allowed:continue
            if p.startswith("/hourly/") and p.count("/")==2 and k=="wall_s":continue
            compare(x[k],y[k],p+"/"+k)
    elif isinstance(x,list) and isinstance(y,list):
        if len(x)!=len(y):diff.append([p,"LENGTH",len(x),len(y)])
        for i,(u,v) in enumerate(zip(x,y)):compare(u,v,p+"/"+str(i))
    elif x!=y:diff.append([p,x,y])
compare(a,b)
access_equal=json.loads((old/"access_0.json").read_text())==json.loads((new/"access_0.json").read_text())
h=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
u=(new/"run.rusage").read_text().split()
r={"passed":not diff and access_equal and (new/"run.exit").read_text().strip()=="0",
   "old_day_sha256":h(old/"day.json"),"new_day_sha256":h(new/"day.json"),
   "new_engine_sha256":h(root/"bin/metroflow-qim-run"),
   "full_scientific_report_exact":not diff,"access_report_exact":access_equal,
   "allowed_execution_metadata_differences":sorted(allowed),
   "differences":diff,"usage":{"user_s":float(u[-4]),"system_s":float(u[-3]),"peak_rss_bytes":int(u[-2])*1024,"wall_s":float(u[-1])},
   "state_digests":[{k:v for k,v in d.items() if k in ("time_s","sha256","state_bytes")} for d in b["state_digests"]],
   "additional_execution_metadata_paths":["/hourly/*/wall_s"]}
with (new/"comparison_v1.json").open("x") as f:json.dump(r,f,indent=2);f.write("\n")
print(json.dumps(r,indent=2))
sys.exit(0 if r["passed"] else 1)
