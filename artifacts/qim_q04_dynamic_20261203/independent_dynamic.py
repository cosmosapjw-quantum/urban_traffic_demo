"""Independent raw/dense audit of four two-step sector policy paths."""
import json,pathlib,sys,hashlib,math
from fractions import Fraction as F
from collections import defaultdict
import numpy as np
R=pathlib.Path(sys.argv[1]);D=R/(sys.argv[2] if len(sys.argv)>2 else 'campaign');CP=R/'checkpoint'
def rd(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def near(a,b,t=1e-6):assert abs(a-b)<=t,(a,b,t)
def ident(p):return {'manifest_sha256':sha(p/'balanced/manifest.json'),'mm_sha256':sha(p/'balanced/mm.json'),'day_sha256':sha(p/'day/day.json'),'access_sha256':sha(p/'day/access_0.json')}
def decode(m):
 c=m['calendar'];l=c['labels']
 h={json.loads(l[i])['block_id']:v for i,v,k in c['homes']}
 t={json.loads(l[p]):(d,j,{json.loads(l[i])['block_id']:v for i,v in ds},c['profiles'][a],c['profiles'][b]) for p,a,b,d,j,e,ds in c['targets']}
 q={(json.loads(l[h])['block_id'],json.loads(l[p])):{json.loads(l[i])['block_id']:v for i,v in ds} for h,p,ds in c.get('destination_choice',[])}
 mo={l[m]:(l[k],s,o,n) for m,k,s,o,n in c['modes']}
 fr={json.loads(l[i])['block_id']:v for _,i,v in c['freight']}
 return h,t,q,mo,fr
def dense(m,g):
 h,t,q,_,_=decode(m);d,j,s,*_=t[g];hs=sorted(h);js=sorted(s)
 a=np.array([h[i] for i in hs],dtype=np.longdouble)/np.longdouble(sum(h.values()))
 v=np.array([[q.get((i,g),{}).get(k,s[k]) for k in js] for i in hs],dtype=np.longdouble)
 cap=np.array([s[k] for k in js],dtype=np.longdouble)
 assert np.max(abs(v.sum(axis=1)-j))<1e-5
 return a,v,cap,d,j
def excess(a,v,cap,d,j):return float(np.maximum((a[:,None]*v*np.longdouble(d/j)).sum(axis=0)-cap,0).sum())
def per_purpose(acc,t):
 groups=defaultdict(lambda:[0,0,F(0),set()])
 seen=set()
 for o,d,g,n,k,c in acc['full']['choice_by_purpose_od']:
  g=json.loads(g);assert d in t[g][2] and (o,d,g) not in seen
  seen.add((o,d,g));assert n==int(n) and k==int(k) and 0<=k<=n and n>0
  z=groups[g,o];z[0]+=int(n);z[1]+=int(k);z[2]+=F(str(c));z[3].add(d)
 out={}
 for g,(d,j,stock,*_) in t.items():
  rows=[x for (gg,_),x in groups.items() if gg==g];n=sum(x[0] for x in rows);k=sum(x[1] for x in rows)
  cov=sum(x[0]*sum(F(str(stock[d])) for d in x[3])/F(str(j)) for x in rows)/n
  cost=(sum(x[2] for x in rows)+(n-k)*86400)/n
  out[g]={'requested':n,'completed':k,'coverage':float(cov),'cost':float(cost),'norigins':len(rows)}
 by_o=defaultdict(lambda:[0,0])
 for (_,o),x in groups.items():by_o[o][0]+=x[0];by_o[o][1]+=x[1]
 for row in acc['full']['rows']:
  assert by_o[row['block']]==[int(row['requested']),int(row.get('completed',0))]
 return out
def stock_snapshot(p):
 return {b['id']:b for b in rd(p/'snapshot.json')['blocks']}
def rank(acc,g,old,cap,budget,active):
 counts=defaultdict(lambda:[0,0])
 for o,d,gg,n,k,c in acc['full']['choice_by_purpose_od']:
  if json.loads(gg)==g:
   counts[d][0]+=int(n);counts[d][1]+=int(k)
 eligible=[]
 for k,v in old.items():
  n,c=counts[k];sl=min(100,int(cap[k]-v))
  assert sl>=0
  if n and sl:eligible.append((F(c,n),k,sl))
 M=min(budget,sum(x[2] for x in eligible)) if active else 0
 left=M;out={}
 for score,k,c in sorted(eligible,key=lambda x:(-x[0],x[1])):
  d=min(c,left)
  if d:out[k]=d;left-=d
  if not left:break
 assert left==0
 return out
def cost(acc,g):
 n=0;c=F(0)
 for o,d,gg,N,K,C in acc['full']['choice_by_purpose_od']:
  if json.loads(gg)==g:n+=int(N);c+=F(str(C))+(int(N)-int(K))*86400
 assert n>0
 return float(c/n)
camp=rd(D/'campaign.json');assert camp['passed'] and len(camp['arms'])==4
initial=rd(CP/'economic.json');sinit=initial['service_opportunities_by_block']
anchor=camp['reference_cost_s'];rstart=camp['initial_rate']
rows=[];children=[]
for mask in range(4):
 p=CP;latent=rstart
 for epoch in (10,11):
  q=D/f'arm_{mask}'/f'epoch_{epoch}'
  z=rd(q/'receipt.json');e=rd(q/'economic.json');prev=rd(p/'economic.json')
  assert z==camp['arms'][mask]['history'][epoch-10] and z['passed']
  ids=ident(p)
  for k,v in ids.items():assert z['prior'][k]==v
  for k,v in ident(q).items():assert z['next'][k]==v
  assert e['parent_economic_identity']==prev['identity'] and e['prior']==z['prior']
  old=stock_snapshot(p);new=stock_snapshot(q);acc=rd(p/'day/access_0.json');old_day=rd(p/'day/day.json')
  j0=prev['jobs_by_block'];s0=prev['service_opportunities_by_block'];h=prev['freight_attraction_index_by_block']
  cap={k:old[k]['job_capacity'] for k in j0};scap={k:v+200 for k,v in sinit.items()}
  doors={x[0] for x in rd(p/'balanced/mm.json')['doors']}
  assert set(j0)<=doors and set(s0)<=doors
  ja=rank(acc,'work',j0,cap,min(1000,53000-int(sum(j0.values()))),bool(mask&1))
  sa=rank(acc,'service',s0,scap,min(500,44000-int(sum(s0.values()))),bool(mask&1))
  j={k:v+ja.get(k,0) for k,v in j0.items()};s={k:v+sa.get(k,0) for k,v in s0.items()}
  assert e['jobs_by_block']==j and e['service_opportunities_by_block']==s
  assert e['freight_attraction_index_by_block']==h==initial['freight_attraction_index_by_block']
  assert {x['block']:x['added'] for x in z['job_investment']['projects']}==ja
  assert {x['block']:x['added'] for x in z['service_investment']['projects']}==sa
  for k,b in new.items():
   assert b['jobs']==old[k]['jobs']+ja.get(k,0)<=b['job_capacity']
   assert {u:v for u,v in b.items() if u!='jobs'}=={u:v for u,v in old[k].items() if u!='jobs'}
  prev_cargo=old_day['cargo_kg'];ratio=prev_cargo['delivered']/prev_cargo['requested']
  delay=old_day['freight']['consignment_delivery_delay_s']['mean']
  gate=ratio>=.99 and delay<=3600
  f=min(21000,prev['freight_declared_kg']+10000) if mask&2 and gate else prev['freight_declared_kg']
  assert e['freight_declared_kg']==f and z['freight_response']['gate']==gate
  c=cost(acc,'service');rate=.5*latent+.5*(.075+.15/(1+math.exp((c-anchor)/7200)))
  near(rate,z['rate_after'],1e-14);near(c,z['prior_cost_s'],1e-9);latent=rate
  joint=rd(q/'joint/manifest.json');prop=rd(q/'proposal/manifest.json');bal=rd(q/'balanced/manifest.json');mm=rd(q/'balanced/mm.json')
  ju=rd(q/'joint/update.json')
  assert ju['prior_manifest_sha256']==ids['manifest_sha256'] and ju['prior_day_sha256']==ids['day_sha256'] and ju['policy']['prior_access_sha256']==ids['access_sha256']
  assert mm['q04_dynamic_choice']['economic_sha256']==sha(q/'economic.json') and mm['q04_dynamic_choice']['economic_identity']==e['identity']
  a0,t0,q0,m0,f0=decode(joint);a1,t1,q1,m1,f1=decode(prop);a2,t2,q2,m2,f2=decode(bal)
  assert a0==a1==a2 and m0==m1==m2 and t1==t2 and f1==f2==e['freight_declared_kg_by_block']
  assert {k:v for k,v in q1.items() if k[1]!='work'}=={k:v for k,v in q2.items() if k[1]!='work'}
  for k in joint['static']:
   if k not in ('identity','city_identity','schedule_identity'):assert joint['static'][k]==bal['static'][k],k
  max_mix=0.;max_tv=0.
  for g in ('work','school','service'):
   st=j if g=='work' else s
   assert t1[g][2]==st and t1[g][1]==sum(st.values()) and t0[g][3:]==t1[g][3:]
   expected=sum(j.values()) if g=='work' else 5300 if g=='school' else min(math.floor(106000*rate+.5),sum(s.values())-5300)
   assert t1[g][0]==expected
   a,v,stock,d,J=dense(joint,g);b,u,stock2,d2,Jp=dense(prop,g)
   assert np.array_equal(a,b)
   err=float(np.max(abs(u-v-(stock2-stock)[None,:])));assert err<1e-9
   tv=float(np.max(np.sum(abs(u/Jp-v/J),axis=1)/2));assert tv<=(Jp-J)/Jp+1e-12
   max_mix=max(max_mix,err);max_tv=max(max_tv,tv)
   if g=='work':
    T=excess(a,v,stock,d,J);Tp=excess(b,u,stock2,d2,Jp)
    bb,y,stock3,d3,Jpp=dense(bal,g);Tf=excess(bb,y,stock3,d3,Jpp)
    l1=float(np.sum(abs(y-u)*b[:,None]))
    near(T,Tp,1e-8);near(l1,2*Tp,1e-7);assert Tf<=z['capacity']['absolute_tolerance_persons']
    near(Tp,z['capacity']['minimum_moved_persons'])
  near(sum(f1.values()),f,1e-7)
  near(sum(abs(f1[k]-f0[k]) for k in f1),abs(f-prev['freight_declared_kg']),1e-7)
  for k in f1:near(f1[k],f*h[k]/sum(h.values()),1e-9)
  day=rd(q/'day/day.json');ac=rd(q/'day/access_0.json');tot=ac['full']['totals']
  assert tot['requested']==sum(tot[k] for k in ('completed','unreachable','unfinished','unsupported'))
  assert tot['unfinished']==tot['unsupported']==tot['stranded']==0
  reqerr=tot['requested']-sum(v[0] for v in t1.values());assert abs(reqerr)<=1+1e-9
  near(day['calendar_totals_fluid'][0],2*sum(v[0] for v in t1.values()),1e-5)
  near(day['calendar_totals_fluid'][2],f,1e-7)
  assert day['threads']==1 and day['time_s']==86400
  po=per_purpose(ac,t1)
  for g,o in po.items():
   a=z['purpose_observations'][g];assert o['requested']==a['requested'] and o['completed']==a['completed']
   near(o['coverage'],a['requested_weighted_destination_coverage'],1e-13);near(o['cost'],a['full_denominator_cost_s'],1e-8)
  assert 'replica=1;freight=consolidated;capacity_kg=2000;max_stops=20' in day['run_spec']
  fr=day['freight'];cargo=day['cargo_kg'];plan=fr['plan']
  assert plan['policy']=='consolidated-depot-tours' and plan['max_truck_load_kg']<=2000+1e-7
  near(plan['cargo_kg'],cargo['requested'],1e-7)
  assert 0<=cargo['delivered']<=cargo['requested']+1e-7
  near(cargo['delivered'],cargo['requested'],1e-7)
  assert fr['consignments']==fr['consignments_delivered'] and fr['truck_legs_on_road_or_pending']==0
  assert fr['trucks_dispatched']==fr['trucks_completed']==plan['trucks']>=math.ceil(cargo['requested']/2000)
  assert plan['legs']==day['vehicles']['offered'][1]
  m=z['metrics']
  assert m['requested']==tot['requested'] and m['completed']==tot['completed'] and m['freight_trucks']==plan['trucks']
  near(m['road_wait_vehicle_s'],sum(v[2]+v[3] for v in day['road_ledger_by_class']),1e-8)
  st=rd(q/'state.json');assert st['epoch']==epoch and st['stocks']==rd(CP/'state.json')['stocks'] and st['city_identity']==e['physical_job_snapshot']
  for fn in ('joint.execution.json','balance.execution.json','day/run.execution.json'):children.append(rd(q/fn))
  rows.append(dict(mask=mask,epoch=epoch,job_stock=sum(j.values()),service_stock=sum(s.values()),freight_declared_kg=f,
   job_projects=len(ja),service_projects=len(sa),max_mixture_residual=max_mix,max_tv=max_tv,
   T_before=T,T_after_transfer=Tp,post_capacity=Tf,L1_residual=abs(l1-2*Tp),request_error=reqerr,
   rate_residual=abs(rate-z['rate_after']),realized_cargo_kg=cargo['requested'],delivered_kg=cargo['delivered'],
   trucks=plan['trucks'],max_load_kg=plan['max_truck_load_kg'],freight_gate=gate))
  p=q
for x in children:assert x['exit']==0 and 0<=x['wall_s']<=7200 and 0<x['peak_rss_bytes']<=8589934592
for x in camp['contrasts']:
 epoch=x['epoch']
 for key,e in x['effects'].items():
  a,b,c,d=[F(str(v['observations'][epoch-9]['metrics'][key])) for v in camp['arms']]
  near(float(b-a),e['development'],1e-7);near(float(c-a),e['freight'],1e-7);near(float(d-b-c+a),e['interaction'],1e-7)
out=dict(passed=True,days=len(rows),children=len(children),max_post_capacity=max(x['post_capacity'] for x in rows),
 max_L1_residual=max(x['L1_residual'] for x in rows),max_saturated_T_residual=max(abs(x['T_before']-x['T_after_transfer']) for x in rows),
 max_mixture_residual=max(x['max_mixture_residual'] for x in rows),max_rate_residual=max(x['rate_residual'] for x in rows),
 max_request_error=max(abs(x['request_error']) for x in rows),max_load_kg=max(x['max_load_kg'] for x in rows),rows=rows)
print(json.dumps(out,indent=2))
