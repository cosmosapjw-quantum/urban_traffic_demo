from itertools import product
from fractions import Fraction as F
import json
n=0
for y in product(range(4),repeat=3):
 for e in product(range(3),repeat=3):
  l=[a-b for a,b in zip(y,e)];u=[a+b for a,b in zip(y,e)]
  best=min(u);keep=[i for i in range(3) if l[i]<=best]
  j=min(range(3),key=lambda i:(y[i],i))
  for t in product(*(range(a,b+1) for a,b in zip(l,u))):
   assert all(i in keep for i in range(3) if t[i]==min(t))
   i=min(range(3),key=lambda i:t[i]);assert t[j]-t[i]<=e[j]+e[i]
   n+=1
g=0
for vals in product(range(-2,3),repeat=6):
 a=vals[:3];b=vals[3:];a=(0,)+a;b=(0,)+b
 valid=[0]+[i for i in range(1,4) if a[i]>=1 and b[i]>=1]
 j=max(valid,key=lambda i:(min(a[i],b[i]),-i))
 assert a[j]>=0 and b[j]>=0 and (j==0 or min(a[j],b[j])>=1)
 g+=1
q=0
for d,r in product(range(1,10),[F(1,2),F(1,3),F(3,4)]):
 for k in range(1,16):
  assert sum(d*r**j for j in range(1,k+1))<=d*r/(1-r);q+=1
assert [4,2,1,0][:3]==[4,2,1,100][:3]
print(json.dumps(dict(passed=True,interval_cases=n,multigrid_cases=g,tail_cases=q,finite_prefix_counterexample=True)))
