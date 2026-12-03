"""Finite exact-rational cross-check; not a production implementation."""
from fractions import Fraction as F
from itertools import product
import json
from math import exp
# two homes, two destinations; any nonnegative row masses, positive q;
# compare exact positive row changes with change in column overflow.
qs=[F(i,4) for i in range(1,4)]
capchecks=0
for p,q,a,b,c,d,j,k in product(qs,qs,range(4),range(4),range(4),range(4),range(1,4),range(1,4)):
    if a+b>j+k or c+d>j+k:
        continue
    def excess(x,y):
        return max(0,x*p+y*q-j)+max(0,x*(1-p)+y*(1-q)-k)
    assert excess(c,d)-excess(a,b)<=max(0,c-a)+max(0,d-b)
    capchecks+=1
growthchecks=0
for a,b,g,h in product(range(5),repeat=4):
    if a+b==0: continue
    old=[F(a,a+b),F(b,a+b)]
    new=[F(a+g,a+b+g+h),F(b+h,a+b+g+h)]
    assert sum(abs(x-y) for x,y in zip(old,new))/2<=F(g+h,a+b+g+h)
    growthchecks+=1
def service(p,r,j,b,s): return min(p*r,j-b*min(p*s,j))
attrchecks=0
for p,p1,r,r1,j,b in product(range(1,7),range(1,7),qs,qs,range(1,5),[F(0),F(1,4)]):
    s=F(2,5)
    x,y,z=service(p,r,j,b,s),service(p1,r,j,b,s),service(p1,r1,j,b,s)
    assert (y-x)+(z-y)==z-x
    assert abs(z-y)<=p1*abs(r1-r)
    assert (z-y)*(r1-r)>=0
    attrchecks+=1
lo,hi,c0,theta,alpha=.075,.225,10000.,7200.,.5
phi=lambda c:lo+(hi-lo)/(1+exp((c-c0)/theta))
L=(hi-lo)/(4*theta)
max_ratio=0.
for i in range(0,86400,137):
    for j in (0,1,499,86400):
        if i==j:continue
        ratio=abs(phi(i)-phi(j))/(L*abs(i-j))
        assert ratio<=1+1e-12
        max_ratio=max(max_ratio,ratio)
print(json.dumps(dict(capacity_inequality_cases=capchecks,home_mixture_cases=growthchecks,attribution_cases=attrchecks,max_sigmoid_slope_ratio=max_ratio,passed=True,scope="finite exact rational enumerations plus sampled binary64 slope"),sort_keys=True))
