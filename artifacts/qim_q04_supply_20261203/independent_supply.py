"""Independent dense long-double and exact rational audit of actual supply paths."""
import json,pathlib,sys,hashlib,math,copy
from fractions import Fraction as F
import numpy as np
R=pathlib.Path(sys.argv[1]);D=R/(sys.argv[2] if len(sys.argv)>2 else 'campaign');CP=R/'checkpoint'
def read(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def near(a,b,t=1e-6):assert abs(a-b)<=t,(a,b,t)
def ident(ep):return {'manifest_sha256':sha(ep/'balanced/manifest.json'),'mm_sha256':sha(ep/'balanced/mm.json'),'day_sha256':sha(ep/'day/day.json'),'access_sha256':sha(ep/'day/access_0.json')}
def snapshot(p):
 v=read(p/'snapshot.json')
 return v,{b['id']:b for b in v['blocks']}
def decode(m):
 c=m['calendar'];l=c['labels']
 h={l[i]:v for i,v,k in c['homes']}
 t={json.loads(l[p]):(d,j,{l[i]:v for i,v in ds},c['profiles'][a],c['profiles'][b]) for p,a,b,d,j,e,ds in c['targets']}
 q={(l[h],json.loads(l[p])):{l[i]:v for i,v in ds} for h,p,ds in c.get('destination_choice',[])}
 mo={l[m]:(l[k],s,o,n) for m,k,s,o,n in c['modes']}
 f={id:v for id,_,v in c['freight']}
 return h,t,q,mo,f
def dense(m,purpose):
 h,t,q,_,_=decode(m);d,j,s,*_=t[purpose];hs=sorted(h);js=sorted(s)
 a=np.array([h[i] for i in hs],dtype=np.longdouble)/np.longdouble(sum(h.values()))
 v=np.array([[q.get((i,purpose),{}).get(k,s[k]) for k in js] for i in hs],dtype=np.longdouble)
 cap=np.array([s[k] for k in js],dtype=np.longdouble)
 assert np.max(abs(v.sum(axis=1)-j))<1e-5
 return a,v,cap,d,j
def excess(a,v,cap,d,j):return float(np.maximum((a[:,None]*v*np.longdouble(d/j)).sum(axis=0)-cap,0).sum())
def service_cost(a):
 n=0;c=0.
 for r in a['full']['choice_by_purpose_od']:
  if r[2]=='"service"':
   n+=r[3];c+=r[5]+(r[3]-r[4])*86400
 assert n>0
 return c/n
camp=read(D/'campaign.json');assert camp['passed']
rows=[];child=[]
orig=read(CP/'state.json')
for arm in ('s0','s1'):
 p=CP
 for i in (7,8):
  q=D/arm/f'epoch_{i}';z=read(q/'receipt.json');rep=z['report'];inv=z['investment']
  for k,h in ident(p).items():assert z['prior'][k]==h
  for k,h in ident(q).items():assert z['next'][k]==h
  prev,old=snapshot(p);cur,new=snapshot(q)
  assert old.keys()==new.keys()
  orig_st=copy.deepcopy(prev);new_st=copy.deepcopy(cur)
  orig_st['identity']=new_st['identity']=''
  for b in orig_st['blocks']:b['jobs']=0
  for b in new_st['blocks']:b['jobs']=0
  assert orig_st==new_st
  delta={k:new[k]['jobs']-old[k]['jobs'] for k in old}
  assert all(0<=delta[k]<=min(100,old[k]['job_capacity']-old[k]['jobs']) for k in old)
  assert all((new[k]['jobs']>0)==(old[k]['jobs']>0) for k in old)
  j=sum(b['jobs'] for b in old.values());jp=sum(b['jobs'] for b in new.values())
  ac=read(p/'day/access_0.json');mm=read(p/'balanced/mm.json')
  doors={v[0] for v in mm['doors']};counts={}
  for x in ac['full']['choice_by_purpose_od']:
   if x[2]!='"work"':continue
   n,c=map(int,x[3:5]);a,b=counts.get(x[1],(0,0));counts[x[1]]=(a+n,b+c)
  cand=[]
  for k,b in old.items():
   n,c=counts.get(k,(0,0))
   if b['jobs']>0 and b['job_capacity']>b['jobs'] and n>0 and k in doors:
    cand.append((F(c,n),k,min(100,b['job_capacity']-b['jobs'])))
  budget=min(1000,53000-j,sum(x[2] for x in cand)) if arm=='s1' else 0
  assert budget==jp-j==inv['added']
  ranked=sorted(cand,key=lambda x:(-x[0],x[1]))
  expected={};left=budget
  for score,k,cap in ranked:
   d=min(left,cap)
   if d:expected[k]=d;left-=d
  assert left==0 and {k:d for k,d in delta.items() if d}==expected
  assert {x['block']:x['added'] for x in inv['projects']}==expected
  joint=read(q/'joint/manifest.json');proposal=read(q/'proposal/manifest.json');balanced=read(q/'balanced/manifest.json')
  ju=read(q/'joint/update.json')
  assert ju['prior_manifest_sha256']==z['prior']['manifest_sha256'] and ju['prior_day_sha256']==z['prior']['day_sha256'] and ju['policy']['prior_access_sha256']==z['prior']['access_sha256']
  h,t,w,m,freight=decode(joint);hp,tp,wp,mp,fp=decode(proposal);hb,tb,wb,mb,fb=decode(balanced)
  assert h==hp==hb and m==mp==mb and tp==tb
  assert w.keys()==wp.keys()
  assert {k:v for k,v in wp.items() if k[1]!='work'}=={k:v for k,v in wb.items() if k[1]!='work'}
  for f in ('activities','intrazonal_laws','link_ids','route_arcs','route_costs','groups','allowed_turns','classes','class_names','incoming','corridors','corridor_routes','windows','signals'):
   assert joint['static'][f]==balanced['static'][f],f
  max_tv=0.;max_mix_error=0.;nrows=0
  for purpose in t:
   a,v,c,d,J=dense(joint,purpose);b,u,c2,d2,Jp=dense(proposal,purpose)
   assert np.array_equal(a,b) and J==j and Jp==jp
   assert t[purpose][3:]==tp[purpose][3:] and t[purpose][2].keys()==tp[purpose][2].keys()
   for label,stock in tp[purpose][2].items():
    block=json.loads(label)['block_id']
    assert stock==new[block]['jobs']
   delta_c=c2-c
   assert np.all(delta_c>=0)
   mixerr=float(np.max(abs(u-v-delta_c[None,:])))
   tv=float(np.max(np.sum(abs(u/Jp-v/J),axis=1)/2))
   assert tv<=(jp-j)/jp+1e-12 and mixerr<1e-9
   max_tv=max(max_tv,tv);max_mix_error=max(max_mix_error,mixerr);nrows+=len(a)
  a,v,c,d,J=dense(joint,'work');b,u,c2,d2,Jp=dense(proposal,'work');bb,y,c3,d3,Jpp=dense(balanced,'work')
  assert d==J==j and d2==d3==Jp==Jpp==jp and np.array_equal(c2,c3)
  T=excess(a,v,c,d,J);Tp=excess(b,u,c2,d2,Jp);Tf=excess(bb,y,c3,d3,Jpp)
  l1=float(np.sum(abs(y-u)*b[:,None]))
  near(T,rep['T_old']);near(Tp,rep['T_new']);near(Tp,T,1e-8);near(l1,2*Tp,1e-7)
  assert Tf<=z['capacity']['absolute_tolerance_persons']
  near(sum(freight.values()),1000.);near(sum(fp.values()),1000.)
  assert freight.keys()==fp.keys() and fp==fb
  for k,v in fp.items():near(v,1000*new[k.removeprefix('freight:')]['jobs']/jp,1e-10)
  fl1=sum(abs(freight[k]-fp[k]) for k in fp)
  near(fl1,rep['freight_L1_kg'],1e-10);assert fl1<=2000*(jp-j)/jp+1e-10
  rr=read(p/'receipt.json');latent=rr['report']['rate_after'];anchor=rr['reference_cost_s'];cost=service_cost(ac)
  calc=.5*latent+.5*(.075+.15/(1+math.exp((cost-anchor)/7200)))
  near(calc,rep['rate_after'],1e-14);near(cost,z['prior_cost_s'],1e-9)
  day=read(q/'day/day.json');acc=read(q/'day/access_0.json');f=acc['full']['totals']
  assert acc['full']['total_opportunities']==jp and f['requested']==sum(f[k] for k in ['completed','unreachable','unsupported','unfinished'])
  error=f['requested']-sum(x[0] for x in tb.values())
  assert abs(error)<=1+1e-9 and f['stranded']==f['unsupported']==f['unfinished']==0
  near(day['calendar_totals_fluid'][0],2*sum(x[0] for x in tb.values()),1e-5)
  s=read(q/'state.json');assert s['stocks']==orig['stocks'] and s['requested_inmigrants']==orig['requested_inmigrants'] and s['epoch']==i and s['city_identity']==cur['identity']
  assert day['time_s']==86400 and day['threads']==1
  for ff in ['joint.execution.json','balance.execution.json','day/run.execution.json']:
   e=read(q/ff);assert e['exit']==0 and 0<=e['wall_s']<=7200 and 0<e['peak_rss_bytes']<=8589934592
   child.append(e)
  rows.append(dict(arm=arm,epoch=i,stock=jp,allocated=budget,projects=len(expected),rows_checked=nrows,max_conditional_tv=max_tv,tv_bound=(jp-j)/jp,max_mixture_residual=max_mix_error,old_T=T,new_T=Tp,saturated_T_residual=abs(Tp-T),post_T=Tf,L1_residual=abs(l1-2*Tp),freight_L1_kg=fl1,request_error=error))
  p=q
assert sha(D/'s0/epoch_7/joint/manifest.json')==sha(D/'s1/epoch_7/joint/manifest.json')
print(json.dumps(dict(passed=True,days=len(rows),children=len(child),rows=rows,max_post_capacity=max(x['post_T'] for x in rows),max_L1_residual=max(x['L1_residual'] for x in rows),max_saturated_T_residual=max(x['saturated_T_residual'] for x in rows),max_mixture_residual=max(x['max_mixture_residual'] for x in rows),max_request_error=max(abs(x['request_error']) for x in rows),common_first_joint=True),indent=2))
