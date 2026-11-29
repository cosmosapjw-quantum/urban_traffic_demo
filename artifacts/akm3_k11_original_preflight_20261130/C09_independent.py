"""Independent integer/rational audit of immutable source, plan and checkpoints.
No simulation kernel or Rust binding is called. Does not assert dynamic convergence.
"""
import collections
import hashlib
import json
import math
import pathlib
import struct
import subprocess
from fractions import Fraction
from functools import lru_cache

D = pathlib.Path(__file__).resolve().parent
R = D / "runs"
Q = 16_000_000_000
H = 32

def sha(b):
    return hashlib.sha256(b).hexdigest()

def encode(o):
    return json.dumps(o, separators=(",", ":"), ensure_ascii=False).encode()

def read(path):
    return json.loads(path.read_bytes())

def raw(name, ext):
    b = subprocess.check_output(["zstd", "-dc", str(R / (name + ext + ".zst"))])
    assert sha(b) == (R / (name + ".raw.sha256")).read_text().strip()
    return b

mfile = D / "manifests/valley_weekday_s7.dt10.json"
m = read(mfile)
assert sha(mfile.read_bytes()) == "2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3"
p = json.loads(raw("weighted_plan", ".json"))
x, c = p["road"], p["census"]
st, cal = m["static"], m["calendar"]
ids = st["link_ids"]
nodes = sorted({n for _, a, b in st["route_arcs"] for n in (a,b)})
ni = {n:i for i,n in enumerate(nodes)}
ei = {n:i for i,n in enumerate(ids)}
arcs = {e:(a,b) for e,a,b in st["route_arcs"]}
turns = {(ei[a],ei[b]) for a,b in st["allowed_turns"]}
assert x["stops"] == nodes and len(nodes)==549 and len(ids)==1586 and len(turns)==3314
for i,e in enumerate(x["edges"]):
    a,b = arcs[ids[i]]
    assert e["id"] == ids[i] and (e["from"],e["to"]) == (ni[a],ni[b])
    L=st["groups"][i][0]
    assert e["length_m"]==math.ceil(L) and e["original_length_bits"]==struct.unpack("<Q",struct.pack("<d",L))[0]
assert sha(encode([nodes,x["edges"],sorted(turns)])) == p["topology_sha"]

def laws(step):
    out=[]
    for L,v,a,b,M,_ in st["groups"]:
        L,v,a,b,M=map(Fraction,(L,v,a,b,M))
        dt=Fraction(step,H)
        f=math.ceil(L/(v*dt)); b0=math.ceil(L/(5*dt))
        C=min(math.floor(5*min(a,b)*dt*Q),math.floor(M*Q)//(f+b0))
        out.append(dict(f=f,b=b0,c=C,k=C*(f+b0)))
        assert C>0 and C*(f+b0)<=M*Q
    return out
assert x["weighted"]["link_laws"]==laws(4)
adj=collections.defaultdict(list)
starts=collections.defaultdict(list)
for i,e in enumerate(x["edges"]): starts[e["from"]].append(i)
for a,b in turns: adj[a].append(b)
for l in list(adj.values())+list(starts.values()): l.sort(key=lambda i:ids[i])
@lru_cache(None)
def tree(o):
    prev={i:None for i in starts[o]}
    end={}
    q=collections.deque(starts[o])
    while q:
        i=q.popleft()
        end.setdefault(x["edges"][i]["to"],i)
        for j in adj[i]:
            if j not in prev: prev[j]=i; q.append(j)
    return prev,end
@lru_cache(None)
def route(o,d):
    if o==d:return None
    prev,end=tree(o)
    if d not in end:return None
    i=end[d]; path=[]
    while i is not None: path.append(i);i=prev[i]
    return path[::-1]
trips=x["trips"]; ranks=x["weighted"]["run_ranks"]; people=x["people"]; cargo=x["cargo"]
pi={o["id"]:o for o in people}
ri={t["id"]:i for i,t in enumerate(trips)}
assert len(pi)==len(people) and len(ri)==len(trips)==len(ranks)
assert len(set(x["vehicle_ids"]))==len(x["vehicle_ids"])
for i,t in enumerate(trips):
    l=t["path"];assert l and x["edges"][l[0]]["from"]==t["from"] and x["edges"][l[-1]]["to"]==t["to"]
    assert all(z in turns for z in zip(l,l[1:]))
    assert len(l)==len(set(l)) and t["enabled"] and t["depart"]<x["horizon"]
    expected={"Car":4*t["seats_q"],"Bus":12*Q,"Truck":t["cargo_g"]*(Q//100000)}[t["class"]]
    assert ranks[i]==expected>0
act={a[0]:(a[1],ni[a[3]],math.ceil(max([a[6]]+[q[0] for q in a[5]]))) for a in st["activities"]}
block={a[0]:a[1] for a in act.values()}
k6=read(D.parent/"akm3_k06_timetable_20261129/C07_matrix.json")
groups=k6["arms"][1]["receipt"]["registry"]["groups"]
od={tuple(g["od"]):[ri[t["id"]] for t in g["connections"]] for g in groups}
assert len(od)==12
for g in groups:
    for a in g["connections"]:
        t=trips[ri[a["id"]]]
        assert t["path"]==[ei[e] for e in a["path"]] and t["depart"]==a["depart"] and t["seats_q"]==a["seat_q"]
        assert x["vehicle_ids"][t["vehicle"]]==a["vehicle"]
for a in st["corridors"]:
    t=trips[ri[a[0]]]
    assert t["depart"]==int(a[3])*H and t["seats_q"]==int(a[4])*Q and t["class"]=="Bus"
labels=cal["labels"]
intra={tuple(a[:3]) for a in cal["laws"]}
def rep(i,window,salt):
    a,b=map(int,window[:2]);return (a+(i*2654435761+salt*104729)%(b-a))*H
def leg(r,t,a,b,d):
    return dict(rides=r,release=t,access_in=a,access_out=b,dwell_before=d)
cnt=collections.Counter(); seen=set(); idx=0; positive=0
for h,hm,stationary in cal["homes"]:
    ob,o,ac=act[labels[h]];ac*=H
    for purpose,po,pr,total,support,external,ds in cal["targets"]:
        assert support==40000 and not external
        w=cal["profiles"][po][0]; v=cal["profiles"][pr][0]
        for d,dm in ds:
            n=int(total)*int(hm)*int(dm)
            if not n:continue
            i=idx;idx+=3;positive+=1
            assert n*12%5==n*3%5==0
            q=n*12//5
            cnt["source_car_q"]+=2*q;cnt["source_bus_q"]+=2*n;cnt["source_noncar_q"]+=2*n*3//5
            db,j,dc=act[labels[d]];dc*=H
            cid=f"c{i}";bid=f"c{i+1}"
            if (h,d,purpose) in intra:
                cnt["car_intrazonal_q"]+=2*q
                assert cid not in pi and bid not in pi
                continue
            out,back=route(o,j),route(j,o)
            if out is None or back is None:
                cnt["car_no_route_q"]+=2*q
                assert cid not in pi
            else:
                a,b=ri[cid+"-out"],ri[cid+"-home"]
                birth,home=rep(i+1,w,1),rep(i+1,v,2)
                assert trips[a]["path"]==out and trips[b]["path"]==back
                assert trips[a]["depart"]==birth+ac and trips[b]["depart"]==home+dc
                assert trips[a]["vehicle"]==trips[b]["vehicle"]
                assert pi[cid]["class"]=="Car" and pi[cid]["q"]==q
                assert pi[cid]["legs"]==[leg([a],birth,ac,dc,0),leg([b],home,dc,ac,int(cal["config"][3])*H)]
                seen.add(cid);cnt["car_supported_q"]+=2*q;cnt["car_cohorts"]+=1
            if (ob,db) in od:
                l=od[(ob,db)]
                assert pi[bid]["class"]=="Bus" and pi[bid]["q"]==n
                assert pi[bid]["legs"]==[leg(l[:2],int(w[1])*H,ac,dc,0),leg(l[2:],int(v[1])*H,dc,ac,int(cal["config"][3])*H)]
                seen.add(bid);cnt["bus_supported_q"]+=2*n;cnt["bus_cohorts"]+=1
            else: assert bid not in pi
    idx+=stationary
assert seen==set(pi)
assert positive*6+len(cal["freight"])==c["source_calendar_legs"]
assert sum(int(h[1]) for h in cal["homes"])==c["source_population"]
ci={v["id"]:v for v in cargo}
for i,(id,a,kg) in enumerate(cal["freight"]):
    g=round(1000*kg);cnt["source_cargo_g"]+=g
    r=route(block[st["depot_block_id"]],act[labels[a]][1])
    if r is None:
        assert id not in ci;cnt["cargo_unassessed_g"]+=g;cnt["cargo_unassessed_rows"]+=1
    else:
        t=ci[id];j=t["run"];cnt["cargo_supported_g"]+=g
        assert t["grams"]==g and trips[j]["path"]==r and trips[j]["cargo_g"]==g
        assert t["ready"]==trips[j]["depart"]==rep(i,[32400,36000] if i%5<3 else [54000,57600],3)
cnt["car_unassessed_q"]=cnt["car_intrazonal_q"]+cnt["car_no_route_q"]
cnt["bus_unassessed_q"]=cnt["source_bus_q"]-cnt["bus_supported_q"]
cnt["noncar_unassessed_q"]=cnt["source_noncar_q"]
for k,v in cnt.items():assert c[k]==v,(k,c[k],v)
assert len(cargo)==len(cal["freight"])-c["cargo_unassessed_rows"]
print("source and all legal routes verified",positive,len(trips),flush=True)

def phase(v):return v if isinstance(v,str) else next(iter(v))
def audit(name,step):
    receipt=read(R/(name+".json")); row=receipt["phases"][-1]
    x["step"]=step;x["weighted"]["link_laws"]=laws(step)
    ident=sha(encode(x));assert ident==receipt["plan"]["input_sha"]
    data=raw(name,".bin")
    assert data[:8]==b"MFK11ST1" and struct.unpack("<Q",data[8:16])[0]==len(data)-48
    digest=sha(data[48:])
    assert digest==data[16:48].hex()==row["state_sha256"]
    s=json.loads(data[48:]);del data
    tick=s["tick"];assert tick==row["tick"] and s["input_sha"]==ident
    assert s["cursor"]==sum(t["depart"]<tick for t in trips)
    intervals=collections.defaultdict(list);entered=exited=live=pending=0
    for i,(d,q,pd,l) in enumerate(zip(s["ds"],s["queues"],s["pending"],x["weighted"]["link_laws"])):
        assert all(d[k]==l[k] for k in l)
        hist=d["hist"];n=tick//step
        assert d["n"]==n and len(hist)==max(l["f"],l["b"])+1
        assert hist[n%len(hist)]==d["now"]
        prev=None
        for j in range(max(0,n-len(hist)+1),n+1):
            a=hist[j%len(hist)];assert 0<=a["a"]-a["b"]<=l["k"]
            if prev:
                assert 0<=a["a"]-prev["a"]<=l["c"] and 0<=a["b"]-prev["b"]<=l["c"]
            prev=a
        a,b=d["now"]["a"],d["now"]["b"];entered+=a;exited+=b
        assert a-b==sum(z["hi"]-z["lo"] for z in q)
        live+=a-b;pending+=sum(z["hi"]-z["lo"] for z in pd)
        for is_pending,spans in [(False,q),(True,pd)]:
            for j,z in enumerate(spans):
                o=z["owner"];t=trips[o]
                assert s["runs"][o]["status"]=="Active" and 0<=z["lo"]<z["hi"]<=ranks[o]
                assert i in t["path"] and (not is_pending or t["path"][0]==i)
                intervals[o].append((0 if is_pending else t["path"].index(i)+1,j,z["lo"],z["hi"]))
    rcount=collections.Counter();active={};onboard={};loaded={};dispatched=delivered=0
    for i,(r,t,w) in enumerate(zip(s["runs"],trips,ranks)):
        status=r["status"];rcount[status]+=1;d=r["delivered"];delivered+=d
        assert (status=="Planned")== (t["depart"]>=tick)
        if status in ("Active","Done"):
            dispatched+=w;assert r["actual_depart"]==t["depart"]
            for _,_,lo,hi in sorted(intervals.pop(i,[]),key=lambda a:(-a[0],a[1])):
                assert lo==d;d=hi
            assert d==w
            if status=="Done":assert r["delivered"]==w and t["depart"]<r["actual_arrival"]<=tick
            else:
                assert r["delivered"]<w and r["actual_arrival"] is None and t["vehicle"] not in active
                active[t["vehicle"]]=i
                for j in r["boarded"]:
                    assert j not in onboard;onboard[j]=i
                for j in r["loaded"]:
                    assert j not in loaded;loaded[j]=i
        else:assert d==0 and r["actual_depart"] is None and not r["boarded"] and not r["loaded"] and i not in intervals
        assert len(set(r["boarded"]))==len(r["boarded"]) and sum(people[j]["q"] for j in r["boarded"])<=t["seats_q"]
        assert all(any(i in l["rides"] for l in people[j]["legs"]) for j in r["boarded"])
        assert len(set(r["loaded"]))==len(r["loaded"]) and sum(cargo[j]["grams"] for j in r["loaded"])<=t["cargo_g"]
        assert all(cargo[j]["run"]==i for j in r["loaded"])
    assert not intervals and dispatched==live+pending+delivered and entered-exited==live
    assert row["rank"]==dict(dispatched=dispatched,delivered=delivered,live=live,pending=pending,road_entered=entered,road_exited=exited)
    assert row["runs"]==dict(planned=rcount["Planned"],active=rcount["Active"],done=rcount["Done"],cancelled=rcount["Cancelled"],disabled=rcount["Disabled"],dispatched=rcount["Active"]+rcount["Done"])
    for i,v in enumerate(s["vehicles"]):
        assert v["active"]==active.get(i) and ((v["at"] is None)!=(v["active"] is None))
    ledgers={k:collections.Counter() for k in ("Car","Bus")}
    for i,(o,z) in enumerate(zip(people,s["people"])):
        q=o["q"]; l=ledgers[o["class"]]; completed=z["completed"];ph=phase(z["phase"])
        assert len(completed)==z["leg"]<=2
        assert completed==sorted(set(completed)) and all(v<=tick for v in completed)
        for j,(lg,tm) in enumerate(zip(o["legs"],completed)):
            ready=max(lg["release"],completed[j-1]+lg["dwell_before"] if j else 0)+lg["access_in"]
            rr=[s["runs"][r] for r in lg["rides"]]
            assert rr[0]["actual_depart"]>=ready
            assert all(r["status"]=="Done" and i in r["boarded"] for r in rr)
            assert rr[-1]["actual_arrival"]+lg["access_out"]==tm
        assert (ph=="On")== (i in onboard)
        if ph=="On":assert onboard[i]==z["phase"]["On"]["run"]
        assert (ph=="Done")== (z["leg"]==2)
        l["supported_q"]+=q*2;l["completed_q"]+=q*len(completed)
        l["scheduled_q"]+=q*sum(lg["release"]<tick for lg in o["legs"])
        l["complete_chain_q"]+=q*(len(completed)//2)
        l[{"Waiting":"waiting_owner_q","On":"onboard_owner_q","Egress":"egress_owner_q","Done":"done_owner_q"}[ph]]+=q
    for k,l in ledgers.items():
        l["scheduled_incomplete_q"]=l["scheduled_q"]-l["completed_q"]
        l["future_q"]=l["supported_q"]-l["scheduled_q"]
        assert all(l[key]==v for key,v in row[k.lower()].items())
    g=collections.Counter()
    for i,(o,z) in enumerate(zip(cargo,s["cargo"])):
        ph=phase(z);g[ph]+=o["grams"];assert (ph=="On")== (i in loaded)
        if ph=="Delivered":assert s["runs"][o["run"]]["status"]=="Done"
    assert row["cargo"]==dict(waiting_g=g["Waiting"],loaded_g=g["On"],delivered_g=g["Delivered"],unassessed_g=c["cargo_unassessed_g"])
    prev=0;ec=collections.Counter()
    for e in s["events"]:
        assert prev<=e["tick"]<=tick and 0<=e["run"]<len(trips)
        prev=e["tick"];ec[e["kind"]]+=1
        if e["kind"]=="Arrive": assert s["runs"][e["run"]]["actual_arrival"]==e["tick"]
    assert len(s["events"])==row["events"]
    assert ec["Arrive"]==rcount["Done"] and ec["Dispatch"]==rcount["Done"]+rcount["Active"]
    assert ec["LegComplete"]==sum(len(o["completed"]) for o in s["people"])
    out=dict(name=name,step=step,sha256=digest,tick=tick,runs=len(trips),owners=len(people),events=len(s["events"]),event_counts=dict(ec),ring_entries=sum(len(d["hist"]) for d in s["ds"]),rank=row["rank"])
    print("checkpoint independently verified",name,out["events"],flush=True)
    return out

checks=[audit("morning",4),audit("fine_morning",2),audit("evening_resume",4)]
a,b=read(R/"original.json"),read(R/"original.recovery.json")
assert a["canonical_logical_sha256"]==b["canonical_logical_sha256"] and a["ledger"]==b["ledger"]
assert a["manifest_sha256"]==b["manifest_sha256"] and a["checkpoint_sha256"]==b["checkpoint_sha256"]
assert sha(subprocess.check_output(["zstd","-dc",str(R/"original.bin.zst")]))==a["checkpoint_sha256"]
assert a["time_s"]==b["time_s"]==25440
out=dict(status="PASS",scope="independent source, exact rational law, route and checkpoint invariant audit; not independent dynamics",positive_source_cohorts=positive,calendar_legs=c["source_calendar_legs"],links=len(ids),turns=len(turns),routes=len(trips),source_census=dict(cnt),checkpoints=checks,original_canonical_recovery=True,original_new_ticks=12)
(D/"C09_independent.json").write_text(json.dumps(out,indent=2)+"\n")
print("PASS",json.dumps(out,sort_keys=True),flush=True)
