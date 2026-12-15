"""Matched 8h refinement audit; no extrapolation of prefix to full day."""
import json,hashlib,struct,subprocess,ijson
from pathlib import Path
from itertools import zip_longest
from collections import Counter
from contextlib import contextmanager
Q=16_000_000_000;H=32
D=Path(__file__).parent
@contextmanager
def stream(p,skip=0):
 with p.open('rb') as f:
  f.seek(skip);z=subprocess.Popen(['zstd','-q','-dc'],stdin=f,stdout=subprocess.PIPE)
  try:
   yield z.stdout
   while z.stdout.read(1<<20):pass
   assert z.wait()==0
  finally:
   z.stdout.close()
   if z.poll() is None:z.terminate();z.wait()
def items(p,k,skip=0):
 with stream(p,skip) as f:yield from ijson.items(f,k,use_float=True)
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def state(p,row,want):
 assert sha(p)==want
 with p.open('rb') as f:h=f.read(48)
 assert h[:8]==b'MFK13SZ1';n=struct.unpack('<Q',h[8:16])[0]
 assert n==row['canonical_state_bytes'] and p.stat().st_size==row['checkpoint_bytes']
 z=hashlib.sha256();m=0
 with stream(p,48) as f:
  while b:=f.read(1<<20):z.update(b);m+=len(b)
 assert m==n and z.digest()==h[16:] and z.hexdigest()==row['state_sha256']
 return dict(bytes=p.stat().st_size,canonical_bytes=n,sha256=want,state_sha256=z.hexdigest())
def weighted_p95(hist):
 if not hist:return None
 target=(95*sum(hist.values())+99)//100;s=0
 for k,v in sorted(hist.items()):
  s+=v
  if s>=target:return k/H
out={}
for case in ('river_weekday_s17','coastal_weekend_s41'):
 R=D/'runs'/case;r=json.load(open(R/'RECEIPT.json'));ref=json.load(open(R/'refine.json'));f=ref['fine'];co=next(p for p in r['full']['phases'] if p['time_s']==28800);fi=f['phases'][-1]
 assert ref['child']['success'] and ref['child']['exit_code']==0 and fi['time_s']==28800 and f['logical_steps']==460800
 for key in ('source_sha','topology_sha','registry_sha256','census','person_cohorts','runs','law_identity'):
  assert f['plan'][key]==r['full']['plan'][key],key
 assert co['input_sha256']!=fi['input_sha256']
 p0=state(R/'cut8.bin',co,r['cut8_sha256']);p1=state(R/'fine8.bin',fi,f['checkpoint_sha256'])
 h=Counter();n=0;co_only=fi_only=0;co_q=fi_q=0;total=0
 for owner,a,b in zip_longest(items(D/'plans'/f'{case}.json.zst','road.people.item'),items(R/'cut8.bin','people.item',48),items(R/'fine8.bin','people.item',48)):
  assert owner is not None and a is not None and b is not None
  total+=1;q=owner['q'];aa=a['completed'];bb=b['completed']
  co_q+=q*len(aa);fi_q+=q*len(bb)
  for x,y in zip(aa,bb):h[abs(x-y)]+=q;n+=1
  co_only+=q*max(0,len(aa)-len(bb));fi_only+=q*max(0,len(bb)-len(aa))
 assert total==f['plan']['person_cohorts'] and co_q==co['car']['completed_q']+co['bus']['completed_q'] and fi_q==fi['car']['completed_q']+fi['bus']['completed_q']
 matched=sum(h.values());assert co_q==matched+co_only and fi_q==matched+fi_only
 out[case]=dict(coarse=p0,fine=p1,owners_checked=total,coarse_completed_q=co_q,fine_completed_q=fi_q,delta_completed_q=fi_q-co_q,matched_completed_q=matched,matched_completed_legs=n,coarse_only_q=co_only,fine_only_q=fi_only,weighted_mean_abs_delta_s=sum(k*v for k,v in h.items())/(H*matched) if matched else None,p95_abs_delta_s=weighted_p95(h),max_abs_delta_s=max(h)/H if matched else None,conditional_time_defined=bool(matched),fine_wall_s=ref['child']['wall_s'],fine_peak_rss_bytes=f['peak_rss_bytes'],fine_peak_as_bytes=f['peak_as_bytes'],full_wall_s=r['full_elapsed_including_preparation_io_validation_s'],full_peak_rss_bytes=r['full']['peak_rss_bytes'],full_canonical_bytes=r['full']['phases'][-1]['canonical_state_bytes'],full_checkpoint_bytes=r['full']['checkpoint_file_bytes'],full_completion=r['terminal_ledger'],scope='8h matched prefix only; undefined completion-time differences if no completed legs')
 print(case,json.dumps({k:v for k,v in out[case].items() if k!='full_completion'}),flush=True)
(D/'C08_comparison.json').write_text(json.dumps(out,indent=2,sort_keys=True)+'\n')
