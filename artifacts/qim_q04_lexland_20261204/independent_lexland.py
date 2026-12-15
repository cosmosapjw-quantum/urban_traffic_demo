"""Independent persistent-land three-stage LP and dense transport audit."""
import json,pathlib,sys,hashlib,math
from fractions import Fraction as F
from collections import defaultdict
import numpy as np
from scipy.optimize import linprog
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
def full_ident(p):
 m=rd(p/'balanced/manifest.json');mm=rd(p/'balanced/mm.json')
 return dict(**ident(p),mm_identity=mm['identity'],schedule_identity=m['calendar']['schedule_identity'],static_identity=m['static']['identity'])
def service_cost(ac):
 n=0;c=F(0)
 for _,_,g,N,K,C in ac['full']['choice_by_purpose_od']:
  if json.loads(g)=='service':n+=int(N);c+=F(str(C))+(int(N)-int(K))*86400
 return float(c/n)
origin=rd(CP/'allocation.json');base={x['block']:x for x in origin['rows']}
hash=sha(CP/'allocation.json');camp=rd(D/'campaign.json')
assert camp['passed'] and camp['origin_sha256']==hash==sha(D/'reserve_origin.json') and len(camp['arms'])==2
assert camp['prior']==full_ident(CP)
den={'residential':15,'mixed':250,'commercial':450,'industrial':140}
L=31500;W=1+1500*2030;Q=1000000
rows=[];children=[];certificates=0
for idx,name in enumerate(('score_only','lex_area')):
 prior=CP;latent=camp['initial_rate'];cum=0
 for epoch in (13,14):
  ep=D/name/f'epoch_{epoch}';p=ep/'actual'
  c=rd(ep/'candidates.json');trow=rd(ep/'transition.json');z=rd(p/'receipt.json');e=rd(p/'economic.json')
  assert camp['arms'][idx]['history'][epoch-13]==trow and trow['receipt']==z and z['passed']
  old=rd(prior/'economic.json');old_snap=rd(prior/'snapshot.json');blocks={b['id']:b for b in old_snap['blocks']}
  obs=defaultdict(lambda:[[0,0],[0,0]])
  prior_ac=rd(prior/'day/access_0.json')
  for o,d,g,n,k,cost in prior_ac['full']['choice_by_purpose_od']:
   if json.loads(g) in ('work','service'):
    gg=('work','service').index(json.loads(g));obs[d][gg][0]+=int(n);obs[d][gg][1]+=int(k)
  sites=c['sites'];assert len(sites)==234 and [x['id'] for x in sites]==sorted(base)
  area=[]
  for x in sites:
   b=blocks[x['id']];b0=base[x['id']];d=den[b['use']];k=math.floor(.65*b['area_m2']/10000*d)
   j=b['jobs'];s=old['service_opportunities_by_block'][x['id']]
   rem=k-j-(s-b0['base_service'])
   assert k==b['job_capacity']==b0['atlas_capacity']==x['capacity'] and j==x['job'] and s==x['service']
   assert rem>=0 and rem==x['reserve'] and j>=b0['base_job'] and s>=b0['base_service']
   if epoch==13:assert rem==b0['remaining'] and j==b0['base_job']+b0['job_added'] and s==b0['base_service']+b0['service_added']
   else:assert rem=={r['block']:r['remaining'] for r in rd(prior/'allocation.json')['rows']}[x['id']]
   assert x['density']==d;area.append(L//d)
   for g in (0,1):
    n,k=obs[x['id']][g];assert x['requested'][g]==n and x['completed'][g]==k
    assert x['cap'][g]==(min(100,rem) if n else 0) and x['score'][g]==(int(F(k,n)*Q) if n else 0)
  assert c['reserve_before']==sum(s['reserve'] for s in sites)==29287-1500*(epoch-13)
  B=len(sites);caps=[tuple(x['cap']) for x in sites];scores=[v for x in sites for v in x['score']];areas=np.repeat(area,2)
  mat=np.zeros((B+2,2*B))
  for i in range(B):mat[i,2*i:2*i+2]=1
  mat[B,::2]=1;mat[B+1,1::2]=1
  rhs=np.array([x['reserve'] for x in sites]+[1000,500]);bounds=[(0,v) for cap in caps for v in cap]
  eq=np.ones((1,2*B));sco=np.array(scores,dtype=float)/Q
  f=linprog(-np.ones(2*B),A_ub=mat,b_ub=rhs,bounds=bounds,method='highs')
  assert f.success;M=round(-f.fun);near(-f.fun,M,1e-7)
  u=linprog(-sco,A_ub=mat,b_ub=rhs,A_eq=eq,b_eq=[M],bounds=bounds,method='highs')
  assert u.success;U=round(-u.fun*Q);near(-u.fun*Q,U,1e-3)
  opt=linprog(areas,A_ub=mat,b_ub=rhs,A_eq=np.vstack([eq,sco]),b_eq=[M,U/Q],bounds=bounds,method='highs')
  assert opt.success;A=round(opt.fun);near(opt.fun,A,1e-6)
  assert (M,U,A)==(1500,1500000000,105000)
  for mode in ('score_only','lex_area'):
   a=c[mode];x=[[v['job_added'],v['service_added']] for v in a['rows']]
   assert all(v['block']==s['id'] for v,s in zip(a['rows'],sites))
   assert all(0<=v[g]<=s['cap'][g] for v,s in zip(x,sites) for g in (0,1))
   assert all(sum(v)<=s['reserve'] for v,s in zip(x,sites))
   assert sum(v[0] for v in x)<=1000 and sum(v[1] for v in x)<=500
   m=sum(map(sum,x));score=sum(v*g for v,g in zip(np.array(x).ravel().tolist(),scores));au=sum(sum(v)*d for v,d in zip(x,area))
   assert m==M==a['total'] and score==U==a['score']
   assert au==c[mode+'_area_units'] if mode=='score_only' else au==c['lex_area_units']==A
   cert=a['certificate'];pi=cert['potentials']
   w=W if mode=='lex_area' else 1
   if mode=='lex_area':assert cert['score_scale']==W and cert['area_scale']==L and cert['area_units']==au
   edges=[(0,1,1000,sum(v[0] for v in x),0),(0,2,500,sum(v[1] for v in x),0)]
   for i,(s,v) in enumerate(zip(sites,x)):
    for g in (0,1):edges.append((g+1,i+3,s['cap'][g],v[g],w*(Q-s['score'][g])+(area[i] if mode=='lex_area' else 0)))
    edges.append((i+3,B+3,s['reserve'],sum(v),0))
   rc=[]
   for v0,v1,cap,flow,cost in edges:
    if flow<cap:rc.append(cost+pi[v0]-pi[v1])
    if flow>0:rc.append(-cost+pi[v1]-pi[v0])
   assert min(rc)>=0 and min(rc)==cert['min_reduced_cost'] and len(rc)==cert['residual_arcs'] and cert['cut']==m
   assert cert['min_cost']==w*(Q*m-score)+(au if mode=='lex_area' else 0)
   for s,v,a0 in zip(sites,x,a['rows']):
    assert a0['base_job']==s['job'] and a0['base_service']==s['service'] and a0['reserve']==s['reserve'] and a0['remaining']==s['reserve']-sum(v)
    near(a0['net_ha_equiv'],sum(v)/s['density'],1e-12)
   near(a['net_ha_equiv'],au/L,1e-10);certificates+=1
  a=rd(p/'allocation.json');assert a==c[name]
  assert z['prior']==c['prior']==full_ident(prior) and z['next']==full_ident(p)
  assert e['prior']==z['prior'] and e['parent_economic_identity']==old['identity']
  assert e['reserve_origin_sha256']==z['reserve_origin_sha256']==hash
  assert e['reserve_sha256']==z['allocation_sha256']==sha(p/'allocation.json') and z['economic_sha256']==sha(p/'economic.json')
  x=[[v['job_added'],v['service_added']] for v in a['rows']]
  j={s['id']:s['job']+v[0] for s,v in zip(sites,x)};ss={s['id']:s['service']+v[1] for s,v in zip(sites,x)}
  assert e['jobs_by_block']==j and e['service_opportunities_by_block']==ss and e['freight_attraction_index_by_block']==old['freight_attraction_index_by_block']
  assert e['job_stock']==sum(j.values())==46000+1000*(epoch-12)
  assert e['service_stock']==sum(ss.values())==44500+500*(epoch-12)
  newrem={i:base[i]['atlas_capacity']-j[i]-(ss[i]-base[i]['base_service']) for i in j}
  assert min(newrem.values())>=0 and sum(newrem.values())==c['reserve_after']==trow['reserve_after']==c['reserve_before']-M
  assert all(newrem[r['block']]==r['remaining'] for r in a['rows'])
  area_now=sum(sum(v)*d for v,d in zip(x,area));cum+=area_now
  original=sum((base[s['id']]['reserve']-base[s['id']]['remaining'])*d for s,d in zip(sites,area))
  area_total=sum((base[s['id']]['reserve']-newrem[s['id']])*d for s,d in zip(sites,area))
  assert area_now==trow['selected_area_units'] and cum==trow['cumulative_area_units'] and area_total==trow['area_from_epoch11_units']==cum+original
  newsnap=rd(p/'snapshot.json')
  for b in newsnap['blocks']:
   o=blocks[b['id']]
   assert b['jobs']==j.get(b['id'],0)<=b['job_capacity'] and {k:v for k,v in b.items() if k!='jobs'}=={k:v for k,v in o.items() if k!='jobs'}
  mm=rd(p/'balanced/mm.json');state=rd(p/'state.json')
  assert state['epoch']==epoch and state['city_identity']==newsnap['identity']==e['physical_job_snapshot'] and state['stocks']==rd(CP/'state.json')['stocks']
  assert state['chain'][epoch-1]==rd(p/'growth.json') and mm['lineage']['chain_sha256'][epoch-1]==sha(p/'growth.json')
  assert mm['q04_land_choice']['reserve_sha256']==sha(p/'allocation.json') and mm['q04_land_choice']['economic_sha256']==sha(p/'economic.json') and mm['q04_land_choice']['reserve_origin_sha256']==hash
  cost=service_cost(prior_ac);rate=.5*latent+.5*(.075+.15/(1+math.exp((cost-camp['reference_cost_s'])/7200)))
  near(rate,z['rate_after'],1e-14);near(cost,mm['q04_land_choice']['prior_cost_s'],1e-9);latent=rate
  joint=rd(ep/'joint/manifest.json');ju=rd(ep/'joint/update.json')
  assert ju['prior_manifest_sha256']==z['prior']['manifest_sha256'] and ju['prior_day_sha256']==z['prior']['day_sha256'] and ju['policy']['prior_access_sha256']==z['prior']['access_sha256']
  prop=rd(p/'proposal/manifest.json');bal=rd(p/'balanced/manifest.json')
  h,t,qs,mo,fr=decode(prop);hb,tb,qb,mb,fb=decode(bal);hj,tj,qj,mj,fj=decode(joint)
  assert h==hb==hj and t==tb and mo==mb==mj and fr==fb==e['freight_declared_kg_by_block']
  assert {k:v for k,v in qs.items() if k[1]!='work'}=={k:v for k,v in qb.items() if k[1]!='work'}
  for k in joint['static']:
   if k not in ('identity','city_identity','schedule_identity'):assert joint['static'][k]==bal['static'][k]
  mx=0.
  for g in ('work','school','service'):
   st=j if g=='work' else ss
   assert t[g][2]==st and t[g][1]==sum(st.values()) and tj[g][3:]==t[g][3:]
   h0,v,c0,d,J=dense(joint,g);h1,w,c1,d1,J1=dense(prop,g)
   assert np.array_equal(h0,h1)
   err=float(np.max(abs(w-v-(c1-c0)[None,:])));assert err<1e-9;mx=max(mx,err)
   assert float(np.max(np.sum(abs(w/J1-v/J),axis=1)/2))<=(J1-J)/J1+1e-12
   if g=='work':
    T=excess(h0,v,c0,d,J);Tp=excess(h1,w,c1,d1,J1);hh,w1,c2,d2,J2=dense(bal,g)
    Tf=excess(hh,w1,c2,d2,J2);l1=float(np.sum(abs(w1-w)*h1[:,None]))
    near(T,Tp,1e-8);near(l1,2*Tp,1e-7);assert Tf<=z['capacity']['absolute_tolerance_persons']
  day=rd(p/'day/day.json');ac=rd(p/'day/access_0.json');tot=ac['full']['totals']
  assert tot['requested']==sum(tot[k] for k in ('completed','unreachable','unfinished','unsupported'))
  assert tot['stranded']==tot['unfinished']==tot['unsupported']==0
  re=tot['requested']-sum(v[0] for v in t.values());assert abs(re)<=1+1e-9
  near(day['calendar_totals_fluid'][0],2*sum(v[0] for v in t.values()),1e-5);near(day['calendar_totals_fluid'][2],21000,1e-7)
  assert day['threads']==1 and day['time_s']==86400 and day['freight']['plan']['max_truck_load_kg']<=2000
  near(day['cargo_kg']['requested'],day['cargo_kg']['delivered'],1e-7)
  po=per_purpose(ac,t)
  for g,o in po.items():
   y=z['purpose_observations'][g];assert y['requested']==o['requested'] and y['completed']==o['completed']
   near(y['requested_weighted_destination_coverage'],o['coverage'],1e-13);near(y['full_denominator_cost_s'],o['cost'],1e-8)
  m=z['metrics'];assert m['requested']==tot['requested'] and m['completed']==tot['completed']
  near(m['road_wait_vehicle_s'],sum(v[2]+v[3] for v in day['road_ledger_by_class']),1e-8)
  children += [rd(ep/'joint.execution.json'),rd(p/'balance.execution.json'),rd(p/'day/run.execution.json')]
  rows.append(dict(policy=name,epoch=epoch,max_flow=M,max_score=U,min_area_units=A,selected_area_units=area_now,cumulative_area_units=cum,remaining=sum(newrem.values()),post_capacity=Tf,L1_residual=abs(l1-2*Tp),saturated_T_residual=abs(T-Tp),mixture_residual=mx,request_error=re))
  prior=p
for v in children:assert v['exit']==0 and 0<=v['wall_s']<=7200 and 0<v['peak_rss_bytes']<=8589934592
print(json.dumps(dict(passed=True,days=len(rows),children=len(children),certificates=certificates,lp_stages=3*len(rows),max_post_capacity=max(x['post_capacity'] for x in rows),max_L1_residual=max(x['L1_residual'] for x in rows),max_request_error=max(abs(x['request_error']) for x in rows),rows=rows),indent=2))
