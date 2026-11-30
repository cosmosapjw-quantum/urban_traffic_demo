"""Independent post-run original-contract audit; no scientific runtime role."""
from pathlib import Path
from fractions import Fraction
from itertools import product
import hashlib,json,math,sys,subprocess
root=Path(sys.argv[1]).resolve()
D=root/'artifacts/akm3_k14_product_contract_20261130'
R=D/'runs'
def read(p):return json.loads(p.read_text())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def stream_hash(p):
 if p.exists():return sha(p),p.stat().st_size
 q=Path(str(p)+'.zst');h=hashlib.sha256();n=0
 with subprocess.Popen(['zstd','-q','-dc',str(q)],stdout=subprocess.PIPE) as z:
  while b:=z.stdout.read(1<<20):h.update(b);n+=len(b)
  assert z.wait()==0
 return h.hexdigest(),n
V=root/'docs/v1/PLAN.json';M=root/'scenarios/v1/release_matrix.json'
v=read(V);m=read(M)
assert sha(V)=='80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313'
assert sha(M)=='1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a'
assert next(x for x in v['nodes'] if x['id']=='V03')['status']=='BLOCKED' and not v['release_evidence']
caseids=[x['id'] for x in m['cases']];assert len(caseids)==3 and len(set(caseids))==3 and m['repeat']==3
slots=list(product(caseids,range(3)));assert len(slots)==9
s0=root/'artifacts/akm3_k11_original_preflight_20261130/manifests'
k12=root/'artifacts/akm3_k12_valley_full_day_20261130/runs/RECEIPT.json'
k13=root/'artifacts/akm3_k13_heldout_cities_20261130/runs'
cross=[]
for c in caseids:
 p=s0/(c+'.dt10.json');a=read(p);r=read(k12 if c.startswith('valley') else k13/c/'RECEIPT.json');f=r['full'];pl=f['plan'];l=r['terminal_ledger'];t=l['person_total'];Q=l['quanta_per_person']
 assert a['static']['step_s']==10 and len(a['static']['corridors'])==24
 assert sha(p)==pl['source_sha'] and a['calendar']['city_identity']==pl['source_city'] and a['calendar']['schedule_identity']==pl['source_schedule']
 assert pl['step']/32==0.125 and r['original_transport_ticks']==0 and r['release_accepted']==False and f['time_s']==86400
 d,s,u,x,active,pending,future=[t[k] for k in ('source_q','supported_q','unsupported_q','completed_q','active_q','pending_q','unreleased_q')]
 assert d==s+u and s==x+active+pending+future
 assert Fraction(x,d)==Fraction(s,d)*Fraction(x,s)
 cross.append(dict(case=c,source_q=d,completed_q=x,unsupported_q=u,original_bus_runs=24,weighted_bus_runs=pl['census']['alternative_bus_runs']+pl['census']['original_empty_bus_runs'],research_step_s=pl['step']/32,original_step_s=10,original_credit=0))
def ledger(x):
 for k in ('persons','vehicles','cargo_kg'):
  l=x['ledger'][k];a,b,c,d,e=(l[s] for s in ('requested','released','completed','pending','active'))
  tol=1e-9*max(1,abs(a),abs(b),abs(c))
  assert all(math.isfinite(z) and z>=-tol for z in (a,b,c,d,e)) and abs(a-b-d)<=tol and abs(b-c-e)<=tol
 return True
keys=('native_identity','city_identity','schedule_identity','calendar_legs','calendar_totals','time_s','ledger','road_totals','road_class_ledgers','byte_budget','canonical_logical_sha256','canonical_logical_bytes','checkpoint_sha256','checkpoint_bytes')
def same(a,b):return all(k in a and k in b and a[k] is not None and a[k]==b[k] for k in keys)
def native(x,m,h,b):
 assert x['manifest_sha256']==h and x['executable_sha256']==b
 assert x['native_identity']=='native-whole-v1:'+m['static']['identity']+':6442450944:bounded_bytes_v1:retained_capacity_v3'
 assert x['city_identity']==m['calendar']['city_identity'] and x['schedule_identity']==m['calendar']['schedule_identity']
 assert x['byte_budget']==6442450944 and 0<x['address_space_limit_bytes']<=8589934592 and 0<x['peak_rss_bytes']<=8589934592 and 0<x['wall_s']<=7200 and x['python_runtime_dependency']=='none'
 ledger(x)
bins={Path(p).name:h for h,p in (line.split() for line in (D/'C06_binaries.sha256').read_text().splitlines())}
b=bins['metroflow-native-run']
p=R/'prefix'
r=read(p/'RECEIPT.json');assert r['status']=='PREFIX_ONLY_NOT_ACCEPTANCE' and r['completed_full_runs']==0 and r['required_full_runs']==9 and r['mode']=='PREFIX_PAIR_ONLY'
assert r['matrix_sha256']==sha(M) and r['run_binary_sha256']==b and r['prepare_binary_sha256']==bins['metroflow-frozen-prepare']
assert [x['case'] for x in r['cases']]==caseids
prefix=[]
for c in r['cases']:
 cid=c['case'];assert c['prefix_pair']['both_verified'] and c['refinement_status']=='NOT_RUN_OR_INCOMPLETE'
 assert len(c['runs'])==2
 old=read(s0/(cid+'.dt10.json'))
 for dt,x in zip((10,5),c['runs']):
  mp=p/cid/f'step{dt}.manifest.json';a=read(mp);h=sha(mp)
  assert a['static']['step_s']==dt and a['calendar']==old['calendar']
  if dt==10:assert h==sha(s0/(cid+'.dt10.json'))
  else:
   st=dict(a['static']);st['step_s']=old['static']['step_s'];st['identity']=old['static']['identity'];assert st==old['static']
  native(x,a,h,b)
  assert x['validated'] and x['time_s']==20 and x['start_s']==0 and x['step_s']==dt and len(x['tick_times_s'])==20//dt and x['resume_verified'] and x['recovery']['matches_successful_run']
  cp=p/cid/f'dt{dt}-r0.bin';rr=read(p/cid/f'dt{dt}-r0.recovery.json');native(rr,a,h,b)
  assert same(x,rr) and stream_hash(cp)==(x['checkpoint_sha256'],x['checkpoint_bytes'])
  prefix.append(dict(case=cid,dt=dt,ticks=len(x['tick_times_s']),clock=x['time_s'],native_recovery=True,original_full_credit=0,original_refinement_credit=0))
hist=read(root/'artifacts/v03_adaptive_rank_20261128/S09_digest_v4.json')
fr=R/'frontier';a=read(fr/'initial.recovery.json');x=read(fr/'result.json');y=read(fr/'result.recovery.json')
m0=read(s0/'valley_weekday_s7.dt10.json');h=sha(s0/'valley_weekday_s7.dt10.json')
for z in (a,x,y):native(z,m0,h,b)
prior=Path(sys.argv[2]);assert sha(prior)==hist['checkpoint_sha256'] and prior.stat().st_size==hist['checkpoint_bytes']
assert same(a,hist) and same(x,y)
assert (fr/'source.before.sha256').read_text().strip()==(fr/'source.after.sha256').read_text().strip()==hist['checkpoint_sha256']
rc=int((fr/'result.exit').read_text());assert x['start_s']==25750
if rc==2:
 assert x['status']=='BLOCKED' and x['time_s']==25750 and x['tick_times_s']==[] and same(x,a) and x['failure']['kind'] and x['failure']['message']
else:
 assert rc==0 and x['status']=='EXECUTED_FOR_REVIEW' and x['time_s']==25760 and len(x['tick_times_s'])==1 and x['failure'] is None
outcp=fr/'result.bin'
if outcp.exists() or Path(str(outcp)+'.zst').exists():assert stream_hash(outcp)==(x['checkpoint_sha256'],x['checkpoint_bytes'])
else:assert rc==2 and x['checkpoint_sha256']==hist['checkpoint_sha256']
report=read(D/'C08_review.json')
assert report['status']=='BLOCKED_TERMINAL' and report['original_full_days_passed']==report['original_8h_refinements_passed']==0 and report['research_full_days_passed']==3 and report['release_accepted']==False
assert [(z['case'],z['repeat']) for z in report['original_slots']]==slots and all(z['credit']==0 and z['status']=='NOT_ATTEMPTED_IN_K14' for z in report['original_slots'])
assert len(report['original_refinement_slots'])==3 and all(z['credit']==0 for z in report['original_refinement_slots'])
assert report['original_frontier']['failure']==x['failure'] and report['original_new_transport_ticks']==len(x['tick_times_s'])
print(json.dumps(dict(status='PASS',source_crosswalk=cross,prefixes=prefix,original_slots=9,original_refinement_slots=3,original_days=0,original_refinements=0,frontier=dict(start_s=x['start_s'],end_s=x['time_s'],failure=x['failure'],rollback_exact=rc==2,checkpoint_sha256=x['checkpoint_sha256'],canonical_sha256=x['canonical_logical_sha256']),scope='independent evidence, integer/floating ledger and checkpoint binding audit; no independent dynamics integration'),indent=2))
