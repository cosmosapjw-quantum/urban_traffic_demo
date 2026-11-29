from fractions import Fraction as F
from itertools import product
import math,json
cut=0
for p in range(6,3073,6):
 for h in (1,24,60,1000,1800):
  upper=2*(min(p//2,h)+min(p//3,24))
  assert 0<=upper<=2*p
  cut+=1
inverse=0
for l,v,w,u in product([10,20,40,80],range(1,16),range(1,16),[F(1,3),F(1,2),F(1)]):
 assert abs(F(l,v)/u-F(l,w)/u)<=3*l*abs(F(1,v)-F(1,w))
 inverse+=1
score=0
for a,b in product([None,0,10,60,120,999],repeat=2):
 f=lambda t:0 if t is None else math.exp(-t/120)
 bound=0 if a is b is None else 1 if a is None or b is None else min(1,abs(a-b)/120)
 assert abs(f(a)-f(b))<=bound+1e-14
 score+=1
counts=[]
for p in [48,192,768,3072]:
 x=2*(min(p//2,1000)+min(p//3,24));counts.append([p,x,2*p-x])
assert counts==[[48,80,16],[192,240,144],[768,816,720],[3072,2048,4096]]
print(json.dumps(dict(status='VERIFIED_SCOPED',cut_cases=cut,inverse_cases=inverse,score_cases=score,cut_bounds=counts,product_residents=48*2048)))
