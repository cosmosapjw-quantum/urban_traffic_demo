from fractions import Fraction as F
from itertools import product
import json
brake=derivative=credit=0
for v,b in product(range(17),range(1,9)):
    v,b=F(v),F(b)
    s=v/b
    L=v*v/(2*b)
    assert v*s-b*s*s/2==L and v-b*s==0
    for k in range(17):
        t=s*k/16
        assert 0<=v*t-b*t*t/2<=L and v-b*t>=0
        brake+=1
    for a in range(-int(b),9):
        assert v*(1+F(a)/b)>=0
        derivative+=1
for K in range(1,17):
    for O in range(K+1):
        for D in range(K-O+1):
            A=K-O-D
            for q in range(O+1):
                assert A+(O-q)+(D+q)==K
                credit+=1
assert F(5)*2==10 and F(10)**2/8>5
print(json.dumps(dict(braking_samples=brake,monotonic_samples=derivative,credit_samples=credit,scope="finite exact rational checks; no general theorem from enumeration"),indent=2))
