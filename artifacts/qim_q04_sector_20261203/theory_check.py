from fractions import Fraction as F
from itertools import product
import json
count=0
for y in product(range(-1,2),repeat=8):
 c=list(y)
 for bit in (1,2,4):
  for m in range(8):
   if m&bit:c[m]-=c[m^bit]
 for m in range(8):
  assert y[m]==sum(c[b] for b in range(8) if b&m==b)
 assert sum(c[1:])==y[7]-y[0]
 count+=1
mix=mass=cover=0
for s,t,a,b in product(range(1,4),range(1,4),range(3),range(3)):
 J=s+t;N=J+a+b
 for k in range(1,2*J):
  p=(F(k,2*J),1-F(k,2*J));q=((J*p[0]+a)/N,(J*p[1]+b)/N)
  tv=sum(abs(x-y) for x,y in zip(p,q))/2
  assert sum(q)==1 and min(q)>0 and tv<=F(a+b,N)
  if a+b:assert q[0]==F(J,N)*p[0]+F(a,N)
  mix+=1
  for D,E in product(range(4),repeat=2):
   assert sum(abs(D*x-E*y) for x,y in zip(p,q))<=abs(D-E)+2*min(D,E)*tv
   mass+=1
 u=(F(s,J),F(t,J));v=(F(s+a,N),F(t+b,N))
 for mask in range(4):
  assert abs(sum((v[i]-u[i]) for i in range(2) if mask&(1<<i)))<=F(a+b,N)
  cover+=1
print(json.dumps({'passed':True,'factorial_cases':count,'mixture_cases':mix,'mass_cases':mass,'fixed_set_coverage_cases':cover}))
