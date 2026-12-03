import json
from pathlib import Path
r=Path('/home/cosmosapjw/metroflow_q03_closure_raw_20261203/parity')
checks=[]
for p in sorted(r.iterdir()):
    def read(k):return json.loads((p/k/'manifest.json').read_text())['calendar']
    j=read('joint'); m=read('new-mode'); t=read('new-time'); d=read('new-destination')
    assert j['modes']==m['modes']
    assert j['targets']==t['targets'] and j['profiles']==t['profiles']
    assert j['destination_choice']==d['destination_choice']
    checks.append(p.name)
print(json.dumps({'independent_oracle':'factor-wise output content comparison','cases':checks,'all_factors_match_single_update':True}))
