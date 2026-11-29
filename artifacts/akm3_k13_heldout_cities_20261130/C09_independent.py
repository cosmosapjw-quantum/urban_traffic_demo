"""Independent streaming K13 source/plan/state audit (ijson C backend).
It does not integrate the traffic dynamics; it checks all plan/state records.
"""
import collections as C
from contextlib import contextmanager
from fractions import Fraction as F
from functools import lru_cache
from itertools import zip_longest
import hashlib,json,math,struct,subprocess,sys
from pathlib import Path
import ijson
import numpy as np
Q=16000000000;H=32;DAY=86400*H
D=Path(sys.argv[1]);case=sys.argv[2];R=D/"runs"/case
M=D.parent/"akm3_k11_original_preflight_20261130/manifests"/(case+".dt10.json")
P=D/"plans"/(case+".json.zst")
def read(p):return json.loads(p.read_text())
def digest(p):
 with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def enc(v):return json.dumps(v,separators=(",",":"),ensure_ascii=False).encode()
@contextmanager
def stream(p,skip=0):
 with p.open("rb") as f:
  f.seek(skip);z=subprocess.Popen(["zstd","-q","-dc"],stdin=f,stdout=subprocess.PIPE)
  try:
   yield z.stdout
   while z.stdout.read(1<<20):pass
   assert z.wait()==0
  finally:
   z.stdout.close()
   if z.poll() is None:z.terminate();z.wait()
def items(p,key,skip=0):
 with stream(p,skip) as f:yield from ijson.items(f,key,use_float=True)
def one(p,key,skip=0):
 a=list(items(p,key,skip));assert len(a)==1,(key,len(a));return a[0]
def sha_state(p,want):
 with p.open("rb") as f:h=f.read(48)
 assert h[:8]==b"MFK13SZ1";n=struct.unpack("<Q",h[8:16])[0]
 assert 0<n<=2*1024**3 and p.stat().st_size<=512*1024**2
 z=hashlib.sha256();sz=0
 with stream(p,48) as f:
  while b:=f.read(1<<20):z.update(b);sz+=len(b)
 assert sz==n and z.digest()==h[16:] and z.hexdigest()==want["state_sha256"]
 return n
def sha_road(p,want):
 z=hashlib.sha256();marker=b'},"census":';found=False
 with stream(p) as f:
  assert f.read(8)==b'{"road":';tail=b""
  while b:=f.read(1<<20):
   data=tail+b
   at=data.find(marker)
   if at>=0:
    z.update(data[:at+1]);found=True;break
   tail=data[-len(marker):];z.update(data[:-len(marker)])
 assert found and z.hexdigest()==want
def stat(rows):
 if not rows:return None
 w=sum(rows.values());a=sorted(rows.items())
 def q(p):
  t=(p*w+99)//100;c=0
  for x,y in a:
   c+=y
   if c>=t:return x/H
 return dict(weight=w,weighted_mean_s=sum(x*y for x,y in a)/(w*H),weighted_p50_s=q(50),weighted_p95_s=q(95),max_s=a[-1][0]/H)
m=read(M);st=m["static"];cal=m["calendar"];probe=read(D/"plans"/(case+".json"));pr=probe["plan"];c=pr["census"]
assert digest(M)==pr["source_sha"] and digest(P)==probe["plan_archive_sha256"]
sha_road(P,pr["input_sha"])
ids=st["link_ids"];ei={v:i for i,v in enumerate(ids)};arcs={v:(a,b) for v,a,b in st["route_arcs"]}
nodes=sorted({v for a,b in arcs.values() for v in (a,b)});ni={v:i for i,v in enumerate(nodes)}
edges=[dict(id=v,from_=ni[arcs[v][0]],to=ni[arcs[v][1]]) for v in ids]
turns={(ei[a],ei[b]) for a,b in st["allowed_turns"]}
adj=[[] for _ in ids];starts=[[] for _ in nodes]
for i,e in enumerate(edges):starts[e["from_"]].append(i)
for a,b in turns:adj[a].append(b)
for a in starts+adj:a.sort(key=lambda i:ids[i])
@lru_cache(None)
def tree(o):
 pred={i:None for i in starts[o]};end={};q=C.deque(starts[o])
 while q:
  i=q.popleft();end.setdefault(edges[i]["to"],i)
  for j in adj[i]:
   if j not in pred:pred[j]=i;q.append(j)
 return pred,end
@lru_cache(None)
def route(o,d):
 if o==d:return None
 pred,end=tree(o)
 if d not in end:return None
 i=end[d];a=[]
 while i is not None:a.append(i);i=pred[i]
 return tuple(a[::-1])
def laws(step):
 z=[]
 for L,v,a,b,M,_ in st["groups"]:
  L,v,a,b,M=map(F,(L,v,a,b,M));dt=F(step,H)
  f=math.ceil(L/(v*dt));g=math.ceil(L/(5*dt))
  cc=min(math.floor(5*min(a,b)*dt*Q),math.floor(M*Q)//(f+g));assert cc>0
  z.append(dict(f=f,b=g,c=cc,k=cc*(f+g)))
 return z
ll=laws(4)
assert one(P,"road.stops")==nodes
pe=one(P,"road.edges")
for i,e in enumerate(pe):
 L=st["groups"][i][0];assert e=={"id":ids[i],"from":edges[i]["from_"],"to":edges[i]["to"],"length_m":math.ceil(L),"original_length_bits":struct.unpack("<Q",struct.pack("<d",L))[0]}
assert hashlib.sha256(enc([nodes,pe,sorted(turns)])).hexdigest()==pr["topology_sha"]
assert one(P,"road.weighted.link_laws")==ll
labels=cal["labels"];acts={a[0]:(a[1],ni[a[3]],math.ceil(max([a[6]]+[v[0] for v in a[5]]))) for a in st["activities"]}
block={v[0]:v[1] for v in acts.values()};intra={tuple(a[:3]) for a in cal["laws"]}
def cohorts():
 idx=0
 for h,hm,stationary in cal["homes"]:
  ob,o,ac=acts[labels[h]]
  for purpose,po,pr0,total,support,external,ds in cal["targets"]:
   assert support==40000 and not external
   w=tuple(map(int,cal["profiles"][po][0][:2]));v=tuple(map(int,cal["profiles"][pr0][0][:2]))
   for d,dm in ds:
    n=int(total)*int(hm)*int(dm)
    if not n:continue
    db,j,dc=acts[labels[d]]
    yield (idx,n,ob,db,o,j,ac,dc,w,v,(h,d,purpose) in intra)
    idx+=3
  idx+=stationary
dwell=int(cal["config"][3]);count=C.Counter();group_mass=C.Counter();group_admit={}
for i,n,ob,db,o,j,ac,dc,w,v,is_intra in cohorts():
 count["positive"]+=1;assert n*12%5==n*3%5==0
 count["source_bus_q"]+=2*n;count["source_car_q"]+=2*n*12//5;count["source_noncar_q"]+=2*n*3//5
 if not is_intra and ob!=db:
  od=(ob,db);group_mass[od]+=n
  admitted=w[1]+ac<=43200 and max(v[1],43200+3600+dc+dwell)+dc<=75600 and 75600+3600+ac<=86400
  group_admit[od]=group_admit.get(od,True) and admitted
assert 6*count["positive"]+len(cal["freight"])==c["source_calendar_legs"]
assert all(count[k]==c[k] for k in ["source_bus_q","source_car_q","source_noncar_q"])
cost=dict(st["route_costs"]);reasons=C.Counter();selected=[];groups=[];rejected=[]
def pc(p):return sum(cost[ids[i]] for i in p)
for od,n in sorted(group_mass.items(),key=lambda x:(-min(x[1],40*Q),x[0])):
 if len(selected)==12:break
 a,b=od
 if not group_admit[od]:reasons["TIME_WINDOW_NOT_ADMITTED"]+=1;continue
 p=route(block[a],block[b]);h=route(block[b],block[a])
 if p is None:reasons["NO_FORWARD_LEGAL_PATH"]+=1;continue
 if h is None:reasons["NO_RETURN_LEGAL_PATH"]+=1;continue
 if pc(p)>3600 or pc(h)>3600:reasons["NOMINAL_ROUTE_COST_EXCEEDS_AUTHORED_DURATION"]+=1;continue
 reasons["ADMITTED"]+=1;selected.append(od)
 j=len(selected);prefix=f"k06-g{j:02}"
 for hub,node in sorted(block.items()):
  if hub in od:continue
  a0=next((k+1 for k,e in enumerate(p[:-1]) if edges[e]["to"]==node),None)
  b0=next((k+1 for k,e in enumerate(h[:-1]) if edges[e]["to"]==node),None)
  if a0 is None or b0 is None:continue
  pp=[p[:a0],p[a0:],h[:b0],h[b0:]]
  if any(pc(z)>1800 for z in pp):continue
  ee=[(a,hub),(hub,b),(b,hub),(hub,a)]
  cons=[]
  for k,(z,(u,v),dep) in enumerate(zip(pp,ee,[43200,45060,75600,77460])):
   cons.append(dict(id=f"{prefix}-{k}",vehicle=prefix+("-A" if k in (0,3) else "-B"),from_=u,to=v,depart=dep*H,scheduled_arrive=(dep+1800)*H,arrive=(dep+1800)*H+846,seat_q=40*Q,cargo_g=0,path=[ids[i] for i in z]))
  for a1 in cons:a1["from"]=a1.pop("from_")
  groups.append(dict(od=list(od),hub=hub,connections=cons));break
 else:rejected.append(list(od))
rg=pr["heldout_registry"]
assert len(group_mass)==rg["positive_interzonal_groups"] and dict(reasons)==rg["considered_decisions"] and len(selected)==rg["selected_before_split"]
assert groups==rg["groups"],"independent same-policy registry"
assert rejected==[a["od"] for a in rg["split_rejected"]]
assert hashlib.sha256(enc(rg)).hexdigest()==pr["registry_sha256"]
del group_mass,group_admit
def rep(i,w,salt):return (w[0]+(i*2654435761+salt*104729)%(w[1]-w[0]))*H
def cars():
 for i,n,ob,db,o,j,ac,dc,w,v,is_intra in cohorts():
  q=n*12//5
  if is_intra:continue
  p,h=route(o,j),route(j,o)
  if p is None or h is None:continue
  yield i,q,p,h,rep(i+1,w,1),rep(i+1,v,2),ac*H,dc*H
def trip(id,vehicle,k,p,dep,seats,cargo):
 return dict(id=id,vehicle=vehicle,**{"class":k},path=list(p),from_=edges[p[0]]["from_"],to=edges[p[-1]]["to"],depart=dep,seats_q=seats,cargo_g=cargo,enabled=True)
bus_ride={};freight=[];veh=[];bus_members=C.defaultdict(list);ncar=c["car_cohorts"]
def trips_expected():
 for vi,(i,q,p,h,dep,back,ac,dc) in enumerate(cars()):
  vid=f"c{i}";veh.append("weighted-car-"+vid)
  yield trip(vid+"-out",vi,"Car",p,dep+ac,q,0),4*q
  yield trip(vid+"-home",vi,"Car",h,back+dc,q,0),4*q
 assert len(veh)==ncar
 declared=dict(st["corridor_routes"])
 for id,a,b,t,seats,_ in sorted(st["corridors"],key=lambda x:((x[1],x[2]),x[3])):
  p=tuple(ei[i] for i in declared[id]);vi=len(veh);veh.append("original-bus-"+id)
  yield trip(id,vi,"Bus",p,int(t)*H,int(seats)*Q,0),12*Q
 i=2*ncar+24
 for g in groups:
  fleet={};rr=[]
  for t in g["connections"]:
   name=t["vehicle"]
   if name not in fleet:fleet[name]=len(veh);veh.append(name)
   p=tuple(ei[e] for e in t["path"])
   yield trip(t["id"],fleet[name],"Bus",p,t["depart"],t["seat_q"],0),12*Q
   rr.append(i);i+=1
  bus_ride[tuple(g["od"])]=rr
 depot=block[st["depot_block_id"]]
 for j,(id,a,kg) in enumerate(cal["freight"]):
  g=round(1000*kg);p=route(depot,acts[labels[a]][1])
  count["source_cargo_g"]+=g
  if p is None:count["cargo_unassessed_g"]+=g;count["cargo_unassessed_rows"]+=1;continue
  vi=len(veh);veh.append("weighted-truck-"+id);dep=rep(j,(32400,36000) if j%5<3 else (54000,57600),3)
  freight.append(dict(id=id,grams=g,run=i,ready=dep));count["cargo_supported_g"]+=g
  yield trip(id,vi,"Truck",p,dep,0,g),g*(Q//100000)
  i+=1
N=pr["runs"];O=pr["person_cohorts"];V=pr["carrier_groups"]
typ=np.dtype([("class","u1"),("vehicle","u4"),("src","u2"),("dst","u2"),("depart","u4"),("rank","u8"),("seat","u8"),("cargo","u8"),("lower","u4")])
tr=np.empty(N,dtype=typ);CL={"Car":0,"Bus":1,"Truck":2};names=["car","bus","truck"]
for j,(a,b) in enumerate(zip_longest(items(P,"road.trips.item"),trips_expected())):
 assert a is not None and b is not None and j<N
 t,w=b;t["from"]=t.pop("from_")
 assert a==t,(j,a["id"],t["id"])
 path=t["path"];assert len(path)==len(set(path)) and all(z in turns for z in zip(path,path[1:]))
 tr[j]=(CL[t["class"]],t["vehicle"],t["from"],t["to"],t["depart"],w,t["seats_q"],t["cargo_g"],sum(ll[i]["f"] for i in path)*4)
assert j+1==N and len(veh)==V
for j,(a,b) in enumerate(zip_longest(items(P,"road.vehicle_ids.item"),veh)):assert a==b
for j,(a,b) in enumerate(zip_longest(items(P,"road.weighted.run_ranks.item"),tr["rank"])):assert a==int(b)
assert list(items(P,"road.cargo.item"))==freight
del veh
print(case,"all trips and graph exact",N,flush=True)
def leg(r,t,a,b,d):return dict(rides=r,release=t,access_in=a,access_out=b,dwell_before=d)
def owners_expected():
 for j,(i,q,p,h,t,u,ac,dc) in enumerate(cars()):
  yield dict(id=f"c{i}",**{"class":"Car"},q=q,legs=[leg([2*j],t,ac,dc,0),leg([2*j+1],u,dc,ac,dwell*H)])
 for i,n,ob,db,o,j,ac,dc,w,v,is_intra in cohorts():
  q=n*12//5
  if is_intra:count["car_intrazonal_q"]+=2*q
  elif route(o,j) is None or route(j,o) is None:count["car_no_route_q"]+=2*q
  else:count["car_supported_q"]+=2*q;count["car_cohorts"]+=1
  if not is_intra and (ob,db) in bus_ride:bus_members[(ob,db)].append((i,n,ac,dc,w,v))
 for od,rr in bus_ride.items():
  for i,n,ac,dc,w,v in bus_members[od]:
   count["bus_supported_q"]+=2*n;count["bus_cohorts"]+=1
   yield dict(id=f"c{i+1}",**{"class":"Bus"},q=n,legs=[leg(rr[:2],w[1]*H,ac*H,dc*H,0),leg(rr[2:],v[1]*H,dc*H,ac*H,dwell*H)])
owner=np.empty(O,dtype=[("class","u1"),("q","u8"),("rides","i4",(4,)),("release","u4",(2,)),("in","u4",(2,)),("out","u4",(2,)),("dwell","u4",(2,))])
for j,(a,b) in enumerate(zip_longest(items(P,"road.people.item"),owners_expected())):
 assert a==b and a is not None and j<O,(j,"owner mismatch")
 legs=a["legs"];rs=[r for l in legs for r in l["rides"]]
 owner[j]=(CL[a["class"]],a["q"],(rs+[-1]*4)[:4],[l["release"] for l in legs],[l["access_in"] for l in legs],[l["access_out"] for l in legs],[l["dwell_before"] for l in legs])
assert j+1==O
count["car_unassessed_q"]=count["car_intrazonal_q"]+count["car_no_route_q"]
count["bus_unassessed_q"]=count["source_bus_q"]-count["bus_supported_q"]
count["noncar_unassessed_q"]=count["source_noncar_q"]
for k,v in count.items():
 if k!="positive":assert c[k]==v,(k,c[k],v)
for k in ["bus_cohorts","bus_supported_q","cargo_unassessed_rows","cargo_unassessed_g"]:assert c[k]==count[k]
assert c["original_empty_bus_runs"]==24 and c["alternative_bus_runs"]==4*len(groups)
print(case,"all owners and original census exact",O,flush=True)
r=read(R/"RECEIPT.json")
if r["status"]!="VERIFIED_SCOPED_FULL_DAY":
 out=dict(status="PLAN_VERIFIED_EXECUTION_BLOCKED",case=case,source_census=dict(count),failure=r.get("failure"));(D/f"C09_{case}.json").write_text(json.dumps(out,indent=2)+"\n");sys.exit(0)
f=r["full"];last=f["phases"][-1];l=r["terminal_ledger"]
cp=R/"full.bin"
if not cp.exists():
 rec=next(a for a in read(D/"C07_checkpoint_files.json")[case] if a["name"]=="full.bin")
 cp=Path(sys.argv[3]);assert not cp.exists()
 with cp.open("xb") as g:
  for p0 in rec["parts"]:
   with Path(p0).open("rb") as h:
    while b:=h.read(1<<20):g.write(b)
 assert digest(cp)==rec["sha256"]
assert digest(cp)==f["checkpoint_sha256"];canonical=sha_state(cp,last)
assert one(cp,"tick",48)==DAY and one(cp,"input_sha",48)==pr["input_sha"]
# All registered terminal state records independently checked; residuals are retained.
status=np.empty(N,dtype="u1");arrival=np.zeros(N,dtype="u4");depart=np.zeros(N,dtype="u4");delivered=np.zeros(N,dtype="u8")
boarded=np.zeros((O,4),dtype="bool");active_owner={};active_vehicle={};loaded=set();run_counts=C.defaultdict(C.Counter);run_ranks=C.defaultdict(C.Counter)
states=["Planned","Active","Done","Cancelled","Disabled"];ct=C.defaultdict(C.Counter);delay=C.defaultdict(C.Counter)
for j,z in enumerate(items(cp,"runs.item",48)):
 t=tr[j];k=names[int(t["class"])];w=int(t["rank"]);ss=z["status"];a=states.index(ss);status[j]=a;run_counts[k][ss.lower()]+=1;run_ranks[k][ss.lower()]+=w
 d=z["delivered"];delivered[j]=d;assert 0<=d<=w and a!=0
 if a in (1,2):
  assert z["actual_depart"]==int(t["depart"]);depart[j]=z["actual_depart"]
  if a==2:
   assert d==w and depart[j]<z["actual_arrival"]<=DAY;arrival[j]=z["actual_arrival"]
   dt=int(arrival[j])-int(depart[j]);assert dt>=int(t["lower"])
   ct[k][dt]+=w;delay[k][dt-int(t["lower"])]+=w
  else:
   assert d<w and z["actual_arrival"] is None
   vi=int(t["vehicle"]);assert vi not in active_vehicle;active_vehicle[vi]=j
 else:assert d==0 and z["actual_depart"] is None and z["actual_arrival"] is None and not z["boarded"] and not z["loaded"]
 ssq=0;ccg=0
 for i in z["boarded"]:
  ix=np.flatnonzero(owner[i]["rides"]==j);assert len(ix)==1 and not boarded[i,ix[0]]
  boarded[i,ix[0]]=True;ssq+=int(owner[i]["q"])
  if a==1:assert i not in active_owner;active_owner[i]=j
 for i in z["loaded"]:
  assert freight[i]["run"]==j;ccg+=freight[i]["grams"]
  if a==1:assert i not in loaded;loaded.add(i)
 assert ssq<=int(t["seat"]) and ccg<=int(t["cargo"])
assert j+1==N
for k,v in l["carrier_by_class"].items():
 for s0 in states:assert v["run_counts"][s0.lower()]==run_counts[k][s0.lower()] and v["declared_run_rank_by_status"][s0.lower()]==run_ranks[k][s0.lower()]
 assert v["delivered_rank"]==sum(int(d) for d,t in zip(delivered,tr) if names[int(t["class"])]==k)
print(case,"all carrier state and actual free-delay lower bounds",N,flush=True)
# Validate exact final queues and rank intervals, including active residual.
ds=one(cp,"ds",48);queues=one(cp,"queues",48);pending=one(cp,"pending",48)
assert len(ds)==len(queues)==len(pending)==len(ids)
ints=C.defaultdict(list);live=pen=entered=exited=0
for j,(z,q,p,law) in enumerate(zip(ds,queues,pending,ll)):
 assert all(z[k]==law[k] for k in law) and z["n"]==DAY//4
 hist=z["hist"];assert len(hist)==max(law["f"],law["b"])+1 and hist[z["n"]%len(hist)]==z["now"]
 prev=None
 for i in range(max(0,z["n"]-len(hist)+1),z["n"]+1):
  y=hist[i%len(hist)];assert 0<=y["a"]-y["b"]<=law["k"]
  if prev:assert 0<=y["a"]-prev["a"]<=law["c"] and 0<=y["b"]-prev["b"]<=law["c"]
  prev=y
 a,b=z["now"]["a"],z["now"]["b"];entered+=a;exited+=b
 assert a-b==sum(z["hi"]-z["lo"] for z in q);live+=a-b;pen+=sum(z["hi"]-z["lo"] for z in p)
 for is_pending,qq in [(False,q),(True,p)]:
  for k,z in enumerate(qq):
   i=z["owner"];assert status[i]==1 and 0<=z["lo"]<z["hi"]<=int(tr[i]["rank"])
   ints[i].append((j,is_pending,k,z["lo"],z["hi"]))
# Retrieve actual paths for active runs only if needed.
if ints:
 for i,t in enumerate(items(P,"road.trips.item")):
  if i not in ints:continue
  path=t["path"];a=int(delivered[i])
  rows=[]
  for j,p,k,lo,hi in ints[i]:
   assert j in path and (not p or path[0]==j);rows.append((0 if p else path.index(j)+1,k,lo,hi))
  for _,_,lo,hi in sorted(rows,key=lambda z:(-z[0],z[1])):assert lo==a;a=hi
  assert a==int(tr[i]["rank"])
assert set(ints)==set(np.flatnonzero(status==1))
dispatched=sum(int(w) for w,s0 in zip(tr["rank"],status) if s0 in (1,2));done=sum(map(int,delivered))
assert dispatched==done+live+pen and entered-exited==live
assert l["rank"]==dict(dispatched=dispatched,delivered=done,live=live,pending=pen)
assert last["rank"]==dict(dispatched=dispatched,delivered=done,live=live,pending=pen,road_entered=entered,road_exited=exited)
reason=("completed","active_onboard","active_egress","pending_first","pending_transfer","unreleased_future","unreleased_parent","unreleased_access_dwell")
mode=C.defaultdict(C.Counter);rec=C.defaultdict(C.Counter);chain=C.Counter();tm=C.defaultdict(C.Counter);completed_count=0
for i,z in enumerate(items(cp,"people.item",48)):
 o=owner[i];k=names[int(o["class"])];q=int(o["q"]);rr=[int(v) for v in o["rides"] if v>=0];parts=[rr[:1],rr[1:]] if len(rr)==2 else [rr[:2],rr[2:]]
 cc=z["completed"];ph=z["phase"] if isinstance(z["phase"],str) else next(iter(z["phase"]))
 assert len(cc)==z["leg"]<=2 and (ph=="Done")== (len(cc)==2)
 assert (ph=="On")== (i in active_owner)
 if ph=="On":assert z["phase"]["On"]["run"]==active_owner[i]
 for j,rides in enumerate(parts):
  if j<len(cc):
   b="completed";completed_count+=1
   ready=max(int(o["release"][j]),cc[j-1]+int(o["dwell"][j]) if j else 0)+int(o["in"][j])
   assert int(depart[rides[0]])>=ready
   for x in rides:assert status[x]==2 and boarded[i,list(o["rides"]).index(x)]
   assert all(int(depart[y])>=int(arrival[x])+5*H for x,y in zip(rides,rides[1:]))
   assert cc[j]==int(arrival[rides[-1]])+int(o["out"][j])<=DAY
   tm[k][cc[j]-int(o["release"][j])]+=q
  elif j>z["leg"]:b="unreleased_future" if int(o["release"][j])>=DAY else "unreleased_parent"
  elif ph=="On":b="active_onboard"
  elif ph=="Egress":b="active_egress"
  else:
   assert ph=="Waiting"
   b="pending_transfer" if z["ride"] else "unreleased_future" if int(o["release"][j])>=DAY else "unreleased_access_dwell" if z["phase"]["Waiting"]["ready"]>DAY else "pending_first"
  mode[k][b]+=q;rec[k][b]+=1
 if len(cc)==2:chain[k]+=q
assert i+1==O
for k in ("car","bus","noncar"):
 a=l["person_by_mode"][k]
 assert a["reason_q"]=={s0:mode[k][s0] for s0 in reason} and a["supported_leg_records"]=={s0:rec[k][s0] for s0 in reason} and a["completed_chain_q"]==chain[k]
 assert a["source_q"]==count["source_"+k+"_q"] and a["unsupported_q"]==count[k+"_unassessed_q"]
 assert a["supported_q"]==sum(mode[k].values())==a["source_q"]-a["unsupported_q"]
for reason0 in reason:
 assert l["person_total"]["reason_q"][reason0]==sum(mode[k][reason0] for k in ("car","bus","noncar"))
for key in ("source_q","supported_q","unsupported_q","completed_q","active_q","pending_q","unreleased_q"):
 assert l["person_total"][key]==sum(l["person_by_mode"][k][key] for k in ("car","bus","noncar"))
assert last["source_unassessed_q"]=={k:count[k+"_unassessed_q"] for k in ("car","bus","noncar")}
assert l["cargo"]["source_g"]==count["source_cargo_g"] and l["cargo"]["supported_g"]==count["cargo_supported_g"] and l["cargo"]["unsupported_g"]==count["cargo_unassessed_g"]
assert all(v==0 for v in (l["person_total"]["active_q"],l["person_total"]["pending_q"],l["person_total"]["unreleased_q"]))
print(case,"all terminal owner obligations exact",completed_count,flush=True)
cg=C.Counter();cr=C.Counter()
for i,z in enumerate(items(cp,"cargo.item",48)):
 o=freight[i];ph=z if isinstance(z,str) else next(iter(z));b="completed" if ph=="Delivered" else "active" if ph=="On" else "unreleased" if o["ready"]>DAY else "pending"
 if ph=="Delivered":assert z["Delivered"]["tick"]==int(arrival[o["run"]])
 assert (ph=="On")== (i in loaded);cg[b]+=o["grams"];cr[b]+=1
assert l["cargo"]["mass_g"]=={b:cg[b] for b in ("completed","active","pending","unreleased")} and l["cargo"]["supported_rows"]=={b:cr[b] for b in ("completed","active","pending","unreleased")}
for i,z in enumerate(items(cp,"vehicles.item",48)):
 assert z["active"]==active_vehicle.get(i) and ((z["active"] is None)!=(z["at"] is None))
assert i+1==V and l["vehicle_groups"]==dict(total=V,active=len(active_vehicle),parked=V-len(active_vehicle))
events=C.Counter();prev=0
for e in items(cp,"events.item",48):
 t=e["tick"];i=e["run"];kind=e["kind"];assert prev<=t<=DAY and 0<=i<N;prev=t;events[kind]+=1
 if kind=="Arrive":assert t==int(arrival[i])
 if kind=="Dispatch":assert t==int(depart[i])
 if kind in ("Board","Alight","LegComplete"):assert 0<=e["owner"]<O
assert sum(events.values())==last["events"] and events["Dispatch"]==sum(run_counts[k]["active"]+run_counts[k]["done"] for k in names) and events["Arrive"]==sum(run_counts[k]["done"] for k in names) and events["LegComplete"]==completed_count
out=dict(status="PASS",case=case,scope="independent streaming source/graph/registry/plan and terminal state audit, not dynamics integration",source_census=dict(count),routes=N,owners=O,events=sum(events.values()),event_counts=dict(events),ring_entries=sum(len(d["hist"]) for d in ds),canonical_bytes=canonical,terminal_ledger_exact=True,rank=l["rank"],person_times_conditional_completed={k:stat(v) for k,v in tm.items()},carrier_times_conditional_completed={k:stat(v) for k,v in ct.items()},carrier_excess_over_discrete_free_delay_lower_bound={k:stat(v) for k,v in delay.items()},independent_dynamics=False)
(D/f"C09_{case}.json").write_text(json.dumps(out,indent=2)+"\n")
print(case,"INDEPENDENT_PASS",json.dumps(out,sort_keys=True),flush=True)
