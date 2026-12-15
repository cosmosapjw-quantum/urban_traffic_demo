"""Independent, offline test-only reconstruction and scientific parity check."""
import hashlib
import json
from pathlib import Path

root=Path(__file__).resolve().parent
raw=Path("/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_10")
old=json.loads((raw/"day/day.json").read_bytes())
manifest=json.loads((raw/"balanced/manifest.json").read_bytes())
prior=json.loads((root.parent/"q05_native_spatial_20261205/fresh/day.json").read_bytes())
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def compact(a):return len(json.dumps(a,separators=(",",":")).encode())
def at(r,t):return next(x for x in r["state_digests"] if x["time_s"]==t)
def cells(row):
    a=row["cells"]
    return [[int(m),int(p),int(e),int(x)] for m,p,e,x in zip(a["mass"],a["pending"],a["entered"],a["exited"])]
def verify(mode):
    p=root/mode
    assert (p/"exit.txt").read_text().strip()=="0"
    r=json.loads((p/"day.json").read_bytes())
    recs=[json.loads(l) for l in (p/"stream.jsonl").read_bytes().splitlines()]
    h,*frames,end=recs
    assert h["kind"]=="header" and h["schema"]==end["schema"]=="metroflow_qim_stream_v1" and end["kind"]=="end"
    assert h["manifest_sha256"]==r["manifest_sha256"]==sha(raw/"balanced/manifest.json")
    assert h["manifest_static_identity"]==manifest["static"]["identity"]
    assert h["city_identity"]==manifest["calendar"]["city_identity"]
    ids=manifest["static"]["link_ids"]
    assert h["link_ids_sha256"]==hashlib.sha256(json.dumps(ids,separators=(",",":")).encode()).hexdigest()
    assert h["run_spec"]==r["run_spec"]==old["run_spec"]
    assert h["model_identity"]==r["model_identity"]==old["model_identity"]
    n=h["link_count"];assert n==len(ids)==1586
    assert h["end_s"]==r["time_s"]==end["time_s"]
    expected=int((h["end_s"]+h["interval_s"]-1)//h["interval_s"])
    assert len(frames)==h["expected_frames"]==r["stream"]["frames"]==end["frames"]==expected
    assert end["receipt_sha256"]==sha(p/"day.json")
    assert end["state_sha256"]==r["state_digests"][-1]["sha256"]
    minute={int(v[0]):(int(v[1]),int(v[2])) for v in r["series_per_minute"]}
    prev=None;results=[];decoded={}
    for i,f in enumerate(frames):
        assert f["kind"]=="frame" and f["seq"]==i
        t=f["time_s"];assert t==min((i+1)*h["interval_s"],h["end_s"])
        if f["encoding"]=="dense":curr=f["rows"]
        else:
            assert f["encoding"]=="delta" and prev is not None
            curr=[v[:] for v in prev]
            ind=[v[0] for v in f["rows"]]
            assert ind==sorted(set(ind)) and all(0<=j<n for j in ind)
            for j,v in f["rows"]:curr[j]=v
        assert len(curr)==n and all(len(v)==4 for v in curr)
        assert all(type(a) is int and 0<=a<2**53 for v in curr for a in v)
        assert all(e-x==m for m,p,e,x in curr)
        dense=compact(curr)
        delta=None if prev is None else [[j,b] for j,(a,b) in enumerate(zip(prev,curr)) if a!=b]
        delta_cost=None if delta is None else compact(delta)
        assert f["dense_payload_bytes"]==dense and f["delta_payload_bytes"]==delta_cost
        assert f["changed_count"]==(n if delta is None else len(delta))
        assert f["encoding"]==("delta" if delta_cost is not None and delta_cost<dense else "dense")
        assert compact(f["rows"])==(delta_cost if f["encoding"]=="delta" else dense)
        if f["encoding"]=="delta":assert f["rows"]==delta
        if prev is not None:
            assert all(b[2]>=a[2] and b[3]>=a[3] for a,b in zip(prev,curr))
        total=sum(v[0] for v in curr);pending=sum(v[1] for v in curr)
        assert f["total_atoms"]==total and f["total_pending"]==pending
        assert f["max_atoms"]==max(v[0] for v in curr)
        assert f["nonempty_links"]==sum(v[0]>0 for v in curr)
        if t%60==0:assert minute[int(t)]==(total,pending)
        for source in [old,prior]:
            for a in source["state_digests"]:
                if a["time_s"]==t and "cells" in a:
                    assert curr==cells(a),(mode,t)
        decoded[t]=curr
        results.append(dict(seq=i,time_s=t,atoms=total,pending=pending,changes=f["changed_count"],encoding=f["encoding"],
                            dense_bytes=dense,encoded_bytes=compact(f["rows"])))
        prev=curr
    assert sum(x["dense_bytes"] for x in results)==r["stream"]["dense_payload_bytes"]
    assert sum(x["encoded_bytes"] for x in results)==r["stream"]["selected_payload_bytes"]
    assert sum(x["encoding"]=="delta" for x in results)==r["stream"]["delta_frames"]
    assert r["stream"]["pending_application_frame_queue"]==0
    assert r["stream"]["row_capacity_bytes"]==2*n*32
    assert r["stream"]["changed_index_capacity_bytes"]==n*8
    if mode=="full":
        assert r["time_s"]==86400
        assert at(r,28800)==at(old,28800)
        assert end["state_sha256"]==old["state_digests"][-1]["sha256"]
        physical=["persons","vehicles","cargo_kg","product","freight","road_totals","road_ledger_by_class",
                  "car_travel_time_s","multimodal","multimodal_realized","multimodal_access_city",
                  "route_choice","series_per_minute","clock_event_audit","causal_event_audit","offer_entry_audit",
                  "integerization","calendar_legs","calendar_totals_fluid","unique_paths"]
        for key in physical:assert r[key]==old[key],key
        for a,b in zip(r["hourly"],old["hourly"]):
            assert {k:v for k,v in a.items() if k!="wall_s"}=={k:v for k,v in b.items() if k!="wall_s"}
        assert len(r["hourly"])==len(old["hourly"])
        assert end["checkpoint"] is None
        extra=dict(matched_full_day_canonical_sha=end["state_sha256"],matched_physical_fields=physical,
                   matched_hourly_without_wall=True,matched_anchor_28800=True)
    else:
        assert r["time_s"]==27000
        assert r["stream_checkpoint"]==end["checkpoint"]
        ck=p/"state.bin"
        if not ck.exists():
            # Restored artifact may be in explicit local backup directory.
            ck=Path("/home/cosmosapjw/research_backups/metroflow_q05_stream_20261205/state.27000.bin")
        assert r["stream_checkpoint"]["sha256"]==sha(ck)==end["state_sha256"]==at(prior,27000)["sha256"]
        assert r["stream_checkpoint"]["state_bytes"]==ck.stat().st_size
        resumed=json.loads((p/"resume.json").read_bytes())
        assert resumed["resumed_from_s"]==27000
        assert resumed["resumed_state_sha256"]==sha(ck)
        assert resumed["state_digests"][-1]["sha256"]==at(old,28800)["sha256"]
        extra=dict(checkpoint_bytes=ck.stat().st_size,checkpoint_sha256=sha(ck),resumed_to_s=resumed["time_s"],
                   resumed_canonical_sha256=resumed["state_digests"][-1]["sha256"],resumed_wall_s=resumed["wall_s"])
    return dict(case=mode,source_sha256=r["manifest_sha256"],frames=results,frame_count=len(frames),link_count=n,
                link_frame_rows=n*len(frames),numeric_fields=n*len(frames)*4,stream_bytes=(p/"stream.jsonl").stat().st_size,
                observer=r["stream"],final_state_sha256=end["state_sha256"],wall_s=r["wall_s"],peak_rss_bytes=r["peak_rss_bytes"],**extra)
print(json.dumps(dict(schema="q05-native-stream-actual-parity-v1",results=[verify("full"),verify("prefix")]),indent=2))
