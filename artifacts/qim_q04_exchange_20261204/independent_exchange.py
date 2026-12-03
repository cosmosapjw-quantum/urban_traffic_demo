"""Independent exact exchange census, reference LP and dense physical audit."""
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
origin=rd(CP/'reserve_origin.json');base={x['block']:x for x in origin['rows']}
hash=sha(CP/'reserve_origin.json')
camp=rd(D/'campaign.json');cand=rd(D/'candidates.json')
assert camp['passed'] and len(camp['arms'])==6 and camp['prior']==cand['prior']==full_ident(CP)
assert camp['origin_sha256']==cand['origin_sha256']==hash==sha(D/'reserve_origin.json')
assert cand['directions']==camp['directions'] and cand['allocations']==camp['allocations']
old=rd(CP/'economic.json');snap=rd(CP/'snapshot.json');blocks={b['id']:b for b in snap['blocks']}
prior_ac=rd(CP/'day/access_0.json')
obs=defaultdict(lambda:[0,0,0,F(0)])
for o,d,g,n,k,c in prior_ac['full']['choice_by_purpose_od']:
 g=json.loads(g)
 if g not in ('work','service'):continue
 N,K=int(n),int(k);assert N==n and K==k and 0<=K<=N and N>0
 c=F.from_float(float(c));assert 0<=c<=86400*K
 a=obs[d,g];a[0]+=N;a[1]+=K;a[2]+=int(c+F(1,2))+86400*(N-K);a[3]+=c+86400*(N-K)
sites=cand['sites'];assert len(sites)==234 and [x['id'] for x in sites]==sorted(base)
den={'residential':15,'mixed':250,'commercial':450,'industrial':140};L=31500;Q=1000000
area=[];tau=[];maxerr=0.
old_alloc={x['block']:x for x in rd(CP/'allocation.json')['rows']}
for x in sites:
 i=x['id'];b=blocks[i];b0=base[i];d=den[b['use']];k=math.floor(.65*b['area_m2']/10000*d)
 j=b['jobs'];s=old['service_opportunities_by_block'][i];rem=k-j-(s-b0['base_service'])
 assert k==b['job_capacity']==b0['atlas_capacity']==x['capacity'] and j==x['job'] and s==x['service']
 assert rem>=0 and rem==x['reserve']==old_alloc[i]['remaining'] and j>=b0['base_job'] and s>=b0['base_service']
 assert x['density']==d;area.append(L//d);ts=[]
 for idx,g in enumerate(('work','service')):
  n,k,ic,rc=obs[i,g];assert x['requested'][idx]==n and x['completed'][idx]==k
  assert x['cap'][idx]==(min(100,rem) if n else 0) and x['score'][idx]==(int(F(k,n)*Q) if n else 0)
  t=int(F(ic,n)+F(1,2)) if n else 0
  if n:
   er=abs(F(t)-rc/n);assert er<=1;maxerr=max(maxerr,float(er))
  ts.append(t)
 tau.append(ts)
assert tau==cand['tau'] and sum(x['reserve'] for x in sites)==26287
B=len(sites);caps=[tuple(x['cap']) for x in sites];scores=[v for x in sites for v in x['score']]
areas=np.repeat(area,2);times=np.array(tau).ravel()
mat=np.zeros((B+2,2*B))
for i in range(B):mat[i,2*i:2*i+2]=1
mat[B,::2]=1;mat[B+1,1::2]=1
rhs=np.array([x['reserve'] for x in sites]+[1000,500]);bounds=[(0,v) for cap in caps for v in cap]
eq=np.ones((1,2*B));sco=np.array(scores,dtype=float)/Q
f=linprog(-np.ones(2*B),A_ub=mat,b_ub=rhs,bounds=bounds,method='highs')
assert f.success;M=round(-f.fun);near(-f.fun,M,1e-7)
u=linprog(-sco,A_ub=mat,b_ub=rhs,A_eq=eq,b_eq=[M],bounds=bounds,method='highs')
assert u.success;U=round(-u.fun*Q);near(-u.fun*Q,U,1e-3);assert (M,U)==(1500,1500000000)
joint=rd(D/'joint/manifest.json');ju=rd(D/'joint/update.json')
assert ju['prior_manifest_sha256']==camp['prior']['manifest_sha256'] and ju['prior_day_sha256']==camp['prior']['day_sha256'] and ju['policy']['prior_access_sha256']==camp['prior']['access_sha256']
names=['pareto_16','exchange_j25','exchange_j50','exchange_s25','exchange_s50','exchange_joint50']
amplitudes=[(0,0),(25,0),(50,0),(0,25),(0,50),(50,50)]
ref=rd(CP/'reference/allocation.json')
assert ref==cand['allocations'][0]==rd(CP/'reference_candidates.json')['allocations'][3]
x0=[[v['job_added'],v['service_added']] for v in ref['rows']]
dirs=[];excluded=set();counts=[]
for g in (0,1):
 possible=[]
 for i,u in enumerate(sites):
  if i in excluded or x0[i][g]<50:continue
  for j,v in enumerate(sites):
   if i==j or j in excluded or area[i]!=area[j] or u['score'][g]!=v['score'][g]:continue
   h=min(x0[i][g],v['cap'][g]-x0[j][g],v['reserve']-sum(x0[j]))
   if h>=50:possible.append((tau[j][g]-tau[i][g],u['id'],v['id'],i,j,h))
 assert possible and min(x[0] for x in possible)>=0
 counts.append(len(possible))
 delta,di,ri,i,j,h=min(possible)
 d=dict(sector=g,donor=i,receiver=j,donor_id=di,receiver_id=ri,hmax=h,delta_tau_s=delta)
 assert d==cand['directions'][g];dirs.append(d);excluded.update((i,j))
assert len(excluded)==4
children=[rd(D/'joint.execution.json')];rows=[];pairs=[];max_exchange_tv_error=0.
ref_props={}
for idx,(name,hs) in enumerate(zip(names,amplitudes)):
 p=D/name
 a=rd(p/'allocation.json');z=rd(p/'receipt.json');e=rd(p/'economic.json')
 assert a==camp['allocations'][idx] and z==camp['arms'][idx] and z['passed'] and z['prior']==camp['prior'] and z['next']==full_ident(p)
 x=[[v['job_added'],v['service_added']] for v in a['rows']]
 assert all(v['block']==s['id'] for v,s in zip(a['rows'],sites))
 assert all(0<=v[g]<=s['cap'][g] for v,s in zip(x,sites) for g in (0,1))
 assert all(sum(v)<=s['reserve'] for v,s in zip(x,sites))
 assert sum(v[0] for v in x)<=1000 and sum(v[1] for v in x)<=500
 m=sum(map(sum,x));score=sum(v*g for v,g in zip(np.array(x).ravel().tolist(),scores))
 au=sum(sum(v)*d for v,d in zip(x,area));tu=sum(sum(w*t for w,t in zip(v,ts)) for v,ts in zip(x,tau))
 assert m==M==a['total'] and score==U==a['score']
 expected=[v[:] for v in x0]
 for g,d in enumerate(dirs):
  expected[d['donor']][g]-=hs[g];expected[d['receiver']][g]+=hs[g]
 assert expected==x and au==307440
 assert tu==755849+sum(h*d['delta_tau_s'] for h,d in zip(hs,dirs))
 if idx==0:
  coef=areas+16*times;W=1+1500*int(coef.max()-coef.min())
  opt=linprog(coef,A_ub=mat,b_ub=rhs,A_eq=np.vstack([eq,sco]),b_eq=[M,U/Q],bounds=bounds,method='highs')
  assert opt.success;near(opt.fun,au+16*tu,1e-5)
  c=a['certificate'];pi=c['potentials']
  assert c['lambda']==16 and c['score_scale']==W and c['area_scale']==L and c['area_units']==au and c['proxy_seconds']==tu
  assert c['min_cost']==W*(Q*m-score)+au+16*tu
  edges=[(0,1,1000,sum(v[0] for v in x),0),(0,2,500,sum(v[1] for v in x),0)]
  for i,(s,v) in enumerate(zip(sites,x)):
   for g in (0,1):edges.append((g+1,i+3,s['cap'][g],v[g],W*(Q-s['score'][g])+int(coef[2*i+g])))
   edges.append((i+3,B+3,s['reserve'],sum(v),0))
  rc=[]
  for v0,v1,cap,flow,cost in edges:
   if flow<cap:rc.append(cost+pi[v0]-pi[v1])
   if flow>0:rc.append(-cost+pi[v1]-pi[v0])
  assert min(rc)>=0 and min(rc)==c['min_reduced_cost'] and len(rc)==c['residual_arcs'] and c['cut']==m
 else:
  c=a['certificate']
  assert c['kind']=='FINITE_FEASIBLE_EXCHANGE_NOT_OPTIMALITY_CERTIFICATE' and c['amplitudes']==list(hs) and c['directions']==dirs
  assert c['reference_proxy_seconds']==755849 and c['proxy_seconds']==tu and c['proxy_delta_seconds']==tu-755849 and c['area_units']==au
 j={s['id']:s['job']+v[0] for s,v in zip(sites,x)};ss={s['id']:s['service']+v[1] for s,v in zip(sites,x)}
 assert e['jobs_by_block']==j and e['service_opportunities_by_block']==ss and e['job_stock']==sum(j.values())==49000 and e['service_stock']==sum(ss.values())==46000
 assert e['freight_attraction_index_by_block']==old['freight_attraction_index_by_block'] and e['freight_declared_kg']==21000
 rem={i:base[i]['atlas_capacity']-j[i]-(ss[i]-base[i]['base_service']) for i in j}
 assert min(rem.values())>=0 and sum(rem.values())==24787
 for s,v,a0 in zip(sites,x,a['rows']):
  assert a0['base_job']==s['job'] and a0['base_service']==s['service'] and a0['reserve']==s['reserve'] and a0['remaining']==rem[s['id']]==s['reserve']-sum(v)
  near(a0['net_ha_equiv'],sum(v)/s['density'],1e-12)
 near(a['net_ha_equiv'],au/L,1e-10)
 assert e['parent_economic_identity']==old['identity'] and e['prior']==z['prior']
 assert e['reserve_origin_sha256']==z['reserve_origin_sha256']==hash and z['allocation_sha256']==e['reserve_sha256']==sha(p/'allocation.json') and z['economic_sha256']==sha(p/'economic.json')
 newsnap=rd(p/'snapshot.json')
 for b in newsnap['blocks']:
  o=blocks[b['id']]
  assert b['jobs']==j.get(b['id'],0)<=b['job_capacity'] and {k:v for k,v in b.items() if k!='jobs'}=={k:v for k,v in o.items() if k!='jobs'}
 mm=rd(p/'balanced/mm.json');state=rd(p/'state.json')
 assert state['epoch']==15 and state['city_identity']==newsnap['identity']==e['physical_job_snapshot'] and state['stocks']==rd(CP/'state.json')['stocks']
 assert state['chain'][14]==rd(p/'growth.json') and mm['lineage']['chain_sha256'][14]==sha(p/'growth.json')
 assert mm['q04_land_choice']['reserve_sha256']==sha(p/'allocation.json') and mm['q04_land_choice']['economic_sha256']==sha(p/'economic.json') and mm['q04_land_choice']['reserve_origin_sha256']==hash
 cost=service_cost(prior_ac);rate=.5*rd(CP/'receipt.json')['rate_after']+.5*(.075+.15/(1+math.exp((cost-z['reference_cost_s'])/7200)))
 near(rate,z['rate_after'],1e-14);near(cost,mm['q04_land_choice']['prior_cost_s'],1e-9)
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
  if idx==0:ref_props[g]=(h1,w,c1,d1,J1)
  else:
   ha,wb,cb,db,Jb=ref_props[g]
   assert np.array_equal(ha,h1) and db==d1 and Jb==J1
   move=hs[0] if g=='work' else hs[1]
   tv=np.sum(abs(w/J1-wb/Jb),axis=1)/2
   err=float(np.max(abs(tv-np.longdouble(move)/J1)))
   assert err<=1e-12;max_exchange_tv_error=max(max_exchange_tv_error,err)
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
 met=z['metrics'];assert met['requested']==tot['requested'] and met['completed']==tot['completed']
 near(met['road_wait_vehicle_s'],sum(v[2]+v[3] for v in day['road_ledger_by_class']),1e-8)
 children += [rd(p/'balance.execution.json'),rd(p/'day/run.execution.json')]
 pairs.append((int(met['requested']),int(met['requested']-met['completed']),met['road_wait_vehicle_s']))
 rows.append(dict(policy=name,area_units=au,proxy_seconds=tu,remaining=sum(rem.values()),post_capacity=Tf,L1_residual=abs(l1-2*Tp),saturated_T_residual=abs(T-Tp),mixture_residual=mx,request_error=re))
n0,f0,y0=pairs[0];eligible=[0]
sel=camp['selection'];assert sel==rd(D/'selection.json')
for idx,(n,f,y) in enumerate(pairs):
 good=f<=f0 and f*n0<=f0*n
 allow=good and y0-y>=3600
 r=sel['rows'][idx]
 assert r['policy']==names[idx] and r['requested']==n and r['failures']==f and r['completion_constraint']==good and r['eligible_improvement']==allow
 near(r['wait_vehicle_s'],y,1e-8);near(r['improvement_vehicle_s'],y0-y,1e-8)
 if allow:eligible.append(idx)
best=min(eligible,key=lambda i:(pairs[i][2],i))
assert sel['selected_index']==best and sel['selected_policy']==names[best]
near(sel['improvement_vehicle_s'],y0-pairs[best][2],1e-8)
y=[v[2] for v in pairs]
for key,a,b in [('work_response',1,2),('service_response',3,4)]:
 z=sel[key];near(z['slope25_vehicle_s_per_slot'],(y[a]-y[0])/25,1e-8);near(z['slope50_vehicle_s_per_slot'],(y[b]-y[0])/50,1e-8)
 near(z['curvature_vehicle_s'],y[b]-2*y[a]+y[0],1e-8)
near(sel['mixed_response_vehicle_s'],y[5]-y[2]-y[4]+y[0],1e-8)
for file in ('balanced/manifest.json','balanced/mm.json','economic.json','allocation.json','snapshot.json','state.json','day/access_0.json'):
 assert sha(CP/'reference'/file)==sha(D/'pareto_16'/file)
assert rd(CP/'reference/receipt.json')['metrics']==camp['arms'][0]['metrics']
for v in children:assert v['exit']==0 and 0<=v['wall_s']<=7200 and 0<v['peak_rss_bytes']<=8589934592
print(json.dumps(dict(passed=True,days=len(rows),children=len(children),reference_certificates=1,lp_stages=3,max_coefficient_rounding_error_s=maxerr,eligible_pair_counts=counts,selected_policy=names[best],max_exchange_tv_error=max_exchange_tv_error,max_post_capacity=max(x['post_capacity'] for x in rows),max_L1_residual=max(x['L1_residual'] for x in rows),max_request_error=max(abs(x['request_error']) for x in rows),rows=rows),indent=2))
