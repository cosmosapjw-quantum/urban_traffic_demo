#!/usr/bin/env python3
"""PLAN SCRIPT: copy explicit consumed inputs; preserve source trees and raw symlinks."""
import argparse, hashlib, json, os, shutil, stat, sys
sys.dont_write_bytecode=True
from pathlib import Path
from manifest import require, sha, write_new
HOME=Path('/home/cosmosapjw')
DEST=HOME/'metroflow_q04_entry_closure_consumed_inputs_20261204'
SCHEMA='q04-consumed-input-copies-v1'

def collect(plan,extra):
    data=json.loads(plan.read_text());records={x['path']:x for x in data['inputs']}
    def add(path,digest,authority):
        p=Path(path)
        require(p.is_absolute() and str(p).startswith(str(HOME)+'/metroflow'),'unexpected external input path')
        require(p.is_file(),'missing consumed file: '+path)
        require(digest is None or (isinstance(digest,str) and len(digest)==64 and all(c in '0123456789abcdef' for c in digest)),'invalid expected SHA: '+path)
        if path in records:
            require(records[path].get('expected_sha256') in [None,digest],'conflicting expected input SHA: '+path)
            if digest:records[path]['expected_sha256']=digest
        else:records[path]={'path':path,'expected_sha256':digest,'authority':[authority]}
    def walk(x,authority):
        if isinstance(x,dict):
            if isinstance(x.get('path'),str) and Path(x['path']).is_absolute() and isinstance(x.get('sha256'),str) and len(x['sha256'])==64:add(x['path'],x['sha256'],authority)
            for key,value in x.items():
                if key in ('initial_files','consumed_files'):
                    require(isinstance(value,dict),'consumed path/SHA map must be an object: '+key)
                    for path,digest in value.items():
                        require(isinstance(digest,str),'consumed path/SHA map value must be a SHA string: '+key)
                        add(path,digest,authority)
                elif key=='physical_execution_files':
                    require(isinstance(value,dict),'physical execution file map must be an object')
                    for path,record in value.items():
                        require(isinstance(record,dict) and isinstance(record.get('sha256'),str),'physical execution file entry must have a SHA string')
                        add(path,record['sha256'],authority)
                        walk(record,authority)
                elif isinstance(value,(dict,list)):walk(value,authority)
        elif isinstance(x,list):
            for y in x:walk(y,authority)
    for p in extra:walk(json.loads(p.read_text()),str(p))
    return data,records

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['capture','refresh']);p.add_argument('plan',type=Path);p.add_argument('--extra-ledger',action='append',default=[],type=Path)
    a=p.parse_args()
    stamp=os.environ.get('Q04_BACKUP_PHASE','')
    require(stamp in ['C09','C10'],'Q04_BACKUP_PHASE must be C09 or C10')
    require((a.mode,stamp) in [('capture','C09'),('refresh','C10')],'copy mode does not match phase')
    data,records=collect(a.plan,a.extra_ledger)
    if a.mode=='capture':require(not DEST.exists() and not DEST.is_symlink(),'new consumed-input root already exists');DEST.mkdir()
    else:require(DEST.is_dir() and not DEST.is_symlink() and json.loads((DEST/'OWNER.json').read_text())['schema']==SCHEMA,'not the owned input-copy directory')
    roots=[Path(x).resolve() for x in data['roots']]
    rows=[]
    for path,row in sorted(records.items()):
        original=Path(path);resolved=original.resolve(strict=True)
        require(resolved.is_file() and not resolved.is_symlink(),'consumed regular referent required')
        actual=sha(resolved);expected=row.get('expected_sha256')
        require(expected is None or actual==expected,'consumed input SHA mismatch: '+path)
        covered=next((str(root) for root in roots if resolved.is_relative_to(root)),None)
        item={'original_path':path,'resolved_path':str(resolved),'sha256':actual,'mode':stat.S_IMODE(resolved.stat().st_mode),'size':resolved.stat().st_size,'expected_sha256':expected,'authority':row.get('authority',[])}
        if covered:item['covered_by_complete_raw_root']=covered
        else:
            key=hashlib.sha256(path.encode()).hexdigest();target=DEST/'payloads'/key
            target.parent.mkdir(exist_ok=True)
            if target.exists():
                # Existing copies are immutable. Changed source bytes retain their old copy.
                if sha(target)!=actual:target=DEST/'payloads'/(key+'.'+actual)
            if not target.exists():
                with os.fdopen(os.open(resolved,os.O_RDONLY|os.O_NOFOLLOW),'rb') as src,target.open('xb') as dst:
                    shutil.copyfileobj(src,dst,4*1024*1024);dst.flush();os.fsync(dst.fileno())
                os.chmod(target,item['mode'])
            require(sha(target)==actual,'consumed copy mismatch')
            item['copy_relative_path']=target.relative_to(DEST).as_posix()
        rows.append(item)
    write_new(DEST/f'INPUTS.{stamp}.json',{'schema':SCHEMA,'plan_sha256':sha(a.plan),'inputs':rows,'absolute_symlinks':'retained unchanged in original RAW; target payloads copied or covered by complete roots'})
    if a.mode=='capture':write_new(DEST/'OWNER.json',{'schema':SCHEMA,'destination':str(DEST),'source_roots':data['roots']})
    print(json.dumps({'status':'CONSUMED_INPUT_COPIES_CREATED','phase':stamp,'files':len(rows),'destination':str(DEST)}))
if __name__=='__main__':main()
