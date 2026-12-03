"""Independent dense long-double and exact-rational audit; never a runtime backend."""
import json,pathlib,sys,hashlib
from fractions import Fraction as F
import numpy as np
R=pathlib.Path(sys.argv[1]);D=R/'valley_factorial';P=R/'valley_v3/epoch_2';E=R/'valley_v3/epoch_3'
def load(p): return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def decode(m):
 c=m['calendar'];l=c['labels']
 h={l[i]:v for i,v,k in c['homes']}
 t={json.loads(l[p]):(q,j,{l[i]:v for i,v in ds},c['profiles'][o],c['profiles'][b]) for p,o,b,q,j,e,ds in c['targets']}
 q={(l[h],json.loads(l[p])):{l[i]:v for i,v in ds} for h,p,ds in c.get('destination_choice',[])}
 modes={l[m]:(l[k],s,o,n) for m,k,s,o,n in c['modes']}
 return h,t,q,modes
def dense(m):
 h,t,q,_=decode(m);d,j,s,*_=t['work'];hs=sorted(h);js=sorted(s)
 a=np.array([h[i] for i in hs],dtype=np.longdouble)*np.longdouble(d)/np.longdouble(sum(h.values()))
 x=np.array([[q.get((i,'work'),{}).get(k,s[k]) for k in js] for i in hs],dtype=np.longdouble)
 x*=a[:,None]/np.longdouble(j)
 caps=np.array([s[k] for k in js],dtype=np.longdouble)
 assert np.max(abs(x.sum(axis=1)-a))<1e-6
 return x,a,caps
def excess(x,j):return float(np.maximum(x.sum(axis=0)-j,0).sum())
def near(a,b,tol=1e-6): assert abs(a-b)<=tol,(a,b,tol)
def source_hashes(p):
 return {'manifest_sha256':sha(p/'balanced/manifest.json'),'mm_sha256':sha(p/'balanced/mm.json'),'access_sha256':sha(p/'day/access_0.json'),'day_sha256':sha(p/'day/day.json')}
rec=load(D/'factorial.json');assert rec['all_arms_completed']
results={};st={}
for arm in ('g0a0','g0a1','g1a0','g1a1'):
 p=D/arm;z=load(p/'receipt.json');rep=z['report']
 for k,h in source_hashes(P).items():assert z['prior'][k]==h
 for k,h in source_hashes(p).items():assert z['next'][k]==h
 old=load(P/'balanced/manifest.json') if arm.endswith('0') else load(D/'joint/manifest.json')
 prop=load(p/'proposal/manifest.json');bal=load(p/'balanced/manifest.json')
 ho,to,qo,mo=decode(old);hp,tp,qp,mp=decode(prop);hb,tb,qb,mb=decode(bal)
 assert hp==hb and tp==tb and mo==mp==mb and qo==qp
 assert all(to[k][1:]==tp[k][1:] for k in to)
 assert {k:v for k,v in qp.items() if k[1]!='work'}=={k:v for k,v in qb.items() if k[1]!='work'}
 x,a,c=dense(old);y,b,c2=dense(prop);v,b2,c3=dense(bal)
 assert np.array_equal(c,c2) and np.array_equal(c2,c3)
 t0=excess(x,c);t1=excess(y,c2);tf=excess(v,c3)
 l1=float(np.abs(v-y).sum());bound=float(np.maximum(b-a,0).sum())
 near(t0,rep['T_old']);near(t1,rep['T_new']);near(bound,rep['row_bound']);near(l1,2*t1)
 assert t1<=t0+bound+1e-6 and tf<=z['capacity']['absolute_tolerance_persons']
 ac=load(p/'day/access_0.json');day=load(p/'day/day.json')
 f=ac['full']['totals'];assert f['requested']==sum(f[k] for k in ('completed','unreachable','unfinished','unsupported'))
 assert abs(sum(k[0] for k in tb.values())-f['requested'])<=1+1e-9 and f['stranded']<=f['unfinished']
 for k in ('requested','completed','unreachable','unfinished','unsupported','stranded'):assert z['metrics'][k]==f[k]
 assert day['time_s']==86400 and day['threads']==1
 st[arm]=load(p/'state.json')
 assert sum(x['original']+x['inmigrants'] for x in st[arm]['stocks'])==rep['population_after']
 assert all(x['original']+x['inmigrants']<=x['base_capacity']+x['added'] for x in st[arm]['stocks'])
 results[arm]={'T_before':t1,'T_after':tf,'L1':l1,'row_bound':bound,'requested':int(f['requested']),'completed':int(f['completed']),'unreachable':int(f['unreachable']),'completion_fraction':F(int(f['completed']),int(f['requested']))}
assert st['g0a0']['stocks']==st['g0a1']['stocks'] and st['g1a0']['stocks']==st['g1a1']['stocks']
for k in ('requested','completed','unreachable','completion_fraction'):
 a,b,c,d=[results[s][k] for s in ('g0a0','g0a1','g1a0','g1a1')]
 near(float(d-c-b+a),rec['contrasts'][k]['interaction'],1e-12)
 near(float((c-a+d-b)/2),rec['contrasts'][k]['growth_symmetric'],1e-12)
 near(float((b-a+d-c)/2),rec['contrasts'][k]['adaptation_symmetric'],1e-12)
for f in ('balanced/manifest.json','balanced/mm.json','state.json','snapshot.json','day/access_0.json'):
 assert sha(E/f)==sha(D/'g1a1'/f)
def compare_phys(a,b):
 x=load(a/'day/day.json');y=load(b/'day/day.json')
 for k in ('persons','vehicles','cargo_kg','freight','product','road_ledger_by_class','road_totals','offer_entry_audit','car_travel_time_s','qim_choice_by_purpose_od','qim_choice_by_purpose_hour'):assert x[k]==y[k],k
 assert {k:v for k,v in x['multimodal'].items() if k!='input_identity'}=={k:v for k,v in y['multimodal'].items() if k!='input_identity'}
 assert [{k:v for k,v in r.items() if k!='wall_s'} for r in x['hourly']]==[{k:v for k,v in r.items() if k!='wall_s'} for r in y['hourly']]
 assert load(a/'day/access_0.json')['full']==load(b/'day/access_0.json')['full']
compare_phys(P,D/'g0a0');compare_phys(E,D/'g1a1')
for z in results.values():z['completion_fraction']=str(z['completion_fraction'])
print(json.dumps({'passed':True,'arms':results,'physical_noop_equal':True,'slow_restart_files_equal':5,'max_post_capacity_excess':max(z['T_after'] for z in results.values()),'max_l1_residual':max(abs(z['L1']-2*z['T_before']) for z in results.values())},indent=2))
