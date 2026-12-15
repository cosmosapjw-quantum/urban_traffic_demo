from fractions import Fraction as F
from itertools import product
from collections import Counter
import json
cases=cones=renew=0
for m in product(range(4),repeat=4):
 M=sum(m)
 if not M:continue
 ids=[i for i,n in enumerate(m) for _ in range(n)]
 shift=min(2,M//2)
 c=Counter((a,ids[(i+shift)%M]) for i,a in enumerate(ids))
 starts=[0]
 for n in m:starts.append(starts[-1]+n)
 for i,j in product(range(4),repeat=2):
  a,b=starts[i]+shift,starts[i+1]+shift
  z=sum(max(0,min(b,starts[j+1]+k*M)-max(a,starts[j]+k*M)) for k in (0,1))
  assert z==c[i,j]
 assert all(sum(c[i,j] for j in range(4))==m[i]==sum(c[j,i] for j in range(4)) for i in range(4))
 active=[i for i in range(4) if m[i]]
 for hbase in (F(0),F(1),F(3)):
  h=[hbase+i if m[i] else F(0) for i in range(4)]
  v=[min(F(5+i),2*h[i]) if m[i] else F(0) for i in range(4)]
  def e(h,v,p):
   nu=F(4,5)*sum(m[i]*(F(5,5+h[i]))**2 for i in active)/M
   dt=F(1,4)
   hh=[h[i]+dt*(sum(F(c[i,j],m[i])*v[j] for j in active)-v[i]) if m[i] else F(0) for i in range(4)]
   vv=[p*min(F(5+i),h[i]) if m[i] else F(0) for i in range(4)]
   pp=p+dt*(F(2,5)-(F(2,5)+nu)*p)
   assert F(1,3)<=pp<=1 and sum(x*n for x,n in zip(hh,m))==sum(x*n for x,n in zip(h,m))
   assert all(x>=y/2 and 0<=y<=5+i for i,(x,y) in enumerate(zip(hh,vv)))
   return hh,vv,pp
  for p in (F(1,3),F(2,3),F(1)):
   h1,v1,p1=e(h,v,p);h2,v2,p2=e(h1,v1,p1)
   assert all((x+y)/2 >= (u+w)/4 for x,y,u,w in zip(h,h2,v,v2))
   cones+=1
  for G in (0,3,13):
   total=sum(n*x for n,x in zip(m,h));g=F(G,M)
   hh=[(x*G/total if total else g) if n else F(0) for x,n in zip(h,m)]
   vv=[min(v[i],2*hh[i]) for i in range(4)]
   assert sum(n*x for n,x in zip(m,hh))==G and all(x>=y/2 for x,y in zip(hh,vv))
   renew+=1
 cases+=1
print(json.dumps(dict(status="VERIFIED_SCOPED",integer_overlap_cases=cases,cone_cases=cones,renewal_cases=renew),indent=2))
