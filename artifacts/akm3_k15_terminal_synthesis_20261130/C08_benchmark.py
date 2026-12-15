"""Explicit independent measurement harness, native verification in both arms."""
from pathlib import Path
import json,subprocess,time,statistics,hashlib
D=Path('artifacts/akm3_k15_terminal_synthesis_20261130');out=D/'runs';ref=(D/'C06_verify.json').read_bytes();rows=[]
for rep in range(3):
 for mode in (('verify','verify-memory-reference') if rep%2==0 else ('verify-memory-reference','verify')):
  p=out/f'verify-{rep}-{mode}.json';t=p.with_suffix('.time')
  cmd=['/usr/bin/time','-f','%M','-o',str(t),'target/release/metroflow-akm3-k15',mode,'.']
  begin=time.perf_counter()
  with p.open('xb') as f:subprocess.run(cmd,check=True,stdout=f)
  elapsed=time.perf_counter()-begin
  assert p.read_bytes()==ref
  rows.append(dict(repeat=rep,mode=mode,elapsed_s=elapsed,peak_rss_kib=int(t.read_text()),result_sha256=hashlib.sha256(ref).hexdigest()))
  print(rows[-1],flush=True)
v={mode:dict(median_s=statistics.median(x['elapsed_s'] for x in rows if x['mode']==mode),median_rss_kib=statistics.median(x['peak_rss_kib'] for x in rows if x['mode']==mode)) for mode in ('verify','verify-memory-reference')}
a=json.loads((D/'C07_synthesis.json').read_text());p=a['pooled'];Q=p['quanta_per_person']
modes={k:{'source_person_legs':v0['source_q']/Q,'completed_person_legs':v0['completed_q']/Q,'unsupported_person_legs':v0['unsupported_q']/Q,'source_completion':v0['source_completion_fraction'],'conditional_completion':v0['conditional_completion_fraction']} for k,v0 in p['mode_totals'].items()}
s=dict(status='MEASURED_MATCHED_EVIDENCE_ONLY',input_files=a['verified_evidence_files'],input_bytes=a['verified_evidence_bytes'],all_result_bytes_equal=True,rows=rows,medians=v,mode_diagnostics=modes,scope='three paired fresh verifier invocations; existing OS page cache not cleared; memory reference reads entire individual file; streaming uses 64KiB; not traffic speedup')
(D/'C08_benchmark.json').write_text(json.dumps(s,indent=2)+'\n')
print('MEDIANS',json.dumps(v),'MODE',json.dumps(modes))
