from fractions import Fraction as F
from itertools import product
import json
n=0
for r0,r1,A,B in product(range(3),repeat=4):
 v=[x for x in product(range(3),repeat=4) if x[0]+x[1]<=r0 and x[2]+x[3]<=r1 and x[0]+x[2]<=A and x[1]+x[3]<=B]
 M=max(map(sum,v));v=[x for x in v if sum(x)==M]
 for scores in product(range(2),repeat=4):
  u=lambda x:sum(a*b for a,b in zip(scores,x))
  U=max(map(u,v));p=[x for x in v if u(x)==U]
  for times in product((1,3),repeat=4):
   C=lambda x:2*(x[0]+x[1])+x[2]+x[3]
   T=lambda x:sum(a*b for a,b in zip(times,x))
   pairs=[]
   for l in (0,1,4,16):
    cost=[2+l*times[0],2+l*times[1],1+l*times[2],1+l*times[3]]
    W=1+(A+B)*(max(cost)-min(cost))
    x=min(v,key=lambda x:W*(M-u(x))+C(x)+l*T(x))
    assert u(x)==U and C(x)+l*T(x)==min(C(y)+l*T(y) for y in p)
    if l:assert not any(C(y)<=C(x) and T(y)<=T(x) and (C(y),T(y))!=(C(x),T(x)) for y in p)
    pairs.append((C(x),T(x)))
   assert all(a[0]<=b[0] and a[1]>=b[1] for a,b in zip(pairs,pairs[1:]))
   n+=1
q=0
roundup=lambda x:int(x+F(1,2))
for n1,n2 in product(range(1,5),repeat=2):
 for c1,c2 in product([F(i,4) for i in range(17)],repeat=2):
  tau=roundup(F(roundup(c1)+roundup(c2),n1+n2))
  assert abs(tau-(c1+c2)/(n1+n2))<=1
  q+=1
print(json.dumps(dict(passed=True,weighted_cases=n,rounding_cases=q)))
