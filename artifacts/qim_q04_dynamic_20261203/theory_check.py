from fractions import Fraction as F
from itertools import product
import json
n=0
for caps in product(range(4),repeat=2):
 for start in product(*(range(c+1) for c in caps)):
  for ds in product(range(3),repeat=6):
   x=list(start);m=0
   for i in range(3):
    d=[min(ds[2*i+j],caps[j]-x[j]) for j in range(2)]
    x=[v+w for v,w in zip(x,d)];m+=sum(d)
   assert m==sum(x)-sum(start)<=sum(caps)-sum(start)
   n+=1
regret=0
for cap in product(range(3),repeat=3):
 for score in product([F(0),F(1,2),F(1)],repeat=3):
  for ds in product([F(-1,4),F(0),F(1,4)],repeat=3):
   sp=[x+y for x,y in zip(score,ds)]
   for M in range(sum(cap)+1):
    vals=[x for x in product(*(range(c+1) for c in cap)) if sum(x)==M]
    val=lambda s,x:sum(a*b for a,b in zip(s,x))
    x=max(vals,key=lambda x:val(score,x));y=max(vals,key=lambda x:val(sp,x))
    left=M;greedy=[0]*3
    for i in sorted(range(3),key=lambda i:(-sp[i],i)):
     greedy[i]=min(left,cap[i]);left-=greedy[i]
    assert val(sp,greedy)==val(sp,y)
    assert val(score,x)-val(score,greedy)<=2*M*max(map(abs,ds))
    regret+=1
rat=0
for n0,n1 in product(range(1,11),repeat=2):
 for k,k1 in product(range(n0+1),range(n1+1)):
  assert abs(F(k,n0)-F(k1,n1))<=F(abs(k-k1)+abs(n0-n1),min(n0,n1))
  rat+=1
freight=0
for a,b,f,g in product(range(1,5),range(1,5),range(4),range(4)):
 h=[F(a,a+b),F(b,a+b)]
 assert sum(abs((g-f)*x) for x in h)==abs(g-f)
 freight+=1
policy=lambda q:11000 if q>=F(99,100) else 1000
assert policy(F(99,100))-policy(F(99,100)-F(1,10**8))==10000
print(json.dumps(dict(passed=True,stock_paths=n,rank_regret=regret,ratio_bounds=rat,freight_mass=freight,threshold_jump_kg=10000)))
