"""Independent audit of K15 terminal synthesis; no traffic integration."""
from pathlib import Path
from fractions import Fraction as F
from collections import Counter
import hashlib,json,math,sys
root=Path(sys.argv[1]).resolve();D=root/'artifacts/akm3_k15_terminal_synthesis_20261130'
def read(p):return json.loads(p.read_text())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def req(x):assert x
lock=read(D/'R01_LOCK.json');o=read(D/'C07_synthesis.json');r=read(D/'R01_parent_plan.json')
assert sha(D/'R01_LOCK.json')==o['lock_sha256']=='a75614bf459634515da5a619965a04f9f291410bf55bd909e465406b809b372e'
assert len(lock['nodes'])==15 and len(lock['files'])==len({x['path'] for x in lock['files']})==417
pins={x['path']:x for x in lock['files']}
for x in lock['files']:
 p=root/x['path'];assert p.resolve()==p and p.is_relative_to(root) and p.stat().st_size==x['bytes'] and sha(p)==x['sha256']
assert sum(x['bytes'] for x in lock['files'])==o['verified_evidence_bytes']==662968728
rs=[]
for i,(n,k,x) in enumerate(zip(r['nodes'][:15],lock['nodes'],o['predecessor_nodes'])):
 assert n['id']==k['id']==x['id']==f'K{i:02}' and n['status']==k['status']==x['status']==('BLOCKED_TERMINAL' if i==14 else 'VERIFIED_SCOPED') and n['evidence']==k['path']==x['receipt']
 z=read(root/k['path']);assert z['status']==k['status'] and not z['release_accepted'] and z['original_v03']=='BLOCKED_UNCHANGED' and sha(root/k['path'])==k['sha256']==x['sha256']
 rs.append(z)
 assert x['scope']==z['scope']
for p in ('docs/v1/PLAN.json','scenarios/v1/release_matrix.json'):
 assert sha(root/p)==pins[p]['sha256']
v=read(root/'docs/v1/PLAN.json');m=read(root/'scenarios/v1/release_matrix.json')
assert next(n for n in v['nodes'] if n['id']=='V03')['status']=='BLOCKED' and not v['release_evidence'] and m['repeat']==3 and m['horizon_s']==86400
Q=16_000_000_000; keys=['source_q','supported_q','unsupported_q','completed_q','active_q','pending_q','unreleased_q','completed_chain_q']
mode={k:Counter() for k in ('car','bus','noncar')};total=Counter();cargo=Counter();unique=set();checks=0
for x in o['cases']:
 case=x['case'];p=root/('artifacts/akm3_k12_valley_full_day_20261130/runs/RECEIPT.json' if case.startswith('valley') else 'artifacts/akm3_k13_heldout_cities_20261130/runs/'+case+'/RECEIPT.json')
 rec=read(p);f=rec['full'];plan=f['plan'];l=rec['terminal_ledger'];s=root/'artifacts/akm3_k11_original_preflight_20261130/manifests'/(case+'.dt10.json')
 k=(sha(s),plan['source_city'],plan['source_schedule']);assert k not in unique;unique.add(k)
 assert sha(p)==x['receipt_sha'] and k==(x['key']['source_sha'],x['key']['city'],x['key']['schedule'])
 assert x['key']['input_sha']==plan['input_sha'] and x['key']['model']==rec['model_identity'] and x['key']['horizon_s']==86400
 assert f['start_s']==0 and f['time_s']==86400 and plan['step']==4 and f['logical_steps']==f['executed_steps']+f['skipped_steps']==691200
 assert x['checkpoint_sha']==f['checkpoint_sha256']==rec['replay']['checkpoint_sha256'] and rec['recover-full']['terminal_ledger']==rec['recover-replay']['terminal_ledger']==l
 assert x['state_sha']==f['phases'][-1]['state_sha256'] and rec['research_full_day_verified'] and rec['checkpoint_bytes_equal'] and x['original_credit']==0
 assert x['wall_s']==rec['full_elapsed_including_preparation_io_validation_s'] and x['peak_rss_bytes']==f['peak_rss_bytes'] and x['peak_as_bytes']==f['peak_as_bytes']
 assert 0<x['wall_s']<=7200 and 0<x['peak_rss_bytes']<=8*1024**3 and 0<x['peak_as_bytes']<=x['address_cap_bytes']==6*1024**3
 t=Counter()
 for name,lm in l['person_by_mode'].items():
  y={k:lm[k] for k in keys};assert y==x['modes'][name]
  d,sup,u,c,a,pend,fut,chain=[y[k] for k in keys]
  assert d==sup+u and sup==c+a+pend+fut and c==sup and 2*chain==c
  t.update(y);mode[name].update(y);checks+=1
 assert dict(t)==x['total'] and all(t[k]==l['person_total'][k] for k in keys[:-1])
 total.update(t)
 g=l['cargo'];z={'source_g':g['source_g'],'supported_g':g['supported_g'],'unsupported_g':g['unsupported_g'],**{k+'_g':v for k,v in g['mass_g'].items()}}
 assert z==x['cargo'] and z['source_g']==z['supported_g']+z['unsupported_g'] and z['completed_g']==z['supported_g']
 cargo.update(z)
 assert l['rank']==x['rank'] and l['rank']['dispatched']==l['rank']['delivered'] and l['rank']['live']==l['rank']['pending']==0
assert len(unique)==3 and o['research_full_days_passed']==3 and not o['release_accepted'] and o['original_full_days_passed']==o['original_8h_refinements_passed']==0
p=o['pooled'];assert dict(cargo)==p['cargo'] and all(total[k]==p['total'][k] for k in keys)
for name,l in mode.items():
 z=p['mode_totals'][name];assert all(l[k]==z[k] for k in keys)
 a=F(l['completed_q'],l['source_q']);assert math.isclose(float(a),z['source_completion_fraction'],rel_tol=1e-15)
 if l['supported_q']:assert F(l['completed_q'],l['supported_q'])==1 and z['conditional_completion_fraction']==1
 else:assert l['completed_q']==0 and z['conditional_completion_fraction'] is None
assert total['source_q']-total['completed_q']==total['unsupported_q']==p['minimum_additional_support_q_for_full_source']
assert p['logical_steps']==sum(x['logical_steps'] for x in o['cases'])==2073600 and p['executed_steps']+p['skipped_steps']==p['logical_steps']
assert rs[2]['candidate_selected']==rs[3]['candidate_selected']==False and rs[2]['all_fine_network_drained']==rs[3]['all_fine_network_drained']==False
c=o['scientific_claims'];assert len(c['questions'])==5 and len(c['axioms'])==7
a={x['name']:x['epoch']['total_outward_elapsed_ticks'] for x in rs[8]['pairs']}
q3=c['questions'][2]['evidence'];assert q3['recurring_fixed_s']==a['BypassFixed']/32 and q3['recurring_wide_s']==a['BypassWide']/32 and q3['stale_fixed_s']==a['StaleFixed']/32 and q3['stale_wide_s']==a['StaleWide']/32
q4=c['questions'][3]['evidence'];assert q4['add_remove_completed_legs']==44 and q4['control_completed_legs']==36
assert c['questions'][4]['evidence']['authored_100k_windows'][1]['residual']==6115
assert c['matched_economy']['zero_heap_hot_loop']==False and c['matched_economy']['hot_loop_alloc_realloc_requested_bytes']==rs[10]['allocation'][0]['economy']['hot_loop_alloc_realloc_requested_bytes']==rs[10]['allocation'][1]['economy']['hot_loop_alloc_realloc_requested_bytes']
assert c['refinement']['Coastal']['matched_completed_legs']==0 and c['refinement']['Coastal']['p95_abs_delta_s'] is None
z=o['original'];f=rs[14]['original_frontier'];assert z['frontier']==f and z['full_days']==0 and z['refinements']==0 and z['original_native_active_prefix_ticks']==12 and z['original_native_preservice_ticks']==18 and z['new_frontier_ticks']==0
assert f['rejected_logical_rows']-f['logical_record_limit']==1152979 and f['rollback_exact'] and f['failure']['message']=='packet state budget'
assert len(rs[14]['original_slots'])==9 and len(rs[14]['original_refinement_slots'])==3 and all(x['credit']==0 for x in rs[14]['original_slots']+rs[14]['original_refinement_slots'])
assert sha(D/'C01_inventory.json')==o['migration']['inventory_snapshot_sha256'] and o['migration']['legacy_full_port']==False
assert o['epoch_terminal'] and o['next_node'] is None and not o['automatic_next'] and o['no_new_epoch']
print(json.dumps(dict(status='PASS',files_verified=len(pins),bytes_verified=p['logical_steps']*0+o['verified_evidence_bytes'],predecessors=len(rs),unique_days=len(unique),mode_partitions=checks,pooled=dict(total),mode_totals={k:dict(x) for k,x in mode.items()},cargo=dict(cargo),exact_completion_fraction=str(F(total['completed_q'],total['source_q'])),original_day_credit=0,original_refinement_credit=0,negative_candidate_witnesses=2,original_frontier_excess=f['excess_rows'],scope='independent hash, source/ledger/identity and numerical evidence audit; no independent whole-day integration'),indent=2,sort_keys=True))
