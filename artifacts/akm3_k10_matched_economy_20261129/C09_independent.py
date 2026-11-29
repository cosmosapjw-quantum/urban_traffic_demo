"""Compare exact canonical K09 objects, not just claimed status or aggregate counts."""
import hashlib,json,subprocess,tempfile,collections
from pathlib import Path
D=Path('artifacts/akm3_k10_matched_economy_20261129');P=Path('artifacts/akm3_k09_connected_scale_20261129');G=Path('artifacts/akm2_g06_service_certificate_20261129');K=Path('artifacts/akm3_k08_passage_luti_20261129')
K07=Path('artifacts/akm3_k07_dynamic_carriers_20261129');K06=Path('artifacts/akm3_k06_timetable_20261129')
sha=lambda b:hashlib.sha256(b).hexdigest()
prior=json.loads((P/'C07_matrix.json').read_text());sel=json.loads((D/'C08_selection.json').read_text());assert sel['selected']=='combined'
checks=collections.Counter();results=[]
for path in [*sorted((D/'trials').glob('*.json')),*sorted((D/'confirm').glob('*.json'))]:
 r=json.loads(path.read_text());i=4 if r['config']['stress'] else 3;a=prior['arms'][i];s=a['summary'];name=a['name']
 assert r['physical_sha256']==s['physical_sha256'] and r['input_sha256']==s['input_sha256'] and r['snapshots']==s['snapshots']
 assert r['checkpoint_sha256']==a['files'][name+'-am.json']['raw_sha256']
 assert r['economy']['executed_steps']+r['economy']['skipped_steps']==403200
 assert r['economy']['scalar_budget_lanes']+r['economy']['simd_budget_lanes']==34*r['economy']['executed_steps']
 if r['variant']=='baseline':assert r['raw_sha256']==a['files'][name+'.json']['raw_sha256']
 checks['trial_snapshot_hash_and_checkpoint']+=1
 checks['snapshot_objects']+=len(s['snapshots'])
native=['target/release/metroflow','native','k10']
with tempfile.TemporaryDirectory(prefix='k10-independent-') as tmp:
 tmp=Path(tmp)
 for i in [0,3,4,5]:
  a=prior['arms'][i];name=a['name'];cfg=a['summary']['config'];base=a['files'][name+'.json']
  raw=subprocess.check_output(['zstd','-q','-d','-c',base['compressed_path']]);assert sha(raw)==base['raw_sha256']
  old=json.loads(raw);del raw
  cp=tmp/(name+'.cp');out=tmp/(name+'.json')
  params=[str(G/'valley-original.manifest.json'),str(K/'C07_matrix.json'),str(P/'C07_matrix.json'),str(cfg['population']),str(cfg['step']),str(cfg['stress']).lower(),sel['selected'],'1',str(out),str(cp) if i in (3,4) else '-']
  receipt=json.loads(subprocess.check_output(native+['run']+params));new=json.loads(out.read_text())
  for key in ['plan','physical','walks','snapshots','index_work']:assert old[key]==new[key],(name,key)
  assert receipt['raw_sha256']==sha(out.read_bytes())
  phys=new['physical'];checks['owner_states']+=len(phys['people']);checks['carrier_states']+=len(phys['runs']);checks['events']+=len(phys['events'])
  for s in new['snapshots']:
   assert s['dispatched_rank']==s['live_rank']+s['pending_rank']+s['delivered_rank']
   assert all(b['completed_crossing_rank']<=b['exited_rank']<=b['entered_rank']<=b['gross_cut_upper_rank'] for b in s['bridges'])
  if i in (3,4):
   assert sha(cp.read_bytes())==a['files'][name+'-am.json']['raw_sha256']
   recovered=tmp/(name+'.resume.json');p=params.copy();p[-2]=str(recovered)
   r=json.loads(subprocess.check_output(native+['resume']+p));z=json.loads(recovered.read_text())
   assert z['physical']==new['physical'] and z['snapshots']==new['snapshots'] and r['physical_sha256']==receipt['physical_sha256']
   assert z['resumed_from']==460800;checks['fresh_100k_resume']+=1
   recovered.unlink();cp.unlink()
  results.append(dict(name=name,state_sha=phys['state_sha'],physical_exact=True,raw_sha=receipt['raw_sha256'],checkpoint_sha=receipt['checkpoint_sha256'],snapshot_exact=True))
  out.unlink();print('K10_SELECTED_EXACT',name,phys['state_sha'],flush=True)
 # Rebuild and execute predecessor paths with default options unchanged.
 a=prior['arms'][0];out=tmp/'k09.json'
 s=json.loads(subprocess.check_output(['target/release/metroflow','native','k09','run',str(G/'valley-original.manifest.json'),str(K/'C07_matrix.json'),'1000','4','false',str(out),'-']))
 assert s==a['summary'] and sha(out.read_bytes())==a['files'][a['name']+'.json']['raw_sha256']
 print('K09_1K_RAW_BYTE_IDENTICAL',flush=True)
 raw8=subprocess.check_output(['target/release/metroflow','native','k08','matrix',str(K07/'C07_matrix.json')]);assert raw8==(K/'C07_matrix.json').read_bytes()
 print('K08_MATRIX_BYTE_IDENTICAL',flush=True)
 c=tmp/'k07';raw7=subprocess.check_output(['target/release/metroflow','native','k07','matrix',str(G/'valley-original.manifest.json'),str(K06/'C07_matrix.json'),str(c)])
 assert raw7==(K07/'C07_matrix.json').read_bytes()
 for name in ['small_inflight.json','small_input.json','valley_inflight.json','valley_input.json']:assert (c/name).read_bytes()==(K07/'checkpoints'/name).read_bytes()
 print('K07_MATRIX_AND_EARLY_CHECKPOINTS_BYTE_IDENTICAL',flush=True)
assert checks['trial_snapshot_hash_and_checkpoint']==71 and checks['fresh_100k_resume']==2
(D/'C09_independent.json').write_text(json.dumps(dict(status='VERIFIED_SCOPED',checks=dict(checks),selected_cases=results,predecessor_replay=True,scope='exact physical objects and canonical state hashes; not a new continuum convergence theorem'),indent=2)+'\n')
