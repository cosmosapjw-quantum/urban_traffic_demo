from fractions import Fraction as F
from itertools import product
import json
gap=0
for a,b,c,d in product([F(0),F(1,3),F(1,2),F(1)],repeat=4):
 if (a==0 and b>0) or (c==0 and d>0):continue
 A=(a*a+b*b+c*c+d*d)/4;J=(a*b+c*d)/2
 assert A-J==((a-b)**2+(c-d)**2)/4 and 0<=J<=A<=1
 gap+=1
bilinear=0
for p,q,r,s in product([F(i,4) for i in range(5)],repeat=4):
 assert r*s-p*q==(r-p)*(s+q)/2+(s-q)*(r+p)/2
 bilinear+=1
def brute(rs,ss,cs):
 def go(i,left):
  if i==len(rs):return 0
  best=go(i+1,left)
  for j,s in enumerate(ss):
   if rs[i]<=s and left[j]:
    z=list(left);z[j]-=1;best=max(best,1+go(i+1,tuple(z)))
  return best
 return go(0,tuple(cs))
seat=0
for n in range(4):
 for rs in product(range(4),repeat=n):
  for ss in [(),(0,),(1,2),(1,1),(0,2,3)]:
   for cs in product(range(3),repeat=len(ss)):
    cut=min([sum(cs),len(rs)]+[sum(r<=t for r in rs)+sum(c for s,c in zip(ss,cs) if s>t) for t in set(rs+ss)])
    left=list(sorted(rs));g=0
    for s,c in sorted(zip(ss,cs)):
     k=min(c,sum(r<=s for r in left));left=left[k:];g+=k
    assert cut==g==brute(rs,ss,cs)
    seat+=1
assert (F(1)+F(1))/4==F(1,2)
print(json.dumps(dict(status='VERIFIED_SCOPED',chain_gap_cases=gap,bilinear_cases=bilinear,suffix_cut_cases=seat,original_bus_fraction=str(F(8988060000,480000000000000)))))
