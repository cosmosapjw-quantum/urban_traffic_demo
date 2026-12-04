#!/usr/bin/env python3
"""Explicit independent CPython 3.12 oracle; never imported by production frontend."""
from pathlib import Path
import hashlib, json, platform, struct, subprocess, sys
root=Path(__file__).resolve().parent
binary=Path(sys.argv[1]).resolve()
repo=Path(sys.argv[2]).resolve()
original=repo/'tools/research/oracles/qim_v4_invariants_python312.py'
out=root/'observer_parity_final'
out.mkdir(exist_ok=False)
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def equal(a,b,path=''):
    if type(a) is not type(b): raise AssertionError((path,type(a).__name__,type(b).__name__))
    if isinstance(a,float):
        if struct.pack('>d',a)!=struct.pack('>d',b):raise AssertionError((path,a.hex(),b.hex()))
    elif isinstance(a,dict):
        if a.keys()!=b.keys():raise AssertionError((path,'keys',list(a),list(b)))
        for k in a:equal(a[k],b[k],path+'/'+k)
    elif isinstance(a,list):
        if len(a)!=len(b):raise AssertionError((path,'length'))
        for i,(x,y) in enumerate(zip(a,b)):equal(x,y,path+'/'+str(i))
    elif a!=b:raise AssertionError((path,a,b))
def child(label,args,expected):
    p=subprocess.run(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=120)
    (out/(label+'.stdout')).write_bytes(p.stdout)
    (out/(label+'.stderr')).write_bytes(p.stderr)
    (out/(label+'.exit')).write_text(str(p.returncode)+'\n')
    assert p.returncode==expected,(label,p.returncode,p.stderr.decode()[:500])
    return p
rows=[]
for name,source in [
 ('sq',Path('/home/cosmosapjw/metroflow_qim_routing_raw_20261202/ref_v4b/cases_v4_whole_sq.json')),
 ('kw',Path('/home/cosmosapjw/metroflow_qim_routing_raw_20261202/ref_v4b/cases_v4_whole_kw.json')),
 ('pq',Path('/home/cosmosapjw/metroflow_qim_routing_raw_20261202/ref_v4b/cases_v4_whole_pq.json')),
 ('adversarial',root/'observer_cases_extra.json')]:
    expected=1 if name=='adversarial' else 0
    py=child(name+'_python',[sys.executable,str(original),str(source)],expected)
    baseline=json.loads(py.stdout)
    variants=[]
    for mode,extra in [('serial',['--threads','1']),('parallel',['--threads','4']),('reference',['--threads','1','--reference'])]:
        p=child(name+'_'+mode,[str(binary),'invariants',str(source),*extra],expected)
        value=json.loads(p.stdout);work=value.pop('native_work')
        equal(baseline,value,name+'/'+mode)
        variants.append({'mode':mode,'native_work':work,'exit':p.returncode,'exact_fields_match':True})
    rows.append({'name':name,'input_path':str(source),'input_sha256':sha(source),'oracle':baseline,'variants':variants})
bad=[]
for item in json.loads((root/'observer_malformed_expected.json').read_text()):
    label='malformed_'+Path(item['file']).stem
    p=child(label,[str(binary),'invariants',item['file']],item['expected_exit'])
    assert p.stderr.strip(),(label,'missing error diagnostic')
    bad.append({**item,'actual_exit':p.returncode,'diagnostic':p.stderr.decode().strip()})
# Empty top-level case list is a historical edge, distinct from a case with zero events.
empty=out/'empty_cases.json';empty.write_text('[]\n')
py=child('empty_python',[sys.executable,str(original),str(empty)],0)
p=child('empty_native',[str(binary),'invariants',str(empty)],0)
v=json.loads(p.stdout);v.pop('native_work');equal(json.loads(py.stdout),v,'empty')
result={'schema':'metroflow_explicit_python_oracle_v1','python':platform.python_version(),
 'oracle_path':str(original),'oracle_sha256':sha(original),'binary':str(binary),'binary_sha256':sha(binary),
 'datasets':rows,'malformed':bad,'empty_top_level_exact':True,'pass':True,
 'scope':'Independent finite Python oracle, not production orchestration; native ordinary/reference/4-thread results use exact integer/type/float-bit equality.'}
(root/'C07_observer_parity.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({'pass':True,'datasets':len(rows),'cases':sum(x['oracle']['cases'] for x in rows),
 'events':sum(x['oracle']['events'] for x in rows),'native_variants_per_dataset':3,'explicit_errors':len(bad),
 'binary_sha256':sha(binary)}))
