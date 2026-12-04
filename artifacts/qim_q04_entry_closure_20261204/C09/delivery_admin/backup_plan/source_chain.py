#!/usr/bin/env python3
"""PLAN SCRIPT: Git increments over the immutable verified native-economy chain.
Administrative file/Git operations only. Execute later, after root's C09/C10 gate.
"""
import argparse, json, os, shutil, subprocess, sys
sys.dont_write_bytecode=True
from pathlib import Path
from manifest import require, sha, write_new
HOME=Path('/home/cosmosapjw')
REPO=HOME/'metroflow_q04_entry_closure_20261204'
BASE=HOME/'research_backups/metroflow_q04_native_economy_20261204'
NEW=HOME/'research_backups/metroflow_q04_entry_closure_20261204'
BRANCH='refs/heads/research/q04-entry-closure-20261204'
BASE_CHAIN_SHA='8824e718a182638661cea0361bcf75333dd3ed1caa4c00701e85a4e9ad74b760'
OLD_INVENTORY_SHA='8e3bf4a247b3872a0736804fe0dd569441bd4a1bf016ad0409d16a593bf9f1d8'
COVERAGE_HELPER_SHA='5a76ca2073fe23c34a3082dcbdf63ac54c64dc008489424dd0da97e39771e53d'

def cmd(argv,cwd=None):
    return subprocess.check_output([str(x) for x in argv],cwd=cwd,text=True,env={**os.environ,'GIT_OPTIONAL_LOCKS':'0'}).strip()
def git(repo,*args):return cmd(['git','-C',repo,*args])
def run(argv,log):
    with log.open('x') as f:subprocess.run([str(x) for x in argv],check=True,stdout=f,stderr=subprocess.STDOUT,env={**os.environ,'GIT_OPTIONAL_LOCKS':'0'})
def valid_sha(x,n=40):return len(x)==n and all(c in '0123456789abcdef' for c in x)
def identity(expected):
    require(valid_sha(expected),'explicit expected commit SHA required')
    require(git(REPO,'status','--porcelain=v1','--untracked-files=all')=='','isolated source is not clean')
    require(git(REPO,'symbolic-ref','--quiet','HEAD')==BRANCH,'wrong source branch')
    actual={'ref':BRANCH,'commit':git(REPO,'rev-parse','HEAD'),'tree':git(REPO,'rev-parse','HEAD^{tree}')}
    require(actual['commit']==expected,'C09/C10 HEAD is not the supplied sealed commit')
    remote=git(REPO,'ls-remote','--exit-code','origin',BRANCH).split()
    require(remote==[expected,BRANCH],'remote source ref differs from sealed local HEAD')
    return actual

def refs(repo):
    rows=[]
    for line in git(repo,'for-each-ref','--format=%(refname) %(objectname)').splitlines():
        ref,obj=line.split();tree=None
        result=subprocess.run(['git','-C',str(repo),'rev-parse','--verify',obj+'^{tree}'],capture_output=True,text=True)
        if result.returncode==0:tree=result.stdout.strip()
        rows.append({'ref':ref,'object':obj,'tree':tree})
    return rows

def safe_bundle(p):
    p=Path(p);require(p.is_file() and not p.is_symlink(),'regular bundle required')
    require(p.parent.resolve() in [BASE,NEW],'unexpected source bundle parent')
    return p

def restore(chain_file,dest,label=None):
    require(not dest.exists() and not dest.is_symlink(),'source restore destination exists')
    require(dest.parent==HOME and dest.name.startswith('metroflow_q04_entry_closure_') and dest.name.endswith('_source_restore_20261204'),'unexpected source restore destination')
    chain=json.loads(chain_file.read_text())
    require(chain['schema']=='q04-source-chain-v1' and chain['historical_inventory_sha256']==OLD_INVENTORY_SHA,'source chain schema/history')
    require(sha(BASE/'source_bundle_candidates.json')==OLD_INVENTORY_SHA,'historical inventory changed')
    require(sha(NEW/'BOOTSTRAP.json')==chain['bootstrap_manifest_sha256'],'backup bootstrap manifest changed')
    for b in chain['bundles']:require(sha(safe_bundle(b['path']))==b['sha256'],'source bundle byte mismatch')
    subprocess.run(['git','init','--bare',str(dest)],check=True,stdout=subprocess.DEVNULL)
    for i,b in enumerate(chain['bundles']):
        git(dest,'bundle','verify',b['path'])
        git(dest,'fetch','--no-tags',b['path'],f'+refs/*:refs/verified-chain-{i}/*')
    require(not (dest/'objects/info/alternates').exists(),'restore must not use alternates')
    for row in chain['current_refs']:
        git(dest,'cat-file','-e',row['object']+'^{object}')
        if row['tree'] is not None:require(git(dest,'rev-parse',row['object']+'^{tree}')==row['tree'],'restored ref tree mismatch')
        git(dest,'check-ref-format',row['ref']);git(dest,'update-ref',row['ref'],row['object'])
    current=chain['current'];git(dest,'symbolic-ref','HEAD',current['ref'])
    require(git(dest,'rev-parse','HEAD')==current['commit'] and git(dest,'rev-parse','HEAD^{tree}')==current['tree'],'restored current source identity')
    git(dest,'fsck','--full','--strict')
    name=label or ('SOURCE_'+chain['phase']+'_RECOVERY_'+dest.name)
    coverage=NEW/(name+'_HISTORICAL_COVERAGE.json')
    require(not coverage.exists(),'coverage receipt already exists')
    require(sha(BASE/'verify_source_coverage.py')==COVERAGE_HELPER_SHA,'coverage helper identity')
    run(['python3','-B',BASE/'verify_source_coverage.py',BASE/'source_bundle_candidates.json',dest,coverage],NEW/(name+'_coverage.log'))
    c=json.loads(coverage.read_text())
    require(c['git_fsck_full_strict_exit']==0 and c['alternates'] is False and c['unique_historical_objects']==92,'historical source coverage failed')
    receipt={'schema':'q04-source-restore-v1','status':'SOURCE_CHAIN_ACTUALLY_RESTORED','source_chain_sha256':sha(chain_file),'current':current,
      'original_source_read_during_restore':False,'destination':str(dest),'fsck_full_strict_exit':0,'alternates':False,'current_ref_count':len(chain['current_refs']),
      'historical_objects':92,'historical_coverage_sha256':sha(coverage),'required_chain_payload_bytes_verified':True}
    write_new(NEW/(name+'_RESTORE.json'),receipt)
    return receipt

def bootstrap(phase):
    plan=Path(__file__).resolve().parent
    names=['PLAN.md','classification.json','closure_inputs.json','manifest.py','copy_consumed_inputs.py','source_chain.py','raw_chain.py','cleanup_candidates.py','run_phase.sh','restore_prior_chain.sh','checks.json','provenance.json']
    dest=NEW/'bootstrap'
    if phase=='C09':
        require(not dest.exists(),'bootstrap already exists');dest.mkdir()
        rows=[]
        for name in names:
            source=plan/name;digest=sha(source);target=dest/name
            with source.open('rb') as src,target.open('xb') as out:shutil.copyfileobj(src,out)
            require(sha(source)==digest and sha(target)==digest,'bootstrap copy changed')
            rows.append({'file':name,'sha256':digest})
        write_new(NEW/'BOOTSTRAP.json',{'schema':'q04-backup-bootstrap-v1','files':rows})
    else:
        v=json.loads((NEW/'BOOTSTRAP.json').read_text())
        require([x['file'] for x in v['files']]==names,'bootstrap inventory changed')
        for row in v['files']:require(sha(dest/row['file'])==row['sha256'] and sha(plan/row['file'])==row['sha256'],'plan/bootstrap changed between phases')
    return sha(NEW/'BOOTSTRAP.json')

def capture(phase,expected):
    current=identity(expected)
    require(sha(BASE/'SOURCE_BUNDLE_CHAIN.json')==BASE_CHAIN_SHA,'canonical old chain metadata changed')
    if phase=='C09':
        require(not NEW.exists() and not NEW.is_symlink(),'new backup path already exists; inspect prior attempt')
        old=json.loads((BASE/'SOURCE_BUNDLE_CHAIN.json').read_text())
        chain={'schema':'q04-source-chain-v1','historical_inventory_sha256':OLD_INVENTORY_SHA,
          'base_chain_path':str(BASE/'SOURCE_BUNDLE_CHAIN.json'),'base_chain_sha256':BASE_CHAIN_SHA,
          'bundles':[{'path':str(BASE/b['file']),'sha256':b['sha256']} for b in old['bundles']]}
        NEW.mkdir();write_new(NEW/'OWNER.json',{'schema':'q04-entry-backup-owner-v1','repo':str(REPO),'base':str(BASE),'branch':BRANCH})
    else:
        require(NEW.is_dir() and not NEW.is_symlink() and json.loads((NEW/'OWNER.json').read_text())['repo']==str(REPO),'not the owned new backup')
        chain=json.loads((NEW/'SOURCE_CHAIN.C09.json').read_text())
        prior=json.loads((NEW/'SOURCE_C09_RESTORE.json').read_text())
        require(prior['source_chain_sha256']==sha(NEW/'SOURCE_CHAIN.C09.json') and prior['status']=='SOURCE_CHAIN_ACTUALLY_RESTORED' and prior['original_source_read_during_restore'] is False,'C09 source restore is not bound')
        git(REPO,'merge-base','--is-ancestor',chain['current']['commit'],current['commit'])
    bootstrap_sha=bootstrap(phase)
    if phase=='C10':require(chain['bootstrap_manifest_sha256']==bootstrap_sha,'C09 bootstrap manifest changed')
    chain['bootstrap_manifest_sha256']=bootstrap_sha
    oldtips=set()
    for b in chain['bundles']:
        require(sha(safe_bundle(b['path']))==b['sha256'],'base source bundle changed')
        for line in cmd(['git','bundle','list-heads',b['path']]).splitlines():oldtips.add(line.split()[0])
    before=refs(REPO);bundle=NEW/f'source.entry_{phase}.increment.bundle'
    require(not bundle.exists(),'source increment already exists')
    run(['git','-C',REPO,'bundle','create',bundle,'--all',*['^'+x for x in sorted(oldtips)]],NEW/f'SOURCE_{phase}_bundle.log')
    require(identity(expected)==current and refs(REPO)==before,'source/refs changed while capturing increment')
    chain['phase']=phase;chain['current']=current;chain['current_refs']=before
    chain['bundles'].append({'path':str(bundle),'sha256':sha(bundle)})
    chainfile=NEW/f'SOURCE_CHAIN.{phase}.json';write_new(chainfile,chain)
    dest=HOME/f'metroflow_q04_entry_closure_{phase.lower()}_source_restore_20261204'
    receipt=restore(chainfile,dest,'SOURCE_'+phase)
    print(json.dumps(receipt,indent=2))

def main():
    p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest='op',required=True)
    a=s.add_parser('capture');a.add_argument('phase',choices=['C09','C10']);a.add_argument('expected_pushed_head')
    a=s.add_parser('restore');a.add_argument('chain',type=Path);a.add_argument('new_destination',type=Path)
    a=p.parse_args()
    if a.op=='capture':capture(a.phase,a.expected_pushed_head)
    else:print(json.dumps(restore(a.chain,a.new_destination),indent=2))
if __name__=='__main__':main()
