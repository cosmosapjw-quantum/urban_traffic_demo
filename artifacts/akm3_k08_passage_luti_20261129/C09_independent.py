"""Independent K08 oracle: individual rank atoms, full absolute cumulative histories,
explicit legal suffix enumeration, finite-information filtration, stock transitions.
No native backend calls, no use of recorded route choices to drive the oracle.
Usage: python3 C09_independent.py K08_MATRIX
"""
import collections,copy,hashlib,json,math,sys
from pathlib import Path
Q=16_000_000_000;HZ=32;RANK=7680;CHANGE=160
XY={"O":(0.,0.),"X":(40.,0.),"A":(60.,0.),"D":(80.,0.),"Z":(40.,-40.),"B":(60.,50.)}
MEASURE="completed last-rank link passage seconds"
def enc(x):return json.dumps(x,separators=(",",":"),ensure_ascii=False).encode()
def sha(x):return hashlib.sha256(enc(x)).hexdigest()
def order(x,keys):return {k:x[k] for k in keys.split()}
def near(a,b):assert math.isclose(a,b,rel_tol=2e-13,abs_tol=2e-13),(a,b)
def canonical_input(x):
 y=order(x,"name absolute_start horizon step stops edges vehicle_ids trips people cargo incidents original_source_sha256 original_registry_sha256 original_bus_unassessed_trip_q original_cargo_unassessed_g")
 y["edges"]=[order(a,"id from to length_m original_length_bits") for a in y["edges"]]
 y["trips"]=[order(a,"id vehicle class path from to depart seats_q cargo_g enabled") for a in y["trips"]]
 y["people"]=[dict(id=p["id"],**{"class":p["class"]},q=p["q"],legs=[order(l,"rides release access_in access_out dwell_before") for l in p["legs"]]) for p in y["people"]]
 y["cargo"]=[order(c,"id grams run ready") for c in y["cargo"]]
 y["incidents"]=[order(c,"edge from until") for c in y["incidents"]]
 return y
def graph_hash(x,turns,version):
 es=[dict(id=e["id"],tail=x["stops"][e["from"]],head=x["stops"][e["to"]],length_m=float(e["length_m"]),toll_units=0.) for e in x["edges"]]
 return sha([version,sorted(es,key=lambda e:e["id"]),sorted([x["edges"][a]["id"],x["edges"][b]["id"]] for a,b in turns)])
def oracle(e):
 x=copy.deepcopy(e["input"]);trips=x["trips"];people=x["people"];edges=x["edges"];stops=x["stops"];cfg=e["config"];turns={tuple(z) for z in e["turns"]};n=len(edges);dt=x["step"];H=x["horizon"];steps=H//dt
 assert dt==4 and H==260*HZ and not x["cargo"] and x["absolute_start"]==0
 gh=graph_hash(x,turns,e["version"]);assert gh==e["graph_id"],(gh,e["graph_id"])
 assert len(people)==len(e["residents"]) and len(trips)==2*len(people)
 fs=[z["length_m"]*HZ//(10*dt) for z in edges];bs=[z["length_m"]*HZ//(5*dt) for z in edges];ks=[z["length_m"]*1920 for z in edges];cap=200*dt
 A=[[0] for _ in edges];B=[[0] for _ in edges];q=[collections.deque() for _ in edges];pending=[collections.deque() for _ in edges]
 schedule=collections.defaultdict(list)
 for r,z in enumerate(trips):schedule[z["depart"]].append(r)
 paths=[list(z["path"]) for z in trips]
 rs=[dict(status="Planned",delivered=0,boarded=[],loaded=[],actual_depart=None,actual_arrival=None) for _ in trips]
 ps=[dict(leg=0,ride=0,phase={"Waiting":{"ready":p["legs"][0]["release"]+p["legs"][0]["access_in"]}},completed=[]) for p in people]
 vs=[dict(at=trips[2*i]["from"],active=None,ready=0) for i in range(len(people))]
 entries={};passages=[];reports=[];choices=[];changes=[];events=[];seen=set();atom_count=0;choice_checks=0;visibility_checks=0
 def event(t,k,r,o=None):events.append(dict(tick=t,kind=k,run=r,owner=o))
 def settle(t):
  for i,(p,s) in enumerate(zip(people,ps)):
   ph=s["phase"]
   if not isinstance(ph,dict) or "Egress" not in ph or ph["Egress"]["due"]>t:continue
   assert ph["Egress"]["due"]==t
   l=p["legs"][s["leg"]];r=l["rides"][-1];s["completed"].append(t);s["leg"]+=1;s["ride"]=0
   if s["leg"]==len(p["legs"]):s["phase"]="Done"
   else:
    l=p["legs"][s["leg"]];s["phase"]={"Waiting":{"ready":max(l["release"],t+max(1,l["dwell_before"]))+l["access_in"]}}
   event(t,"LegComplete",r,i)
 def choose(r,j,t,old):
  nonlocal choice_checks,visibility_checks
  if cfg["information"]=="Fixed" or stops[edges[j]["to"]]!="X" or not trips[r]["id"].endswith("-out") or trips[r]["id"]=="r000-out":return old
  now=t/HZ;radius=5 if cfg["information"]=="Narrow" else 1000
  actual=e["choices"][len(choices)];assert (actual["run"],actual["edge"],actual["tick"],actual["prior_path"])==(r,j,t,old)
  snap=actual["observation"];assert snap["time_s"]==now and snap["decision"]=="en_route";visible=0;costs=[]
  for k,l in enumerate(edges):
   best=None
   for p in passages: # committed passages only, including earlier completed step
    if p["edge"]!=k:continue
    stamp=p["exited"]/HZ;d=math.dist(XY["X"],XY[stops[l["to"]]])
    delivered=stamp+2+d/100
    if d<=radius and delivered<=now and now-stamp<=180:
     if best is None or p["exited"]>best[0]["exited"]:best=(p,delivered)
   o=snap["costs"][k]
   assert o["key"]==dict(kind="link",id=l["id"],**{"class":"car"}) and o["measure"]==MEASURE
   if best:
    p,delivered=best;visible+=1;sec=(p["exited"]-p["entered"])/HZ
    assert o["source"]=="tail-report:completed_K08_tail" and o["version"]==gh and o["population"]==trips[p["run"]]["id"]
    near(o["stamp_s"],p["exited"]/HZ);near(o["age_s"],now-p["exited"]/HZ);near(o["delivered_s"],delivered)
   else:
    sec=l["length_m"]/10
    assert o["source"]=="DECLARED_PRIOR" and o["version"]==gh+":declared-free"
    assert all(o[a] is None for a in ("stamp_s","age_s","delivered_s","population"))
   near(o["seconds"],sec);costs.append(sec);visibility_checks+=1
  near(snap["coverage_fraction"],visible/n)
  pos=old.index(j);prefix=old[:pos+1];blocked={edges[prefix[0]]["from"],*(edges[k]["to"] for k in prefix)}
  # Enumerate every simple legal suffix; only two possible routes on this graph.
  options=[]
  def dfs(last,tail,used,suffix):
   if tail==trips[r]["to"]:options.append(suffix);return
   for a,b in sorted(turns):
    if a==last and edges[b]["from"]==tail and edges[b]["to"] not in used:
     dfs(b,edges[b]["to"],used|{edges[b]["to"]},suffix+[b])
  dfs(j,edges[j]["to"],blocked,[])
  options.sort(key=lambda p:(sum(costs[k] for k in p),tuple(edges[k]["id"] for k in p)))
  options=options[:3];assert options
  count=collections.Counter(k for path in options for k in path)
  sizes=[sum(edges[k]["length_m"]/count[k] for k in p)/sum(edges[k]["length_m"] for k in p) for p in options]
  gs=[sum(costs[k] for k in p) for p in options];logs=[-(c-min(gs))+math.log(s) for c,s in zip(gs,sizes)]
  weights=[math.exp(z-max(logs)) for z in logs];prob=[v/sum(weights) for v in weights]
  alternatives=actual["decision"]["alternatives"];assert len(alternatives)==len(options)
  for p,g,s,pr,a in zip(options,gs,sizes,prob,alternatives):
   assert a["suffix"]==[edges[k]["id"] for k in p] and a["commitment"]==dict(graph_id=gh,links=[edges[k]["id"] for k in prefix+p],position=pos)
   near(a["generalized_cost_s"],g);near(a["travel_time_s"],g);near(a["path_size"],s);near(a["probability"],pr)
   near(a["length_m"],sum(edges[k]["length_m"] for k in prefix+p))
  cumul=0;selected=options[-1]
  for p,pr in zip(options,prob):
   cumul+=pr
   if cumul>=.5:selected=p;break
  new=prefix+selected;assert actual["quantile"]==.5 and actual["selected"]==new
  choices.append((r,j,t));choice_checks+=1
  if new!=old:changes.append(dict(run=r,edge=j,tick=t,old=old.copy(),new=new.copy(),whole_rank=RANK))
  return new
 for nstep in range(steps):
  t=nstep*dt;end=t+dt;settle(t)
  for r in schedule.get(t,[]):
   z=trips[r];v=vs[z["vehicle"]];state=rs[r]
   if not z["enabled"]:state["status"]="Disabled";event(t,"Disabled",r);continue
   if v["at"]!=z["from"] or v["active"] is not None or v["ready"]>t:
    state["status"]="Cancelled";event(t,"Cancelled",r);continue
   vs[z["vehicle"]]=dict(at=None,active=r,ready=0)
   state["status"]="Active";state["actual_depart"]=t;event(t,"Dispatch",r)
   i=z["vehicle"];person=ps[i];p=people[i]
   assert p["q"]==z["seats_q"]==Q
   ph=person["phase"]
   if isinstance(ph,dict) and "Waiting" in ph and ph["Waiting"]["ready"]<=t and p["legs"][person["leg"]]["rides"][person["ride"]]==r:
    person["phase"]={"On":{"run":r}};state["boarded"].append(i);event(t,"Board",r,i)
   pending[paths[r][0]].extend((r,j) for j in range(RANK))
  send=[min(cap,A[k][max(0,nstep+1-fs[k])]-B[k][-1]) for k in range(n)]
  recv=[min(cap,ks[k]+B[k][max(0,nstep+1-bs[k])]-A[k][-1]) for k in range(n)]
  assert min(send+recv)>=0
  for z in x["incidents"]:
   if z["from"]<=t<z["until"]:recv[z["edge"]]=0
  ent=[0]*n;leave=[0]*n;incoming=[collections.deque() for _ in edges];completed=[];new_passages=[]
  for j in range(n):
   while send[j]:
    r,k=q[j][0]
    if k==0 and len(q[j])>=RANK and q[j][RANK-1]==(r,RANK-1) and rs[r]["delivered"]==0 and (r,j) not in seen:
     assert all(q[j][a]==(r,a) for a in range(0,RANK,97))
     seen.add((r,j))
     if paths[r][-1]!=j:paths[r]=choose(r,j,t,paths[r])
    i=paths[r].index(j);dst=paths[r][i+1] if i+1<len(paths[r]) else None
    if dst is not None and not recv[dst]:break
    q[j].popleft();send[j]-=1;leave[j]+=1;atom_count+=1
    if k==RANK-1:
     entered=entries.pop((r,j));assert entered<end;new_passages.append(dict(run=r,edge=j,entered=entered,exited=end))
    if dst is not None:
     assert (j,dst) in turns;recv[dst]-=1;ent[dst]+=1;incoming[dst].append((r,k))
     if k==RANK-1:assert (r,dst) not in entries;entries[r,dst]=end
    else:
     assert rs[r]["status"]=="Active" and rs[r]["delivered"]==k;rs[r]["delivered"]+=1
     if k==RANK-1:completed.append(r)
  for j in range(n):
   while pending[j] and recv[j]:
    r,k=pending[j].popleft();recv[j]-=1;ent[j]+=1;atom_count+=1;incoming[j].append((r,k))
    if k==RANK-1:assert (r,j) not in entries;entries[r,j]=end
  for j in range(n):
   q[j].extend(incoming[j]);A[j].append(A[j][-1]+ent[j]);B[j].append(B[j][-1]+leave[j])
   assert A[j][-1]-B[j][-1]==len(q[j]) and len(q[j])<=ks[j]
  for p in new_passages:
   l=edges[p["edge"]];reports.append(dict(channel="tail-report",observation=dict(key=dict(kind="link",id=l["id"],**{"class":"car"}),seconds=(p["exited"]-p["entered"])/HZ,stamp_s=p["exited"]/HZ,start_s=p["entered"]/HZ,end_s=p["exited"]/HZ,mass_veh=1.,sensor_xy=list(XY[stops[l["to"]]]),source="completed_K08_tail",version=gh,population=trips[p["run"]]["id"],measure=MEASURE)))
  passages.extend(new_passages)
  for r in completed:
   z=trips[r];s=rs[r];assert s["delivered"]==RANK and s["status"]=="Active" and vs[z["vehicle"]]["active"]==r
   s["status"]="Done";s["actual_arrival"]=end;vs[z["vehicle"]]=dict(at=z["to"],active=None,ready=end+CHANGE);event(end,"Arrive",r)
   for i in s["boarded"]:
    a=ps[i];assert a["phase"]=={"On":{"run":r}};l=people[i]["legs"][a["leg"]];a["ride"]+=1
    a["phase"]={"Egress":{"due":end+l["access_out"]}};event(end,"Alight",r,i)
 settle(H)
 assert not entries and not any(q) and not any(pending)
 assert changes==e["changes"] and len(choices)==len(e["choices"]) and reports==e["reports"] and passages==e["passages"]
 for r,p in zip(trips,paths):r["path"]=p
 assert x==e["final_input"]
 want=e["physical"]
 for name,v in [("runs",rs),("people",ps),("vehicles",vs),("events",events),("road_totals",[[a[-1],b[-1]] for a,b in zip(A,B)])]:assert want[name]==v,(name,e["version"])
 assert all(s["status"]=="Done" for s in rs) and all(p["phase"]=="Done" for p in ps)
 assert all(v["at"]==trips[2*i]["from"] for i,v in enumerate(vs))
 assert want["car"]==dict(owner_q=len(ps)*Q,waiting_q=0,onboard_q=0,egress_q=0,done_q=len(ps)*Q,requested_leg_q=2*len(ps)*Q,completed_leg_q=2*len(ps)*Q,completed_chain_q=len(ps)*Q)
 assert all(ks[j]+B[j][steps-bs[j]]-A[j][-1]==ks[j] for j in range(n)) and e["quiescent"] and e["end_ready"]
 ds=[]
 for j in range(n):
  m=max(fs[j],bs[j])+1;ring=[]
  for slot in range(m):
   i=max(0,steps-(steps-slot)%m);ring.append(dict(a=A[j][i],b=B[j][i]))
  ds.append(dict(f=fs[j],b=bs[j],k=ks[j],c=cap,hist=ring,mode="Ring",n=steps,now=dict(a=A[j][-1],b=B[j][-1])))
 ih=sha(canonical_input(x));assert ih==want["input_sha"]
 state=dict(input_sha=ih,tick=H,cursor=len(trips),ds=ds,queues=[[] for _ in edges],pending=[[] for _ in edges],runs=rs,people=ps,cargo=[],vehicles=vs,events=events)
 assert sha(state)==want["state_sha"],(sha(state),want["state_sha"])
 cutoff=100
 for block,m in e["metrics"].items():
  idx=[i for i,p in enumerate(e["residents"]) if block=="ALL" or p["home"]==block];births=[trips[2*i]["depart"]/HZ for i in idx]
  done=[ps[i]["completed"][0]/HZ for i in idx];nreq=len(idx)
  ages=[d-b for b,d in zip(births,done) if d<=cutoff];ncomp=len(ages)
  realized=sum(math.exp(-a/120) for a in ages)/nreq
  eventual=realized+sum(math.exp(-(cutoff-b)/120) for b,d in zip(births,done) if d>cutoff)/nreq
  a=m["outward"];assert (a["requested"],a["supported"],a["unavailable"],a["completed"],a["unfinished_supported"])==(nreq,nreq,0,ncomp,nreq-ncomp)
  near(a["realized"],realized);near(a["eventual_upper"],eventual);near(a["restricted_exposure_veh_s"],sum(min(d,cutoff)-b for b,d in zip(births,done)))
  if ncomp:near(a["effective_cost_s"],-120*math.log(realized));near(a["conditional_mean_s"],sum(ages)/ncomp)
  else:assert a["effective_cost_s"] is None and a["conditional_mean_s"] is None
  assert m["chains_cutoff"]==sum(ps[i]["completed"][1]<=cutoff*HZ for i in idx) and m["chains_end"]==nreq and m["end_completed_legs"]==2*nreq
 assert e["total_outward_elapsed_ticks"]==sum(ps[i]["completed"][0]-trips[2*i]["depart"] for i in range(len(ps)))
 return dict(version=e["version"],population=len(ps),cell_steps=steps*n,atom_transfers=atom_count,passages=len(passages),choices=choice_checks,visible_cost_checks=visibility_checks,route_changes=len(changes),events=len(events),state_sha=want["state_sha"])

def growth_check(g):
 residents=[dict(id=i,home="O" if i<4 else "Z") for i in range(6)];pending=[];add=[0,0];built=[False,False];cum=0;construction=0;previous=None;stock_checks=0
 for i,e in enumerate(g["epochs"]):
  t=e["traffic"];assert t["residents"]==residents and e["pending_ids_before"]==pending
  alloc=[sum(r["home"]==b for r in residents) for b in ("O","Z")]
  before=e["growth_before"];assert before["allocations"]==alloc and before["added"]==add and before["built"]==built and before["pending_increment"]==len(pending) and before["requested_increment"]==2*i
  cum+=2*len(residents)
  access=e["access_used"];assert access["stamp_s"]==i*300+100
  expected={b:t["metrics"][b]["outward"]["effective_cost_s"] for b in ("O","Z") if t["metrics"][b]["outward"]["effective_cost_s"] is not None};assert dict(access["costs"])==expected
  ids=[x["id"] for x in t["input"]["edges"]];top=e["topology"]
  assert top["next"]==t["graph_id"] and top["new_cache_initial"] and top["old_graph_drained"]
  if previous:
   graph,old=previous;assert graph!=t["graph_id"] and top["previous"]==graph and top["added"]==[z for z in ids if z not in old] and top["removed"]==[z for z in old if z not in ids]
  previous=(t["graph_id"],ids)
  if i==2:assert e["growth_after"] is None;break
  assert t["end_ready"] and access["stamp_s"]<(i+1)*300
  pending.extend([6+2*i,7+2*i]);admitted=[]
  for j,b in [(1,"Z"),(0,"O")]:
   if expected.get(b,math.inf)>70:continue
   if pending and not built[j] and construction+20<=40:
    built[j]=True;construction+=20;add[j]=8
   free=[4,2][j]+add[j]-alloc[j];number=min(free,len(pending))
   for _ in range(number):
    p=dict(id=pending.pop(0),home=b);residents.append(p);admitted.append(p.copy());alloc[j]+=1
  moved=None
  if expected.get("Z",math.inf)<=70 and alloc[1]<2+add[1] and before["allocations"][0]>1:
   p=min((p for p in residents if p["id"]!=0 and p["home"]=="O" and p["id"] in {z["id"] for z in t["residents"]}),key=lambda p:p["id"],default=None)
   if p:moved=p["id"];p["home"]="Z";alloc[0]-=1;alloc[1]+=1
  residents.sort(key=lambda p:p["id"])
  # Native admission receipt is block order O,Z; only Z admitted in registered arms.
  assert e["admitted"]==admitted and e["moved_resident"]==moved and e["residents_after"]==residents and e["pending_ids_after"]==pending
  a=e["growth_after"];assert a["allocations"]==alloc and a["added"]==add and a["built"]==built and a["pending_increment"]==len(pending) and a["construction_m"]==construction and a["consumed_access_stamp_s"]==access["stamp_s"] and a["epoch_s"]==(i+1)*300
  assert len(residents)+len(pending)==6+2*(i+1) and len({p["id"] for p in residents}|set(pending))==len(residents)+len(pending)
  stock_checks+=1
 assert g["final_residents"]==residents and g["pending_ids"]==pending and g["cumulative_requested_legs"]==g["cumulative_completed_legs"]==cum
 return stock_checks
if __name__=="__main__":
 m=json.loads(Path(sys.argv[1]).read_text());assert m["status"]=="PASSAGE_LUTI_SCOPED"
 cases=[oracle(p["epoch"]) for p in m["pairs"]]
 for g in m["growth"]:
  cases.extend(oracle(e["traffic"]) for e in g["epochs"])
 stock=sum(growth_check(g) for g in m["growth"])
 result=dict(status="VERIFIED_SCOPED",reference="full cumulative histories and atom queue, independently enumerated routes and causal visibility; no native calls",epochs=len(cases),stock_updates=stock,cases=cases)
 for k in ("cell_steps","atom_transfers","passages","choices","visible_cost_checks","route_changes","events"):result[k]=sum(r[k] for r in cases)
 print(json.dumps(result,indent=2))
