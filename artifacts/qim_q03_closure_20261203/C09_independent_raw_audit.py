import copy, hashlib, json, math
from pathlib import Path
R=Path('/home/cosmosapjw/metroflow_q03_closure_raw_20261203'); C=R/'campaign_1'
CASES=['river_weekday_s17','coastal_weekend_s41','valley_weekday_s7']
ENGINE='603cfce15997f60c01e3d6c25c6801e397af23e29340dc5495ef769133b197c9'
FIELDS=['model_identity','run_spec','persons','vehicles','cargo_kg','freight','product','multimodal','road_ledger_by_class','road_totals','offer_entry_audit','car_travel_time_s']
def load(p):return json.loads(Path(p).read_text())
def sha(p):
 h=hashlib.sha256()
 with Path(p).open('rb') as f:
  for b in iter(lambda:f.read(1024*1024),b''):h.update(b)
 return h.hexdigest()
def close(a,b,tol=1e-9):assert abs(a-b)<=tol,(a,b,tol)
def fixed(m):
 x=copy.deepcopy(m)
 for k in ['identity','schedule_identity']:x['static'].pop(k,None)
 for k in ['schedule_identity','destination_choice','modes','profiles']:x['calendar'].pop(k,None)
 for t in x['calendar']['targets']:t[1]=None
 return x
def svc(mm):return {k:v for k,v in mm.items() if k not in ['identity','manifest_static_identity','mode_choice','time_choice','destination_choice','joint_choice','work_capacity_choice']}
def fixed_pair(a,b):
 assert fixed(a)==fixed(b)
 assert len(b['calendar']['profiles'])>=len(a['calendar']['profiles'])
 assert b['calendar']['profiles'][:len(a['calendar']['profiles'])]==a['calendar']['profiles']
 for x,y in zip(a['calendar']['modes'],b['calendar']['modes']):assert x[:2]+x[3:]==y[:2]+y[3:]
 assert len(a['calendar']['modes'])==len(b['calendar']['modes'])
def fates(a):
 t=a['full']['totals'];assert all(isinstance(t[k],(int,float)) and math.isfinite(t[k]) and t[k]>=0 and int(t[k])==t[k] for k in ['requested','completed','unreachable','unfinished','unsupported','stranded'])
 assert t['requested']==sum(t[k] for k in ['completed','unreachable','unfinished','unsupported'])
 assert t['stranded']<=t['unfinished'] and t['unsupported']==0
 assert all(sum(r[k] for r in a['full']['rows'])==t[k] for k in ['requested','completed','unreachable','unfinished','unsupported','stranded'])
 return t
def epochs(case):
 case_dir=C/case;prior_dir=R/'inputs'/case;prior_man=prior_dir/'manifest.json';prior_mm=prior_dir/'mm.json';prior_day=prior_dir/'day.json';prior_acc=prior_dir/'access.json';rows=[]
 for n in range(1,4):
  e=case_dir/f'epoch_{n}'
  if not (e/'epoch_receipt.json').exists():return rows,None
  rec=load(e/'epoch_receipt.json');assert rec['passed'],rec
  j=e/'joint';b=e/'balanced';a=load(prior_man);q=load(j/'manifest.json');z=load(b/'manifest.json');am=load(prior_mm);qm=load(j/'mm.json');zm=load(b/'mm.json');ju=load(j/'update.json');bu=load(b/'update.json')
  assert ju['prior_manifest_sha256']==sha(prior_man) and ju['prior_day_sha256']==sha(prior_day)
  for p in [ju['policy']]+[ju['policy'][k] for k in ['mode','time','destination']]:
   assert p['prior_access_sha256']==sha(prior_acc) and p['prior_schedule_identity']==a['calendar']['schedule_identity'] and p['prior_mm_identity']==am['identity']
  fixed_pair(a,q);fixed_pair(q,z);assert svc(am)==svc(qm)==svc(zm)
  assert q['calendar']['modes']==z['calendar']['modes'] and q['calendar']['targets']==z['calendar']['targets'] and q['calendar']['profiles']==z['calendar']['profiles']
  t=next(t for t in q['calendar']['targets'] if json.loads(q['calendar']['labels'][t[0]])=='work');g=t[0];D,S=t[3:5];stock=dict(t[6]);homes={h[0]:h[1] for h in q['calendar']['homes']};pop=q['calendar']['config'][0];tol=1e-10*D
  qr={(h,p):dict(ds) for h,p,ds in q['calendar']['destination_choice']};zr={(h,p):dict(ds) for h,p,ds in z['calendar']['destination_choice']};assert {k:v for k,v in qr.items() if k[1]!=g}=={k:v for k,v in zr.items() if k[1]!=g}
  before={d:[] for d in stock};after={d:[] for d in stock};l1=[];max_row=0
  for h,hm in homes.items():
   scale=D*(hm/pop)/S; x=qr.get((h,g),{});y=zr.get((h,g),{});max_row=max(max_row,abs(math.fsum(w-stock[d] for d,w in y.items()))*scale)
   for d in set(x)|set(y):
    before[d].append(scale*(x.get(d,stock[d])-stock[d]));after[d].append(scale*(y.get(d,stock[d])-stock[d]));l1.append(scale*abs(y.get(d,stock[d])-x.get(d,stock[d])))
  bcols={d:D/S*s+math.fsum(before[d]) for d,s in stock.items()};zcols={d:D/S*s+math.fsum(after[d]) for d,s in stock.items()};T=math.fsum(max(bcols[d]-s,0) for d,s in stock.items());excess=math.fsum(max(zcols[d]-s,0) for d,s in stock.items());L1=math.fsum(l1)
  assert D<=S and max_row<=tol and excess<=tol;close(L1,2*T,tol);close(L1,bu['policy']['measured_l1_persons'],tol);close(T,bu['policy']['minimum_moved_persons'],tol)
  day=e/'day/day.json';acc=e/'day/access_0.json';dr=load(day);ar=load(acc);assert dr['manifest_sha256']==sha(b/'manifest.json') and dr['executable_sha256']==ENGINE and dr['time_s']==86400 and dr['threads']==1 and dr['step_s']==5 and dr['python_runtime_dependency']=='none';ft=fates(ar)
  assert dr['qim_choice_by_purpose_hour']==ar['full']['choice_by_purpose_hour'] and dr['qim_choice_by_purpose_od']==ar['full']['choice_by_purpose_od']
  expected=sum(t[3] for t in z['calendar']['targets']);close(dr['calendar_totals_fluid'][0],2*expected,1e-5)
  assert abs(ft['requested']-expected)<=1+1e-9
  for name,p in [('manifest_sha256',b/'manifest.json'),('mm_sha256',b/'mm.json'),('day_sha256',day),('access_sha256',acc)]:assert rec['next'][name]==sha(p)
  for name,p in [('manifest_sha256',prior_man),('mm_sha256',prior_mm),('day_sha256',prior_day),('access_sha256',prior_acc)]:assert rec['prior'][name]==sha(p)
  rows.append({'epoch':n,'work_T':T,'work_L1':L1,'capacity_excess':excess,'capacity_max_row_residual':max_row,'requested':ft['requested'],'completed':ft['completed']})
  prior_man=b/'manifest.json';prior_mm=b/'mm.json';prior_day=day;prior_acc=acc
 return rows,(prior_man,prior_mm,prior_day)
def acceptance(case,source):
 d=C/case/'acceptance'
 if source is None or not (d/'case_receipt.json').exists():return None
 man,mm,day=source;a=load(d/'dt5/manifest.json');m=load(d/'dt5/mm.json');assert sha(man)==sha(d/'dt5/manifest.json') and sha(mm)==sha(d/'dt5/mm.json')
 for name,dt in [('dt10',10),('dt2_5',2.5)]:
  x=load(d/name/'manifest.json');y=load(d/name/'mm.json');assert x['static']['step_s']==dt
  aa=copy.deepcopy(a)
  for v in [x,aa]:
   for k in ['identity','step_s']:v['static'].pop(k)
  assert x==aa
  aa=copy.deepcopy(m)
  for v in [y,aa]:
   for k in ['identity','manifest_static_identity']:v.pop(k)
  assert y==aa
 full=[load(d/f'full_{i}/day.json') for i in range(3)];old=load(day)
 for r in full:
  assert r['manifest_sha256']==sha(man) and r['executable_sha256']==ENGINE and r['time_s']==86400
  assert all(r[k]==full[0][k] for k in FIELDS+['state_digests'])
 assert all(full[0][k]==old[k] for k in FIELDS+['state_digests'])
 for i in range(3):
  assert sha(d/f'full_{i}/access_0.json')==sha(d/'full_0/access_0.json');fates(load(d/f'full_{i}/access_0.json'))
 horizon=43200 if case=='coastal_weekend_s41' else 28800;grids=[load(d/n/'day.json') for n in ['refine_10','refine_5','refine_2_5']];assert all(x['integerization']==grids[0]['integerization'] for x in grids)
 assert grids[1]['state_digests'][0]['sha256']==next(v['sha256'] for v in full[0]['state_digests'] if v['time_s']==horizon)
 demand=sum(full[0]['vehicles']['offered']);means=[];curves=[]
 for x,y in zip(grids,grids[1:]):
  for k in ['outward_release_to_completion','return_release_to_completion','road_offer_to_exit']:
   u,v=x['car_travel_time_s'][k],y['car_travel_time_s'][k]
   if u['count']==v['count']==0 and k!='outward_release_to_completion':continue
   assert u['count']>0 and v['count']>0
   diff=abs(u['mean']-v['mean']);bound=max(1,.02*v['mean']);assert diff<=bound;means.append(diff/bound)
  assert [v['hour'] for v in x['hourly']]==list(range(horizon//3600)) and [v['hour'] for v in y['hourly']]==list(range(horizon//3600))
  sx=sy=err=0
  for u,v in zip(x['hourly'],y['hourly']):sx+=u['sinks'];sy+=v['sinks'];err=max(err,abs(sx-sy)/demand)
  assert err<=.02;curves.append(err)
 checkpoint=sha(d/'state.qim');save=load(d/'save.json');resume=load(d/'resume.json')
 assert save['sha256']==checkpoint==full[0]['state_digests'][0]['sha256'];assert resume['resumed_state_sha256']==checkpoint and resume['resumed_from_s']==28800
 assert all(resume[k]==full[0][k] for k in FIELDS);assert resume['state_digests'][0]['sha256']==full[0]['state_digests'][2]['sha256']
 return {'full_replays':3,'refinement_max_mean_error_over_tolerance':max(means),'curve_max_fraction':max(curves),'restart_equal':True,'observed_vs_unobserved_same_state':True}
def resources(case):
 rows=[]
 for p in (C/case).rglob('*.execution.json'):
  r=load(p);assert r['exit_code']==0 and r['launch_error'] is None and r['wall_s']<=7200 and r['address_space_bytes']==8589934592 and r['threads']==1
  usage=r['rusage_user_system_maxrss_kib'];assert 0<usage[2]*1024<=8589934592
  raw=[float(x) for x in p.with_name(p.name.replace('.execution.json','.rusage')).read_text().splitlines()[-1].split()];assert raw==usage
  assert r['sha256']==sha(R/'bin'/r['bin']);rows.append((r['wall_s'],usage[2]*1024))
 return {'processes':len(rows),'max_wall_s':max((r[0] for r in rows),default=0),'max_rss_bytes':max((r[1] for r in rows),default=0)}
report=[]
for case in CASES:
 es,source=epochs(case);ac=acceptance(case,source);report.append({'case':case,'epochs':es,'acceptance':ac,'resources':resources(case)})
print(json.dumps({'cases':report,'complete':all(len(r['epochs'])==3 and r['acceptance'] for r in report)},indent=2))
