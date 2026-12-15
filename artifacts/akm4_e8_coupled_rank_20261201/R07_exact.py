# Independent exact-rational test of merged boundaries in fixed shared-rate runs.
from fractions import Fraction as F
from itertools import product
import json
cases=boundaries=marks=0
for w in product((1,2),repeat=2):
 for a in product((1,2,3),repeat=4):
  for cap in (1,2,3,5):
   q=[F(cap*x,sum(w)) for x in w]
   queues=[list(map(F,a[:2])),list(map(F,a[2:]))]
   # Exact reference headwise shared priority until one source runs out.
   T=min(sum(queues[i])/q[i] for i in range(2))
   x=[F(0),F(0)];p=[0,0];rem=[r[0] for r in queues];t=F(0);old=[]
   while t<T:
    h=min([T-t]+[rem[i]/q[i] for i in range(2)])
    assert h>0
    old.append((t,t+h,tuple(p),tuple(q[i]*h for i in range(2))))
    for i in range(2):
     rem[i]-=q[i]*h;x[i]+=q[i]*h
     if rem[i]==0:
      p[i]+=1
      if p[i]<2:rem[i]=queues[i][p[i]]
    t+=h
   times=sorted({F(0),T}|{z for i in range(2) for z in [queues[i][0]/q[i]] if z<T})
   new=[(l,r,tuple(int(l*q[i]>=queues[i][0]) for i in range(2)),tuple(q[i]*(r-l) for i in range(2))) for l,r in zip(times,times[1:])]
   assert old==new
   cases+=1;boundaries+=len(old);marks+=2*len(old)
print(json.dumps(dict(cases=cases,global_intervals=boundaries,marked_portions=marks)))
