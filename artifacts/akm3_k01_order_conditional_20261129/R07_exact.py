from fractions import Fraction as F
from itertools import product
from collections import Counter
import json
def counts(w):
 return Counter(zip(w,w[1:]+w[:1]))
def lag(w,k):
 h=[8+4*x for x in w]
 return F(sum(h[i]*h[(i+k)%len(w)] for i in range(len(w))),len(w))
a=(0,0,1,1,0,0,1,1);b=(0,0,0,1,0,1,1,1)
assert counts(a)==counts(b) and lag(a,1)==lag(b,1)==100
assert [(104-200+lag(w,2))/4 for w in (a,b)]==[0,1]
checks=equitable=0
for n in range(2,9):
 for w in product(range(2),repeat=n):
  for ctx in (False,True):
   lab=[(w[i],w[(i+1)%n]) if ctx else (w[i],) for i in range(n)]
   types=sorted(set(lab));ids=[types.index(t) for t in lab];m=Counter(ids);c=counts(tuple(ids))
   assert all(sum(c[x,j] for j in m)==m[x]==sum(c[j,x] for j in m) for x in m)
   h=[F(8+4*t[0]) for t in types];v=[x/4 for x in h];dt=F(1,2)
   def euler(h,v):
    u=[sum(F(c[i,j],m[i])*v[j] for j in m) for i in range(len(m))]
    return [x+dt*(y-z) for x,y,z in zip(h,u,v)],[(1-dt/F(3,4))*z+dt/F(3,4)*min(6,x/4) for x,z in zip(h,v)]
   h1,v1=euler(h,v);h2,v2=euler(h1,v1);hf=[(x+y)/2 for x,y in zip(h,h2)];vf=[(x+y)/2 for x,y in zip(v,v2)]
   assert sum(m[i]*h[i] for i in m)==sum(m[i]*hf[i] for i in m)
   for hs,vs in [(h1,v1),(h2,v2),(hf,vf)]:assert all(x>=2*y and 0<=y<=6 for x,y in zip(hs,vs))
   eq=all(sum(c[i,j]>0 for j in m)==1 for i in m)
   if eq:
    hm=[h[i] for i in ids];vm=[v[i] for i in ids]
    def e(h,v):
     return [x+dt*(v[(i+1)%n]-v[i]) for i,x in enumerate(h)],[(1-dt/F(3,4))*z+dt/F(3,4)*min(6,x/4) for x,z in zip(h,v)]
    x,y=e(hm,vm);x,y=e(x,y)
    assert [(u+t)/2 for u,t in zip(hm,x)]==[hf[i] for i in ids] and [(u+t)/2 for u,t in zip(vm,y)]==[vf[i] for i in ids]
    equitable+=1
   checks+=1
print(json.dumps(dict(status="VERIFIED_SCOPED",binary_partition_cases=checks,equitable_lifts=equitable,lag2=[str(lag(w,2)) for w in (a,b)],pair_rate=["0","1"]),indent=2))
