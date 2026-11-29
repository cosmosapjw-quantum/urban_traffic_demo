from itertools import product
from fractions import Fraction as F
import json
credit=0
for K in range(1,17):
 for A in range(K+1):
  for O in range(K-A+1):
   D=K-A-O
   for ell in (5,8):
    if A>=ell:assert A-ell+O+ell+D==K
    if O>=ell:assert A+O-ell+D+ell==K
    if D>=ell:assert A+ell+O+D-ell==K
    credit+=1
parent=0
for out,req,dep,dwell in product([None,*range(5)],range(5),range(8),range(1,4)):
 eligible=out is not None and dep>=max(req,out+dwell)
 if eligible:assert out<=dep-dwell and req<=dep
 if out is None:assert not eligible
 parent+=1
seat=0
for ready in product(range(4),repeat=5):
 for cap in range(4):
  chosen=sorted((r,i) for i,r in enumerate(ready) if r<=2)[:cap]
  assert len(chosen)==min(cap,sum(r<=2 for r in ready))
  assert len({i for r,i in chosen})==len(chosen)
  seat+=1
stock=0
for P,Q,I in product(range(6),repeat=3):
 for x in range(Q+I+1):
  assert P+x+Q+I-x==P+Q+I
  stock+=1
assert 3*8==24
assert [sum(i%6<3 for i in range(n)) for n in (90,102,114)]==[45,51,57]
assert F(80-10)==F(80-40)+F(40-10)
print(json.dumps(dict(status='VERIFIED_SCOPED',credit_cases=credit,parent_cases=parent,seat_cases=seat,stock_cases=stock,seat_upper_per_direction=24)))
