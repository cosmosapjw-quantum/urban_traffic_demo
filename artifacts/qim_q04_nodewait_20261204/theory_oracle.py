"""Independent exact rational oracle, never the production simulation backend."""
from fractions import Fraction as F
from itertools import product
import json

def segment(q, a, c, h):
    d = a-c
    end = max(q+d*h, F(0))
    area = q*h+d*h*h/2 if d >= 0 or q+d*h >= 0 else q*q/(-2*d)
    return end, area, q+a*h-end

def area_integral(q, a, c, h):
    # Separate geometric integration: add the actual emptying event, then trapezoids.
    cuts = [F(0), h]
    if c > a and 0 < q/(c-a) < h:
        cuts.insert(1, q/(c-a))
    return sum((v-u)*(max(F(0),q+(a-c)*u)+max(F(0),q+(a-c)*v))/2
               for u,v in zip(cuts,cuts[1:]))

def occupation(m, r, d, a, b):
    return m*max(F(0),min(b,d)-max(a,r))

fluid = 0
for q,a,c,h in product(map(F,range(5)),map(F,range(5)),map(F,range(5)),[F(0),F(1,4),F(1,2),F(1),F(2),F(5)]):
    end,area,out = segment(q,a,c,h)
    assert end >= 0 and out >= 0 and out <= c*h
    assert q+a*h == end+out and area == area_integral(q,a,c,h)
    for ratio in [F(0),F(1,5),F(1,2),F(3,4),F(1)]:
        q1,i1,d1 = segment(q,a,c,h*ratio)
        q2,i2,d2 = segment(q1,a,c,h*(1-ratio))
        assert (q2,i1+i2,d1+d2) == (end,area,out)
        fluid += 1
waiting = 0
vals = [F(k,4) for k in range(-4,13)]
for m,r,d,cut in product([F(0),F(1),F(3,2)],vals,vals,[F(0),F(1,4),F(1),F(7,4),F(2)]):
    if d < r:
        continue
    assert occupation(m,r,d,F(0),F(2)) == occupation(m,r,d,F(0),cut)+occupation(m,r,d,cut,F(2))
    waiting += 1
coarse = occupation(F(1),F(0),F(2),F(0),F(1))
fine = occupation(F(1),F(3,4),F(2),F(0),F(1))
assert (coarse,fine,coarse-fine)==(F(1),F(1,4),F(3,4))
ready=[F(3,4),F(1,2)]
coarse_winner=min(range(2),key=lambda i:(ready[i],i))
clipped_winner=min(range(2),key=lambda i:(max(ready[i]-1,F(0)),i))
absolute_winner=min(range(2),key=lambda i:(ready[i],i))
assert (coarse_winner,clipped_winner,absolute_winner)==(1,0,1)
# Constructive finite exact fixed-path stability checks (not network samples).
stability=0
for q0,q1,a0,a1,c0,c1 in product(map(F,range(3)), repeat=6):
    e=max(abs(q0-q1),abs(q0+a0-c0-(q1+a1-c1)))
    r0=segment(q0,a0,c0,F(1));r1=segment(q1,a1,c1,F(1))
    assert abs(r0[0]-r1[0]) <= 2*e and abs(r0[1]-r1[1]) <= 2*e
    stability += 1
print(json.dumps({"status":"PASS_FINITE_EXACT_ORACLE","production_native":"NOT_RUN_AT_THEORY_STAGE","fluid_partition_cases":fluid,"waiting_partition_cases":waiting,"fixed_path_stability_cases":stability,"source_reservation_wait":[str(coarse),str(fine)],"source_difference":str(coarse-fine),"ready_winners":[coarse_winner,clipped_winner,absolute_winner],"scope":"R05 rational formulas on enumerated domains; no full-city or floating-point certification"},indent=2))
