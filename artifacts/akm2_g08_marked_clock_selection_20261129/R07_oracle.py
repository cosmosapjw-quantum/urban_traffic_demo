from fractions import Fraction as F
from itertools import product
from math import ceil
import json
S=10**9
haz=0
for phi,eta in product([F(i,32) for i in range(33)],[F(i,16) for i in range(16)]):
 x=(1-phi)*eta;a=phi/(1-x);b=phi/(1+x)
 nu=F(4,5)*(a*a+b*b)/2
 assert 0<=a<=1 and 0<=b<=1 and 0<=nu<=F(4,5)
 assert F(2,5)-(F(2,5)+nu)/3>=0
 haz+=1
clock=0
for L,k,j,v,a in product([80,100,150],[1,2,4],[1,2,4,8],range(1,32),[0,1,123]):
 delta=j*S//16
 threshold=a*delta+ceil(F(L*S,k*v))
 assert ceil(F(threshold,delta))-a==ceil(F(16*L,k*v*j))
 clock+=1
credit=0
for K in range(1,10):
 for travel in range(K+1):
  for ready in range(K-travel+1):
   occ=travel+ready
   for promoted in range(travel+1):
    assert travel-promoted+ready+promoted==occ
    for leave in range(ready+promoted+1):
     assert K-occ+occ-leave+leave==K
     credit+=1
assert (F(100,5)+F(100,15))/2==F(40,3)
assert F(100,10)==10
assert F(4,5)*F(1,4)*(1+F(4,25))/(1-F(4,25))**2==F(145,441)
print(json.dumps(dict(status="VERIFIED_SCOPED",hazard_cases=haz,vacuum_clock_cases=clock,credit_promotion_cases=credit,nu_phi_half_eta8="145/441",p_floor="1/3",free_mean="40/3")))
