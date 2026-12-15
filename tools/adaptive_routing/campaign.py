"""Process-only launcher for registered Rust research invocations. Run from repository root."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

PLAN = Path("docs/adaptive_routing/PLAN.proposed.json")
ROOT = Path("/tmp/metroflow-adaptive-20261205")
BASE = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic"
def sha(p):
    with open(p, "rb") as inp:
        return hashlib.file_digest(inp, "sha256").hexdigest()

def dump(path, data):
    with path.open("x") as out:
        json.dump(data, out, indent=2)
        out.write("\n")

def execute(row, program, args, dest, sources, variables):
    dest.mkdir(parents=True, exist_ok=False)
    env = {**{k:os.environ[k] for k in ["PATH","HOME"]}, "LC_ALL":"C", "RAYON_NUM_THREADS":"1", **variables}
    start = time.time()
    exe_hash = sha(program)
    inputs = {str(p):sha(p) for p in sources}
    cap = row["wall_cap_s"]
    argv = ["/usr/bin/time","-o",str(dest/"usage.tsv"),"-f","%e\t%U\t%S\t%M",
            "timeout","--kill-after=5s",str(cap),"prlimit",f"--as={row['peak_rss_cap_bytes']}","--",str(program),*map(str,args)]
    dump(dest/"launch.json",dict(id=row["id"],argv=argv,source_head=subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip(),
             inputs=inputs,binary_sha256=exe_hash,env=variables,plan_sha256=sha(PLAN)))
    with (dest/"stdout").open("xb") as out, (dest/"stderr").open("xb") as err:
        proc=subprocess.run(argv,stdout=out,stderr=err,env=env)
    u,s,sy,rss=(dest/"usage.tsv").read_text().splitlines()[-1].split()
    result=dict(id=row["id"],exit_code=proc.returncode,wall_s=float(u),cpu_user_s=float(s),cpu_system_s=float(sy),
                peak_rss_bytes=int(rss)*1024,binary_sha256=exe_hash,started_unix_s=start,
                inputs_unchanged=all(sha(p)==v for p,v in inputs.items()),binary_unchanged=sha(program)==exe_hash)
    result["within_caps"]=result["wall_s"]<=cap and result["peak_rss_bytes"]<=row["peak_rss_cap_bytes"]
    if proc.returncode:
        result["error"]=(dest/"stderr").read_text()[-1500:]
    dump(dest/"process.json",result)
    return result

def benchmark(plan, program, root, inputs):
    rows=[]
    for row in plan["experiments"]["A09"]["invocations"]:
        dest=root/"bench"/row["id"]
        source=inputs/"baseline/manifest.json"
        args=[source,row["workload"],row["implementation"],row["threads"],row["cache"]]
        proc=execute(row,program,args,dest,[source],{})
        run=dict(**row,process=proc)
        if proc["exit_code"]==0:
            run["query_result"]=json.loads((dest/"stdout").read_text())
        rows.append(run)
        if proc["exit_code"]: break
    with (root/"bench/benchmark.jsonl").open("x") as out:
        for row in rows:out.write(json.dumps(row,sort_keys=True)+"\n")
    return 0 if len(rows)==80 and all(r["process"]["exit_code"]==0 for r in rows) else 1

def city(plan,program,root,inputs,id):
    exp=plan["experiments"]["A11"]
    rows={r["id"]:r for group in ["same_od_cells","continuations","slow_feedback"] for r in exp[group]}
    row=rows[id]
    cont="source_cell_id" in row
    origin=rows[row["source_cell_id"]] if cont else row
    if origin.get("kind")=="policy_internal_seed":
        raise ValueError("deterministic model consumes no policy RNG; do not launch this conditional cell")
    topology={"H0":"baseline","H1":"detour"}[origin["topology"]]
    dt=origin.get("road_dt_s",5)
    inp=inputs/topology if dt==5 else root/"refinement"/topology/("dt"+str(dt))
    if origin.get("epoch")==1: inp=root/"slow"/origin["id"]/"inputs"
    manifest,mm=inp/"manifest.json",inp/"mm.json"
    arm=origin["arm"]
    mode={"B0":"finite","B1":"instant","B2":"finite","B3":"frozen"}[arm]
    tau=0 if arm=="B1" else 120
    spec=f"{BASE};enroute={'off' if arm=='B0' else 'on'};adaptive={mode};activity_tau={tau};activity_kappa=1;info_latency=60;mm={mm}"
    dest=root/"city"/id
    sources=[manifest,mm]
    var={}
    if cont:
        parent=root/"city"/origin["id"]
        full=json.loads((parent/"day.json").read_text())
        state=parent/"mid.bin"
        matched=[d for d in full["state_digests"] if d["time_s"]==43200]
        assert len(matched)==1 and matched[0]["sha256"]==sha(state)
        sources += [state,parent/"day.json"]
        args=["--resume",manifest,state,86400,spec,dest/"day.json"]
    else:
        args=["--stream",manifest,86400,dest/"day.json",1800,"43200" if arm=="B2" and dt==5 else "",spec]
        if arm=="B2" and dt==5 and origin.get("epoch",0)==0:args += [43200,dest/"mid.bin"]
        var={"METROFLOW_QIM_TRIP_TABLE":str(dest/"trips.csv"),"METROFLOW_QIM_ACCESS_OUT":str(dest/"access_0.json"),"METROFLOW_QIM_CHOICE_OBSERVE":"1","METROFLOW_QIM_DEST_OBSERVE":"1","METROFLOW_QIM_TRIP_CELLS":"1586"}
    proc=execute(row,program,args,dest,sources,var)
    if proc["exit_code"]: return proc["exit_code"]
    day=json.loads((dest/"day.json").read_text())
    ok=day["time_s"]==86400 and proc["inputs_unchanged"] and proc["binary_unchanged"] and proc["within_caps"]
    if cont:
        ok=ok and full["state_digests"][-1]["sha256"]==day["state_digests"][-1]["sha256"]
    dump(dest/"verified.json",dict(id=id,pass_scoped=ok,state_sha256=day["state_digests"][-1]["sha256"],day_sha256=sha(dest/"day.json")))
    return 0 if ok else 1

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("node",choices=["A09","A11"]);p.add_argument("program",type=Path)
    p.add_argument("--root",type=Path,default=ROOT);p.add_argument("--inputs",type=Path,default=ROOT/"inputs");p.add_argument("--id")
    a=p.parse_args();plan=json.loads(PLAN.read_text());program=a.program.resolve(strict=True)
    raise SystemExit(benchmark(plan,program,a.root,a.inputs) if a.node=="A09" else city(plan,program,a.root,a.inputs,a.id))
