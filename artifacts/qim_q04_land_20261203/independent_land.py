"""Independent exact source census, LP and dense traffic-input audit."""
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
camp=rd(D/'campaign.json');assert camp['passed'] and len(camp['arms'])==4
old=rd(CP/'economic.json');snap=rd(CP/'snapshot.json');blocks={b['id']:b for b in snap['blocks']}
obs=defaultdict(lambda:[[0,0],[0,0]])
for o,d,g,n,k,c in rd(CP/'day/access_0.json')['full']['choice_by_purpose_od']:
 if json.loads(g) in ('work','service'):
  gg=('work','service').index(json.loads(g));obs[d][gg][0]+=int(n);obs[d][gg][1]+=int(k)
sites=rd(D/'sites.json');assert len(sites)==234 and [x['id'] for x in sites]==sorted(old['jobs_by_block'])
density={'mixed':250,'residential':15,'commercial':450,'industrial':140}
for x in sites:
 b=blocks[x['id']];den=density[b['use']];k=math.floor(.65*b['area_m2']/10000*den)
 assert k==b['job_capacity']==x['capacity'] and b['jobs']==x['job'] and x['reserve']==k-b['jobs']
 assert x['service']==old['service_opportunities_by_block'][x['id']] and x['density']==den
 for g in range(2):
  n,c=obs[x['id']][g];assert x['requested'][g]==n and x['completed'][g]==c
  assert x['cap'][g]==(min(100,x['reserve']) if n else 0)
  assert x['score'][g]==(int(F(c,n)*1000000) if n else 0)
B=len(sites);caps=[tuple(x['cap']) for x in sites];scores=[v for x in sites for v in x['score']]
mat=np.zeros((B+2,2*B))
for i in range(B):mat[i,2*i:2*i+2]=1
mat[B,::2]=1;mat[B+1,1::2]=1
rhs=np.array([x['reserve'] for x in sites]+[1000,500])
bounds=[(0,v) for c in caps for v in c]
lp=linprog(-np.ones(2*B),A_ub=mat,b_ub=rhs,bounds=bounds,method='highs')
assert lp.success and abs(lp.fun+1500)<1e-7
opt=linprog(-np.array(scores,dtype=float),A_ub=mat,b_ub=rhs,A_eq=np.ones((1,2*B)),b_eq=[1500],bounds=bounds,method='highs')
assert opt.success and abs(opt.fun+1500000000)<1e-4
joint=rd(D/'joint/manifest.json');ju=rd(D/'joint/update.json');ids=ident(CP)
assert ju['prior_manifest_sha256']==ids['manifest_sha256'] and ju['prior_day_sha256']==ids['day_sha256'] and ju['policy']['prior_access_sha256']==ids['access_sha256']
cand=rd(D/'allocation_candidates.json');assert cand['independent_excess']==sum(max(0,sum(v)-s['reserve']) for s,v in zip(sites,cand['independent']))==272
def priority(order,shared=True):
 x=[[0,0] for _ in sites]
 for g in order:
  left=(1000,500)[g]
  for i in sorted(range(B),key=lambda i:(-sites[i]['score'][g],sites[i]['id'])):
   z=min(left,sites[i]['cap'][g],sites[i]['reserve']-x[i][1-g] if shared else sites[i]['cap'][g])
   x[i][g]=z;left-=z
   if not left:break
 return x
assert cand['independent']==priority((0,1),False)
children=[rd(D/'joint.execution.json')];rows=[]
for idx,policy in enumerate(['freeze','job_first','service_first','optimal']):
 p=D/policy;z=rd(p/'receipt.json');e=rd(p/'economic.json');a=rd(p/'allocation.json')
 assert a==camp['allocations'][idx] and z==camp['arms'][idx] and z['prior']==camp['prior']
 assert all(z['prior'][k]==v for k,v in ids.items()) and all(z['next'][k]==v for k,v in ident(p).items())
 for directory,record in [(CP,z['prior']),(p,z['next'])]:
  m=rd(directory/'balanced/manifest.json');mm=rd(directory/'balanced/mm.json')
  assert record['mm_identity']==mm['identity'] and record['schedule_identity']==m['calendar']['schedule_identity'] and record['static_identity']==m['static']['identity']
 x=[[v['job_added'],v['service_added']] for v in a['rows']]
 assert all(v['block']==s['id'] for v,s in zip(a['rows'],sites))
 if idx==0:assert sum(map(sum,x))==0
 if idx in (1,2):assert x==priority((0,1) if idx==1 else (1,0))
 assert all(0<=v[g]<=s['cap'][g] for v,s in zip(x,sites) for g in (0,1))
 assert all(sum(v)<=s['reserve'] for v,s in zip(x,sites))
 m=sum(map(sum,x));u=sum(v*g for v,g in zip(np.array(x).ravel().tolist(),scores))
 assert m==a['total'] and u==a['score']
 if idx==3:
  assert m==-round(lp.fun) and u==-round(opt.fun)
  pi=a['certificate']['potentials'];edges=[(0,1,1000,sum(v[0] for v in x),0),(0,2,500,sum(v[1] for v in x),0)]
  for i,(s,v) in enumerate(zip(sites,x)):
   for g in (0,1):edges.append((g+1,i+3,s['cap'][g],v[g],1000000-s['score'][g]))
   edges.append((i+3,B+3,s['reserve'],sum(v),0))
  rc=[]
  for u0,v,cap,flow,c in edges:
   if flow<cap:rc.append(c+pi[u0]-pi[v])
   if flow>0:rc.append(-c+pi[v]-pi[u0])
  assert min(rc)>=0 and len(rc)==a['certificate']['residual_arcs']
  assert min(rc)==a['certificate']['min_reduced_cost']
  assert a['certificate']['cut']==m
 j={s['id']:s['job']+v[0] for s,v in zip(sites,x)};ss={s['id']:s['service']+v[1] for s,v in zip(sites,x)}
 assert e['jobs_by_block']==j and e['service_opportunities_by_block']==ss and e['freight_attraction_index_by_block']==old['freight_attraction_index_by_block']
 for s,v,r in zip(sites,x,a['rows']):
  assert r['remaining']==s['reserve']-sum(v)
  near(r['net_ha_equiv'],sum(v)/s['density'],1e-12)
  assert r['net_ha_equiv']<=.65*s['area_m2']/10000-s['job']/s['density']+1e-9
 near(a['net_ha_equiv'],sum(sum(v)/s['density'] for s,v in zip(sites,x)),1e-10)
 newsnap=rd(p/'snapshot.json')
 for b in newsnap['blocks']:
  o=blocks[b['id']]
  assert b['jobs']==j.get(b['id'],0)<=b['job_capacity'] and {k:v for k,v in b.items() if k!='jobs'}=={k:v for k,v in o.items() if k!='jobs'}
 assert e['reserve_sha256']==sha(p/'allocation.json')
 prop=rd(p/'proposal/manifest.json');bal=rd(p/'balanced/manifest.json');mm=rd(p/'balanced/mm.json')
 assert mm['q04_land_choice']['reserve_sha256']==sha(p/'allocation.json') and mm['q04_land_choice']['economic_sha256']==sha(p/'economic.json')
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
 for fn in ('balance.execution.json','day/run.execution.json'):children.append(rd(p/fn))
 rows.append(dict(policy=policy,allocated=m,score=u,post_capacity=Tf,L1_residual=abs(l1-2*Tp),saturated_T_residual=abs(T-Tp),mixture_residual=mx,request_error=re))
for v in children:assert v['exit']==0 and 0<=v['wall_s']<=7200 and 0<v['peak_rss_bytes']<=8589934592
print(json.dumps(dict(passed=True,days=len(rows),children=len(children),lp_max_flow=-lp.fun,lp_max_score=-opt.fun,dual_certificate=True,
 max_post_capacity=max(x['post_capacity'] for x in rows),max_L1_residual=max(x['L1_residual'] for x in rows),max_request_error=max(abs(x['request_error']) for x in rows),rows=rows),indent=2))
