"""Independent finite-ring Python oracle. Not a scientific production backend."""
from pathlib import Path
from collections import Counter
from fractions import Fraction as F
import hashlib, json, math, struct, statistics

A=Path(__file__).parent
raw=json.loads((A/'C07_matrix.json').read_bytes())
summary=json.loads((A/'C07_summary.json').read_bytes())
bench=json.loads((A/'C08_bench.json').read_bytes())
T=[(8,2,5,6,4,.75),(12,3,5,6,4,.75),(16,2.5,8,4,5,.5),(6,1,8,4,5,.5),(28,4,5,6,4,.75),(4,.5,8,4,5,.5),(10,2.5,5,6,4,.75),(14,2.5,5,6,4,.75),(6,2.5,5,6,4,.75)]
assert [tuple(x[k] for k in ('h','v','ell','cap','target','tau')) for x in raw['types']]==T
cases={'alternating':[1,0,1,0],'clustered':[1,1,0,0],'pulse':[7,8]+[6]*30,'mixed_periodic':[0,2,1,3]*8,
'pair_a':[0,0,1,1,0,0,1,1]*4,'pair_b':[0,0,0,1,0,1,1,1]*4,
'mixed_holdout':[0,2,0,1,3,2,1,0,2,3,3,0,1,2,3,1,4,0,3,2,1,5,3,4,2,1,0,3,5,4,1,2]}
held={'pair_a','pair_b','mixed_holdout'}
assert {c['name']:c['types'] for c in raw['cases']}==cases
assert {c['name'] for c in raw['cases'] if c['heldout']}==held
assert raw['horizon_s']==32 and raw['distance_m']==20 and raw['original_transport_ticks']==0
C=Counter();max_same=0.
def near(a,b):
 global max_same
 assert math.isfinite(a) and math.isfinite(b) and abs(a-b)<=3e-9*(1+max(abs(a),abs(b))), (a,b)
 max_same=max(max_same,abs(a-b))
 C['scalar_checks']+=1
def near_arr(a,b):
 assert (a is None)==(b is None)
 if a is not None:near(a,b)
def make_graph(types,arm):
 n=len(types);keys=[];ids=[]
 for i,t in enumerate(types):
  key=(i,) if arm=='Ordered' else (t,types[(i+1)%n]) if arm=='Context' else (t,)
  if key not in keys:keys.append(key)
  ids.append(keys.index(key))
 k=len(keys);ns=[ids.count(i) for i in range(k)];ts=[types[ids.index(i)] for i in range(k)]
 es=Counter(zip(ids,ids[1:]+ids[:1]))
 cols=[];counts=[];offs=[0]
 for i in range(k):
  for j in range(k):
   if es[i,j]:cols.append(j);counts.append(es[i,j])
  offs.append(len(cols))
  assert sum(es[i,j] for j in range(k))==ns[i]==sum(es[j,i] for j in range(k))
 P=[[(j,F(es[i,j],ns[i])) for j in range(k) if es[i,j]] for i in range(k)]
 if arm=='Annealed':P=[[(j,F(ns[j],n)) for j in range(k)] for i in range(k)]
 eq=arm!='Annealed' and all(offs[i+1]-offs[i]==1 for i in range(k))
 return ids,ns,ts,cols,counts,offs,P,eq
def obs(ids,ts,h,v,P,types):
 n=len(ids);hh=[h[i] for i in ids];vv=[v[i] for i in ids]
 mean=math.fsum(hh)/n;vm=math.fsum(vv)/n
 dl=[math.fsum(float(w)*v[j] for j,w in row)-v[i] for i,row in enumerate(P)]
 dh=[dl[i] for i in ids];ell=[T[i][2] for i in types];L=sum(T[i][0]+T[i][2] for i in types)
 lead=[dl[i]+v[i] for i in range(len(v))]
 return dict(mean_gap=mean,gap_variance=math.fsum((x-mean)**2 for x in hh)/n,
  gap_variance_rate=2*math.fsum((x-mean)*d for x,d in zip(hh,dh))/n,flow_veh_s=n/L*vm,mean_speed=vm,
  hazard=.8*math.fsum((l/(l+x))**2 for l,x in zip(ell,hh))/n,
  hazard_rate=-1.6*math.fsum(l*l*d/(l+x)**3 for l,x,d in zip(ell,hh,dh))/n,
  lag1_gap_product=math.fsum(hh[i]*hh[(i+1)%n] for i in range(n))/n,
  lag2_gap_product=math.fsum(hh[i]*hh[(i+2)%n] for i in range(n))/n,
  pair_product_rate=math.fsum(dh[i]*hh[(i+1)%n]+hh[i]*dh[(i+1)%n] for i in range(n))/n,
  lifted_leader_residual_max_mps=max(abs(lead[a]-vv[(i+1)%n]) for i,a in enumerate(ids)),
  first_mode=[2*math.fsum((x-mean)*fn(2*math.pi*i/n) for i,x in enumerate(hh))/n for fn in (math.cos,math.sin)])
def mobility(p,u,nu,dt):
 k=.4+nu;l=.5;pe=.4/k
 ek=math.exp(-k*dt);el=math.exp(-l*dt);z=(l-k)*dt
 c=l*dt*el*(1+z/2+z*z/6+z*z*z/24) if abs(z)<1e-6 else l*(ek-el)/(l-k)
 pn=pe+(p-pe)*ek;un=pe+(u-pe)*el+(p-pe)*c
 dx=pe*dt+(p-pe)*(-math.expm1(-k*dt))/k-2*(un-u)
 return pn,un,dx
def rhs(h,v,ts,P):
 return ([math.fsum(float(w)*v[j] for j,w in row)-v[i] for i,row in enumerate(P)],
         [(min(T[t][3],max(0,h[i]/T[t][4]))-v[i])/T[t][5] for i,t in enumerate(ts)])
def check_cone(h,v,ts,ns,g):
 assert all(x>=-1e-10 and y>=-1e-10 and y<=T[t][3]+1e-10 and x>=2*y-1e-10 for x,y,t in zip(h,v,ts))
 assert abs(sum(n*x for n,x in zip(ns,h))-g)<1e-8*(1+g)
 C['cone_states']+=1
def verify(r):
 types=cases[r['scenario']];arm=r['arm'];dt=r['dt'];ids,ns,ts,cols,cnt,offs,P,eq=make_graph(types,arm)
 g=r['graph'];assert (g['owners'],g['weights'],g['types'],g['columns'],g['edge_counts'],g['offsets'],g['equitable'])==(ids,ns,ts,cols,cnt,offs,eq)
 G=sum(T[i][0] for i in types);L=sum(T[i][0]+T[i][2] for i in types)
 near(g['initial_gap_sum_m'],G);near(g['ring_length_m'],L)
 h=[T[t][0] for t in ts];v=[T[t][1] for t in ts];d=[0.]*len(ts);arr=[None]*len(ts)
 p=u=pf=uf=1.;clock=0.;phi=(L-G)/L;eta=.8
 nu_fixed=.8/2*((phi/(1-(1-phi)*eta))**2+(phi/(1+(1-phi)*eta))**2)
 near(r['static_eta8_hazard'],nu_fixed)
 for tick in range(round(32/dt)+1):
  t=tick*dt
  if tick%round(1/dt)==0:
   x=r['samples'][round(t)];assert x['t']==t
   for k,vs in [('h',h),('v',v),('d',d)]:
    for a,b in zip(x['state'][k],vs,strict=True):near(a,b)
   for a,b in zip(x['state']['arrival'],arr,strict=True):near_arr(a,b)
   want=obs(ids,ts,h,v,P,types)
   for k,q in want.items():
    if k=='first_mode':
     for a,b in zip(x['obs'][k],q):near(a,b)
    else:near(x['obs'][k],q)
   near(x['passive']['p'],p);near(x['passive']['u'],u);near(x['passive_clock_s'],clock)
   C['sample_observations']+=1
  if t==32:break
  nu=.8*math.fsum(n*(T[k][2]/(T[k][2]+x))**2 for n,k,x in zip(ns,ts,h))/len(ids)
  p,u,dx=mobility(p,u,nu,dt);clock+=dx;pf,uf,_=mobility(pf,uf,nu_fixed,dt)
  dh,dv=rhs(h,v,ts,P)
  h1=[x+dt*y for x,y in zip(h,dh)];v1=[x+dt*y for x,y in zip(v,dv)]
  dh1,dv1=rhs(h1,v1,ts,P)
  h2=[x+dt*y for x,y in zip(h1,dh1)];v2=[x+dt*y for x,y in zip(v1,dv1)]
  for hs,vs in [(h1,v1),(h2,v2)]:check_cone(hs,vs,ts,ns,G)
  for i,(v0,w) in enumerate(zip(v,v1)):
   inc=dt*(v0+w)/2
   if arr[i] is None and d[i]+inc>=20:
    rem=20-d[i];acc=(w-v0)/dt
    z=v0+math.sqrt(max(0,v0*v0+2*acc*rem))
    assert z>0;arr[i]=t+2*rem/z
   d[i]+=inc
  h=[(x+y)/2 for x,y in zip(h,h2)];v=[(x+y)/2 for x,y in zip(v,v2)]
  check_cone(h,v,ts,ns,G);C['group_steps']+=len(ns)
 for i,m in enumerate(r['marks']):
  assert (m['owner'],m['atom'],m['group'],m['birth_s'],m['route'],m['class_length_m'])==(i,types[i],ids[i],-(i%4),i%2,T[types[i]][2])
  near_arr(m['arrival_s'],arr[ids[i]]);C['marked_arrivals']+=1
 near(r['static_eta8_final']['p'],pf);near(r['static_eta8_final']['u'],uf)
 assert r['passive_hazard_only']
 C['runs']+=1

by={(r['scenario'],r['arm'],r['dt']):r for r in raw['runs']}
assert len(by)==112
for r in by.values():verify(r)
# Independent high-accuracy ordered micro trajectory using classical RK4.
def rk4(types,dt):
 n=len(types);h=[T[i][0] for i in types];v=[T[i][1] for i in types];d=[0.]*n;arrival=[None]*n
 P=[[( (i+1)%n, F(1))] for i in range(n)];ids=list(range(n))
 def f(y):
  h=y[:n];v=y[n:2*n]
  return [v[(i+1)%n]-v[i] for i in range(n)]+[(min(T[t][3],max(0,h[i]/T[t][4]))-v[i])/T[t][5] for i,t in enumerate(types)]+v
 y=h+v+d;samples=[]
 def add(a,b,s):return [x+s*z for x,z in zip(a,b)]
 for j in range(round(32/dt)+1):
  t=j*dt
  if j%round(1/dt)==0:
   samples.append(dict(h=y[:n],v=y[n:2*n],d=y[2*n:],obs=obs(ids,types,y[:n],y[n:2*n],P,types)))
  if t==32:break
  a=f(y);b=f(add(y,a,dt/2));c=f(add(y,b,dt/2));e=f(add(y,c,dt))
  q=[x+dt*(u+2*w+2*z+s)/6 for x,u,w,z,s in zip(y,a,b,c,e)]
  for i in range(n):
   u,w=y[2*n+i],q[2*n+i]
   if arrival[i] is None and w>=20:
    # Linear distance interpolation, independent of SSPRK stage event root.
    arrival[i]=t+dt*(20-u)/(w-u)
  y=q
 return samples,arrival
rk={};conv=[]
for name,types in cases.items():
 ref,arr=rk4(types,1/128);rk[name]=(ref,arr)
 for dt in (.5,.25,.125,.0625):
  r=by[name,'Ordered',dt];errs=[0.,0.,0.,0.]
  for x,y in zip(r['samples'],ref):
   for i,k in enumerate(('h','v','d')):
    errs[i]=max(errs[i],max(abs(a-b) for a,b in zip(x['state'][k],y[k])))
  errs[3]=max(abs(m['arrival_s']-t) for m,t in zip(r['marks'],arr))
  conv.append(dict(scenario=name,dt=dt,max_gap_m=errs[0],max_speed_mps=errs[1],max_distance_m=errs[2],max_arrival_s=errs[3]))
  C['rk4_grid_comparisons']+=1
 C['independent_micro_replays']+=1
# Independent aggregate gate over verified native observations (and robustness
# to RK4 reference as additional diagnostic, not replacement of frozen gate).
def err(name,arm,dt,ref,arr):
 r=by[name,arm,dt];g=ref[0]['obs']['mean_gap'];f=len(cases[name])/r['graph']['ring_length_m']*6
 z=[sum(abs(x['obs'][k]-y['obs'][k])/scale for x,y in zip(r['samples'],ref))/33 for k,scale in [('gap_variance',g*g),('flow_veh_s',f),('hazard',.8)]]
 ages=[abs(x['arrival_s']-y) for x,y in zip(r['marks'],arr)];return z+[sum(ages)/len(ages)/32]
aggs={};rkaggs={}
for arm,dt in [('Ordered',.125),('Annealed',.0625),('Local',.0625),('Context',.0625)]:
 vals=[];qvals=[]
 for name in sorted(held):
  r=by[name,'Ordered',.0625];vals.append(err(name,arm,dt,r['samples'],[m['arrival_s'] for m in r['marks']]))
  qvals.append(err(name,arm,dt,*rk[name]))
 key='OrderedAdjacent' if arm=='Ordered' else arm
 aggs[key]=[sum(x)/3 for x in zip(*vals)];rkaggs[key]=[sum(x)/3 for x in zip(*qvals)]
 for a,b in zip(aggs[key],next(x['errors'] for x in summary['aggregates'] if x['arm']==key)):near(a,b)
gate=lambda a:all(aggs['Annealed'][j]-aggs[a][j]>aggs['OrderedAdjacent'][j] for j in (0,1,3))
assert not gate('Local') and gate('Context') and summary['selected']=='Context'
# One exact repeated motif, independently reconstruct full benchmark byte digest
# from the actual smaller fine ordered physical state; no timing reproduction.
r=by['mixed_periodic','Ordered',.0625];s=r['samples'][-1]['state']
sha=hashlib.sha256()
for i in range(32768):
 a=i%4
 for k in ('h','v','d'):sha.update(struct.pack('<d',s[k][a]))
 t=s['arrival'][a];sha.update(b'\x01' if t is not None else b'\x00')
 if t is not None:sha.update(struct.pack('<d',t))
assert sha.hexdigest()==bench['reference_owner_digest']
assert len(bench['trials'])==12 and all(x['owner_state_sha256']==sha.hexdigest() for x in bench['trials'])
times={}
for name in sorted({x['name'] for x in bench['trials']}):
 q=[x for x in bench['trials'] if x['name']==name]
 assert len(q)==3
 times[name]={k:statistics.median(x[k] for x in q) for k in ['wall_s','step_sum_s','sample_observe_s','tick_p50_s','tick_p95_s']}
print(json.dumps(dict(status='VERIFIED_SCOPED',**C,max_same_law_absolute_difference=max_same,
 ordered_independent_reference='RK4 dt=1/128s, sampled at integer seconds; linear event interpolation',
 convergence=conv,heldout_aggregates=aggs,heldout_rk4_diagnostic=rkaggs,bench_owner_digest=sha.hexdigest(),bench_medians=times,
 scope='all112 independent SSPRK2 trajectory and passive response checks, seven independent ordered RK4 trajectories, matched gate and exact motif digest; no network solver'),indent=2))
