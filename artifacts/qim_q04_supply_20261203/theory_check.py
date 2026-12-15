from fractions import Fraction as F
from itertools import product
import json
n=0;sat=0
for a,b,g,h in product(range(1,4),range(1,4),range(3),range(3)):
 j=a+b;jp=j+g+h
 for x,y in product(range(1,2*j),repeat=2):
  w=[[F(x,2),F(2*j-x,2)],[F(y,2),F(2*j-y,2)]]
  wp=[[r[0]+g,r[1]+h] for r in w]
  for row,rowp in zip(w,wp):
   assert sum(rowp)==jp and all(t>0 for t in rowp)
   tv=sum(abs(u/j-v/jp) for u,v in zip(row,rowp))/2
   assert tv<=F(g+h,jp)
  for p in (F(1,4),F(1,2),F(3,4)):
   for demand in (1,j,jp,jp+1):
    W,Wp=min(demand,j),min(demand,jp)
    T=sum(max(0,F(W,j)*(p*w[0][k]+(1-p)*w[1][k])-s) for k,s in enumerate((a,b)))
    Tp=sum(max(0,F(Wp,jp)*(p*wp[0][k]+(1-p)*wp[1][k])-s) for k,s in enumerate((a+g,b+h)))
    assert Tp<=F(Wp*j,jp*W)*T
    if demand>=jp:assert Tp==T;sat+=1
    n+=1
    # stock-proportional freight
    assert (abs(F(a,j)-F(a+g,jp))+abs(F(b,j)-F(b+h,jp)))/2<=F(g+h,jp)
greedy=0
for cap in product(range(3),repeat=3):
 for scores in product(range(3),repeat=3):
  for m in range(sum(cap)+1):
   left=m;out=[0]*3
   for i in sorted(range(3),key=lambda i:(-scores[i],i)):
    out[i]=min(cap[i],left);left-=out[i]
   best=max(sum(x*s for x,s in zip(xs,scores)) for xs in product(*(range(c+1) for c in cap)) if sum(xs)==m)
   assert sum(x*s for x,s in zip(out,scores))==best
   greedy+=1
print(json.dumps(dict(passed=True,capacity_cases=n,saturated_cases=sat,greedy_cases=greedy)))
