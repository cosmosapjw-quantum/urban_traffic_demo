"""Independent test-only reference; never part of production Python frontend."""
import hashlib
import json
from pathlib import Path
root=Path(__file__).resolve().parent
raw=Path("/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2")
pins={}
for line in (root/"INPUTS.sha256").read_text().splitlines():
    h,p=line.split("  ",1); pins[Path(p)]=h
def load(p,expected):
    b=p.read_bytes()
    assert hashlib.sha256(b).hexdigest()==expected, str(p)
    return json.loads(b)
def compact(v):
    return len(json.dumps(v,separators=(",",":")).encode())
results=[]
for name in ("river","coastal","valley","valley_fresh"):
    city=name.removesuffix("_fresh")
    p=raw/f"long_{city}"/"epoch_10"
    city_path,manifest_path,day_path=p/"snapshot.json",p/"balanced/manifest.json",p/"day/day.json"
    c=load(city_path,pins[city_path]);m=load(manifest_path,pins[manifest_path])
    if name=="valley_fresh":
        day_path=root/"fresh/day.json"
        day_hash=(root/"fresh/day.sha256").read_text().split()[0]
    else:
        day_hash=pins[day_path]
    day=load(day_path,day_hash)
    out_path=root/"spatial"/f"{name}.json"
    out_bytes=out_path.read_bytes();o=json.loads(out_bytes)
    assert o["source_sha256"]==day_hash and o["manifest_sha256"]==pins[manifest_path] and o["city_sha256"]==pins[city_path]
    assert o["city_identity"]==c["identity"]==m["static"]["city_identity"]==m["calendar"]["city_identity"]
    assert o["manifest_static_identity"]==m["static"]["identity"]
    assert o["schedule_identity"]==m["calendar"]["schedule_identity"]==m["static"]["schedule_identity"]
    assert o["model_identity"]==day["model_identity"] and o["producer_sha256"]==day["executable_sha256"]
    assert o["time_s"]==day["time_s"]
    sections=c["roadmap"]["sections"]
    assert len(o["sections"])==len(sections)
    for a,b in zip(o["sections"],sections):
        assert a["id"]==b["id"] and a["start"]==b["start"] and a["end"]==b["end"] and a["length_m"]==b["length_m"]
        assert a["facility"]==b["facility"] and a["hierarchy"]==b["hierarchy"]
        points=[tuple(map(float,s.split(","))) for s in a["points_xy"].split()]
        assert points==[(x,-y) for x,y,z in b["points"]], a["id"]
    arcs={x:(y,z) for x,y,z in m["static"]["route_arcs"]}
    ids=m["static"]["link_ids"]
    assert len(ids)==len(set(ids))==o["link_count"]==len(o["links"])
    for i,(id,link) in enumerate(zip(ids,o["links"])):
        assert link["id"]==id and (link["tail"],link["head"])==arcs[id]
        sec=sections[link["section"]]
        sid,di=id.rsplit("|",1);di=int(di)
        assert sec["id"]==sid and link["direction"]==di
        assert sec["forward_lanes" if di==0 else "backward_lanes"]>0
        assert (link["tail"],link["head"])==(sec["start"],sec["end"]) if di==0 else (link["tail"],link["head"])==(sec["end"],sec["start"])
        assert link["length_m"]==sec["length_m"]==m["static"]["groups"][i][0]
    actual=[x for x in day["state_digests"] if "cells" in x]
    assert o["unobserved_digest_times_s"]==[x["time_s"] for x in day["state_digests"] if "cells" not in x]
    assert len(actual)==len(o["frames"])
    prev=None;decoded=None;stats=[]
    for frame,source in zip(o["frames"],actual):
        assert frame["time_s"]==source["time_s"] and frame["state_sha256"]==source["sha256"]
        cells=source["cells"]
        expected=[[int(a),int(b),int(e),int(x),float(s)] for a,b,e,x,s in zip(cells["mass"],cells["pending"],cells["entered"],cells["exited"],cells["speed"])]
        assert len(expected)==len(ids)
        changed=len(ids) if prev is None else sum(a!=b for a,b in zip(prev,expected))
        assert frame["changed_count"]==changed
        if frame["encoding"]=="dense":
            decoded=[list(r) for r in frame["rows"]]
            if prev is not None:
                assert frame["delta_payload_bytes"]>=frame["dense_payload_bytes"]
        else:
            updates=frame["rows"]
            indices=[u[0] for u in updates]
            assert indices==sorted(set(indices))==[i for i,(a,b) in enumerate(zip(prev,expected)) if a!=b]
            assert len(indices)==changed and frame["delta_payload_bytes"]<frame["dense_payload_bytes"]
            for i,row in updates:
                decoded[i]=list(row)
        assert decoded==expected
        assert frame["dense_payload_bytes"]==compact(expected)
        assert compact(frame["rows"])<=frame["dense_payload_bytes"]
        assert all(type(row[0]) is int and type(row[1]) is int and type(row[2]) is int and type(row[3]) is int for row in decoded)
        residual=max(abs(r[2]-r[3]-r[0]) for r in decoded)
        assert residual==0
        if prev is not None:
            assert all(b[2]>=a[2] and b[3]>=a[3] for a,b in zip(prev,decoded))
        assert frame["total_atoms"]==sum(r[0] for r in decoded)
        assert frame["total_pending"]==sum(r[1] for r in decoded)
        assert frame["max_atoms"]==max(r[0] for r in decoded)
        assert frame["nonempty_links"]==sum(r[0]>0 for r in decoded)
        stats.append(dict(time_s=frame["time_s"],atoms=frame["total_atoms"],pending=frame["total_pending"],
                          max_atoms=frame["max_atoms"],nonempty_links=frame["nonempty_links"],changes=changed,
                          encoding=frame["encoding"],dense_bytes=frame["dense_payload_bytes"],
                          encoded_bytes=compact(frame["rows"]),max_local_residual=residual))
        prev=expected
    results.append(dict(case=name,links=len(ids),sections=len(sections),frames=stats,
                        checked_link_frame_rows=len(ids)*len(actual),checked_raw_numeric_fields=5*len(ids)*len(actual),
                        unobserved=o["unobserved_digest_times_s"],projection_bytes=len(out_bytes),
                        projection_sha256=hashlib.sha256(out_bytes).hexdigest(),source_sha256=day_hash))
old=load(raw/"long_valley/epoch_10/day/day.json",pins[raw/"long_valley/epoch_10/day/day.json"])
fresh=load(root/"fresh/day.json",(root/"fresh/day.sha256").read_text().split()[0])
def at(d,t):return next(x for x in d["state_digests"] if x["time_s"]==t)
a,b=at(old,28800),at(fresh,28800)
assert a["sha256"]==b["sha256"] and a["cells"]==b["cells"] and a["ledger"]==b["ledger"] and a["totals"]==b["totals"]
print(json.dumps(dict(schema="q05-spatial-actual-parity-v1",actual_fresh_prefix_s=fresh["time_s"],
    fresh_producer_sha256=fresh["executable_sha256"],matched_28800_state_sha256=a["sha256"],
    matched_raw_cells_ledgers_totals=True,case_results=results,
    total_link_frame_rows=sum(r["checked_link_frame_rows"] for r in results),
    total_raw_numeric_fields=sum(r["checked_raw_numeric_fields"] for r in results)),indent=2))
