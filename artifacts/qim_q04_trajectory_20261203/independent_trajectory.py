"""Independent arithmetic and raw-ledger audit, not an execution backend."""
import json,pathlib,sys,hashlib,math
from fractions import Fraction as F
import numpy as np
R=pathlib.Path(sys.argv[1]);D=R/'campaign';CP=R/'checkpoint'
A=('g0a0','g0a1','g1a0','g1a1')
def read(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def near(a,b,t=1e-6):assert abs(a-b)<=t,(a,b,t)
def ident(ep):
 return {'manifest_sha256':sha(ep/'balanced/manifest.json'),'mm_sha256':sha(ep/'balanced/mm.json'),'day_sha256':sha(ep/'day/day.json'),'access_sha256':sha(ep/'day/access_0.json')}
def decode(m):
 c=m['calendar'];l=c['labels']
 h={l[i]:v for i,v,k in c['homes']}
 t={json.loads(l[p]):(d,j,{l[i]:v for i,v in ds},c['profiles'][a],c['profiles'][b]) for p,a,b,d,j,e,ds in c['targets']}
 q={(l[h],json.loads(l[p])):{l[i]:v for i,v in ds} for h,p,ds in c.get('destination_choice',[])}
 mo={l[m]:(l[k],s,o,n) for m,k,s,o,n in c['modes']}
 return h,t,q,mo
def dense(m):
 h,t,q,_=decode(m);d,j,s,*_=t['work'];hs=sorted(h);js=sorted(s)
 a=np.array([h[i] for i in hs],dtype=np.longdouble)*np.longdouble(d)/np.longdouble(sum(h.values()))
 x=np.array([[q.get((i,'work'),{}).get(k,s[k]) for k in js] for i in hs],dtype=np.longdouble)
 x*=a[:,None]/np.longdouble(j)
 cap=np.array([s[k] for k in js],dtype=np.longdouble)
 assert np.max(abs(x.sum(axis=1)-a))<1e-6
 return x,a,cap
def excess(x,cap):return float(np.maximum(x.sum(axis=0)-cap,0).sum())
def stock(s):return {v['id']:v['original']+v['inmigrants'] for v in s['stocks']}
def cost(a):
 n=0;c=0.
 for r in a['full']['choice_by_purpose_od']:
  if r[2]=='"service"':
   n+=r[3];c+=r[5]+(r[3]-r[4])*86400.
 assert n>0
 return c/n
def physics(p,q):
 a,b=(read(x/'day/day.json') for x in (p,q))
 for k in ('persons','vehicles','cargo_kg','freight','product','road_ledger_by_class','road_totals','offer_entry_audit','car_travel_time_s','qim_choice_by_purpose_od','qim_choice_by_purpose_hour'):assert a[k]==b[k],k
 for k in ('multimodal',):
  assert {k:v for k,v in a[k].items() if k!='input_identity'}=={k:v for k,v in b[k].items() if k!='input_identity'}
 assert [{k:v for k,v in row.items() if k!='wall_s'} for row in a['hourly']]==[{k:v for k,v in row.items() if k!='wall_s'} for row in b['hourly']]
 assert read(p/'day/access_0.json')['full']==read(q/'day/access_0.json')['full']
camp=read(D/'campaign.json');assert camp['passed'] and camp['common_new_horizon']==3
base=stock(read(CP/'common_state.json'))
rows=[];metrics={};stocks={};children=[]
for name in A:
 p=CP/name
 rec=read(p/'receipt.json')
 init=read(p/'state.json');initial=stock(init)
 anchor=rec['reference_cost_s'];r0=rec['report']['rate_after']
 metrics[name]=[camp['arms'][name]['observations'][0]]
 stocks[name]=[initial]
 forces=[]
 for i in range(4,7):
  q=D/name/f'epoch_{i}';z=read(q/'receipt.json');rep=z['report']
  for k,h in ident(p).items():assert z['prior'][k]==h
  for k,h in ident(q).items():assert z['next'][k]==h
  assert z['reference_cost_s']==anchor
  ac0=read(p/'day/access_0.json');c=cost(ac0);near(c,z['prior_cost_s'],1e-9)
  phi=.075+.15/(1+math.exp((c-anchor)/7200));forces.append(phi)
  rcalc=r0 if name.endswith('0') else r0/2**len(forces)+sum(f/2**(len(forces)-j) for j,f in enumerate(forces))
  near(rcalc,rep['rate_after'],1e-14)
  old=read(p/'balanced/manifest.json') if name.endswith('0') else read(D/name/f'joint_{i}/manifest.json')
  prop=read(q/'proposal/manifest.json');bal=read(q/'balanced/manifest.json')
  ho,to,qo,mo=decode(old);hp,tp,qp,mp=decode(prop);hb,tb,qb,mb=decode(bal)
  assert hp==hb and tp==tb and mo==mp==mb and qo==qp
  assert all(to[k][1:]==tp[k][1:] for k in to)
  assert {k:v for k,v in qp.items() if k[1]!='work'}=={k:v for k,v in qb.items() if k[1]!='work'}
  x,a,j=dense(old);y,b,j2=dense(prop);v,b2,j3=dense(bal)
  assert np.array_equal(j,j2) and np.array_equal(j2,j3)
  t0,t1,tf=excess(x,j),excess(y,j2),excess(v,j3)
  l1=float(abs(v-y).sum());bound=float(np.maximum(b-a,0).sum())
  near(t0,rep['T_old']);near(t1,rep['T_new']);near(bound,rep['row_bound']);near(l1,2*t1)
  assert t1<=t0+bound+1e-6 and tf<=z['capacity']['absolute_tolerance_persons']
  s=read(q/'state.json');h=stock(s);prev=read(p/'state.json');old_h=stock(prev)
  assert h.keys()==old_h.keys() and all(h[k]>=old_h[k] for k in h)
  assert all(v['original']+v['inmigrants']<=v['base_capacity']+v['added'] for v in s['stocks'])
  assert all(v['original']==u['original'] for v,u in zip(s['stocks'],prev['stocks']))
  inc=1000 if name.startswith('g1') else 0
  assert sum(h.values())+s['pending']==sum(initial.values())+init['pending']+(i-3)*inc
  assert s['requested_inmigrants']==init['requested_inmigrants']+(i-3)*inc
  assert sum(h.values())==rep['population_after']
  ac=read(q/'day/access_0.json');day=read(q/'day/day.json');f=ac['full']['totals']
  assert f['requested']==sum(f[k] for k in ('completed','unreachable','unfinished','unsupported'))
  assert f['stranded']==f['unfinished']==f['unsupported']==0
  error=f['requested']-sum(x[0] for x in tb.values())
  assert abs(error)<=1+1e-9
  assert abs(day['calendar_totals_fluid'][0]-2*sum(x[0] for x in tb.values()))<1e-5
  assert day['time_s']==86400 and day['threads']==1
  m=camp['arms'][name]['observations'][i-3]
  for k in ('requested','completed','unreachable','unfinished','unsupported','stranded'):assert m[k]==f[k]
  near(m['completion_fraction'],f['completed']/f['requested'],1e-14)
  near(m['service_cost_s'],cost(ac),1e-9)
  near(m['road_wait_vehicle_s'],sum(x[2]+x[3] for x in day['road_ledger_by_class']),1e-8)
  assert m['car_vehicles']==day['vehicles']['offered'][0]
  if name=='g0a0':physics(p,q)
  for ff in [q/'day/run.execution.json',q/'balance.execution.json']+([D/name/f'joint_{i}.execution.json'] if name.endswith('1') else []):
   e=read(ff);assert e['exit']==0 and 0<=e['wall_s']<=7200 and 0<e['peak_rss_bytes']<=8589934592
   children.append(e)
  rows.append({'arm':name,'epoch':i,'capacity_after':tf,'L1_residual':abs(l1-2*t1),'rate_memory_residual':abs(rcalc-rep['rate_after']),'request_error':error})
  metrics[name].append(m);stocks[name].append(h);p=q
# Exact rational counts / completion fractions plus observed input-driven rate envelope.
bound=0.
for j,day in enumerate(camp['daily']):
 s,t=stocks['g1a0'][j],stocks['g1a1'][j]
 assert s.keys()==t.keys()==base.keys()
 ps,pt=sum(s.values()),sum(t.values())
 common=sum(min(s[k],t[k]) for k in s)
 tv=sum(abs(F(s[k],ps)-F(t[k],pt)) for k in s)/2
 assert tv<=1-F(common,max(ps,pt))<=1-F(sum(base.values()),max(ps,pt))
 near(float(tv),day['housing_tv'],1e-14)
 if j:
  delta=abs(metrics['g0a1'][j]['prior_cost_s']-metrics['g1a1'][j]['prior_cost_s'])
  bound=.5*bound+.5*.15/(4*7200)*delta
 near(bound,day['rate_difference_bound'],1e-14)
 actual=abs(metrics['g0a1'][j]['rate_after']-metrics['g1a1'][j]['rate_after'])
 assert actual<=bound+1e-14
 for k in ('requested','completed','unreachable','car_vehicles','road_wait_vehicle_s'):
  a,b,c,d=[F(str(metrics[n][j][k])) for n in A]
  near(float(d-c-b+a),day['effects'][k]['interaction'],1e-7)
for k in ('requested','completed','unreachable','car_vehicles','road_wait_vehicle_s'):
 a,b,c,d=[sum(F(str(x[k])) for x in metrics[n]) for n in A]
 near(float(d-c-b+a),camp['cumulative_sampled_days'][k]['interaction'],1e-7)
ratios=[F(int(sum(x['completed'] for x in metrics[n])),int(sum(x['requested'] for x in metrics[n]))) for n in A]
near(float(ratios[3]-ratios[2]-ratios[1]+ratios[0]),camp['cumulative_sampled_days']['completion_fraction_ratio_of_sums']['interaction'],1e-14)
print(json.dumps({'passed':True,'rows':rows,'new_days':len(rows),'checked_children':len(children),'max_child_rss':max(x['peak_rss_bytes'] for x in children),'max_child_wall':max(x['wall_s'] for x in children),'max_capacity_after':max(x['capacity_after'] for x in rows),'max_L1_residual':max(x['L1_residual'] for x in rows),'max_rate_memory_residual':max(x['rate_memory_residual'] for x in rows),'max_request_error':max(abs(x['request_error']) for x in rows),'zero_control_physical_checks':3,'cumulative_ratio_exact':[str(x) for x in ratios]},indent=2))
