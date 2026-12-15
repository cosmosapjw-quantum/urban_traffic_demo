"""Independent test-only audit: exact rational counts/rank/contrasts and dense long-double stock algebra."""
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
snap=rd(CP/'snapshot.json');b0={x['id']:x for x in snap['blocks']}
source=rd(CP/'day/access_0.json');doors={x[0] for x in rd(CP/'balanced/mm.json')['doors']}
counts=defaultdict(lambda:[0,0])
for o,d,g,n,k,c in source['full']['choice_by_purpose_od']:
 if g=='"work"':counts[d][0]+=int(n);counts[d][1]+=int(k)
candidates=[]
for k,b in b0.items():
 n,c=counts[k]
 if b['jobs']>0 and b['job_capacity']>b['jobs'] and n>0 and k in doors:
  candidates.append((F(c,n),k,min(100,b['job_capacity']-b['jobs'])))
left=1000;delta={}
for score,k,cap in sorted(candidates,key=lambda x:(-x[0],x[1])):
 x=min(cap,left);delta[k]=x;left-=x
 if not left:break
assert left==0
old={k:b['jobs'] for k,b in b0.items() if b['jobs']>0}
new={k:v+delta.get(k,0) for k,v in old.items()}
assert sum(old.values())==42000 and sum(new.values())==43000
maps=[old,new]
camp=rd(D/'campaign.json');assert camp['passed'] and len(camp['arms'])==8
joint=rd(D/'joint/manifest.json');jh,jt,jq,jm,jf=decode(joint)
ju=rd(D/'joint/update.json');ids=ident(CP)
assert ju['prior_manifest_sha256']==ids['manifest_sha256'] and ju['prior_day_sha256']==ids['day_sha256'] and ju['policy']['prior_access_sha256']==ids['access_sha256']
rows=[];children=[rd(D/'joint.execution.json')]
for mask in range(8):
 p=D/f'arm_{mask}';z=rd(p/'receipt.json');e=rd(p/'economic.json')
 assert z==camp['arms'][mask] and z['passed'] and z['mask']==mask
 for k,v in ids.items():assert z['prior'][k]==v
 for k,v in ident(p).items():assert z['next'][k]==v
 J,S,H=mask&1,(mask>>1)&1,(mask>>2)&1
 assert e['jobs_by_block']==maps[J] and e['service_opportunities_by_block']==maps[S] and e['freight_attraction_index_by_block']==maps[H]
 assert e['job_stock']==42000+1000*J and e['service_stock']==42000+1000*S and e['freight_index']==42000+1000*H
 ss=rd(p/'snapshot.json');assert ss['identity']==e['physical_job_snapshot']
 for b in ss['blocks']:
  oldb=b0[b['id']];assert b['jobs']==oldb['jobs']+J*delta.get(b['id'],0)
  assert {k:v for k,v in b.items() if k!='jobs'}=={k:v for k,v in oldb.items() if k!='jobs'}
 assert {k:v for k,v in ss.items() if k not in ('blocks','identity')}=={k:v for k,v in snap.items() if k not in ('blocks','identity')}
 prop=rd(p/'proposal/manifest.json');bal=rd(p/'balanced/manifest.json');mm=rd(p/'balanced/mm.json')
 assert mm['q04_sector_choice']['economic_sha256']==sha(p/'economic.json') and mm['q04_sector_choice']['economic_identity']==e['identity']
 h,t,q,mo,fr=decode(prop);hb,tb,qb,mb,fb=decode(bal)
 assert h==hb==jh and t==tb and mo==mb==jm and fr==fb==e['freight_declared_kg_by_block']
 assert {k:v for k,v in q.items() if k[1]!='work'}=={k:v for k,v in qb.items() if k[1]!='work'}
 for g in ('work','school','service'):
  bit=J if g=='work' else S
  assert t[g][2]==maps[bit] and t[g][1]==sum(maps[bit].values())
  assert t[g][3:]==jt[g][3:]
  assert t[g][0]==(42000+1000*J if g=='work' else 5300 if g=='school' else 16617)
  a,v,c,d,j=dense(joint,g);b,u,c2,d2,j2=dense(prop,g)
  assert np.array_equal(a,b)
  mx=float(np.max(abs(u-v-(c2-c)[None,:])))
  assert mx<1e-9
  tv=float(np.max(np.sum(abs(u/j2-v/j),axis=1)/2))
  assert tv<=bit*1000/j2+1e-12
  if g=='work':
   T=excess(a,v,c,d,j);Tp=excess(b,u,c2,d2,j2)
   bb,y,c3,d3,j3=dense(bal,g);Tf=excess(bb,y,c3,d3,j3)
   l1=float(np.sum(abs(y-u)*b[:,None]))
   near(T,Tp,1e-8);near(l1,2*Tp,1e-7)
   assert Tf<=z['capacity']['absolute_tolerance_persons']
   near(Tp,z['capacity']['minimum_moved_persons'])
 for k in fr:near(fr[k],1000*maps[H][k]/sum(maps[H].values()),1e-10)
 near(sum(fr.values()),1000.)
 day=rd(p/'day/day.json');acc=rd(p/'day/access_0.json');v=acc['full']['totals'];m=z['metrics']
 assert v['requested']==sum(v[k] for k in ('completed','unreachable','unsupported','unfinished'))
 assert v['unsupported']==v['unfinished']==v['stranded']==0
 error=v['requested']-sum(x[0] for x in t.values());assert abs(error)<=1+1e-9
 near(day['calendar_totals_fluid'][0],2*sum(x[0] for x in t.values()),1e-5)
 assert day['time_s']==86400 and day['threads']==1
 obs=per_purpose(acc,t)
 for g,o in obs.items():
  u=z['purpose_observations'][g]
  assert u['requested']==o['requested'] and u['completed']==o['completed'] and u['observed_origins']==o['norigins']
  near(u['requested_weighted_destination_coverage'],o['coverage'],1e-13);near(u['full_denominator_cost_s'],o['cost'],1e-8)
  near(m[g+'_requested_weighted_destination_coverage'],o['coverage'],1e-13)
 assert sum(x['requested'] for x in obs.values())==v['requested']
 assert sum(x['completed'] for x in obs.values())==v['completed']
 for k in ('completed','requested','unreachable'):assert m[k]==v[k]
 near(m['road_wait_vehicle_s'],sum(a[2]+a[3] for a in day['road_ledger_by_class']),1e-8)
 assert m['cargo_requested_kg']==day['cargo_kg']['requested'] and m['cargo_delivered_kg']==day['cargo_kg']['delivered']
 assert m['freight_vehicles']==day['vehicles']['offered'][1]
 assert z['work_payload_sha256']==sha(p/'work_payload.json')==sha(D/f'arm_{J}'/'work_payload.json')
 for f in ('balance.execution.json','day/run.execution.json'):children.append(rd(p/f))
 rows.append(dict(mask=mask,work_excess=Tp,post_excess=Tf,l1_residual=abs(l1-2*Tp),request_error=error,purpose=obs))
for x in children:assert x['exit']==0 and 0<=x['wall_s']<=7200 and 0<x['peak_rss_bytes']<=8589934592
for k,v in camp['contrasts'].items():
 y=[F(str(a['metrics'][k])) for a in camp['arms']]
 for m in range(8):
  c=sum((-1)**(m.bit_count()-i.bit_count())*y[i] for i in range(8) if i&m==i)
  near(float(c),v['coefficients'][m],1e-8*max(1,abs(float(c))))
 assert sum(F(str(x)) for x in v['coefficients'][1:])==y[7]-y[0] if k in ('requested','completed','unreachable') else True
print(json.dumps(dict(passed=True,days=len(rows),children=len(children),investment_projects=len(delta),max_post_excess=max(x['post_excess'] for x in rows),max_l1_residual=max(x['l1_residual'] for x in rows),max_request_error=max(abs(x['request_error']) for x in rows),work_payload_invariant=True,rows=rows),indent=2))
