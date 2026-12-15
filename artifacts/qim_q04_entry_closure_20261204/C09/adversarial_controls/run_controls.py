#!/usr/bin/env python3
"""Two authorized actual C07 aggregate identity controls; no scientific edits."""
from pathlib import Path
import copy,datetime,hashlib,json,os,subprocess,time
R=Path('/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204')
REPO=Path('/home/cosmosapjw/metroflow_q04_entry_closure_20261204')
OUT=R/'C09_actual_aggregate_controls'
VAL=R/'bin_c07/metroflow-qim-luti'
INPUT=R/'completion_inputs_v2.json'
SCI=R/'completion_v2/SCIENTIFIC_GATE.json'
EXPECTED_SCI='f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca'
def sha(p):
 h=hashlib.sha256()
 with Path(p).open('rb') as f:
  for b in iter(lambda:f.read(1048576),b''):h.update(b)
 return h.hexdigest()
def utc():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def save(p,v):
 b=(json.dumps(v,indent=2,ensure_ascii=False)+'\n').encode()
 with Path(p).open('xb') as f:f.write(b)
def strict_pairs(items):
 d={}
 for k,v in items:
  if k in d:raise RuntimeError('duplicate JSON key '+k)
  d[k]=v
 return d
def read(p):return json.loads(Path(p).read_bytes(),object_pairs_hook=strict_pairs)
def attempts():
 return {str(p):sha(p) for p in sorted(R.rglob('*')) if p.is_file() and (p.name.endswith('.execution.json') or p.name.endswith('.rusage'))}
assert OUT.is_dir() and not OUT.is_symlink()
assert sorted(p.name for p in OUT.iterdir())==['run_controls.py']
assert sha(SCI)==EXPECTED_SCI
s=read(SCI);m=read(INPUT)
assert s['scientific_q04_pass'] is True and s['native_scientific_consumer'] is True
assert s['all_epoch_job_count']==13 and s['final_subject_count']==7
assert s['unique_full_day_repetition_processes']==18 and len(s['gates'])==13 and all(v is True for v in s['gates'].values())
assert s['completion_inputs_sha256']==sha(INPUT)=='812382ef91ce18756c25596d543dd487d9ddfd42667f097f8b30afac6b19ae1f'
assert sha(VAL)==s['validator_sha256']=='a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5'
module=REPO/'crates/metroflow-rust/src/bin/qim_adaptive_growth/full_completion.rs'
assert sha(module)==s['compiled_completion_module_sha256']=='5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447'
pa=read(R/'completion_v2/physical_audits.json')
assert pa['passed'] is True and pa['final_subject_count']==7 and pa['unique_full_day_processes']==18
for job,expected in [('witness_h1a0','9e1a3466e8386d3b29904c2c7d3601d62c1d33eb7ce746a340cf52637e1da48f'),('witness_h1a1','0a32f004d34f60565deee41eff1f91074ba38712f6936fe72b57ece2e9564a67')]:
 a=pa['subjects'][job]['audit']
 assert a['passed'] is True and a['epoch_binding']['job_id']==job and a['epoch_binding']['update_index']==12
 assert a['verification_path']==m['physical_receipts'][job] and a['verification_sha256']==sha(Path(a['verification_path']))==expected
lockpath=REPO/'artifacts/qim_q04_entry_closure_20261204/C05/binary_lock.json'
lock=read(lockpath)
paths={SCI,INPUT,VAL,module,lockpath,R/'C09_review/AGGREGATE_CONTROL_PLAN.md',Path(lock['source_inventory_path'])}
paths.update((R/'bin_c05').iterdir())
paths.update(Path(x) for x in m['physical_receipts'].values())
paths.update([Path(m['effects_receipt']),Path(m['slow_restart_receipt'])])
paths.update(R/'completion_v2'/p for p in s['component_reports'])
paths.update(REPO/'artifacts/qim_q04_entry_closure_20261204'/p for p in ['full_q04_contract.json','full_q04_contract_v2.json','C07/validator_lock.json'])
for p in paths:assert p.is_file() and not p.is_symlink(),str(p)
pins={str(p):sha(p) for p in sorted(paths)}
for rel,h in s['component_reports'].items():assert pins[str(R/'completion_v2'/rel)]==h
before_attempts=attempts()
save(OUT/'BEFORE.json',{'schema':'q04-aggregate-control-pins-v1','created_utc':utc(),'wrapper_pid':os.getpid(),'original_files':pins,'recorded_execution_file_pins':before_attempts})
old=f'"witness_h1a1": "{m["physical_receipts"]["witness_h1a1"]}"'.encode()
new=f'"witness_h1a1": "{m["physical_receipts"]["witness_h1a0"]}"'.encode()
ib=INPUT.read_bytes();assert ib.count(old)==1
mb=ib.replace(old,new,1)
mut=OUT/'wrong_h1a1_subject.inputs.json'
with mut.open('xb') as f:f.write(mb)
expected=copy.deepcopy(m);expected['physical_receipts']['witness_h1a1']=m['physical_receipts']['witness_h1a0']
assert read(mut)==expected and mb.replace(new,old,1)==ib
save(OUT/'MUTATION.json',{'schema':'q04-single-path-mutation-v1','pointer':'/physical_receipts/witness_h1a1','before':m['physical_receipts']['witness_h1a1'],'after':m['physical_receipts']['witness_h1a0'],'original_input_sha256':sha(INPUT),'mutant_input_sha256':sha(mut),'only_checked_textual_substitution':True,'unchanged_numeric_lexemes_preserved':True,'replacement_actual_receipt_sha256':sha(Path(m['physical_receipts']['witness_h1a0']))})
rows=[]
for name,bins,inp,error in [
 ('wrong_h1a1_subject',R/'bin_c05',mut,'physical verification bound to wrong city/arm/final epoch'),
 ('wrong_original_producer',R/'bin_c07',INPUT,'original C05 binary directory')
]:
 out=OUT/name;assert not out.exists()
 argv=[str(VAL),'full-q04-completion',str(REPO),str(bins),str(inp),str(out)]
 stdout=OUT/(name+'.stdout');stderr=OUT/(name+'.stderr');timing=OUT/(name+'.time')
 assert not stdout.exists() and not stderr.exists() and not timing.exists()
 started=utc();t0=time.monotonic()
 with stdout.open('xb') as fo,stderr.open('xb') as fe:
  p=subprocess.Popen(['/usr/bin/time','-v','-o',str(timing),*argv],cwd=REPO,stdout=fo,stderr=fe)
  save(OUT/(name+'.launch.json'),{'argv':argv,'measurement_argv':['/usr/bin/time','-v','-o',str(timing),*argv],'cwd':str(REPO),'wrapper_pid':os.getpid(),'time_process_pid':p.pid,'started_utc':started,'native_executable_sha256':sha(VAL),'input_sha256':sha(inp)})
  code=p.wait()
 elapsed=time.monotonic()-t0;finished=utc()
 with (OUT/(name+'.exit')).open('x') as f:f.write(str(code)+'\n')
 err=stderr.read_text()
 row={'name':name,'argv':argv,'started_utc':started,'finished_utc':finished,'elapsed_wall_s':elapsed,'exit_code':code,'expected_error':error,'expected_refusal_reached':code!=0 and error in err,'stderr':err,'stdout_sha256':sha(stdout),'stderr_sha256':sha(stderr),'time_sha256':sha(timing),'input_sha256':sha(inp),'native_output_files':{str(q.relative_to(OUT)):sha(q) for q in sorted(out.rglob('*')) if q.is_file()} if out.exists() else {}}
 save(OUT/(name+'.result.json'),row);rows.append(row)
 print(json.dumps({'control':name,'exit_code':code,'expected_refusal_reached':row['expected_refusal_reached'],'wall_s':elapsed,'stderr':err}),flush=True)
 if not row['expected_refusal_reached']:raise RuntimeError('unexpected aggregate refusal: '+name)
after={p:sha(Path(p)) for p in pins};after_attempts=attempts()
assert after==pins,'an original authority changed'
assert after_attempts==before_attempts,'recorded execution files changed'
save(OUT/'AFTER.json',{'schema':'q04-aggregate-control-pins-v1','created_utc':utc(),'original_files':after,'recorded_execution_file_pins':after_attempts,'originals_unchanged':True,'recorded_execution_files_unchanged':True})
summary={'schema':'q04-actual-aggregate-domain-controls-v1','status':'TWO_EXPECTED_NATIVE_REFUSALS','positive_scientific_gate':str(SCI),'positive_scientific_gate_sha256':EXPECTED_SCI,'actual_native_control_invocations':2,'positive_control_reexecuted':False,'controls':rows,'original_authority_pins':len(pins),'originals_unchanged':True,'recorded_execution_files_unchanged':True,'recorded_execution_files_before':len(before_attempts),'recorded_execution_files_after':len(after_attempts),'new_recorded_physical_processes':0,'new_physical_processes':0,'physical_run_basis':'Frozen read-only full-completion evaluation; original execution-file census identical before and after; no physical producer invocation. Negative controls fail before resource census.','full_q04_completion':False,'publication_and_backup_pending':True,'wrapper_sha256':sha(Path(__file__)),'before_sha256':sha(OUT/'BEFORE.json'),'after_sha256':sha(OUT/'AFTER.json'),'mutation_sha256':sha(OUT/'MUTATION.json')}
save(OUT/'SUMMARY.json',summary)
print(json.dumps({'summary':str(OUT/'SUMMARY.json'),'sha256':sha(OUT/'SUMMARY.json'),'status':summary['status']}),flush=True)
