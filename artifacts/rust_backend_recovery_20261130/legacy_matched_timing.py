"""One-time migration oracle only. Reads exactly the Rust benchmark declaration."""
from pathlib import Path
from dataclasses import asdict
from time import perf_counter
from statistics import median
import json, sys
from metroflow.active_meso import ActiveMeso, MesoLink, DriverGroup, MesoConfig
D=Path(sys.argv[1]);rows=[]
def compare(a,b):
 if isinstance(a,(int,float)):
  e=abs(a-b);assert e<=1e-7+1e-10*max(abs(a),abs(b)),(a,b,e);return (1,e)
 if isinstance(a,(tuple,list)):
  assert len(a)==len(b);r=[compare(x,y) for x,y in zip(a,b)];return sum(x[0] for x in r),max((x[1] for x in r),default=0)
 assert isinstance(a,dict) and set(a)==set(b);r=[compare(x,b[k]) for k,x in a.items()];return sum(x[0] for x in r),max((x[1] for x in r),default=0)
for n in (2,256):
 r=json.loads((D/'bench_optimized'/f'n{n}_cached_t1.json').read_text());spec=r['spec'];times=[]
 model=ActiveMeso([MesoLink(**x) for x in spec['links']],[DriverGroup(**x) for x in spec['groups']],MesoConfig(**spec['config']))
 for _ in range(3):
  s=model.initial_state();start=perf_counter()
  for f in spec['frames']:
   controls={e.key:v for e,v in zip(model.links,f['scales'])};green={e.key:v for e,v in zip(model.links,f['green'])}
   for _ in range(f['repeat']):s=model.step(s,f['arrivals'],capacity_scale=controls,green=green)
  times.append(perf_counter()-start)
  count,error=compare(asdict(s),r['final_legacy_state'])
 row=dict(groups=n,steps=400,source='actual original Python closure for migration test only',input_sha256=r['input_sha256'],python_times_s=times,python_median_s=median(times),rust_cached_median_s=r['median_s'],final_state_checks=count,max_abs_error=error)
 rows.append(row);print(json.dumps(row),flush=True)
(D/'legacy_matched_timing.json').write_text(json.dumps(rows,indent=2)+'\n')
