import json,hashlib, pathlib, subprocess
D=pathlib.Path('artifacts/akm3_k15_terminal_synthesis_20261130');P=pathlib.Path('docs/akm3/PLAN.json');plan=json.loads(P.read_text())
assert plan['version']=='3.0.0' and plan['nodes'][-1]['status']=='PLANNED'
def digest(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
files={};nodes=[]
def add(p,h=None,origin='observed'):
 p=pathlib.Path(p);assert not p.is_absolute() and '..' not in p.parts and p.is_file()
 z=digest(p)
 if h is not None:assert z==h,(p,z,h)
 key=str(p);v=dict(path=key,sha256=z,bytes=p.stat().st_size,origin=origin)
 if key in files:assert files[key]['sha256']==z
 else:files[key]=v
for i,n in enumerate(plan['nodes'][:-1]):
 p=pathlib.Path(n['evidence']);r=json.loads(p.read_text());assert r['status']==n['status'] and r['release_accepted']==False
 add(p,origin='observed_predecessor_disposition');nodes.append(dict(id=n['id'],status=n['status'],attempts=n['attempts_used'],path=str(p),sha256=digest(p)))
 for k,h in r.get('evidence_sha256',r.get('evidence',{}) if i==0 else {}).items():add(p.parent/k,h,'declared_predecessor_pin')
 if i in (1,2,3):
  for k,name in [('raw_sha256','C07_matrix.json'),('summary_sha256','C07_summary.json'),('benchmark_sha256','C08_bench.json'),('independent_sha256','C09_independent.json')]:add(p.parent/name,r[k],'declared_predecessor_pin')
 if i==11:
  for a in r['source_manifests']:add(a['path'],a['sha256'],'declared_source_pin')
  for name in ['C09_independent.json','C10_matched_refinement.json','C08_refinement.json','runs/original.json','runs/original.recovery.json','runs/original.bin.zst','runs/continuous.json','runs/continuous.raw.sha256','runs/evening_resume.json','runs/evening_resume.bin.zst','runs/morning.bin.zst','runs/fine_morning.bin.zst','runs/weighted_plan.json','runs/weighted_plan.json.zst']:
   add(p.parent/name,origin='observed_K11_material')
for name in ['docs/v1/PLAN.json','scenarios/v1/release_matrix.json','docs/akm/RESEARCH_SSOT_KO.md','docs/akm2/RESEARCH_SSOT_KO.md','docs/akm3/MIGRATION_KO.md','artifacts/akm3_k12_valley_full_day_20261130/runs/RECEIPT.json','artifacts/akm3_k13_heldout_cities_20261130/runs/river_weekday_s17/RECEIPT.json','artifacts/akm3_k13_heldout_cities_20261130/runs/coastal_weekend_s41/RECEIPT.json','artifacts/akm3_k14_product_contract_20261130/C08_review.json','artifacts/v03_adaptive_rank_20261128/S09_digest_v4.json','artifacts/v03_adaptive_rank_20261128/S09_junction_blocker.json']:add(name)
(D/'R01_parent_plan.json').write_bytes(P.read_bytes())
add(D/'R01_parent_plan.json',origin='frozen_parent_plan')
v=dict(schema='metroflow_akm3_k15_lock_v1',parent_commit='c1ad60e01d11d1be1cbeb67243b14ad687e7433e',nodes=nodes,files=sorted(files.values(),key=lambda x:x['path']))
(D/'R01_LOCK.json').write_text(json.dumps(v,indent=2)+'\n')
print('LOCK',len(nodes),len(files),sum(x['bytes'] for x in files.values()),digest(D/'R01_LOCK.json'))
