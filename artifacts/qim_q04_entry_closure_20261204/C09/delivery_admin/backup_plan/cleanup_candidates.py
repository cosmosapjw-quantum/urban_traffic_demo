#!/usr/bin/env python3
"""PLAN SCRIPT: report conditional cleanup candidates; never deletes anything."""
import json,sys
sys.dont_write_bytecode=True
from pathlib import Path
from manifest import require,sha,write_new
HOME=Path('/home/cosmosapjw');NEW=HOME/'research_backups/metroflow_q04_entry_closure_20261204'
def main():
    require(NEW.is_dir() and not NEW.is_symlink() and json.loads((NEW/'OWNER.json').read_text())['schema']=='q04-entry-backup-owner-v1','not the owned new archive')
    source=NEW/'SOURCE_C10_RESTORE.json';raw=NEW/'RAW_C10_RESTORE.json'
    s=json.loads(source.read_text());r=json.loads(raw.read_text())
    require(s['status']=='SOURCE_CHAIN_ACTUALLY_RESTORED' and r['status']=='RAW_BASE_DELTA_ACTUALLY_RESTORED','final source/raw actual restores are required')
    require(s['source_chain_sha256']==sha(NEW/'SOURCE_CHAIN.C10.json') and r['raw_chain_sha256']==sha(NEW/'RAW_CHAIN.C10.json'),'final restore receipts are stale')
    require(s['original_source_read_during_restore'] is False and s['alternates'] is False,'source restore must be independent')
    require(r['original_raw_read_during_restore'] is False and r['symlinks_followed_during_verification'] is False,'restore must be independent of originals')
    chain=json.loads((NEW/'SOURCE_CHAIN.C10.json').read_text())
    for b in chain['bundles']:require(sha(Path(b['path']))==b['sha256'],'required source chain payload changed')
    rc=json.loads((NEW/'RAW_CHAIN.C10.json').read_text())
    for b in rc['archives']:require(sha(NEW/b['file'])==b['sha256'],'required raw chain payload changed')
    candidates=[]
    for kind in ['source','raw']:
      for phase in ['C09','C10']:
        receipt=NEW/f'{kind.upper()}_{phase}_RESTORE.json';v=json.loads(receipt.read_text());p=Path(v['destination'])
        require(p==HOME/f'metroflow_q04_entry_closure_{phase.lower()}_{kind}_restore_20261204','unexpected temporary restore path')
        require(not p.is_symlink(),'temporary restore became a symlink')
        expected_status='SOURCE_CHAIN_ACTUALLY_RESTORED' if kind=='source' else 'RAW_BASE_DELTA_ACTUALLY_RESTORED'
        key='source_chain_sha256' if kind=='source' else 'raw_chain_sha256'
        require(v['status']==expected_status and v[key]==sha(NEW/f'{kind.upper()}_CHAIN.{phase}.json'),'temporary restore receipt is stale')
        candidates.append({'path':str(p),'class':'OWNED_TEMPORARY_INDEPENDENT_RESTORE','receipt':str(receipt),'receipt_sha256':sha(receipt),'exists':p.is_dir(),'condition':'root may remove only this exact owned restore after preserving final closeout; no originals or archives are candidates'})
    result={'schema':'q04-conditional-cleanup-plan-v1','status':'REPORT_ONLY_NO_DELETION','existing_source_bundle_deletions':[],
      'reason':'all13 existing source payloads are required chains/dictionary dependencies; prior47payload+6alias cleanup already executed',
      'owned_temporary_restore_candidates':candidates,'protected_new_source_chain':[x['path'] for x in chain['bundles']],
      'protected_new_raw_chain':[str(NEW/x['file']) for x in rc['archives']],'deletions_performed':[]}
    write_new(NEW/'CLEANUP_CANDIDATES.C10.json',result);print(json.dumps(result,indent=2))
if __name__=='__main__':main()
