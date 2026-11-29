"""Independent exact K06 oracle; original immutable manifest -> all cohort IDs,
mass and access; directed arc legality, temporal/fleet and fixed-chain allocations.
No imports of MetroFlow or calls to Rust for reference computations.
Usage: python3 C09_independent.py MANIFEST HISTORICAL_G06 K05_MATRIX K06_MATRIX
"""
import sys,json,hashlib,math,collections
from pathlib import Path
from decimal import Decimal
from itertools import chain
P,G,K,M=map(Path,sys.argv[1:])
sha=lambda b:hashlib.sha256(b).hexdigest()
m=json.loads(P.read_text()); old=json.loads(G.read_text()); prev=json.loads(K.read_text()); result=json.loads(M.read_text())
assert sha(P.read_bytes())=='2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3'
assert sha(G.read_bytes())=='f1099411bba2b56e0c1672b2c5e6db162d5aeded9a4bbb125fbba7c9464f5175'
assert sha(K.read_bytes())=='96e70c586082c3f9f29158f54fdc182319a01165785400b15defc5127dfbc7b6'
c,s=m['calendar'],m['static']; labels=c['labels'];Q=16_000_000_000;HZ=32;T=86400*HZ
nodes={a[1]:a[3] for a in s['activities']}
acts={a[0]:(a[1],a[6],math.ceil(max(a[6],*(x[0] for x in a[5])))) for a in s['activities']}
arcs={a:(b,c) for a,b,c in s['route_arcs']};costs=dict(s['route_costs']);turns=set(map(tuple,s['allowed_turns']))
outgoing=collections.defaultdict(list);nexts=collections.defaultdict(list)
for a,(b,z) in sorted(arcs.items()):outgoing[b].append(a)
for a,b in sorted(turns):nexts[a].append(b)
def path_check(path,o,d,ride):
 assert path and arcs[path[0]][0]==nodes[o] and arcs[path[-1]][1]==nodes[d]
 assert all((a,b) in turns and arcs[a][1]==arcs[b][0] for a,b in zip(path,path[1:]))
 assert sum(costs[x] for x in path)<=ride
def bfs(o,d):
 if nodes[o]==nodes[d]:return None
 todo=collections.deque(outgoing[nodes[o]]); pred={a:None for a in todo}
 while todo:
  a=todo.popleft()
  if arcs[a][1]==nodes[d]:
   p=[]
   while a is not None:p.append(a);a=pred[a]
   return p[::-1]
  for b in nexts[a]:
   if b not in pred:pred[b]=a;todo.append(b)
 return None
# Independent factorized calendar, exact cohort q (not f64 person weights).
cohorts=[];nxt=0;intra=set((h,d,p) for h,d,p,_ in c['laws'])
for h,hm,stationary in c['homes']:
 o,native_o,oa=acts[labels[h]]
 for purpose,po,pr,total,support,external,ds in c['targets']:
  assert support==40000 and not external
  out=c['profiles'][po][0];back=c['profiles'][pr][0]
  for d,dm in ds:
   q=int(total)*int(hm)*int(dm)
   if not q:continue
   z,native_z,za=acts[labels[d]]
   cohorts.append(dict(id=nxt+1,od=(o,z),mass=q,out=int(out[1]),home=int(back[1]),oa=oa,za=za,native_o=native_o,native_z=native_z,intra=(h,d,purpose) in intra))
   nxt+=3
 nxt+=stationary
assert len(cohorts)==153036 and 2*sum(x['mass'] for x in cohorts)==30000*Q
# Original contract: direct first supported departure and outward-only parent relaxation.
slots=collections.defaultdict(list)
for rid,o,d,dep,seats,_ in s['corridors']:
 slots[(o,d)].append((int(dep),rid,int(seats)*Q))
for v in slots.values():v.sort()
assert len(slots)==4 and all((d,o) not in slots for o,d in slots)
cap={rid:q for v in slots.values() for _,rid,q in v};assigned=collections.Counter();outward=collections.Counter();compat=0;support=0
for x in cohorts:
 o,d=x['od'];q=x['mass']
 for pair,ready,isout in [(x['od'],math.ceil(x['out']+x['native_o']),True),((d,o),math.ceil(x['home']+x['native_z']),False)]:
  if pair not in slots:continue
  compat+=q
  runs=[(t,rid) for t,rid,_ in slots[pair] if t>=ready]
  if runs:
   rid=runs[0][1];assigned[rid]+=q;support+=1
   if isout:outward[rid]+=q
orig=result['original'];assert orig==old['original']
assert compat==orig['od_compatible_q']==26831400000 and support==orig['original_direct_supported_legs']==18
assert sum(min(assigned[rid],q) for rid,q in cap.items())==orig['original_fixed_capacity_ceiling_q']==26831400000
assert sum(min(outward[rid],q) for rid,q in cap.items())==orig['parent_aware_fixed_ceiling_q']==8988060000
assert orig['full_bus_activity_chain_ceiling_q']==0 and sum(cap.values())==960*Q
# Common hubs directly on existing outward and home legal paths.
groups=old['alternative']['selected_groups']; group_od=[tuple(g['od']) for g in groups]
bins=collections.defaultdict(list)
for x in cohorts:
 if not x['intra'] and x['od'] in group_od:bins[x['od']].append(x)
def split(g):
 o,d=g['od'];a=g['outward']['path'];b=g['home']['path']
 for h,node in sorted(nodes.items()):
  if h in (o,d):continue
  ia=[i+1 for i,x in enumerate(a[:-1]) if arcs[x][1]==node]
  ib=[i+1 for i,x in enumerate(b[:-1]) if arcs[x][1]==node]
  if ia and ib:
   i,j=ia[0],ib[0];ps=[a[:i],a[i:],b[:j],b[j:]]
   od=[(o,h),(h,d),(d,h),(h,o)]
   if all(sum(costs[x] for x in p)<=1800 for p in ps):
    for p,(u,v) in zip(ps,od):path_check(p,u,v,1800)
    return h,ps
 raise AssertionError("no hub")
splits=[split(g) for g in groups]
# Independent freight requests and lexicographic top-K legal path selection.
depot=s['depot_block_id'];assert nodes[depot]==s['depot_node_or_None']
requests=[dict(id=rid,destination=acts[labels[i]][0],grams=int(Decimal(str(kg))*1000)) for rid,i,kg in c['freight']]
assert len(requests)==234 and sum(x['grams'] for x in requests)==1_000_000
choices=[]; rejected={}
for x in sorted(requests,key=lambda x:(-x['grams'],x['id'])):
 if len(choices)==8:break
 a,b=bfs(depot,x['destination']),bfs(x['destination'],depot)
 if a and b and sum(costs[z] for z in a)<=900 and sum(costs[z] for z in b)<=900:
  choices.append((x,a,b))
 else:rejected[x['id']]='NO_LEGAL_FIXED_SLOT_PATH'
assert len(choices)==8
delay={}
for r in prev['network_rows']:
 if r['spec']['segments']==4 and r['spec']['step']==1:
  pp=r['physical'];ds=[x['arrival']-x['released'] for x in pp['progress'] if x['arrival'] is not None]
  delay[r['spec']['red']]=dict(red=r['spec']['red'],completed=len(ds),max_ticks=max(ds),trace_sha256=pp['trace_sha256'])
assert [delay[i]['max_ticks'] for i in (False,True)]==[270,846]
assert result['k05_delays']==[delay[False],delay[True]]
# Exact structural hashing of Rust Registry, preserving declared field order.
def order(x,keys):return {k:x[k] for k in keys.split()}
def reorder_conn(x):return order(x,'id vehicle from to depart scheduled_arrive arrive seat_q cargo_g path')
def digest_reg(r):
 z=order(r,'schema arm original_registry_sha256 source_sha256 delay groups freight_connections fleet')
 z['delay']=order(z['delay'],'red completed max_ticks trace_sha256')
 z['groups']=[dict(od=g['od'],hub=g['hub'],connections=[reorder_conn(x) for x in g['connections']]) for g in z['groups']]
 z['freight_connections']=[reorder_conn(x) for x in z['freight_connections']]
 z['fleet']=[order(x,'vehicle initial_stop final_stop runs') for x in z['fleet']]
 return sha(json.dumps(z,ensure_ascii=False,separators=(',',':')).encode())
def conn(rid,v,o,d,dep,ride,ds,seat,cargo,path):
 path_check(path,o,d,ride)
 return dict(id=rid,vehicle=v,from_=o,to=d,depart=dep*HZ,scheduled_arrive=(dep+ride)*HZ,arrive=(dep+ride)*HZ+ds,seat_q=seat,cargo_g=cargo,path=path)
def normal(x):
 x['from']=x.pop('from_');return x
def legal_change(a,b):return a['to']==b['from'] and b['depart']-a['arrive']>=5*HZ
checks=collections.Counter();rows=[];registry_hashes=set()
for armrow in result['arms']:
 arm=armrow['arm'];a=armrow['receipt'];r=a['registry'];red=arm not in ('RobustClear','TightClear');ds=delay[red]['max_ticks'];gap=20 if arm.startswith('Tight') else 60;seats=5 if arm=='ScarceRed' else 40;outonly=arm=='OutOnlyRed'
 assert r['delay']==delay[red] and r['arm']==arm and r['source_sha256']==sha(P.read_bytes())
 assert digest_reg(r)==a['registry_sha256'];registry_hashes.add(a['registry_sha256'])
 runs=[];wanted_groups=[];full=0;out_total=0
 for j,(g,(hub,ps),actual,gout) in enumerate(zip(groups,splits,r['groups'],a['passenger']['groups']),1):
  o,d=g['od'];pref=f'k06-g{j:02d}'
  od=[(o,hub),(hub,d),(d,hub),(hub,o)];dep=[43200,45000+gap,75600,77400+gap]
  rs=[normal(conn(f'{pref}-{i}',pref+('-A' if i in (0,3) else '-B'),*od[i],dep[i],1800,ds,seats*Q,0,ps[i])) for i in range(2 if outonly else 4)]
  assert actual==dict(od=[o,d],hub=hub,connections=rs);runs+=rs
  cs=bins[(o,d)]; eligible=[];out_mass=0
  for x in cs:
   out_end=rs[1]['arrive']+x['za']*HZ
   out=(x['out']+x['oa'])*HZ<=rs[0]['depart'] and legal_change(rs[0],rs[1]) and out_end<=T
   if out:out_mass+=x['mass']
   if not outonly:
    ready=max(x['home']*HZ,out_end+max(1,int(c['config'][3])*HZ))+x['za']*HZ
    end=rs[3]['arrive']+x['oa']*HZ
    if out and ready<=rs[2]['depart'] and rs[2]['depart']>out_end and legal_change(rs[2],rs[3]) and end<=T:eligible.append((x,out_end,end))
  full_mass=sum(x['mass'] for x,_,_ in eligible);bound=min(full_mass,seats*Q) if not outonly else 0;left=bound;alloc=[]
  for x,u,v in eligible:
   q=min(left,x['mass'])
   if q:alloc.append(dict(cohort_id=x['id'],mass_q=q,out_arrival_tick=u,home_arrival_tick=v));left-=q
  assert left==0 and gout['allocations']==alloc
  out_upper=min(out_mass,seats*Q);out_total+=out_upper;full+=bound
  assert gout['od']==[o,d] and gout['cohort_count']==len(cs) and gout['demand_q']==sum(x['mass'] for x in cs)
  assert gout['cut']==dict(outbound_eligible_q=out_mass,full_eligible_q=full_mass,outbound_upper_q=out_upper,full_cut_q=bound,assigned=[[x['cohort_id'],x['mass_q']] for x in alloc])
  assert gout['run_load_q']==[[x['id'],bound] for x in rs]
  assert all(bound<=x['seat_q'] for x in rs)
  checks['passenger_cohort_eligibility']+=len(cs);checks['group_cut_checks']+=1;checks['assigned_owner_rows']+=len(alloc)
  wanted_groups.append(sum(x['mass'] for x in cs))
 p=a['passenger'];assert p['source_cohorts']==153036 and p['source_trip_q']==30000*Q and p['conditional_chain_q']==full and p['conditional_trip_q']==2*full and p['unallocated_trip_q']==30000*Q-2*full and p['outbound_relaxed_q']==out_total and p['selected_group_mass_q']==sum(wanted_groups)
 # Exact truck run schedule and all source cargo rows; check depot continuity.
 fr=[]
 for i,(x,pa,pb) in enumerate(choices):
  dep=57660+1920*i
  fr+=[normal(conn(f'k06-f{i:02d}-load','k06-truck',depot,x['destination'],dep,900,ds,0,1_000_000,pa)),normal(conn(f'k06-f{i:02d}-return','k06-truck',x['destination'],depot,dep+960,900,ds,0,0,pb))]
 assert r['freight_connections']==fr;runs+=fr
 chosen={x['id']:(x,fr[2*i],fr[2*i+1]) for i,(x,_,_) in enumerate(choices)}
 mass=0;ff=a['freight']
 assert len(ff['rows'])==len(requests)
 for x,v in zip(requests,ff['rows']):
  assert v['request']==x and v['assigned_g']+v['unassigned_g']==x['grams']
  if x['id'] in chosen:
   _,f,b=chosen[x['id']];assert v['assigned_g']==x['grams'] and v['loaded_run']==f['id'] and v['empty_return_run']==b['id'] and v['arrival_tick']==f['arrive'] and v['status']=='CONDITIONAL_SERVICE_NODE_DELIVERY';mass+=x['grams']
  else:assert v['assigned_g']==0 and v['status']==rejected.get(x['id'],'UNSELECTED_LOWER_PRIORITY_NOT_ROUTE_CHECKED')
  checks['cargo_rows']+=1
 assert ff['requested_g']==1_000_000 and ff['conditional_assigned_g']==mass and ff['unassigned_g']==1_000_000-mass and ff['physical_trucks']==1
 fleet=collections.defaultdict(list)
 assert len({x['id'] for x in runs})==len(runs)
 for run in runs:
  assert 0<=run['depart']<run['scheduled_arrive']<=run['arrive']<=T
  assert not(run['seat_q'] and run['cargo_g'])
  fleet[run['vehicle']].append(run);checks['directed_connections']+=1;checks['road_arcs']+=len(run['path'])
 expected=[]
 for vehicle,rs in sorted(fleet.items()):
  rs.sort(key=lambda x:(x['depart'],x['id']))
  assert all(legal_change(x,y) for x,y in zip(rs,rs[1:]));checks['fleet_successor_checks']+=len(rs)-1
  expected.append(dict(vehicle=vehicle,initial_stop=rs[0]['from'],final_stop=rs[-1]['to'],runs=len(rs)))
 assert r['fleet']==expected and len(fleet)==25
 assert a['actual_completed_trip_q']==a['actual_cargo_delivered_g']==0 and a['conditional_only'] and a['original_runs_retained_not_used']==24
 assert a['other_modes']==dict(car_person_trips_unassessed=72000,noncar_person_trips_unassessed=18000)
 rows.append(dict(arm=arm,chain_q=full,trip_q=2*full,cargo_g=mass,registry_sha256=a['registry_sha256']))
assert len(registry_hashes)==6 and len(rows)==6
assert [x['chain_q'] for x in rows]==[1587025920000,1587025920000,1587025920000,0,960000000000,0]
print(json.dumps(dict(status='VERIFIED_SCOPED',source_sha256=sha(P.read_bytes()),original_cohorts=len(cohorts),original_parent_aware_q=8988060000,original_chain_q=0,checks=checks,freight_top8_g=sum(x['grams'] for x,_,_ in choices),freight_rejected_higher_priority=rejected,arms=rows),indent=2))
