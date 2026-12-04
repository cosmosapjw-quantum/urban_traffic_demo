#!/usr/bin/env python3
"""Administrative Q04 final seals. Never builds, simulates, archives, restores or deletes.
Draft: review before actual use. All outputs are exclusive/readonly files outside sealed RAW.
"""
import argparse
import contextlib
import datetime as dt
import fcntl
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
sys.dont_write_bytecode = True

BASE_DIR = Path('/home/cosmosapjw')
REPO = BASE_DIR/'metroflow_q04_entry_closure_20261204'
RAW = BASE_DIR/'metroflow_q04_entry_closure_raw_20261204'
ARCHIVE = BASE_DIR/'research_backups/metroflow_q04_entry_closure_20261204'
OLD_ARCHIVE = BASE_DIR/'research_backups/metroflow_q04_native_economy_20261204'
COPY_ROOT = BASE_DIR/'metroflow_q04_entry_closure_consumed_inputs_20261204'
ROOT_NAMES = [RAW.name, 'metroflow_q04_nodewait_raw_20261204', COPY_ROOT.name]
ROOT_PATHS = [BASE_DIR/x for x in ROOT_NAMES]
BRANCH = 'refs/heads/research/q04-entry-closure-20261204'
STAGES = [f'R{i:02d}' for i in range(1,11)] + [f'C{i:02d}' for i in range(1,11)]
CONTRACT = '5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556'
PRODUCER = '7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9'
SCI_VALIDATOR = 'a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5'
SCI_SOURCE = '5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447'
BASE_CHAIN_SHA = '8824e718a182638661cea0361bcf75333dd3ed1caa4c00701e85a4e9ad74b760'
HISTORICAL_INVENTORY_SHA = '8e3bf4a247b3872a0736804fe0dd569441bd4a1bf016ad0409d16a593bf9f1d8'
MANIFEST_HELPER_SHA = '6d69d40ef2a40b0b6652feec2cae92ccf6feb8aa727882048463fd7f4ef698fc'
CLASSIFICATION = RAW/'blocker_diagnosis/backup_plan/classification.json'
COMPONENTS = ['entry_native/ENTRY_GATE.json','allocation_audit.json','all_epoch_audit.json',
 'frontier_audit.json','physical_audits.json','effects_audit.json','slow_restart_audit.json','resource_audit.json']
GATES = ['original_nodewait_native_prerequisite','native_calibrated_allocation_fixtures',
 'all_three_actual_26_update_trajectories','all_six_actual_sensitivity_paths',
 'all_four_actual_12_update_witness_paths','actual_selected_frontier_epoch15_to16',
 'all_seven_final_physical_input_obligations','same_saved_inputs_effects_on_both_grids',
 'full_slow_state_restart_native13_to14','all_owned_attempt_resources',
 'original_v1_failure_preserved','consumed_inputs_unchanged','all_consumed_modern_engine_processes_censused']
RESTORES = {str(BASE_DIR/f'metroflow_q04_entry_closure_{phase.lower()}_{kind}_restore_20261204'):
 {'phase':phase,'kind':kind} for kind in ['source','raw'] for phase in ['C09','C10']}
PRELIM = ARCHIVE/'RESTORE_VERIFIED_CLOSEOUT.json'
FINAL = ARCHIVE/'FINAL_CLOSEOUT.json'

def require(ok, message):
    if not ok: raise RuntimeError(message)
def valid_hash(x, n=64):
    return isinstance(x,str) and len(x)==n and all(c in '0123456789abcdef' for c in x)
def unique_object(pairs):
    result={}
    for k,v in pairs:
        require(k not in result, 'duplicate JSON key: '+k)
        result[k]=v
    return result
def decode(data):
    return json.loads(data, object_pairs_hook=unique_object,
        parse_constant=lambda x: (_ for _ in ()).throw(ValueError('nonfinite JSON: '+x)))
def lexical(path):
    p=Path(path)
    require(p.is_absolute() and '..' not in p.parts and str(p)==str(path), 'canonical absolute path required')
    return p
def real_directory(path):
    p=lexical(path)
    require(p.is_dir() and not p.is_symlink() and p.resolve()==p, 'real directory required: '+str(p))
    return p
def relative(root, name):
    require(isinstance(name,str) and name and not Path(name).is_absolute()
        and all(x not in ('','..','.') for x in name.split('/')), 'unsafe relative path')
    return root/name
def file_sha(path):
    p=lexical(path)
    require(p.resolve(strict=True)==p, 'evidence path must not contain a symlink: '+str(p))
    before=p.lstat()
    require(stat.S_ISREG(before.st_mode), 'regular file required: '+str(p))
    def identity(s): return (s.st_dev,s.st_ino,s.st_size,s.st_mtime_ns,s.st_ctime_ns)
    hasher=hashlib.sha256()
    with os.fdopen(os.open(p,os.O_RDONLY|os.O_NOFOLLOW),'rb') as stream:
        opened=os.fstat(stream.fileno())
        require(identity(before)==identity(opened), 'file changed before open')
        for block in iter(lambda:stream.read(4*1024*1024), b''):hasher.update(block)
        require(identity(opened)==identity(os.fstat(stream.fileno())), 'file changed while hashing')
    require(identity(before)==identity(p.lstat()), 'file replaced while hashing')
    return hasher.hexdigest()
class Pins:
    def __init__(self): self.files={}
    def add(self,path,expected=None):
        p=lexical(path)
        require(expected is None or valid_hash(expected), 'invalid expected SHA')
        actual=file_sha(p)
        require(expected is None or actual==expected, 'file SHA mismatch: '+str(p))
        require(str(p) not in self.files or self.files[str(p)]==actual, 'conflicting consumed SHA')
        self.files[str(p)]=actual
        return {'path':str(p),'sha256':actual}
    def read(self,path,expected=None):
        self.add(path,expected)
        return decode(Path(path).read_bytes())
    def recheck(self):
        for p,h in self.files.items(): require(file_sha(p)==h, 'pinned file changed: '+p)
def git(repo,*args):
    env=dict(os.environ)
    for key in ['GIT_DIR','GIT_COMMON_DIR','GIT_WORK_TREE','GIT_INDEX_FILE',
                'GIT_OBJECT_DIRECTORY','GIT_ALTERNATE_OBJECT_DIRECTORIES','GIT_SHALLOW_FILE']:
        env.pop(key,None)
    env['GIT_OPTIONAL_LOCKS']='0'
    env['GIT_NO_REPLACE_OBJECTS']='1'
    result=subprocess.run(['git','-C',str(repo),*args],text=True,capture_output=True,env=env)
    require(result.returncode==0, 'read-only Git operation failed: '+args[0])
    return result.stdout.strip()
def now(): return dt.datetime.now(dt.timezone.utc).isoformat()
def timestamp(x):
    require(isinstance(x,str), 'timestamp string')
    parsed=dt.datetime.fromisoformat(x.replace('Z','+00:00'))
    require(parsed.tzinfo is not None, 'timestamp needs timezone')
    return parsed
def ordered_stages(data):
    lines=data.splitlines(keepends=True)
    require(len(lines)==20 and all(x.endswith(b'\n') for x in lines), 'exact twenty terminated stage rows')
    rows=[]
    for index,(line,label) in enumerate(zip(lines,STAGES),1):
        row=decode(line)
        require(row.get('stage')==label and valid_hash(row.get('commit'),40)
            and row.get('remote')==row['commit'], 'stage order/commit/remote mismatch')
        require(isinstance(row.get('paths'),list) and row['paths'], 'published path list required')
        for name in row['paths']: relative(REPO,name)
        timestamp(row.get('verified_utc'))
        rows.append({**row,'ledger_line_1based':index,
            'ledger_line_sha256':hashlib.sha256(line).hexdigest()})
    require(len({r['commit'] for r in rows})==20, 'one distinct commit per stage required')
    return rows
def stage_ancestry(repo,rows):
    previous=None
    for row in rows:
        commit=row['commit']
        git(repo,'cat-file','-e',commit+'^{commit}')
        row['restored_tree']=git(repo,'rev-parse',commit+'^{tree}')
        if previous:git(repo,'merge-base','--is-ancestor',previous,commit)
        previous=commit
def live_source(rows,expected_tree=None):
    require(git(REPO,'status','--porcelain=v1','--untracked-files=all')=='', 'source worktree not clean')
    require(git(REPO,'symbolic-ref','--quiet','HEAD')==BRANCH, 'source branch changed')
    commit=git(REPO,'rev-parse','HEAD'); tree=git(REPO,'rev-parse','HEAD^{tree}')
    require(commit==rows[-1]['commit'], 'live HEAD differs from C10 stage')
    require(expected_tree is None or tree==expected_tree, 'live C10 tree changed')
    remote=git(REPO,'ls-remote','--exit-code','origin',BRANCH).split()
    require(remote==[commit,BRANCH], 'current remote differs from C10')
    stage_ancestry(REPO,rows)
    return {'ref':BRANCH,'commit':commit,'tree':tree,'remote':remote,'observed_utc':now()}
def active_owned_processes():
    active=[]
    for directory in Path('/proc').iterdir():
        if not directory.name.isdigit():continue
        try:parts=(directory/'cmdline').read_bytes().split(b'\0')
        except (FileNotFoundError,PermissionError,ProcessLookupError):continue
        argv=[x.decode(errors='replace') for x in parts if x]
        if not argv:continue
        executable=Path(argv[0])
        native=executable.name.startswith('metroflow') and (
            str(executable).startswith(str(RAW)+'/') or any(str(RAW) in a for a in argv[1:]))
        wrapper=any(Path(a).parent==RAW and Path(a).name.startswith('run_')
            and Path(a).name.endswith('_v2.sh') for a in argv)
        if native or wrapper:active.append({'pid':int(directory.name),'argv':argv})
    return active
@contextlib.contextmanager
def quiescent():
    held=[]
    try:
        for i in range(2):
            p=RAW/f'physical_slots/slot_{i}.lock'
            require(p.resolve(strict=True)==p and stat.S_ISREG(p.lstat().st_mode), 'physical slot file')
            fd=os.open(p,os.O_RDONLY|os.O_NOFOLLOW)
            try:fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB)
            except BaseException:os.close(fd);raise RuntimeError('physical slot is active')
            held.append(fd)
        require(not active_owned_processes(), 'owned native/wrapper process remains active')
        yield
    finally:
        for fd in held:os.close(fd)
def bootstrap(pins,source_chains):
    boot=pins.read(ARCHIVE/'BOOTSTRAP.json')
    require(boot.get('schema')=='q04-backup-bootstrap-v1', 'bootstrap schema')
    digest=pins.files[str(ARCHIVE/'BOOTSTRAP.json')]
    require(all(c['bootstrap_manifest_sha256']==digest for c in source_chains.values()), 'bootstrap chain binding')
    names=set()
    for row in boot['files']:
        require(Path(row['file']).name==row['file'] and row['file'] not in names, 'bootstrap file domain')
        names.add(row['file']);pins.add(ARCHIVE/'bootstrap'/row['file'],row['sha256'])
    require('manifest.py' in names, 'manifest verifier missing from bootstrap')
    pins.add(ARCHIVE/'bootstrap/manifest.py',MANIFEST_HELPER_SHA)
    spec=importlib.util.spec_from_file_location('q04_frozen_backup_manifest',ARCHIVE/'bootstrap/manifest.py')
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    return module.manifest
def historical_object_trees(inventory):
    require(isinstance(inventory,dict) and isinstance(inventory.get('entries'),list),
        'historical inventory entries')
    expected={}
    for entry in inventory['entries']:
        require(isinstance(entry,dict) and isinstance(entry.get('heads'),list),
            'historical inventory heads')
        for row in entry['heads']:
            require(isinstance(row,dict) and valid_hash(row.get('object'),40)
                and valid_hash(row.get('tree'),40), 'historical inventory object/tree domain')
            obj=row['object'];tree=row['tree']
            require(obj not in expected or expected[obj]==tree,
                'conflicting historical inventory tree identity')
            expected[obj]=tree
    require(len(expected)==92, 'frozen historical inventory object count')
    return expected
def exact_historical_coverage(coverage,expected):
    rows=coverage.get('object_tree_coverage')
    require(isinstance(rows,list), 'historical coverage rows')
    actual={}
    for row in rows:
        require(isinstance(row,dict) and valid_hash(row.get('object'),40)
            and valid_hash(row.get('tree'),40), 'historical coverage object/tree domain')
        require(row['object'] not in actual, 'duplicate historical coverage object')
        actual[row['object']]=row['tree']
    require(actual==expected, 'historical coverage differs from exact frozen inventory')
def chains(pins):
    owner=pins.read(ARCHIVE/'OWNER.json')
    require(owner['schema']=='q04-entry-backup-owner-v1' and owner['repo']==str(REPO)
        and owner['base']==str(OLD_ARCHIVE) and owner['branch']==BRANCH, 'archive owner mismatch')
    pins.add(OLD_ARCHIVE/'SOURCE_BUNDLE_CHAIN.json',BASE_CHAIN_SHA)
    historical=historical_object_trees(pins.read(
        OLD_ARCHIVE/'source_bundle_candidates.json',HISTORICAL_INVENTORY_SHA))
    source={};raw={};receipts={};manifests={}
    for phase in ['C09','C10']:
        sc=source[phase]=pins.read(ARCHIVE/f'SOURCE_CHAIN.{phase}.json')
        sr=pins.read(ARCHIVE/f'SOURCE_{phase}_RESTORE.json')
        rc=raw[phase]=pins.read(ARCHIVE/f'RAW_CHAIN.{phase}.json')
        rr=pins.read(ARCHIVE/f'RAW_{phase}_RESTORE.json')
        require(sc['schema']=='q04-source-chain-v1' and sc['phase']==phase
            and sc['historical_inventory_sha256']==HISTORICAL_INVENTORY_SHA
            and sc['base_chain_sha256']==BASE_CHAIN_SHA, 'source chain authority')
        require(sc['base_chain_path']==str(OLD_ARCHIVE/'SOURCE_BUNDLE_CHAIN.json'), 'base chain path')
        require(len(sc['bundles'])==(3 if phase=='C09' else 4), 'complete source layer count')
        for b in sc['bundles']:
            p=lexical(b['path']);require(p.parent in (OLD_ARCHIVE,ARCHIVE), 'source bundle domain')
            pins.add(p,b['sha256'])
        require(sr['schema']=='q04-source-restore-v1' and sr['status']=='SOURCE_CHAIN_ACTUALLY_RESTORED'
            and sr['source_chain_sha256']==pins.files[str(ARCHIVE/f'SOURCE_CHAIN.{phase}.json')]
            and sr['current']==sc['current'] and sr['original_source_read_during_restore'] is False
            and sr['alternates'] is False and sr['fsck_full_strict_exit']==0
            and sr['historical_objects']==92 and sr['required_chain_payload_bytes_verified'] is True,
            'source restore receipt mismatch')
        coverage=pins.read(ARCHIVE/f'SOURCE_{phase}_HISTORICAL_COVERAGE.json',sr['historical_coverage_sha256'])
        require(sr['current_ref_count']==len(sc['current_refs']), 'source ref count mismatch')
        require(coverage['status']=='OLD_ADVERTISED_SOURCE_COVERAGE_VERIFIED'
            and coverage['restored_repository']==sr['destination']
            and coverage['inventory_sha256']==HISTORICAL_INVENTORY_SHA
            and coverage['git_fsck_full_strict_exit']==0 and coverage['alternates'] is False
            and coverage['unique_historical_objects']==92
            and len(coverage['object_tree_coverage'])==92
            and coverage['restored_head']==sc['current']['commit'], 'historical coverage receipt')
        exact_historical_coverage(coverage,historical)
        require(rc['schema']=='q04-raw-incremental-chain-v1' and rc['phase']==phase
            and rc['roots']==ROOT_NAMES and len(rc['archives'])==(1 if phase=='C09' else 2), 'raw chain domain')
        require(rc['source_chain_file']==f'SOURCE_CHAIN.{phase}.json'
            and rc['source_chain_sha256']==pins.files[str(ARCHIVE/f'SOURCE_CHAIN.{phase}.json')]
            and rc['source_restore_sha256']==pins.files[str(ARCHIVE/f'SOURCE_{phase}_RESTORE.json')],
            'raw/source chain linkage')
        for b in rc['archives']:
            p=relative(ARCHIVE,b['file']);require(p.parent==ARCHIVE, 'raw archive path')
            pins.add(p,b['sha256']);require(p.stat().st_size==b['bytes'], 'raw archive size')
        for name,h in [('snapshot_file','snapshot_sha256'),('final_manifest','final_manifest_sha256')]:
            p=relative(ARCHIVE,rc[name]);require(p.parent==ARCHIVE,'raw metadata path');pins.add(p,rc[h])
        mf=manifests[phase]=pins.read(ARCHIVE/rc['final_manifest'])
        require(rr['schema']=='q04-raw-restore-v1' and rr['status']=='RAW_BASE_DELTA_ACTUALLY_RESTORED'
            and rr['phase']==phase and rr['raw_chain_sha256']==pins.files[str(ARCHIVE/f'RAW_CHAIN.{phase}.json')]
            and rr['final_manifest_sha256']==rc['final_manifest_sha256']
            and rr['source_chain_sha256']==rc['source_chain_sha256']
            and rr['original_raw_read_during_restore'] is False
            and rr['symlinks_followed_during_verification'] is False, 'raw restore receipt mismatch')
        for key in ['identity','excluded_identity','files','logical_bytes']:require(rr[key]==mf[key],'raw restored summary mismatch')
        for kind,record in [('source',sr),('raw',rr)]:
            target=str(BASE_DIR/f'metroflow_q04_entry_closure_{phase.lower()}_{kind}_restore_20261204')
            require(record['destination']==target,'restore destination allowlist')
            receipts[target]={'phase':phase,'kind':kind,'receipt':record,
                'receipt_ref':pins.add(ARCHIVE/f'{kind.upper()}_{phase}_RESTORE.json'),
                'coverage':coverage if kind=='source' else None}
    old=decode((OLD_ARCHIVE/'SOURCE_BUNDLE_CHAIN.json').read_bytes())
    old_bundles=[{'path':str(OLD_ARCHIVE/b['file']),'sha256':b['sha256']} for b in old['bundles']]
    require(source['C09']['bundles'][:-1]==old_bundles
        and source['C10']['bundles'][:-1]==source['C09']['bundles'],'source increments do not extend frozen chain')
    require(raw['C10']['archives'][:-1]==raw['C09']['archives'],'raw delta does not extend C09 base')
    return source,raw,receipts,manifests
def verify_restore(path,entry,source,manifests,manifest_fn,rows):
    dest=real_directory(path);phase=entry['phase'];kind=entry['kind']
    if kind=='raw':
        require(manifest_fn(dest,ROOT_NAMES)==manifests[phase], 'actual restored raw tree mismatch: '+path)
    else:
        require(not (dest/'objects/info/alternates').exists(), 'source restore alternates dependency')
        current=source[phase]['current'];prefix=rows[:19] if phase=='C09' else rows
        require(current['commit']==prefix[-1]['commit'] and current['ref']==BRANCH, 'restored stage boundary')
        require(git(dest,'rev-parse','HEAD')==current['commit']
            and git(dest,'rev-parse','HEAD^{tree}')==current['tree'],'actual restored source HEAD/tree')
        stage_ancestry(dest,prefix)
        for bundle in source[phase]['bundles']:git(dest,'bundle','verify',bundle['path'])
        for row in source[phase]['current_refs']:
            require(valid_hash(row['object'],40) and (row['tree'] is None or valid_hash(row['tree'],40)), 'source ref object/tree hash domain')
            git(dest,'cat-file','-e',row['object']+'^{object}')
            if row['tree'] is not None:require(git(dest,'rev-parse',row['object']+'^{tree}')==row['tree'],'restored advertised tree')
        for row in entry['coverage']['object_tree_coverage']:
            require(valid_hash(row['object'],40) and valid_hash(row['tree'],40), 'historical object/tree hash domain')
            require(git(dest,'rev-parse',row['object']+'^{tree}')==row['tree'],'historical restored object/tree')
        git(dest,'fsck','--full','--strict')
def science_and_plan(bindings,pins):
    gate_path=lexical(bindings['scientific_gate']);g=pins.read(gate_path,bindings['scientific_sha'])
    require(g['schema']=='metroflow-full-q04-scientific-gate-v1' and g['contract_sha256']==CONTRACT
        and g['original_producer_sha256']==PRODUCER and g['validator_sha256']==SCI_VALIDATOR
        and g['compiled_completion_module_sha256']==SCI_SOURCE
        and g['scientific_q04_pass'] is True and g['native_scientific_consumer'] is True
        and g['publication_and_backup_pending'] is True and g['full_q04_completion'] is False
        and g['new_physical_processes']==0,'exact native scientific authority mismatch')
    require(set(g['gates'])==set(GATES) and all(g['gates'][k] is True for k in GATES), 'scientific conjunction incomplete')
    pins.add(bindings['scientific_validator'],SCI_VALIDATOR)
    pins.add(REPO/'crates/metroflow-rust/src/bin/qim_adaptive_growth/full_completion.rs',SCI_SOURCE)
    require(set(g['component_reports'])==set(COMPONENTS),'complete native component reports')
    for name,h in g['component_reports'].items():pins.add(relative(gate_path.parent,name),h)
    resource=pins.read(gate_path.parent/'resource_audit.json')
    require(resource['passed'] is True and resource['active_physical_children_at_close']==0,
        'native resource close not quiescent')
    inventory=g['consumed_files'];require(isinstance(inventory,dict) and inventory,'native consumed inventory missing')
    executions=resource['physical_execution_files']
    require(isinstance(executions,dict) and executions,'physical execution file inventory missing')
    for path,record in executions.items():
        require(inventory.get(path)==record['sha256'],'resource execution absent from native consumed closure')
    for path,h in inventory.items():
        p=lexical(path);resolved=p.resolve(strict=True)
        pins.add(resolved,h)
    prov=pins.read(bindings['plan_provenance'],bindings['plan_provenance_sha'])
    val=pins.read(bindings['plan_validation'],bindings['plan_validation_sha'])
    required={'executable_path','executable_sha256','argv','exit_code','stdout_path','stdout_sha256',
        'plan_path','plan_sha256','scientific_gate_sha256'}
    require(required<=set(prov),'native PLAN invocation fields missing')
    require(prov['stdout_path']==bindings['plan_validation']
        and prov['stdout_sha256']==bindings['plan_validation_sha']
        and prov['scientific_gate_sha256']==bindings['scientific_sha']
        and prov['plan_path']==str(REPO/'docs/qim/PLAN.json')
        and type(prov['exit_code']) is int and prov['exit_code']==0,
        'native PLAN invocation binding mismatch')
    exe=lexical(prov['executable_path']);pins.add(exe,prov['executable_sha256'])
    require(prov['argv'] in [[str(exe),'plan','validate','--root',str(REPO)],
        [str(exe),'plan-qim','validate','--root',str(REPO)]], 'actual native plan validate argv required')
    p=pins.read(REPO/'docs/qim/PLAN.json',prov['plan_sha256'])
    require(p['version']=='1.3.0' and p['nodes'][3]['id']=='Q04'
        and p['nodes'][3]['status']=='VERIFIED_SCOPED' and p['q04_evidence_sha256']==bindings['scientific_sha'],
        'promoted PLAN1.3 scientific binding')
    pins.add(relative(REPO,p['q04_evidence']),bindings['scientific_sha'])
    pins.add(relative(REPO,p['q04_prior_plan']),p['q04_prior_plan_sha256'])
    require(val['status']=='ACTIVE_CONTRACT_VALIDATED' and val['version']=='1.3.0'
        and val['plan_id']==p['plan_id'] and val['plan_authority']=='docs/qim/PLAN.json'
        and val['nodes']==len(p['nodes']) and val['release_accepted'] is False
        and val['original_v03']=='SUPERSEDED_HISTORICAL_BLOCKED'
        and val['acceptance_status']==p['acceptance_status']
        and val['amended_acceptance_status']==p['amended_acceptance_status'],
        'actual native PLAN validation result mismatch')
    if 'source_inventory_path' in prov or 'source_inventory_sha256' in prov:
        inv=pins.read(prov['source_inventory_path'],prov['source_inventory_sha256'])
        items=inv.get('files',inv) if isinstance(inv,dict) else inv
        if isinstance(items,dict):items=[{'path':k,'sha256':v} for k,v in items.items()]
        require(isinstance(items,list) and items,'PLAN source inventory shape')
        seen=set()
        for item in items:
            name=item['path'];require(name not in seen,'duplicate PLAN source inventory path');seen.add(name)
            loc=Path(name) if Path(name).is_absolute() else relative(REPO,name)
            pins.add(loc,item['sha256'])
    return g,resource,{'plan':pins.add(REPO/'docs/qim/PLAN.json'),
        'validation':pins.add(bindings['plan_validation']),'invocation':pins.add(bindings['plan_provenance']),
        'executable':pins.add(exe)}
def external_closure(g,pins,final_manifest):
    inv=pins.read(COPY_ROOT/'INPUTS.C10.json')
    require(inv['schema']=='q04-consumed-input-copies-v1','consumed copies schema')
    entries={e['path']:e for e in final_manifest['entries'] if e['kind']=='file'}
    copies={};seen=set()
    for row in inv['inputs']:
        path=row['original_path'];require(path not in seen,'duplicate copied input path');seen.add(path)
        p=lexical(path);resolved=p.resolve(strict=True)
        require(str(resolved)==row['resolved_path'],'consumed original referent changed')
        pins.add(resolved,row['sha256'])
        require(row.get('expected_sha256') in (None,row['sha256']),'copied authoritative hash mismatch')
        if 'covered_by_complete_raw_root' in row:
            root=Path(row['covered_by_complete_raw_root'])
            require(root in ROOT_PATHS and resolved.is_relative_to(root),'false raw input coverage')
            stored=resolved
        else:
            stored=relative(COPY_ROOT,row['copy_relative_path']);pins.add(stored,row['sha256'])
        key=stored.relative_to(BASE_DIR).as_posix()
        require(key in entries and entries[key]['sha256']==row['sha256'],'consumed payload absent from final archive manifest')
        copies[path]=row['sha256'];copies[str(resolved)]=row['sha256']
    for path,h in g['consumed_files'].items():
        resolved=Path(path).resolve(strict=True)
        if any(resolved.is_relative_to(root) for root in ROOT_PATHS):
            key=resolved.relative_to(BASE_DIR).as_posix()
            require(key in entries and entries[key]['sha256']==h,'scientific raw input absent from final manifest')
        else:require(copies.get(path)==h or copies.get(str(resolved))==h,'external scientific input not copied')
    return {'inventory':pins.add(COPY_ROOT/'INPUTS.C10.json'),'copied_or_covered_rows':len(inv['inputs']),
        'native_consumed_files':len(g['consumed_files'])}
def originals(pins):
    classification=pins.read(CLASSIFICATION)
    require(classification['schema']=='metroflow-q04-backup-classification-v1'
        and classification['source_cleanup']['eligible_existing_bundle_deletions']==[],
        'protected prior classification changed')
    dirs=[]
    for row in classification['records']:
        p=lexical(row['path'])
        if valid_hash(row.get('sha256')):pins.add(p,row['sha256'])
        else:
            real_directory(p);s=p.stat()
            dirs.append({'path':str(p),'device':s.st_dev,'inode':s.st_ino})
    return {'classification':pins.add(CLASSIFICATION),'protected_directory_identities':dirs}
def context(bindings,verify_all_restores):
    real_directory(ARCHIVE);pins=Pins()
    source,raw,receipts,manifests=chains(pins)
    manifest_fn=bootstrap(pins,source)
    data=(RAW/'push_receipts.jsonl').read_bytes();pins.add(RAW/'push_receipts.jsonl')
    rows=ordered_stages(data);live=live_source(rows,source['C10']['current']['tree'])
    require(source['C09']['current']['commit']==rows[18]['commit']
        and source['C10']['current']=={k:live[k] for k in ['ref','commit','tree']},'source phase commits')
    g,resource,plan=science_and_plan(bindings,pins)
    require(manifest_fn(BASE_DIR,ROOT_NAMES)==manifests['C10'],'original final RAW differs from captured manifest')
    closure=external_closure(g,pins,manifests['C10']);protected=originals(pins)
    if verify_all_restores:
        for path,entry in receipts.items():verify_restore(path,entry,source,manifests,manifest_fn,rows)
        restored=BASE_DIR/'metroflow_q04_entry_closure_c10_raw_restore_20261204'/RAW.name/'push_receipts.jsonl'
        require(restored.read_bytes()==data,'restored twenty-stage ledger bytes differ')
        previous=BASE_DIR/'metroflow_q04_entry_closure_c09_raw_restore_20261204'/RAW.name/'push_receipts.jsonl'
        require(previous.read_bytes()==b''.join(data.splitlines(keepends=True)[:19]),
            'C09 restored ledger is not the exact nineteen-stage prefix')
    # C09 proves19 rows; C10 proves20. The old receipt is not silently applied to the new stage.
    return {'pins':pins,'source':source,'raw':raw,'receipts':receipts,'manifests':manifests,
        'manifest_fn':manifest_fn,'rows':rows,'live':live,'science':g,'plan':plan,
        'closure':closure,'protected':protected}
def write_immutable(path,value):
    real_directory(ARCHIVE)
    require(path in (PRELIM,FINAL) and path.parent==ARCHIVE and not path.exists() and not path.is_symlink(),
        'exclusive external seal destination required')
    data=(json.dumps(value,indent=2,ensure_ascii=False)+'\n').encode()
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o444)
    with os.fdopen(fd,'wb') as stream:stream.write(data);stream.flush();os.fsync(stream.fileno())
    dfd=os.open(ARCHIVE,os.O_RDONLY|os.O_DIRECTORY)
    try:os.fsync(dfd)
    finally:os.close(dfd)
    print(json.dumps({'path':str(path),'sha256':file_sha(path),'status':value['status']}))
def binding_args(args):
    return {k:str(getattr(args,k)) for k in ['scientific_gate','scientific_sha','scientific_validator',
        'plan_validation','plan_validation_sha','plan_provenance','plan_provenance_sha']}
def prepare(args):
    require(not PRELIM.exists() and not PRELIM.is_symlink(),'preliminary seal already exists')
    bindings=binding_args(args)
    for name in ['scientific_sha','plan_validation_sha','plan_provenance_sha']:require(valid_hash(bindings[name]),'explicit root SHA required')
    with quiescent():
        c=context(bindings,True);pins=c['pins'];script=pins.add(Path(__file__).resolve())
        pins.recheck()
        require(c['manifest_fn'](BASE_DIR,ROOT_NAMES)==c['manifests']['C10'],'RAW changed during preliminary seal')
        output={'schema':'q04-restore-verified-closeout-v1','status':'RESTORE_VERIFIED_CLEANUP_PENDING',
            'created_utc':now(),'full_q04_completion':False,'bindings':bindings,'script':script,
            'native_scientific_authority':'root-pinned actual C07 scientific receipt and native PLAN1.3 validation; no Python science recomputation',
            'publication':{'ledger':pins.add(RAW/'push_receipts.jsonl'),'stages':c['rows'],'final':c['live']},
            'plan':c['plan'],'external_input_closure':c['closure'],'protected':c['protected'],
            'verified_restore_directories':c['receipts'],'live_final_raw_manifest':pins.add(ARCHIVE/c['raw']['C10']['final_manifest']),
            'protected_files':pins.files,'cleanup_allowlist':sorted(RESTORES),'deletions_performed':[],
            'acyclicity':'outside sealed RAW/source; no self hash; no dependency on future cleanup/final seal'}
        require(not active_owned_processes(),'owned process started before preliminary seal commit')
        write_immutable(PRELIM,output)
def action_rows(value,prior_hash,receipt_hashes):
    require(value.get('schema')=='q04-cleanup-actions-v1'
        and value.get('prior_seal_sha256')==prior_hash,'cleanup authority mismatch')
    timestamp(value.get('started_utc'));timestamp(value.get('finished_utc'))
    require(timestamp(value['finished_utc'])>=timestamp(value['started_utc']),'cleanup time order')
    rows=value.get('actions');require(isinstance(rows,list) and len(rows)==4,'four explicit cleanup dispositions required')
    seen=set()
    for row in rows:
        path=row.get('path');require(path in RESTORES and path not in seen,'cleanup allowlist or duplicate violation');seen.add(path)
        require(row.get('action') in ('removed','retained')
            and row.get('verification_receipt_sha256')==receipt_hashes[path],'cleanup verification binding')
        if row['action']=='removed':
            require(type(row.get('exit_code')) is int and row['exit_code']==0
                and row.get('command') in [[tool,'-rf','--',path] for tool in ['rm','/bin/rm','/usr/bin/rm']],
                'actual successful single-allowlisted-directory rm command required')
    require(seen==set(RESTORES),'cleanup coverage')
    return rows
def finish(args):
    require(not FINAL.exists() and not FINAL.is_symlink(),'final seal already exists')
    require(valid_hash(args.prior_sha) and valid_hash(args.actions_sha),'explicit prior/actions hashes required')
    with quiescent():
        pcheck=Pins();prior=pcheck.read(PRELIM,args.prior_sha)
        require(prior['schema']=='q04-restore-verified-closeout-v1'
            and prior['status']=='RESTORE_VERIFIED_CLEANUP_PENDING'
            and prior['full_q04_completion'] is False
            and prior['cleanup_allowlist']==sorted(RESTORES),'prior actual restore seal')
        require(prior['script']['path']==str(Path(__file__).resolve())
            and prior['script']['sha256']==file_sha(Path(__file__).resolve()),'sealing script changed since restore proof')
        actions_path=lexical(args.actions);require(actions_path.parent==ARCHIVE,'cleanup receipt must be outside sealed RAW/source')
        actions=pcheck.read(actions_path,args.actions_sha)
        require(timestamp(actions['started_utc'])>=timestamp(prior['created_utc']),'cleanup predates verified restore boundary')
        hashes={p:v['receipt_ref']['sha256'] for p,v in prior['verified_restore_directories'].items()}
        dispositions=action_rows(actions,args.prior_sha,hashes)
        classification=ARCHIVE/'CLEANUP_CANDIDATES.C10.json'
        require(actions.get('classification_path')==str(classification),'cleanup classification path')
        cls=pcheck.read(classification,actions['classification_sha256'])
        require(cls['schema']=='q04-conditional-cleanup-plan-v1' and cls['status']=='REPORT_ONLY_NO_DELETION'
            and cls['existing_source_bundle_deletions']==[] and cls['deletions_performed']==[],
            'prior bundle deletion not authorized')
        candidates=cls['owned_temporary_restore_candidates']
        require(len(candidates)==4 and {r['path'] for r in candidates}==set(RESTORES),'duplicate classification domain')
        for row in candidates:
            require(row['class']=='OWNED_TEMPORARY_INDEPENDENT_RESTORE' and row['exists'] is True
                and row['receipt']==prior['verified_restore_directories'][row['path']]['receipt_ref']['path']
                and row['receipt_sha256']==hashes[row['path']],'duplicate classification receipt')
        # Validate originals/chains/authority again, but do not demand deleted verified copies.
        c=context(prior['bindings'],False);pins=c['pins']
        require(c['live']['commit']==prior['publication']['final']['commit']
            and c['live']['tree']==prior['publication']['final']['tree'],'final source changed')
        require(c['receipts']==prior['verified_restore_directories'],'restore proof changed after preliminary seal')
        for path,h in prior['protected_files'].items():pins.add(path,h)
        require(c['protected']==prior['protected'],'protected original directory identity changed')
        require(set(cls['protected_new_source_chain'])=={b['path'] for b in c['source']['C10']['bundles']}
            and set(cls['protected_new_raw_chain'])=={str(ARCHIVE/b['file']) for b in c['raw']['C10']['archives']},
            'cleanup protected archive classification')
        removed=[]
        for row in dispositions:
            path=Path(row['path'])
            if row['action']=='removed':
                require(not path.exists() and not path.is_symlink(),'claimed removal still exists')
                removed.append(str(path))
            else:verify_restore(str(path),c['receipts'][str(path)],c['source'],c['manifests'],c['manifest_fn'],c['rows'])
        pins.recheck();pcheck.recheck()
        require(c['manifest_fn'](BASE_DIR,ROOT_NAMES)==c['manifests']['C10'],'RAW changed during final seal')
        output={'schema':'q04-final-administrative-closeout-v1','status':'Q04_COMPLETE_V2_RESTORED_AND_CLOSED',
            'created_utc':now(),'full_q04_completion':True,
            'scope':'Frozen v2 synthetic Q04; v1 remains negative; Q05/main/release excluded',
            'restore_verified_closeout':pcheck.add(PRELIM,args.prior_sha),
            'scientific_gate':pins.add(prior['bindings']['scientific_gate'],prior['bindings']['scientific_sha']),
            'plan':c['plan'],'publication':{'ledger':pins.add(RAW/'push_receipts.jsonl'),'stages':c['rows'],'final':c['live']},
            'external_input_closure':c['closure'],'protected':c['protected'],
            'duplicate_classification':pcheck.add(classification,actions['classification_sha256']),
            'cleanup_actions':pcheck.add(actions_path,args.actions_sha),'removed_verified_copies':removed,
            'verified_restore_directories':c['receipts'],'protected_files':pins.files,
            'required_prior_bundles_deleted':False,'automatic_deletion':False,
            'acyclicity':'final external receipt; no self hash; no write to certified source or RAW'}
        require(not active_owned_processes(),'owned process started before final seal commit')
        write_immutable(FINAL,output)
def main():
    parser=argparse.ArgumentParser(description=__doc__);subs=parser.add_subparsers(dest='mode',required=True)
    p=subs.add_parser('prepare')
    for name in ['scientific-gate','scientific-sha','scientific-validator','plan-validation',
                 'plan-validation-sha','plan-provenance','plan-provenance-sha']:
        p.add_argument('--'+name,required=True)
    p=subs.add_parser('finish')
    p.add_argument('--prior-sha',required=True);p.add_argument('--actions',required=True);p.add_argument('--actions-sha',required=True)
    args=parser.parse_args()
    if args.mode=='prepare':prepare(args)
    else:finish(args)
if __name__=='__main__':
    try:main()
    except Exception as exc:
        print('FINAL_SEAL_REJECTED: '+str(exc),file=sys.stderr)
        sys.exit(1)
