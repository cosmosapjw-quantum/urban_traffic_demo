from fractions import Fraction as F
from itertools import product
import math,json
elig=0
for s,l,d,c,a,r,t in product([0,1],[0,2],[0,1,4],[1,2],[0,2,5],[0,2,5],range(9)):
    delivered=d<=r and s+l+F(d,c)<=t and t-s<=a
    if delivered:
        assert t>=s and d<=r+1 and s+l+F(d,c)<=t
    if a<l+F(d,c):assert not delivered
    elig+=1
exposure=0
for h in range(1,6):
    for births in product(range(h),repeat=3):
        for durations in product(range(1,5),repeat=3):
            ends=[b+t for b,t in zip(births,durations)]
            exact=sum(min(h,d)-b for b,d in zip(births,ends))
            ticks=sum(sum(b<=t<d for b,d in zip(births,ends)) for t in range(h))
            assert exact==ticks;exposure+=1
paired=0
for a,b in product(product(range(4),repeat=3),repeat=2):
    d=[y-x for x,y in zip(a,b)]
    assert sum(d)==sum(max(x,0) for x in d)-sum(max(-x,0) for x in d)
    paired+=1
jensen=0
for ages in product([0,30,60,120],repeat=3):
    for mask in product([0,1],repeat=3):
        c=sum(mask);p=c/3
        A=sum(m*math.exp(-a/120) for m,a in zip(mask,ages))/3
        assert 0<=A<=p+1e-14
        if c:
            m=sum(m*a for m,a in zip(mask,ages))/c
            assert p*math.exp(-m/120)<=A+1e-14
        else:assert A==0
        jensen+=1
assert .5*math.exp(-30/120)<math.exp(-80/120)
print(json.dumps(dict(status="VERIFIED_SCOPED",causal_cases=elig,exposure_cases=exposure,paired_cases=paired,jensen_cases=jensen,reversal=[.5*math.exp(-30/120),math.exp(-80/120)])))
