"""Independent K07 reference: sparse full cumulative histories and individual rank atoms.
No native backend calls in the reference evolution. Native fresh-process resume checked separately.
"""
import bisect
import collections
import hashlib
import json
import math
import struct
import sys
from decimal import Decimal
from pathlib import Path

Q=16_000_000_000
HZ=32
CHANGE=160
RANK={"Car":7680,"Bus":15360,"Truck":19200}
CLASS={"Car":0,"Bus":1,"Truck":2}
def sha(b): return hashlib.sha256(b).hexdigest()
def enc(x): return json.dumps(x,ensure_ascii=False,separators=(",",":")).encode()
def ordered(x,keys): return {k:x[k] for k in keys.split()}
def canonical_input(x):
    y=ordered(x,"name absolute_start horizon step stops edges vehicle_ids trips people cargo incidents original_source_sha256 original_registry_sha256 original_bus_unassessed_trip_q original_cargo_unassessed_g")
    y["edges"]=[ordered(a,"id from to length_m original_length_bits") for a in y["edges"]]
    y["trips"]=[ordered(a,"id vehicle class path from to depart seats_q cargo_g enabled") for a in y["trips"]]
    y["people"]=[dict(id=p["id"],class_=p["class"],q=p["q"],legs=[ordered(l,"rides release access_in access_out dwell_before") for l in p["legs"]]) for p in y["people"]]
    y["people"]=[{"id":p["id"],"class":p["class_"],"q":p["q"],"legs":p["legs"]} for p in y["people"]]
    y["cargo"]=[ordered(c,"id grams run ready") for c in y["cargo"]]
    y["incidents"]=[ordered(c,"edge from until") for c in y["incidents"]]
    return y
def spans(q):
    result=[]
    for r,j in q:
        if result and result[-1]["owner"]==r and result[-1]["hi"]==j:
            result[-1]["hi"]=j+1
        else: result.append(dict(owner=r,lo=j,hi=j+1))
    return result
class History:
    # Store exact changes at absolute step endpoints, not a circular buffer.
    def __init__(self,L,step):
        self.f=L*32//(10*step); self.b=L*32//(5*step)
        self.k=L*1920; self.c=200*step
        assert self.k==self.c*(self.f+self.b) and self.f>0
        self.ts=[0];self.aa=[0];self.bb=[0]
    def at(self,i):
        j=bisect.bisect_right(self.ts,max(0,i))-1
        return self.aa[j],self.bb[j]
    def budgets(self,n):
        return min(self.c,self.at(n+1-self.f)[0]-self.bb[-1]),min(self.c,self.k+self.at(n+1-self.b)[1]-self.aa[-1])
    def commit(self,n,a,b):
        if a or b:
            self.ts.append(n);self.aa.append(self.aa[-1]+a);self.bb.append(self.bb[-1]+b)
        assert 0<=self.aa[-1]-self.bb[-1]<=self.k
    def ring(self,n):
        m=max(self.f,self.b)+1
        h=[]
        for j in range(m):
            ix=n-(n-j)%m
            a,b=self.at(ix);h.append(dict(a=a,b=b))
        a,b=self.at(n)
        return dict(f=self.f,b=self.b,k=self.k,c=self.c,hist=h,mode="Ring",n=n,now=dict(a=a,b=b))

def oracle(row,cp_path=None):
    x=row["input"];want=row["physical"];step=x["step"];H=x["horizon"];start=x["absolute_start"]
    trips=x["trips"]; people=x["people"]; cargo=x["cargo"]; N=len(x["edges"])
    ih=sha(enc(canonical_input(x)));assert ih==want["input_sha"],("input hash",x["name"])
    schedule=collections.defaultdict(list)
    for r,p in enumerate(trips):schedule[p["depart"]].append(r)
    departures=sorted(schedule)
    histories=[History(e["length_m"],step) for e in x["edges"]]
    q=[collections.deque() for _ in range(N)];pending=[collections.deque() for _ in range(N)]
    counts=[[0,0,0] for _ in range(N)]
    successor=[{a:(p["path"][i+1] if i+1<len(p["path"]) else None) for i,a in enumerate(p["path"])} for p in trips]
    rs=[dict(status="Planned",delivered=0,boarded=[],loaded=[],actual_depart=None,actual_arrival=None) for _ in trips]
    ps=[dict(leg=0,ride=0,phase={"Waiting":{"ready":max(0,p["legs"][0]["release"]+p["legs"][0]["access_in"]-start)}},completed=[]) for p in people]
    cs=["Waiting"]*len(cargo);vs=[dict(at=None,active=None,ready=0) for _ in x["vehicle_ids"]]
    for i in sorted(range(len(trips)),key=lambda i:(trips[i]["depart"],i)):
        p=trips[i];v=vs[p["vehicle"]]
        if v["at"] is None:v["at"]=p["from"]
    events=[];cursor=0;active=0;mixed=0;atoms=0;steps=0;idle=0;cp_checked=0
    cp=None
    if cp_path is not None:
        envelope=json.loads(cp_path.read_text()); assert envelope["input_sha"]==ih and sha(envelope["payload"].encode())==envelope["payload_sha"]
        cp=json.loads(envelope["payload"])
    def ev(t,k,r,o=None):events.append(dict(tick=t,kind=k,run=r,owner=o))
    def settle(t):
        for i,(p,s) in enumerate(zip(people,ps)):
            ph=s["phase"]
            if not isinstance(ph,dict) or "Egress" not in ph:continue
            due=ph["Egress"]["due"]
            if due>t:continue
            assert due==t
            r=p["legs"][s["leg"]]["rides"][-1]
            s["completed"].append(t);s["leg"]+=1;s["ride"]=0
            if s["leg"]==len(p["legs"]):s["phase"]="Done"
            else:
                l=p["legs"][s["leg"]];ready=max(l["release"],start+t+max(1,l["dwell_before"]))+l["access_in"]-start
                s["phase"]={"Waiting":{"ready":ready}}
            ev(t,"LegComplete",r,i)
    def snapshot(t):
        return dict(input_sha=ih,tick=t,cursor=cursor,ds=[h.ring(t//step) for h in histories],queues=[spans(z) for z in q],pending=[spans(z) for z in pending],runs=rs,people=ps,cargo=cs,vehicles=vs,events=events)
    def check_cp(t):
        nonlocal cp_checked
        if cp is not None and t==cp["tick"]:
            snap=snapshot(t)
            assert snap==cp,("checkpoint structure",x["name"])
            assert sha(enc(snap))==envelope["payload_sha"],("checkpoint bytes",x["name"])
            cp_checked+=1
    t=0
    while t<H:
        check_cp(t)
        settle(t)
        # An empty road/pending state has zero flux until the next external event.
        # Delayed receiving credits still exist in absolute cumulative history.
        if not active and t not in schedule:
            j=bisect.bisect_right(departures,t)
            nex=departures[j] if j<len(departures) else H
            for p in ps:
                ph=p["phase"]
                if isinstance(ph,dict) and "Egress" in ph:nex=min(nex,ph["Egress"]["due"])
            if cp is not None and t<cp["tick"]:nex=min(nex,cp["tick"])
            assert nex>t and (nex-t)%step==0 and not any(q) and not any(pending)
            idle+=(nex-t)//step;t=nex;continue
        for r in schedule.get(t,[]):
            cursor+=1; p=trips[r];s=rs[r];v=vs[p["vehicle"]]
            if not p["enabled"]:
                s["status"]="Disabled";ev(t,"Disabled",r);continue
            if v["at"]!=p["from"] or v["active"] is not None or v["ready"]>t:
                s["status"]="Cancelled";ev(t,"Cancelled",r);continue
            vs[p["vehicle"]]=dict(at=None,active=r,ready=0)
            s["status"]="Active";s["actual_depart"]=t;active+=1;ev(t,"Dispatch",r)
            seats=p["seats_q"]
            for i,(o,z) in enumerate(zip(people,ps)):
                ph=z["phase"]
                if isinstance(ph,dict) and "Waiting" in ph and ph["Waiting"]["ready"]<=t and o["legs"][z["leg"]]["rides"][z["ride"]]==r and o["q"]<=seats:
                    seats-=o["q"];z["phase"]={"On":{"run":r}};s["boarded"].append(i);ev(t,"Board",r,i)
            space=p["cargo_g"]
            for i,o in enumerate(cargo):
                if cs[i]=="Waiting" and o["run"]==r and o["ready"]<=start+t and o["grams"]<=space:
                    space-=o["grams"];cs[i]={"On":{"run":r}};s["loaded"].append(i);ev(t,"Load",r,i)
            pending[p["path"][0]].extend((r,j) for j in range(RANK[p["class"]]))
        n=t//step;bs=[h.budgets(n) for h in histories]
        send=[a for a,b in bs];recv=[b for a,b in bs]
        assert min(send+recv)>=0
        for z in x["incidents"]:
            if z["from"]<=t<z["until"]:recv[z["edge"]]=0
        ent=[0]*N;leave=[0]*N;incoming=[collections.deque() for _ in range(N)];arrivals=[]
        # Independent individual atom transfer, not a span-min batch.
        for e in range(N):
            while send[e]:
                r,j=q[e][0];dst=successor[r][e]
                if dst is not None and recv[dst]==0:break
                q[e].popleft();send[e]-=1;leave[e]+=1;atoms+=1;cl=CLASS[trips[r]["class"]];counts[e][cl]-=1
                if dst is not None:
                    recv[dst]-=1;ent[dst]+=1;incoming[dst].append((r,j));counts[dst][cl]+=1
                else:
                    assert rs[r]["status"]=="Active" and rs[r]["delivered"]==j
                    rs[r]["delivered"]+=1
                    if j+1==RANK[trips[r]["class"]]:arrivals.append(r)
        for e in range(N):
            while pending[e] and recv[e]:
                r,j=pending[e].popleft();recv[e]-=1;ent[e]+=1;atoms+=1;incoming[e].append((r,j));counts[e][CLASS[trips[r]["class"]]]+=1
        for e,h in enumerate(histories):
            q[e].extend(incoming[e]);h.commit(n+1,ent[e],leave[e])
            assert h.aa[-1]-h.bb[-1]==len(q[e])==sum(counts[e]) and min(counts[e])>=0
        mixed+=int(any(sum(v>0 for v in z)>1 for z in counts))
        t+=step;steps+=1
        for r in arrivals:
            p=trips[r];s=rs[r];assert s["status"]=="Active" and s["delivered"]==RANK[p["class"]] and vs[p["vehicle"]]["active"]==r
            s["status"]="Done";s["actual_arrival"]=t;vs[p["vehicle"]]=dict(at=p["to"],active=None,ready=t+CHANGE);active-=1
            ev(t,"Arrive",r)
            for i in s["boarded"]:
                z=ps[i];l=people[i]["legs"][z["leg"]]
                assert z["phase"]=={"On":{"run":r}} and l["rides"][z["ride"]]==r
                z["ride"]+=1
                z["phase"]={"Egress":{"due":t+l["access_out"]}} if z["ride"]==len(l["rides"]) else {"Waiting":{"ready":t+CHANGE}}
                ev(t,"Alight",r,i)
            for i in s["loaded"]:
                assert cs[i]=={"On":{"run":r}}
                cs[i]={"Delivered":{"tick":t}};ev(t,"Deliver",r,i)
    settle(H); snap=snapshot(H)
    assert steps+idle==H//step and cursor==len(trips)
    assert mixed==row["work"]["mixed_class_steps"]
    assert cp_checked==int(cp is not None)
    for key in ("runs","people","cargo","vehicles","events","queues","pending"):assert snap[key]==want[key],(x["name"],key)
    assert [[h.aa[-1],h.bb[-1]] for h in histories]==want["road_totals"]
    assert sha(enc(snap))==want["state_sha"],("state bytes",x["name"],sha(enc(snap)),want["state_sha"])
    for cl,key in (("Bus","bus"),("Car","car")):
        ledger=dict(owner_q=0,waiting_q=0,onboard_q=0,egress_q=0,done_q=0,requested_leg_q=0,completed_leg_q=0,completed_chain_q=0)
        for p,s in zip(people,ps):
            if p["class"]!=cl:continue
            mass=p["q"];ledger["owner_q"]+=mass
            ph=s["phase"];kind=ph if isinstance(ph,str) else next(iter(ph))
            ledger[{"Done":"done_q","Waiting":"waiting_q","On":"onboard_q","Egress":"egress_q"}[kind]]+=mass
            ledger["requested_leg_q"]+=mass*len(p["legs"])
            ledger["completed_leg_q"]+=mass*len(s["completed"])
            ledger["completed_chain_q"]+=mass*(len(s["completed"])//2)
        assert ledger==want[key]
    grams=collections.Counter()
    for c,s in zip(cargo,cs):grams[s if isinstance(s,str) else next(iter(s))]+=c["grams"]
    assert want["requested_cargo_g"]==sum(grams.values()) and want["waiting_cargo_g"]==grams["Waiting"] and want["loaded_cargo_g"]==grams["On"] and want["delivered_cargo_g"]==grams["Delivered"]
    for status,key in (("Done","completed_runs"),("Active","active_runs"),("Cancelled","cancelled_runs"),("Disabled","disabled_runs")):assert want[key]==sum(r["status"]==status for r in rs)
    return dict(name=x["name"],step=step,atom_transfers=atoms,active_steps=steps,idle_steps=idle,events=len(events),mixed_steps=mixed,checkpoint_checked=cp_checked,state_sha=want["state_sha"])

def source_check(m,k,x):
    c=m["calendar"];s=m["static"];labels=c["labels"]
    acts={a[0]:(a[1],math.ceil(max(a[6],*(z[0] for z in a[5])))) for a in s["activities"]}
    intra={(h,d,p) for h,d,p,_ in c["laws"]}
    groups=k["arms"][1]["receipt"]["registry"]["groups"][:2]
    ods=[tuple(g["od"]) for g in groups]
    selected={};total=0;count=0;idx=0
    for h,hm,stationary in c["homes"]:
        o,oa=acts[labels[h]]
        for purpose,po,pr,t,support,external,ds in c["targets"]:
            assert support==40000 and not external
            for d,dm in ds:
                q=int(t)*int(hm)*int(dm)
                if not q:continue
                z,za=acts[labels[d]];cohort=idx+1;idx+=3;count+=1;total+=q
                if (o,z) in ods and (h,d,purpose) not in intra:
                    selected[f"c{cohort}"]=(q,ods.index((o,z)),int(c["profiles"][po][0][1])*HZ,int(c["profiles"][pr][0][1])*HZ,oa*HZ,za*HZ)
        idx+=stationary
    assert count==153036 and total*2==30000*Q
    assert len(selected)==6
    for p in x["people"]:
        q,j,out,home,oa,za=selected.pop(p["id"])
        assert p["q"]==q and p["class"]=="Bus"
        assert p["legs"]==[dict(rides=[4*j,4*j+1],release=out,access_in=oa,access_out=za,dwell_before=0),dict(rides=[4*j+2,4*j+3],release=home,access_in=za,access_out=oa,dwell_before=int(c["config"][3])*HZ)]
    assert not selected
    arcs={a:(o,d) for a,o,d in s["route_arcs"]};turns=set(map(tuple,s["allowed_turns"]))
    lengths={i:g[0] for i,g in zip(s["link_ids"],s["groups"])}
    for e in x["edges"]:
        l=lengths[e["id"]];assert e["original_length_bits"]==struct.unpack("<Q",struct.pack("<d",l))[0] and e["length_m"]==math.ceil(l/10)*10
        assert arcs[e["id"]]==(x["stops"][e["from"]],x["stops"][e["to"]])
    expected=[z for g in groups for z in g["connections"]]+k["arms"][1]["receipt"]["registry"]["freight_connections"][:4]
    assert len(x["trips"])==13
    for a,b in zip(x["trips"][:12],expected):
        path=[x["edges"][e]["id"] for e in a["path"]]
        assert path==b["path"] and all((u,v) in turns for u,v in zip(path,path[1:]))
        assert a["id"]==b["id"] and x["vehicle_ids"][a["vehicle"]]==b["vehicle"] and a["depart"]+x["absolute_start"]==b["depart"] and a["seats_q"]==b["seat_q"] and a["cargo_g"]==b["cargo_g"]
    bg=x["trips"][12];assert bg["id"]=="authored-empty-background-car" and bg["class"]=="Car" and bg["seats_q"]==0 and bg["path"]==x["trips"][0]["path"]
    demands={i:int(Decimal(str(kg))*1000) for i,_,kg in c["freight"]}
    assert len(demands)==234 and sum(demands.values())==1000000
    for o in x["cargo"]:assert demands[o["id"]]==o["grams"] and o["ready"]==57600*HZ
    assert sum(z["grams"] for z in x["cargo"])+x["original_cargo_unassessed_g"]==1000000
    assert 2*sum(z["q"] for z in x["people"])+x["original_bus_unassessed_trip_q"]==30000*Q
    return dict(source_cohorts=count,source_freight=len(demands),legal_selected_paths=12,original_edges=len(x["edges"]))

if __name__=="__main__":
    mp,kp,rp,cpdir=map(Path,sys.argv[1:])
    m=json.loads(mp.read_text());k=json.loads(kp.read_text());raw=json.loads(rp.read_text())
    assert sha(mp.read_bytes())=="2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3"
    assert sha(kp.read_bytes())=="a511ba481344f6dcaf27ff6f0517344a80ca4ddc386f942c29d44a76399c5fba"
    report=[]
    for i,row in enumerate(raw["network_rows"]):
        cp=cpdir/("small_inflight.json" if i==1 else "valley_inflight.json") if i in (1,8) else None
        report.append(oracle(row,cp))
    source=source_check(m,k,raw["network_rows"][8]["input"])
    result=dict(status="VERIFIED_SCOPED",representation="individual rank atoms, sparse absolute cumulative history, independent event evolution; exact idle skipping",arms=len(report),source=source,cases=report)
    for key in ("atom_transfers","active_steps","idle_steps","events","checkpoint_checked"):result[key]=sum(r[key] for r in report)
    print(json.dumps(result,indent=2))
