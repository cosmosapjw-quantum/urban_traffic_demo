#!/usr/bin/env python3
"""Administrative wrapper for one actual, frozen C07 full-completion invocation.
No scientific calculations, report replacement, implicit retry, or physical jobs.
Run only after the original suite and all final physical controllers have closed.
"""
from pathlib import Path
import argparse, datetime, fcntl, hashlib, json, os, subprocess, sys

RAW = Path("/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204")
REPO = Path("/home/cosmosapjw/metroflow_q04_entry_closure_20261204")
VALIDATOR = RAW / "bin_c07/metroflow-qim-luti"
VALIDATOR_SHA = "a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5"
PRODUCER = RAW / "bin_c05/metroflow-qim-luti"
PRODUCER_SHA = "7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9"
MODULE = REPO / "crates/metroflow-rust/src/bin/qim_adaptive_growth/full_completion.rs"
MODULE_SHA = "5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447"
INPUTS = RAW / "completion_inputs_v2.json"
OUT = RAW / "completion_v2"
LOG = RAW / "C09_full_completion_invocation"

def sha(p):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda:f.read(1048576), b""): h.update(b)
    return h.hexdigest()

def now(): return datetime.datetime.now(datetime.timezone.utc).isoformat()
def write(p,v):
    with p.open("x") as f: json.dump(v,f,ensure_ascii=False,indent=2);f.write("\n")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--execute",action="store_true",required=True)
    parser.parse_args()
    for p,expected in ((VALIDATOR,VALIDATOR_SHA),(PRODUCER,PRODUCER_SHA),(MODULE,MODULE_SHA)):
        if sha(p)!=expected: raise RuntimeError("frozen original identity changed: "+str(p))
    if (RAW/"campaign_v2.controller.exit").read_text().strip()!="0":
        raise RuntimeError("original campaign controller has not closed successfully")
    inputs=json.loads(INPUTS.read_text())
    for p in [*inputs["physical_receipts"].values(),inputs["effects_receipt"],inputs["slow_restart_receipt"]]:
        if not Path(p).is_file(): raise RuntimeError("required actual receipt missing: "+p)
    # Hold the existing two physical locks throughout the read-only scientific consumer.
    locks=[]
    for ix in (0,1):
        f=(RAW/f"physical_slots/slot_{ix}.lock").open("rb")
        fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB);locks.append(f)
    if OUT.exists() or LOG.exists(): raise RuntimeError("one-shot completion output/log already exists")
    LOG.mkdir()
    argv=[str(VALIDATOR),"full-q04-completion",str(REPO),str(PRODUCER.parent),str(INPUTS),str(OUT)]
    invocation=["/usr/bin/time","-v","-o",str(LOG/"native.time"),*argv]
    launch={"schema":"q04-actual-full-completion-invocation-v1","started_utc":now(),
        "argv":argv,"wrapper_argv":invocation,"cwd":str(REPO),
        "validator_sha256":sha(VALIDATOR),"producer_sha256":sha(PRODUCER),
        "compiled_completion_module_sha256":sha(MODULE),"inputs_sha256":sha(INPUTS),
        "wrapper_source_sha256":sha(Path(__file__).resolve()),"scientific_evaluation":"unchanged native C07 only"}
    write(LOG/"launch.json",launch)
    with (LOG/"stdout").open("xb") as stdout,(LOG/"stderr").open("xb") as stderr:
        rc=subprocess.run(invocation,cwd=REPO,stdout=stdout,stderr=stderr).returncode
    (LOG/"exit").write_text(str(rc)+"\n")
    result={**launch,"finished_utc":now(),"exit_code":rc,
        "stdout_path":str(LOG/"stdout"),"stdout_sha256":sha(LOG/"stdout"),
        "stderr_path":str(LOG/"stderr"),"stderr_sha256":sha(LOG/"stderr"),
        "time_path":str(LOG/"native.time"),"time_sha256":sha(LOG/"native.time")}
    for p,expected in ((VALIDATOR,VALIDATOR_SHA),(PRODUCER,PRODUCER_SHA),(MODULE,MODULE_SHA)):
        if sha(p)!=expected: raise RuntimeError("frozen identity changed during actual invocation: "+str(p))
    if rc==0:
        gate=OUT/"SCIENTIFIC_GATE.json"
        result.update(scientific_gate_path=str(gate),scientific_gate_sha256=sha(gate))
    write(LOG/"provenance.json",result)
    print(json.dumps(result,ensure_ascii=False))
    return rc

if __name__=="__main__": sys.exit(main())
