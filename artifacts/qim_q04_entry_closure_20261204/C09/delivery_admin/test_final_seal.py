#!/usr/bin/env python3
"""Memory controls with a SHA-pinned, read-only historical inventory fixture.
No mutation, Git, archive, restore, preparation or finalization call.
"""
import importlib.util
import copy
import hashlib
from types import SimpleNamespace
from unittest import mock
import json
from pathlib import Path
import sys
import unittest
sys.dont_write_bytecode=True
spec=importlib.util.spec_from_file_location('q04_final_seal_draft',Path(__file__).with_name('final_seal.py'))
seal=importlib.util.module_from_spec(spec);spec.loader.exec_module(seal)

def ledger():
    return [{'stage':s,'commit':f'{i+1:040x}','remote':f'{i+1:040x}',
        'paths':['docs/qim/q04_entry_closure/'+s+'.md'],'verified_utc':'2026-12-04T00:00:00+00:00'}
        for i,s in enumerate(seal.STAGES)]
def encode(rows):
    return ''.join(json.dumps(r)+'\n' for r in rows).encode()
def actions():
    hashes={p:format(i+1,'064x') for i,p in enumerate(seal.RESTORES)}
    value={'schema':'q04-cleanup-actions-v1','prior_seal_sha256':'a'*64,
        'started_utc':'2026-12-04T00:00:00+00:00','finished_utc':'2026-12-04T00:01:00+00:00',
        'actions':[{'path':p,'action':'retained','verification_receipt_sha256':h} for p,h in hashes.items()]}
    return value,hashes
class Controls(unittest.TestCase):
    def test_unique_and_finite_json(self):
        for data in ['{"x":1,"x":2}','{"a":{"x":1,"x":2}}','{"x":NaN}','{"x":Infinity}']:
            with self.subTest(data=data),self.assertRaises(Exception):seal.decode(data)
        self.assertEqual(seal.decode('{"a":[1,true,null]}'),{'a':[1,True,None]})
    def test_exact_stage_domain_positive(self):
        rows=seal.ordered_stages(encode(ledger()))
        self.assertEqual(len(rows),20);self.assertEqual(rows[-1]['stage'],'C10')
    def test_stage_missing_duplicate_order_remote_and_path(self):
        variants=[]
        x=ledger();variants.append(encode(x[:-1]))
        x=ledger();x[10]['stage']='R10';variants.append(encode(x))
        x=ledger();x[0],x[1]=x[1],x[0];variants.append(encode(x))
        x=ledger();x[19]['remote']='0'*40;variants.append(encode(x))
        x=ledger();x[19]['paths']=['../outside'];variants.append(encode(x))
        variants.append(encode(ledger()).rstrip(b'\n'))
        for raw in variants:
            with self.subTest(raw=raw[:60]),self.assertRaises(Exception):seal.ordered_stages(raw)
    def test_exact_retained_and_removed_action_shapes(self):
        value,hashes=actions();self.assertEqual(len(seal.action_rows(value,'a'*64,hashes)),4)
        row=value['actions'][0];row.update(action='removed',command=['rm','-rf','--',row['path']],exit_code=0)
        self.assertEqual(len(seal.action_rows(value,'a'*64,hashes)),4)
    def test_cleanup_outside_duplicate_stale_and_multi_target(self):
        for mutation in range(6):
            value,hashes=actions();row=value['actions'][0]
            if mutation==0:row['path']='/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204'
            if mutation==1:value['actions'][1]=dict(row)
            if mutation==2:row['verification_receipt_sha256']='0'*64
            if mutation==3:row.update(action='removed',command=['rm','-rf','--',row['path'],'/some/original'],exit_code=0)
            if mutation==4:row.update(action='removed',command=['rm','-rf','--',row['path']],exit_code=False)
            if mutation==5:value['prior_seal_sha256']='b'*64
            with self.subTest(mutation=mutation),self.assertRaises(Exception):seal.action_rows(value,'a'*64,hashes)
    def test_relative_and_hash_domains(self):
        for path in ['../escape','/absolute','a/../escape','a//b','./a']:
            with self.subTest(path=path),self.assertRaises(Exception):seal.relative(seal.ARCHIVE,path)
        self.assertFalse(seal.valid_hash('0'*63));self.assertFalse(seal.valid_hash('G'*64))
        self.assertTrue(seal.valid_hash('a'*64))

# Exercise the actual chains() consumer, not a second implementation of its
# historical-coverage predicate. Transport hashing/stat calls are in-memory
# doubles; the semantic inventory is the real, immutable historical fixture.
class MemoryPins:
    def __init__(self, payloads): self.payloads=payloads;self.files={}
    @staticmethod
    def digest(path):
        if path==seal.OLD_ARCHIVE/'SOURCE_BUNDLE_CHAIN.json':return seal.BASE_CHAIN_SHA
        if path==seal.OLD_ARCHIVE/'source_bundle_candidates.json':return seal.HISTORICAL_INVENTORY_SHA
        return hashlib.sha256(str(path).encode()).hexdigest()
    def add(self,path,expected=None):
        path=Path(path);actual=self.digest(path)
        if expected is not None and str(path) in self.payloads:
            seal.require(expected==actual,'memory fixture binding mismatch')
        self.files[str(path)]=actual
        return {'path':str(path),'sha256':actual}
    def read(self,path,expected=None):
        self.add(path,expected);return copy.deepcopy(self.payloads[str(path)])

def chain_fixture(inventory, old_chain, coverage_rows):
    archive=seal.ARCHIVE;digest=MemoryPins.digest
    payloads={str(archive/'OWNER.json'):{'schema':'q04-entry-backup-owner-v1',
        'repo':str(seal.REPO),'base':str(seal.OLD_ARCHIVE),'branch':seal.BRANCH},
        str(seal.OLD_ARCHIVE/'source_bundle_candidates.json'):inventory}
    bundles=[{'path':str(seal.OLD_ARCHIVE/b['file']),'sha256':b['sha256']} for b in old_chain['bundles']]
    raw_archives=[];fake_sizes={}
    for i,phase in enumerate(('C09','C10')):
        bundle=archive/f'source.entry_{phase}.increment.bundle'
        bundles=bundles+[{'path':str(bundle),'sha256':digest(bundle)}]
        current={'ref':seal.BRANCH,'commit':format(i+1,'040x'),'tree':format(i+3,'040x')}
        sc={'schema':'q04-source-chain-v1','phase':phase,'historical_inventory_sha256':seal.HISTORICAL_INVENTORY_SHA,
            'base_chain_path':str(seal.OLD_ARCHIVE/'SOURCE_BUNDLE_CHAIN.json'),'base_chain_sha256':seal.BASE_CHAIN_SHA,
            'bootstrap_manifest_sha256':'a'*64,'bundles':copy.deepcopy(bundles),'current':current,'current_refs':[]}
        source_dest=seal.BASE_DIR/f'metroflow_q04_entry_closure_{phase.lower()}_source_restore_20261204'
        sr={'schema':'q04-source-restore-v1','status':'SOURCE_CHAIN_ACTUALLY_RESTORED',
            'source_chain_sha256':digest(archive/f'SOURCE_CHAIN.{phase}.json'),'current':current,
            'original_source_read_during_restore':False,'destination':str(source_dest),'fsck_full_strict_exit':0,
            'alternates':False,'current_ref_count':0,'historical_objects':92,
            'historical_coverage_sha256':digest(archive/f'SOURCE_{phase}_HISTORICAL_COVERAGE.json'),
            'required_chain_payload_bytes_verified':True}
        cv={'schema':1,'status':'OLD_ADVERTISED_SOURCE_COVERAGE_VERIFIED','restored_repository':str(source_dest),
            'inventory_sha256':seal.HISTORICAL_INVENTORY_SHA,'git_fsck_full_strict_exit':0,'alternates':False,
            'unique_historical_objects':92,'object_tree_coverage':copy.deepcopy(coverage_rows),
            'restored_head':current['commit'],'bundle_entries':len(inventory['entries']),
            'advertised_ref_occurrences':sum(len(e['heads']) for e in inventory['entries'])}
        raw_file=archive/f'raw.{phase}.tar.zst';fake_sizes[str(raw_file)]=0
        raw_archives=raw_archives+[{'file':raw_file.name,'sha256':digest(raw_file),'bytes':0}]
        rc={'schema':'q04-raw-incremental-chain-v1','phase':phase,'roots':seal.ROOT_NAMES,
            'archives':copy.deepcopy(raw_archives),'snapshot_file':f'raw.{phase}.snar',
            'snapshot_sha256':digest(archive/f'raw.{phase}.snar'),'final_manifest':f'RAW_{phase}_MANIFEST.json',
            'final_manifest_sha256':digest(archive/f'RAW_{phase}_MANIFEST.json'),
            'source_chain_file':f'SOURCE_CHAIN.{phase}.json','source_chain_sha256':digest(archive/f'SOURCE_CHAIN.{phase}.json'),
            'source_restore_sha256':digest(archive/f'SOURCE_{phase}_RESTORE.json')}
        mf={'identity':'memory fixture only','excluded_identity':[],'files':0,'logical_bytes':0,'entries':[]}
        rr={'schema':'q04-raw-restore-v1','status':'RAW_BASE_DELTA_ACTUALLY_RESTORED','phase':phase,
            'raw_chain_sha256':digest(archive/f'RAW_CHAIN.{phase}.json'),'final_manifest_sha256':rc['final_manifest_sha256'],
            'source_chain_sha256':rc['source_chain_sha256'],
            'destination':str(seal.BASE_DIR/f'metroflow_q04_entry_closure_{phase.lower()}_raw_restore_20261204'),
            'original_raw_read_during_restore':False,'symlinks_followed_during_verification':False,
            **{k:mf[k] for k in ('identity','excluded_identity','files','logical_bytes')}}
        for name,value in [(f'SOURCE_CHAIN.{phase}.json',sc),(f'SOURCE_{phase}_RESTORE.json',sr),
            (f'SOURCE_{phase}_HISTORICAL_COVERAGE.json',cv),(f'RAW_CHAIN.{phase}.json',rc),
            (f'RAW_{phase}_RESTORE.json',rr),(f'RAW_{phase}_MANIFEST.json',mf)]:payloads[str(archive/name)]=value
    return MemoryPins(payloads),fake_sizes

class HistoricalCoverageControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        ib=(seal.OLD_ARCHIVE/'source_bundle_candidates.json').read_bytes()
        bb=(seal.OLD_ARCHIVE/'SOURCE_BUNDLE_CHAIN.json').read_bytes()
        if hashlib.sha256(ib).hexdigest()!=seal.HISTORICAL_INVENTORY_SHA:raise RuntimeError('historical fixture SHA changed')
        if hashlib.sha256(bb).hexdigest()!=seal.BASE_CHAIN_SHA:raise RuntimeError('historical base fixture SHA changed')
        cls.inventory=seal.decode(ib);cls.old_chain=seal.decode(bb)
        expected={}
        for entry in cls.inventory['entries']:
            for row in entry['heads']:
                if row['object'] in expected and expected[row['object']]!=row['tree']:raise RuntimeError('fixture conflict')
                expected[row['object']]=row['tree']
        cls.coverage=[{'object':obj,'tree':tree} for obj,tree in sorted(expected.items())]
        if len(cls.coverage)!=92:raise RuntimeError('historical fixture domain changed')
    def consume(self,rows,inventory=None):
        pins,sizes=chain_fixture(self.inventory if inventory is None else inventory,self.old_chain,rows)
        original_stat=Path.stat
        def memory_stat(path,*args,**kwargs):
            if str(path) in sizes:return SimpleNamespace(st_size=sizes[str(path)])
            return original_stat(path,*args,**kwargs)
        with mock.patch.object(Path,'stat',memory_stat):return seal.chains(pins)
    def test_actual_inventory_exact_coverage_positive(self):
        source,raw,receipts,_=self.consume(self.coverage)
        self.assertEqual(set(source),{'C09','C10'});self.assertEqual(len(receipts),4)
    def test_same_tuple_repeated_92_times_rejected(self):
        with self.assertRaises(RuntimeError):self.consume([dict(self.coverage[0]) for _ in range(92)])
    def test_one_historical_object_omitted_and_replaced_rejected(self):
        rows=copy.deepcopy(self.coverage)
        self.assertNotIn('0'*40,{r['object'] for r in rows})
        rows[-1]={'object':'0'*40,'tree':rows[-1]['tree']}
        with self.assertRaises(RuntimeError):self.consume(rows)
    def test_one_historical_object_missing_rejected(self):
        with self.assertRaises(RuntimeError):self.consume(self.coverage[:-1])
    def test_conflicting_inventory_tree_rejected(self):
        bad=copy.deepcopy(self.inventory);row=copy.deepcopy(bad['entries'][0]['heads'][0])
        row['tree']='0'*40 if row['tree']!='0'*40 else '1'*40
        bad['entries'][0]['heads'].append(row)
        with self.assertRaises(RuntimeError):self.consume(self.coverage,bad)

if __name__=='__main__':unittest.main()
