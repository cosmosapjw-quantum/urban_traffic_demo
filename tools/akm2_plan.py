#!/usr/bin/env python3
"""Read/render current scientific SSOT. This is planning, not simulation."""
import argparse
import json
import re
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
DOC=ROOT/"docs/akm2/RESEARCH_SSOT_KO.md"
PASS={"VERIFIED_SCOPED","ACCEPTED"}
TERMINAL=PASS|{"STOPPED","BLOCKED_TERMINAL"}
STATUS=TERMINAL|{"PLANNED","READY","IN_PROGRESS","BLOCKED"}


def load():
    matches=re.findall(r"<!-- AKM2_DAG_BEGIN -->\s*```json\s*(.*?)\s*```\s*<!-- AKM2_DAG_END -->",DOC.read_text(),re.S)
    assert len(matches)==1
    return json.loads(matches[0])


def validate(p):
    assert p["plan_id"]=="METROFLOW-AKM2" and p["version"]=="2.0.0"
    assert p["maximum_candidates"]==3 and p["maximum_work_in_progress"]==2
    assert 0<p["max_reference_work_fraction"]<=.15
    nodes=p["nodes"]; by={n["id"]:n for n in nodes}
    assert len(nodes)==len(by)==12 and list(by)==[f"G{i:02}" for i in range(12)]
    assert sum(n["max_attempts"] for n in nodes)==p["maximum_total_attempts"]==20
    assert sum(n["status"]=="IN_PROGRESS" for n in nodes)<=p["maximum_work_in_progress"]
    for n in nodes:
        assert n["status"] in STATUS and 0<=n["attempts_used"]<=n["max_attempts"]<=2
        assert n["deliverable"] and n["claim_gate"] and n["lane"]
        deps=n["requires"]+n["requires_terminal"]
        assert len(deps)==len(set(deps)) and all(k in by and k<n["id"] for k in deps)
        if n["status"] in TERMINAL:
            assert n.get("evidence") and (ROOT/n["evidence"]).is_file()
        else:
            assert n["attempts_used"]<n["max_attempts"]
        if n["status"] in PASS|{"READY","IN_PROGRESS"}:
            assert all(by[k]["status"] in PASS for k in n["requires"])
            assert all(by[k]["status"] in TERMINAL for k in n["requires_terminal"])
    if by["G08"]["status"] in PASS:
        assert by["G08"].get("selected_candidate") in ("P1","P2","P3","NONE")
        if by["G08"]["selected_candidate"]=="NONE":
            assert by["G09"]["status"]=="STOPPED" and by["G10"]["status"]=="BLOCKED_TERMINAL"
    return by


def ready(p,by):
    return [n["id"] for n in p["nodes"] if n["status"] in {"READY","PLANNED"} and all(by[k]["status"] in PASS for k in n["requires"]) and all(by[k]["status"] in TERMINAL for k in n["requires_terminal"])]


def views(p):
    dot=["digraph AKM2 {","  rankdir=LR;","  node [shape=box];"]
    mer=["flowchart TD"]
    for n in p["nodes"]:
        i=n["id"];label=f'{i} {n["name"]} [{n["status"]}]'
        dot.append(f"  {i} [label="+json.dumps(label,ensure_ascii=False)+"];")
        mer.append(f'  {i}["{label}"]')
        for k in n["requires"]:
            dot.append(f"  {k} -> {i};");mer.append(f"  {k} --> {i}")
        for k in n["requires_terminal"]:
            dot.append(f'  {k} -> {i} [style=dashed,label="terminal"];');mer.append(f"  {k} -. terminal .-> {i}")
    return {"DAG.dot":"\n".join(dot+["}"])+"\n","DAG.mmd":"\n".join(mer)+"\n"}


def main():
    ap=argparse.ArgumentParser();ap.add_argument("command",choices=["validate","render","next"]);args=ap.parse_args()
    p=load();by=validate(p);v=views(p)
    if args.command=="render":
        for f,s in v.items():(DOC.parent/f).write_text(s)
    elif args.command=="validate":
        for f,s in v.items():assert (DOC.parent/f).read_text()==s
    r=ready(p,by)
    available=max(0,p["maximum_work_in_progress"]-sum(n["status"]=="IN_PROGRESS" for n in by.values()))
    print(json.dumps({"status":"VALID_SCIENCE_PLAN_NOT_RELEASE","nodes":len(by),"scoped_or_accepted":sum(n["status"] in PASS for n in by.values()),
        "terminal":sum(n["status"] in TERMINAL for n in by.values()),"attempts_used":sum(n["attempts_used"] for n in by.values()),
        "attempts_limit":p["maximum_total_attempts"],"ready":r,"next":r[:available]},ensure_ascii=False))


if __name__=="__main__":main()
