"""Test-only dense long-double audit, not a simulation backend."""
import sys,json,hashlib,math,pathlib
import numpy as np
R=pathlib.Path(sys.argv[1])
def read(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def cal(p):return read(p)['calendar']
def decode(c):
 l=c['labels']; h={l[i]:m for i,m,_ in c['homes']}
 t={json.loads(l[p]):(d,j,{l[i]:v for i,v in ds},c['profiles'][a],c['profiles'][b]) for p,a,b,d,j,ext,ds in c['targets']}
 modes={l[m]:(l[k],s,o,n) for m,k,s,o,n in c['modes']}
 choice={(l[h],json.loads(l[p])):{l[i]:v for i,v in ds} for h,p,ds in c.get('destination_choice',[])}
 return h,t,modes,choice
def matrix(c):
 h,t,_,o=decode(c); d,j,stock,*_=t['work']
 hs=sorted(h); js=sorted(stock); p=np.longdouble(sum(h.values()))
 a=np.array([h[i] for i in hs],dtype=np.longdouble)*np.longdouble(d)/p
 x=np.array([[o.get((i,'work'),{}).get(k,stock[k]) for k in js] for i in hs],dtype=np.longdouble)
 x*=a[:,None]/np.longdouble(j)
 cap=np.array([stock[k] for k in js],dtype=np.longdouble)
 assert np.max(np.abs(x.sum(axis=1)-a))<=1e-7
 return x,a,cap
def excess(x,cap):return float(np.maximum(x.sum(axis=0)-cap,0).sum())
def near(a,b,tol=1e-6):assert abs(a-b)<=tol,(a,b,tol)
def manifest_hashes(ep):
 return {'manifest_sha256':sha(ep/'balanced/manifest.json'),'mm_sha256':sha(ep/'balanced/mm.json'),'day_sha256':sha(ep/'day/day.json'),'access_sha256':sha(ep/'day/access_0.json')}
allrows=[]
for case in ('valley_v3','river_v3','coastal_v3'):
 d=R/case
 if not (d/'campaign.json').is_file():continue
 camp=read(d/'campaign.json');assert camp['passed'] and len(camp['epochs'])==3
 for n in range(1,4):
  ep=d/f'epoch_{n}'; prior=d/f'epoch_{n-1}'
  rec=read(ep/'receipt.json'); rep=rec['report'];g=read(ep/'growth.json')
  for k,v in manifest_hashes(ep).items():assert rec['next'][k]==v
  for k,v in manifest_hashes(prior).items():assert rec['prior'][k]==v
  a=cal(ep/'joint/manifest.json'); b=cal(ep/'proposal/manifest.json'); z=cal(ep/'balanced/manifest.json')
  ah,at,am,ac=decode(a);bh,bt,bm,bc=decode(b);zh,zt,zm,zc=decode(z)
  assert ah.keys()==bh.keys() and all(bh[k]>=ah[k] for k in ah)
  assert bh==zh and am==bm==zm and bt==zt and ac==bc
  assert {k:v for k,v in zc.items() if k[1]!='work'}=={k:v for k,v in bc.items() if k[1]!='work'}
  for k in at:
   assert at[k][1:]==bt[k][1:]
  for k in ['activities','intrazonal_laws','link_ids','route_arcs','route_costs','groups','allowed_turns','classes','class_names','incoming','corridors','corridor_routes','windows','signals']:
   assert read(ep/'joint/manifest.json')['static'][k]==read(ep/'balanced/manifest.json')['static'][k],k
  # Compare fixed label-keyed calendar law tables, and freight.
  def law(c):return sorted(tuple(c['labels'][i] for i in r) for r in c['laws'])
  def freight(c):return sorted((x,c['labels'][y],v) for x,y,v in c['freight'])
  assert law(a)==law(z) and freight(a)==freight(z)
  x,ra,cap=matrix(a);y,rb,cap2=matrix(b);zz,rz,cap3=matrix(z)
  assert np.array_equal(cap,cap2) and np.array_equal(cap2,cap3)
  ta,tb,tz=excess(x,cap),excess(y,cap),excess(zz,cap)
  bound=float(np.maximum(rb-ra,0).sum())
  l1=float(np.abs(zz-y).sum())
  near(ta,rep['T_old']);near(tb,rep['T_new']);near(bound,rep['row_bound']);assert tb-ta<=bound+1e-6
  assert tz<=rec['capacity']['absolute_tolerance_persons'];near(l1,2*tb)
  old=read(prior/'state.json');new=read(ep/'state.json')
  os={s['id']:s for s in old['stocks']};ns={s['id']:s for s in new['stocks']}
  assert os.keys()==ns.keys()
  for k,v in ns.items():
   assert v['original']==os[k]['original'] and v['inmigrants']>=os[k]['inmigrants'] and v['original']+v['inmigrants']<=v['base_capacity']+v['added']
  pop=sum(s['original']+s['inmigrants'] for s in ns.values())
  assert pop==rep['population_after']==g['population_after'] and sum(s['inmigrants'] for s in ns.values())+new['pending']==new['requested_inmigrants']
  cost=rec['prior_cost_s'];anchor=rec['reference_cost_s'];r0=.4 if case.startswith('coastal') else .15
  rate=0.5*rep['rate_before']+0.5*(r0/2+r0/(1+math.exp((cost-anchor)/7200))) if cost is not None else rep['rate_before']
  near(rate,rep['rate_after'],1e-14)
  near(rep['service_mechanical_delta']+rep['service_rate_delta'],rep['service_total_delta'],1e-9)
  assert abs(rep['service_quantization_delta'])<=.5+1e-9
  q=sum(t[0] for t in zt.values());f=rec['fates'];assert abs(q-f['requested'])<=1+1e-9
  assert f['requested']==sum(f[k] for k in ['completed','unreachable','unfinished','unsupported'])
  assert f['stranded']<=f['unfinished'] and f['unsupported']==0
  allrows.append({'case':case,'epoch':n,'T_old_dense':ta,'T_new_dense':tb,'T_after_dense':tz,'L1_dense':l1,'row_bound_dense':bound,'request_error':f['requested']-q,'population':pop,'service':rep['service'],'complete':f['completed'],'unreachable':f['unreachable']})
print(json.dumps({'rows':allrows,'passed':len(allrows)==9,'epochs_verified':len(allrows)},indent=2))
