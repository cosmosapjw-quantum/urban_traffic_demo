"""Finite exact rational check of the conditional gap variance bound."""
from fractions import Fraction as F
from itertools import combinations_with_replacement
import json
cases=0
for ell in map(F,[1,2,5]):
 for hs in combinations_with_replacement(map(F,[0,1,2,4,8]),3):
  for i in range(1,7):
   for j in range(1,8-i):
    ws=[F(i,8),F(j,8),F(8-i-j,8)]
    assert all(w>0 for w in ws) and sum(ws)==1
    g=sum(w*h for w,h in zip(ws,hs))
    var=sum(w*(h-g)**2 for w,h in zip(ws,hs))
    f=lambda h:(ell/(ell+h))**2
    delta=sum(w*f(h) for w,h in zip(ws,hs))-f(g)
    assert 3*ell**2*var/(ell+max(hs))**4<=delta<=min(3*var/ell**2,1-f(g))
    cases+=1
print(json.dumps(dict(status="PASS",cases=cases,scope="exact rational three-atom nonnegative gap grid; inequality derived analytically, no empirical hazard validation")))
