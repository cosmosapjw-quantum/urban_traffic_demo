from pathlib import Path
from fractions import Fraction as F
from itertools import product
import json
D=Path('artifacts/akm3_k15_terminal_synthesis_20261130')
r=json.load(open('artifacts/akm3_k14_product_contract_20261130/C06_crosswalk.json'))
keys=['source_q','supported_q','unsupported_q','completed_q','active_q','pending_q','unreleased_q','completed_chain_q']
tot={k:dict.fromkeys(keys,0) for k in ['car','bus','noncar']};Q=16000000000
for c in r['cases']:
 for m,v in c['research_terminal_ledger']['person_by_mode'].items():
  for k in keys:tot[m][k]+=v[k]
for v in tot.values():assert v['source_q']==v['supported_q']+v['unsupported_q'] and v['supported_q']==sum(v[k] for k in ['completed_q','active_q','pending_q','unreleased_q'])
sumv={k:sum(v[k] for v in tot.values()) for k in keys}
n=0
for d in range(1,13):
 for s in range(d+1):
  for c in range(s+1):
   for a in range(s-c+1):
    for p in range(s-c-a+1):
     f=s-c-a-p;assert d-c==(d-s)+a+p+f;n+=1
     if s:assert F(c,d)==F(s,d)*F(c,s)
out=dict(partitions=n,quanta_per_person=Q,mode_totals=tot,pooled=sumv,completion_fraction=str(F(sumv['completed_q'],sumv['source_q'])),unsupported_fraction=str(F(sumv['unsupported_q'],sumv['source_q'])),original_slots=9,original_credit=0,original_frontier_excess=95601045-94448066)
print(json.dumps(out,indent=2))
