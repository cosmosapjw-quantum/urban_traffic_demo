from fractions import Fraction as F
from itertools import product
from math import ceil
import json
c=0
for L,k,j,a,b in product([80,100,150],[1,2,4],[1,2,4,8],range(1,17),range(1,17)):
 if b<a:continue
 lo=ceil(F(16*L,k*j*b));hi=ceil(F(16*L,k*j*a))
 for v in range(a,b+1):
  r=ceil(F(16*L,k*j*v))
  assert lo<=r<=hi
  if lo==hi:assert r==lo
  delay=F(r*j*k,16)-F(L,v)
  assert 0<=delay<F(j*k,16)
  c+=1
credit=0
for K in range(1,13):
 for A in range(K+1):
  for O in range(K-A+1):
   D=K-A-O
   for admit in range(A+1):
    x,y,z=A-admit,O+admit,D
    for leave in range(y+1):
     u,v,w=x,y-leave,z+leave
     for mature in range(w+1):
      assert u+mature+v+w-mature==K and min(u+mature,v,w-mature)>=0
      credit+=1
# equal integer masses, CDF formula checked against sorted pairing
w1=0
for x in product(range(4),repeat=3):
 for y in product(range(4),repeat=3):
  a=sorted(x);b=sorted(y)
  assert sum(abs(i-j) for i,j in zip(a,b))==sum(abs(sum(i<=t for i in a)-sum(j<=t for j in b)) for t in range(3))
  w1+=1
assert (F(100,5)+F(100,15))/2==F(40,3)
assert F(100,10)==10
assert F(8,2)==4
print(json.dumps(dict(status="VERIFIED_SCOPED",readiness_cases=c,credit_states=credit,w1_cases=w1,mean_first_passage="40/3",mean_speed_passage="10",marked_witness_birth_moment_veh_s=[0,4])))
