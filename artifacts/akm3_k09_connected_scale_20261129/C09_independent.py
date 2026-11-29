"""K09 independent source, identity, event, rank partition and cut audit.
No Rust calls for the reference checks. Full actual atom replay uses the already
independent K07 absolute-history oracle on the registered 1k case.
"""
import collections,hashlib,importlib.util,json,math,subprocess,sys
from fractions import Fraction as F
from pathlib import Path
Q=16_000_000_000;HZ=32;START=6*3600*HZ;END=14*3600*HZ;DWELL=3600*HZ
RANK={"Car":7680,"Bus":15360,"Truck":19200}
def sha(b):return hashlib.sha256(b).hexdigest()
def enc(x):return json.dumps(x,separators=(",",":"),ensure_ascii=False).encode()
def side(d):return d//8
def route(a,b):return [2*a]+([32+side(a)] if side(a)!=side(b) else [])+[2*b+1]
def raw_file(f):
 p=Path(f["compressed_path"]);b=p.read_bytes();assert sha(b)==f["compressed_sha256"] and len(b)==f["compressed_bytes"]
 r=subprocess.check_output(["zstd","-q","-d","-c",str(p)])
 assert sha(r)==f["raw_sha256"] and len(r)==f["raw_bytes"]
 return r
def source_audit(path):
 raw=path.read_bytes();assert sha(raw)=="2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3"
 m=json.loads(raw);c=m["calendar"];s=m["static"]
 home=sum(F(str(h[1])) for h in c["homes"]);assert home==100000
 masses=[F(0)]*3;rows=0
 for purpose,po,pr,total,support,external,ds in c["targets"]:
  assert not external
  total=F(str(total));support=F(str(support));dest=sum(F(str(z[1])) for z in ds)
  assert dest==support
  for j,mode in enumerate(c["modes"]):
   masses[j]+=2*total*home/F(str(c["config"][0]))*dest/support*F(str(mode[2]))
  rows+=2*sum(h[1]>0 for h in c["homes"])*sum(z[1]>0 for z in ds)*len(c["modes"])
 freight={i:int(F(str(kg))*1000) for i,_,kg in c["freight"]}
 assert masses==[72000,30000,18000] and len(freight)==234 and sum(freight.values())==1000000
 assert rows+len(freight)==918450 and len(s["route_arcs"])==1586
 veq=sum(m/F(str(c["modes"][j][3])) for j,m in enumerate(masses) if not c["modes"][j][4])+F(sum(freight.values()),1000)/F(str(c["config"][4]))
 assert veq==58801
 return freight,dict(source_calendar_legs=rows+len(freight),person_legs=list(map(int,masses)),vehicle_equivalent=int(veq),cargo_g=sum(freight.values()),source_links=len(s["route_arcs"]))
def check_partitions(x,state,totals,stats):
 trips=x["trips"];runs=state["runs"];intervals=collections.defaultdict(list)
 pending_rank=live_rank=0
 for edge,(q,p) in enumerate(zip(state["queues"],state["pending"])):
  a,b=totals[edge];n=0
  for pos,span in enumerate(q):
   r,lo,hi=span["owner"],span["lo"],span["hi"];assert runs[r]["status"]=="Active" and 0<=lo<hi<=RANK[trips[r]["class"]]
   n+=hi-lo;intervals[r].append((trips[r]["path"].index(edge)+1,pos,lo,hi));stats["span_checks"]+=1
  assert n==a-b and 0<=n<=1920*x["edges"][edge]["length_m"];live_rank+=n
  for pos,span in enumerate(p):
   r,lo,hi=span["owner"],span["lo"],span["hi"];assert runs[r]["status"]=="Active" and trips[r]["path"][0]==edge and 0<=lo<hi<=RANK[trips[r]["class"]]
   intervals[r].append((0,pos,lo,hi));pending_rank+=hi-lo;stats["span_checks"]+=1
 disp=delivered=0
 for r,(z,s) in enumerate(zip(trips,runs)):
  W=RANK[z["class"]];d=s["delivered"];v=intervals[r]
  if s["status"] in ("Active","Done"):
   disp+=W;delivered+=d;cursor=d
   for _,_,lo,hi in sorted(v,key=lambda p:(-p[0],p[1])):assert lo==cursor;cursor=hi
   assert cursor==W and (s["status"]=="Done")== (d==W)
  else:assert d==0 and not v and s["actual_depart"] is None
  stats["rank_partition_checks"]+=1
 assert disp==delivered+live_rank+pending_rank
 return dict(dispatched_rank=disp,delivered_rank=delivered,live_rank=live_rank,pending_rank=pending_rank)
def check_cut(x,s,runs,stats):
 t=s["tick"];assert len(s["road_totals"])==34
 for i,b in zip((32,33),s["bridges"]):
  a,z=s["road_totals"][i];closed=sum(max(0,min(t,j["until"])-j["from"]) for j in x["incidents"] if j["edge"]==i)
  bound=200*(t-closed);done=[r for r,(p,q) in enumerate(zip(x["trips"],runs)) if i in p["path"] and q["status"]=="Done"]
  rank=sum(RANK[x["trips"][r]["class"]] for r in done);origins={x["trips"][r]["from"] for r in done}
  assert b==dict(edge=x["edges"][i]["id"],entered_rank=a,exited_rank=z,gross_cut_upper_rank=bound,completed_crossing_runs=len(done),completed_crossing_rank=rank,distinct_completed_origin_districts=len(origins))
  assert 0<=rank<=z<=a<=bound
  stats["cut_checks"]+=1
def audit_arm(arm,freight,old_oracle,atom=False):
 name=arm["name"];raw=raw_file(arm["files"][name+".json"]);e=json.loads(raw);del raw
 plan=e["plan"];x=plan["road"];p=e["physical"];res=plan["residents"];trips=x["trips"];people=x["people"];cargo=x["cargo"];cfg=plan["config"];n=cfg["population"];dt=cfg["step"]
 assert x["absolute_start"]==START and x["horizon"]==END and p["tick"]==END
 assert len(res)==n and [r["id"] for r in res]==list(range(n))
 assert len(x["edges"])==34 and len(x["stops"])==18 and len(x["vehicle_ids"])==len(set(x["vehicle_ids"]))
 assert sha(enc([x["stops"],x["edges"]]))==plan["topology_sha256"]
 assert sha(enc(old_oracle.canonical_input(x)))==p["input_sha"]
 cnt=collections.Counter(r["mode"] for r in res);assert cnt==dict(Car=n*36//100,Bus=n*15//100,Walk=n*9//100,Stationary=n*40//100)
 assert collections.Counter(r["purpose"] for r in res)==dict(Work=n*40//100,School=n*5//100,Service=n*15//100,Stationary=n*40//100)
 stats=collections.Counter();owner_indices=set();walkmap={w["resident"]:w for w in e["walks"]}
 for r in res:
  h=r["id"]%16;assert r["home"]==h
  if r["mode"]=="Stationary":assert r["destination"] is None and r["road_person"] is None and r["depart"] is None;continue
  dest_side=1-side(h) if (r["id"]//16)%2==0 else side(h);d=dest_side*8+(h%8+1+(r["id"]//32)%7)%8;assert r["destination"]==d and d!=h
  assert r["depart"]%dt==r["return_requested"]%dt==0
  if r["mode"]=="Walk":
   assert r["road_person"] is None
   L=sum(x["edges"][j]["length_m"] for j in route(h,d));travel=math.ceil(F(L*5*HZ,7*dt))*dt+HZ;a=r["depart"];b=a+travel;c=max(r["return_requested"],b+DWELL)
   assert walkmap[r["id"]]==dict(resident=r["id"],outward_start=a,outward_arrive=b,home_start=c,home_arrive=c+travel,distance_m=L);stats["walk_checks"]+=1
  else:
   i=r["road_person"];assert i not in owner_indices;owner_indices.add(i);o=people[i]
   assert o["id"]==f'r{r["id"]:06d}' and o["class"]==r["mode"] and o["q"]==Q and len(o["legs"])==2
   a,b=[l["rides"][0] for l in o["legs"]];assert trips[a]["path"]==route(h,d) and trips[b]["path"]==route(d,h) and trips[a]["vehicle"]==trips[b]["vehicle"]
   assert trips[a]["depart"]==r["depart"] and trips[b]["depart"]==r["return_requested"]
   stats["road_owner_checks"]+=1
 assert owner_indices==set(range(len(people))) and len(walkmap)==cnt["Walk"]
 assert {c["id"]:c["grams"] for c in cargo}==freight
 for r in trips:
  path=r["path"];assert path==route(r["from"],r["to"]) and len(set(path))==len(path)
  assert all(x["edges"][a]["to"]==x["edges"][b]["from"] for a,b in zip(path,path[1:]))
  stats["path_checks"]+=1
 for a in range(16):
  for b in range(16):
   if a!=b:
    pa=route(a,b);assert x["edges"][pa[0]]["from"]==a and x["edges"][pa[-1]]["to"]==b
 # Independent event journal replay of physical vehicle location, manifest and actual activity clocks.
 riders=collections.defaultdict(list);loads=collections.defaultdict(list)
 for i,o in enumerate(people):
  for l in o["legs"]:
   for r in l["rides"]:riders[r].append(i)
 for i,c in enumerate(cargo):loads[c["run"]].append(i)
 rs=[dict(status="Planned",boarded=[],loaded=[],actual_depart=None,actual_arrival=None) for _ in trips]
 ps=[dict(leg=0,ride=0,phase={"Waiting":{"ready":max(0,o["legs"][0]["release"]+o["legs"][0]["access_in"]-START)}},completed=[]) for o in people]
 cs=["Waiting"]*len(cargo);vs=[dict(at=None,active=None,ready=0) for _ in x["vehicle_ids"]]
 for r in sorted(trips,key=lambda r:r["depart"]):
  v=vs[r["vehicle"]]
  if v["at"] is None:v["at"]=r["from"]
 evs=p["events"];assert all(a["tick"]<=b["tick"] for a,b in zip(evs,evs[1:]))
 expected_board={};expected_load={};j=0
 def event(ev):
  t=ev["tick"];r=ev["run"];i=ev["owner"];kind=ev["kind"];z=trips[r];s=rs[r];v=vs[z["vehicle"]]
  if kind=="Dispatch":
   assert t==z["depart"] and z["enabled"] and s["status"]=="Planned" and v["at"]==z["from"] and v["active"] is None and v["ready"]<=t
   vs[z["vehicle"]]=dict(at=None,active=r,ready=0);s["status"]="Active";s["actual_depart"]=t
   cap=z["seats_q"];expected=[]
   for a in riders[r]:
    o=people[a];st=ps[a];ph=st["phase"]
    if isinstance(ph,dict) and "Waiting" in ph and ph["Waiting"]["ready"]<=t and o["legs"][st["leg"]]["rides"][st["ride"]]==r and o["q"]<=cap:
     expected.append(a);cap-=o["q"]
   expected_board[r]=expected
   cap=z["cargo_g"];expected=[]
   for a in loads[r]:
    o=cargo[a]
    if cs[a]=="Waiting" and o["ready"]<=START+t and o["grams"]<=cap:expected.append(a);cap-=o["grams"]
   expected_load[r]=expected
  elif kind=="Cancelled":
   assert t==z["depart"] and s["status"]=="Planned" and (v["at"]!=z["from"] or v["active"] is not None or v["ready"]>t);s["status"]="Cancelled"
  elif kind=="Board":
   assert s["status"]=="Active" and s["actual_depart"]==t and i==expected_board[r][len(s["boarded"])]
   assert isinstance(ps[i]["phase"],dict) and "Waiting" in ps[i]["phase"];ps[i]["phase"]={"On":{"run":r}};s["boarded"].append(i)
  elif kind=="Load":
   assert s["status"]=="Active" and s["actual_depart"]==t and i==expected_load[r][len(s["loaded"])] and cs[i]=="Waiting"
   cs[i]={"On":{"run":r}};s["loaded"].append(i)
  elif kind=="Arrive":
   assert s["status"]=="Active" and s["actual_depart"]<t and v["active"]==r and s["boarded"]==expected_board[r] and s["loaded"]==expected_load[r]
   s["status"]="Done";s["actual_arrival"]=t;vs[z["vehicle"]]=dict(at=z["to"],active=None,ready=t+160)
  elif kind=="Alight":
   assert s["status"]=="Done" and s["actual_arrival"]==t and i in s["boarded"]
   a=ps[i];l=people[i]["legs"][a["leg"]];assert a["phase"]=={"On":{"run":r}} and l["rides"][a["ride"]]==r;a["ride"]+=1
   a["phase"]={"Egress":{"due":t+l["access_out"]}}
  elif kind=="LegComplete":
   a=ps[i];o=people[i];assert a["phase"]=={"Egress":{"due":t}} and o["legs"][a["leg"]]["rides"][-1]==r
   a["completed"].append(t);a["leg"]+=1;a["ride"]=0
   if a["leg"]==len(o["legs"]):a["phase"]="Done"
   else:
    l=o["legs"][a["leg"]];a["phase"]={"Waiting":{"ready":max(l["release"],START+t+max(1,l["dwell_before"]))+l["access_in"]-START}}
  elif kind=="Deliver":
   assert s["status"]=="Done" and s["actual_arrival"]==t and i in s["loaded"] and cs[i]=={"On":{"run":r}}
   cs[i]={"Delivered":{"tick":t}}
  else:raise AssertionError(kind)
  stats["events"]+=1
 for s in e["snapshots"]:
  cut=s["tick"];final=s["final_inclusive"]
  while j<len(evs):
   ev=evs[j];t=ev["tick"]
   if t>cut or t==cut and not final and ev["kind"] not in ("Arrive","Alight","Deliver"):break
   event(ev);j+=1
  md={k:dict(residents=0,requested_legs=0,scheduled_legs_before_cutoff=0,completed_legs=0,completed_chains=0,cross_bridge_completed_legs=0,waiting=0,moving=0,egress=0,done=0) for k in ("Car","Bus","Walk")}
  for r in res:
   m=r["mode"]
   if m=="Stationary":continue
   z=md[m];z["residents"]+=1;z["requested_legs"]+=2;z["scheduled_legs_before_cutoff"]+=int(r["depart"]<cut)+int(r["return_requested"]<cut)
   if m=="Walk":
    w=walkmap[r["id"]];done=lambda t:t<=cut if final else t<cut
    legs=int(done(w["outward_arrive"]))+int(done(w["home_arrive"]))
    phase="done" if legs==2 else "moving" if (w["outward_start"]<cut and not done(w["outward_arrive"])) or (w["home_start"]<cut and not done(w["home_arrive"])) else "waiting"
   else:
    a=ps[r["road_person"]];legs=len(a["completed"]);ph=a["phase"];phase={"Waiting":"waiting","On":"moving","Egress":"egress","Done":"done"}[ph if isinstance(ph,str) else next(iter(ph))]
   z[phase]+=1;z["completed_legs"]+=legs;z["completed_chains"]+=legs//2
   if side(r["home"])!=side(r["destination"]):z["cross_bridge_completed_legs"]+=legs
  assert s["modes"]==md and s["stationary"]==cnt["Stationary"]
  assert s["completed_runs"]==sum(a["status"]=="Done" for a in rs) and s["active_runs"]==sum(a["status"]=="Active" for a in rs) and s["cancelled_runs"]==sum(a["status"]=="Cancelled" for a in rs) and s["planned_runs"]==sum(a["status"]=="Planned" for a in rs)
  assert s["dispatched_rank"]==sum(RANK[z["class"]] for z,a in zip(trips,rs) if a["actual_depart"] is not None)
  assert s["dispatched_rank"]==s["delivered_rank"]+s["live_rank"]+s["pending_rank"]
  grams=collections.Counter()
  for z,a in zip(cargo,cs):grams[a if isinstance(a,str) else next(iter(a))]+=z["grams"]
  assert s["cargo_requested_g"]==1000000 and s["cargo_delivered_g"]==grams["Delivered"] and s["cargo_loaded_g"]==grams["On"] and s["cargo_waiting_g"]==grams["Waiting"]
  check_cut(x,s,rs,stats);stats["snapshot_checks"]+=1
 assert j==len(evs) and ps==p["people"] and cs==p["cargo"] and vs==p["vehicles"]
 for r,s in enumerate(rs):
  assert {k:v for k,v in p["runs"][r].items() if k!="delivered"}==s
  if s["status"] in ("Active","Done"):assert s["boarded"]==expected_board[r] and s["loaded"]==expected_load[r]
 assert check_partitions(x,p,p["road_totals"],stats)=={k:e["snapshots"][-1][k] for k in ("dispatched_rank","delivered_rank","live_rank","pending_rank")}
 assert e["snapshots"]==arm["summary"]["snapshots"] and p["state_sha"]==arm["summary"]["physical_sha256"] and p["state_sha"]==e["snapshots"][-1]["state_sha256"]
 # Full AM checkpoint state is independently checked against its rank and hash.
 cpname=name+"-am.json"
 if cpname in arm["files"]:
  env=json.loads(raw_file(arm["files"][cpname]));s=json.loads(env["payload"]);assert sha(env["payload"].encode())==env["payload_sha"]==e["snapshots"][0]["state_sha256"] and env["input_sha"]==p["input_sha"] and s["tick"]==4*3600*HZ
  totals=[[d["now"]["a"],d["now"]["b"]] for d in s["ds"]];assert totals==e["snapshots"][0]["road_totals"]
  assert check_partitions(x,s,totals,stats)=={k:e["snapshots"][0][k] for k in ("dispatched_rank","delivered_rank","live_rank","pending_rank")}
  assert s["cursor"]==sum(z["depart"]<s["tick"] for z in trips)
  for d,edge in zip(s["ds"],x["edges"]):
   f=edge["length_m"]*HZ//(10*dt);b=edge["length_m"]*HZ//(5*dt);assert (d["f"],d["b"],d["k"],d["c"],d["n"],len(d["hist"]))==(f,b,edge["length_m"]*1920,dt*200,s["tick"]//dt,max(f,b)+1)
  stats["checkpoint_checks"]+=1
 atom_report=None
 if atom:atom_report=old_oracle.oracle(dict(input=x,physical=p,work=e["work"]))
 return dict(name=name,checks=dict(stats),physical_sha=p["state_sha"],atom_reference=atom_report),[r["completed"] for r in p["people"]]
if __name__=="__main__":
 d=Path(sys.argv[1]);m=json.loads((d/"C07_matrix.json").read_text())
 src=Path("artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json")
 freight,source=source_audit(src)
 spec=importlib.util.spec_from_file_location("old_independent",Path("artifacts/akm3_k07_dynamic_carriers_20261129/C09_independent.py"));o=importlib.util.module_from_spec(spec);spec.loader.exec_module(o)
 results=[];times={};counts=collections.Counter()
 for a in m["arms"]:
  r,t=audit_arm(a,freight,o,atom=(a["name"]=="n1000-dt4-stress0"));results.append(r);counts.update(r["checks"])
  if a["summary"]["config"]["population"]==1000:times[a["name"]]=t
  print("VERIFIED",r["name"],r["checks"],file=sys.stderr,flush=True)
 a=times["n1000-dt4-stress0"];b=times["n1000-dt2-stress0"];diff=[abs(u-v) for r,s in zip(a,b) for u,v in zip(r,s)]
 assert len(diff)==1020 and all(len(r)==len(s)==2 for r,s in zip(a,b))
 result=dict(status="VERIFIED_SCOPED",source=source,arms=len(results),checks=dict(counts),cases=results,refinement=dict(matched_road_person_leg_times=len(diff),max_abs_tick_difference=max(diff),mean_abs_tick_difference=sum(diff)/len(diff),same_completion=True))
 print(json.dumps(result,indent=2))
