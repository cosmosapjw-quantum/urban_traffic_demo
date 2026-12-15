from fractions import Fraction as F
from itertools import product
import json
from pathlib import Path
D=Path('artifacts/akm3_k14_product_contract_20261130')
n=0
for b in product((False,True),repeat=12):
 assert (sum(b[:9])==9 and sum(b[9:])==3)==all(b);n+=all(b)
assert n==1
bindings=0
for b in product((False,True),repeat=6):
 assert (sum(b)==6)==all(b);bindings+=1
a=(1,2);b=(2,1);assert sum(a)==sum(b) and a[0]!=b[0]
rows=[]
k12=json.load(open('artifacts/akm3_k12_valley_full_day_20261130/C10_DISPOSITION.json'));k13=json.load(open('artifacts/akm3_k13_heldout_cities_20261130/C10_DISPOSITION.json'))
for name,l in [('valley',k12['full']['terminal_ledger'])]+[(k,v['terminal_ledger']) for k,v in k13['cases'].items()]:
 t=l['person_total'];d,s,c,u=[t[k] for k in ('source_q','supported_q','completed_q','unsupported_q')];assert d==s+u and 0<=c<=s
 assert F(c,d)==F(s,d)*F(c,s)
 rows.append(dict(case=name,source_q=d,supported_q=s,completed_q=c,ratio=str(F(c,d)),original_credit=0))
print(json.dumps(dict(matrix_boolean_cases=4096,all_true=n,binding_cases=bindings,projection_counterexample=[a,b],research=rows),indent=2))
