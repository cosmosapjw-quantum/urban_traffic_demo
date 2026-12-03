"""Exact small finite theorem checks; independent enumeration."""
from fractions import Fraction as F
from itertools import product
import json
tv=lambda a,b:sum(abs(x-y) for x,y in zip(a,b))/2
prod=lambda xs:[a*b*c for a,b,c in product(*xs)]
A=[[F(1,4),F(1,4),F(1,2)],[F(1,3),F(2,3)],[F(2,5),F(3,5)]]
B=[[F(1,8),F(1,4),F(5,8)],[F(1,2),F(1,2)],[F(3,5),F(2,5)]]
x,y=prod(A),prod(B)
a=tv(x,y)
v=[tv(p,q) for p,q in zip(A,B)]
assert max(v)<=a<=1-(1-v[0])*(1-v[1])*(1-v[2])
# Add another unchanged category to test exact aggregation.
A[0]=[F(1,4),F(1,8),F(1,8),F(1,2)]
B[0]=[F(1,8),F(1,8),F(1,8),F(5,8)]
assert tv(prod(A),prod(B))==a
even=[F(1,4) if sum(t)%2==0 else F(0) for t in product(range(2),repeat=3)]
odd=[F(1,4) if sum(t)%2 else F(0) for t in product(range(2),repeat=3)]
assert tv(even,odd)==1
tuples=list(product(range(2),repeat=3))
for i,j in [(0,1),(0,2),(1,2)]:
 for u,vv in product(range(2),repeat=2):
  assert sum(w for t,w in zip(tuples,even) if (t[i],t[j])==(u,vv))==sum(w for t,w in zip(tuples,odd) if (t[i],t[j])==(u,vv))
print(json.dumps({'exact_product_tv':str(a),'parity_tv':str(tv(even,odd)),'all_pairwise_equal':True}))
