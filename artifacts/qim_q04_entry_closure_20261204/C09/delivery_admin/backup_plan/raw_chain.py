#!/usr/bin/env python3
"""PLAN SCRIPT: new C09/C10 incremental raw archive and actual restore verification.
No simulation. Raw absolute symlinks are preserved as opaque targets; verification
never follows them. Explicit external consumed input copies are a third root.
"""
import argparse, json, os, shutil, subprocess, sys
sys.dont_write_bytecode=True
from pathlib import Path
from manifest import require,sha,write_new,manifest
HOME=Path('/home/cosmosapjw')
NEW=HOME/'research_backups/metroflow_q04_entry_closure_20261204'
ROOTS=['metroflow_q04_entry_closure_raw_20261204','metroflow_q04_nodewait_raw_20261204','metroflow_q04_entry_closure_consumed_inputs_20261204']

def check_owned(live=False):
    require(NEW.is_dir() and not NEW.is_symlink(),'source backup must be prepared first')
    owner=json.loads((NEW/'OWNER.json').read_text())
    require(owner['schema']=='q04-entry-backup-owner-v1' and owner['repo']==str(HOME/'metroflow_q04_entry_closure_20261204'),'not the owned new archive')
    if live:
        for name in ROOTS:require((HOME/name).is_dir() and not (HOME/name).is_symlink(),'required raw root missing: '+name)

def pack(archive,snapshot,log):
    require(not archive.exists(),'archive output exists')
    with archive.open('xb') as out,log.open('x') as err:
        z=subprocess.Popen(['zstd','-q','-T1','-3','-c'],stdin=subprocess.PIPE,stdout=out,stderr=err)
        try:
            t=subprocess.Popen(['tar','--create','--format=gnu','--sparse','--listed-incremental='+str(snapshot),'--file=-','--directory='+str(HOME),'--',*ROOTS],stdout=z.stdin,stderr=err)
            z.stdin.close();tr=t.wait();zr=z.wait()
            require(tr==0 and zr==0,'tar/zstd capture failed; retain partial output and stop')
            out.flush();os.fsync(out.fileno())
        except BaseException:
            z.kill();z.wait();raise

def unpack(archive,dest,log):
    # The exact archive SHA is checked by restore() before extraction.
    with log.open('x') as err:
        z=subprocess.Popen(['zstd','-q','-d','-c',str(archive)],stdout=subprocess.PIPE,stderr=err)
        try:
            t=subprocess.Popen(['tar','--extract','--listed-incremental=/dev/null','--same-permissions','--no-same-owner','--delay-directory-restore','--file=-','--directory='+str(dest)],stdin=z.stdout,stderr=err)
            z.stdout.close();tr=t.wait();zr=z.wait()
            require(tr==0 and zr==0,'tar/zstd restore failed; retain incomplete fresh restore')
        except BaseException:
            z.kill();z.wait();raise

def restore(chain_file,dest,label=None):
    check_owned();chain=json.loads(chain_file.read_text())
    require(chain['schema']=='q04-raw-incremental-chain-v1' and chain['roots']==ROOTS,'raw chain roots/schema')
    require(dest.parent==HOME and dest.name.startswith('metroflow_q04_entry_closure_') and dest.name.endswith('_raw_restore_20261204'),'unexpected restore destination')
    require(not dest.exists() and not dest.is_symlink(),'restore destination already exists')
    for protected in [NEW,*[HOME/x for x in ROOTS],HOME/'metroflow_q04_entry_closure_20261204']:
        require(not dest.is_relative_to(protected) and not protected.is_relative_to(dest),'restore overlaps protected source/raw/archive')
    expected_path=NEW/chain['final_manifest'];require(expected_path.parent==NEW and sha(expected_path)==chain['final_manifest_sha256'],'raw final manifest identity')
    expected=json.loads(expected_path.read_text())
    for row in chain['archives']:
        p=NEW/row['file'];require(p.parent==NEW and p.is_file() and not p.is_symlink() and sha(p)==row['sha256'] and p.stat().st_size==row['bytes'],'raw archive payload mismatch')
    name=label or ('RAW_'+chain['phase']+'_RECOVERY_'+dest.name)
    receipt_path=NEW/(name+'_RESTORE.json');require(not receipt_path.exists(),'restore receipt already exists')
    dest.mkdir()
    for i,row in enumerate(chain['archives']):unpack(NEW/row['file'],dest,NEW/(name+f'_part{i}.log'))
    actual=manifest(dest,ROOTS);require(actual==expected,'restored raw path/type/hash/size/mode/link target mismatch')
    sourcechain=NEW/chain['source_chain_file'];require(sha(sourcechain)==chain['source_chain_sha256'],'source linkage changed')
    receipt={'schema':'q04-raw-restore-v1','status':'RAW_BASE_DELTA_ACTUALLY_RESTORED','phase':chain['phase'],
      'raw_chain_sha256':sha(chain_file),'final_manifest_sha256':sha(expected_path),'source_chain_sha256':sha(sourcechain),
      'destination':str(dest),'original_raw_read_during_restore':False,'symlinks_followed_during_verification':False,
      'identity':actual['identity'],'excluded_identity':actual['excluded_identity'],'files':actual['files'],'logical_bytes':actual['logical_bytes']}
    write_new(receipt_path,receipt);return receipt

def capture(phase):
    check_owned(True);source=NEW/f'SOURCE_CHAIN.{phase}.json';source_receipt=NEW/f'SOURCE_{phase}_RESTORE.json'
    require(source.is_file() and source_receipt.is_file(),'actual source-chain restore required before raw capture')
    sr=json.loads(source_receipt.read_text());require(sr['source_chain_sha256']==sha(source) and sr['status']=='SOURCE_CHAIN_ACTUALLY_RESTORED','source restoration proof is stale')
    require((HOME/ROOTS[2]/f'INPUTS.{phase}.json').is_file(),'refresh/capture consumed inputs for this phase first')
    final=NEW/f'RAW_{phase}_MANIFEST.json';snapshot=NEW/f'raw.{phase}.snar';archive=NEW/f'raw.{phase}.tar.zst'
    for p in [final,snapshot,archive,NEW/f'RAW_CHAIN.{phase}.json']:require(not p.exists() and not p.is_symlink(),'raw phase output already exists')
    before=manifest(HOME,ROOTS);write_new(final,before)
    previous=[]
    if phase=='C10':
        old=json.loads((NEW/'RAW_CHAIN.C09.json').read_text());proof=json.loads((NEW/'RAW_C09_RESTORE.json').read_text())
        require(proof['raw_chain_sha256']==sha(NEW/'RAW_CHAIN.C09.json') and proof['status']=='RAW_BASE_DELTA_ACTUALLY_RESTORED','C09 raw restore prerequisite')
        require(sha(NEW/old['snapshot_file'])==old['snapshot_sha256'],'C09 GNU incremental snapshot changed')
        shutil.copyfile(NEW/old['snapshot_file'],snapshot);previous=old['archives']
    pack(archive,snapshot,NEW/f'RAW_{phase}_create.log')
    require(manifest(HOME,ROOTS)==before,'live raw changed during capture; no cleanup eligibility')
    chain={'schema':'q04-raw-incremental-chain-v1','phase':phase,'roots':ROOTS,
      'archives':previous+[{'file':archive.name,'sha256':sha(archive),'bytes':archive.stat().st_size}],
      'snapshot_file':snapshot.name,'snapshot_sha256':sha(snapshot),'final_manifest':final.name,'final_manifest_sha256':sha(final),
      'source_chain_file':source.name,'source_chain_sha256':sha(source),'source_restore_sha256':sha(source_receipt),
      'symlink_policy':'exact original target strings; never dereference during restore identity verification; explicit external payload copies are in the third root'}
    chainfile=NEW/f'RAW_CHAIN.{phase}.json';write_new(chainfile,chain)
    dest=HOME/f'metroflow_q04_entry_closure_{phase.lower()}_raw_restore_20261204'
    receipt=restore(chainfile,dest,'RAW_'+phase)
    require(manifest(HOME,ROOTS)==before,'live raw changed before final independent verification completed')
    print(json.dumps(receipt,indent=2))

def main():
    p=argparse.ArgumentParser(description=__doc__);s=p.add_subparsers(dest='op',required=True)
    a=s.add_parser('capture');a.add_argument('phase',choices=['C09','C10'])
    a=s.add_parser('restore');a.add_argument('chain',type=Path);a.add_argument('new_destination',type=Path)
    a=p.parse_args()
    if a.op=='capture':capture(a.phase)
    else:print(json.dumps(restore(a.chain,a.new_destination),indent=2))
if __name__=='__main__':main()
