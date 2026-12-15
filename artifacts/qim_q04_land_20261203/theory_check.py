from itertools import product
from fractions import Fraction as F
import json
n=0
for R in product(range(3),repeat=2):
 for a in product(range(3),repeat=2):
  for b in product(range(3),repeat=2):
   local=[[(x,y) for x in range(a[i]+1) for y in range(b[i]+1) if x+y<=R[i]] for i in range(2)]
   for A,B in product(range(3),repeat=2):
    feas=[(x0+x1,y0+y1) for (x0,y0),(x1,y1) in product(*local) if x0+x1<=A and y0+y1<=B]
    m=max(x+y for x,y in feas)
    assert m==min(A+B,B+sum(min(r,x) for r,x in zip(R,a)),A+sum(min(r,y) for r,y in zip(R,b)),sum(min(r,x+y) for r,x,y in zip(R,a,b)))
    n+=1
q=0
for scores in product([F(0),F(1,3),F(2,3),F(1)],repeat=4):
 for cap in product(range(3),repeat=2):
  feas=[(x0,y0,x1,y1) for x0,y0,x1,y1 in product(range(3),repeat=4) if x0+y0<=cap[0] and x1+y1<=cap[1] and x0+x1<=2 and y0+y1<=2]
  M=max(map(sum,feas));feas=[x for x in feas if sum(x)==M]
  v=lambda x:sum(a*b for a,b in zip(scores,x))
  u=lambda x:sum(int(10*s)*z for s,z in zip(scores,x))
  z=max(feas,key=v);x=max(feas,key=u)
  assert 0<=v(z)-v(x)<=F(M,10)
  q+=1
print(json.dumps(dict(passed=True,cut_cases=n,quantization_cases=q)))
