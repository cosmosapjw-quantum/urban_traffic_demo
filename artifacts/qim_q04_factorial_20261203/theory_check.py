from fractions import Fraction as F
from itertools import product
import json
counts={}
n=0
for y in product(range(-2,3),repeat=4):
 a,b,c,d=map(F,y);i=d-b-c+a
 assert (b-a)+(c-a)+i==d-a
 assert (b-a+i/2)+(c-a+i/2)==d-a
 n+=1
counts['factorial']=n
n=0
q=[F(i,4) for i in range(5)]
for p,r,x,y,u,v in product(q,repeat=6):
 old=[p*x,p*(1-x),(1-p)*y,(1-p)*(1-y)]
 new=[r*u,r*(1-u),(1-r)*v,(1-r)*(1-v)]
 assert sum(abs(a-b) for a,b in zip(old,new))/2<=abs(p-r)+r*abs(u-x)+(1-r)*abs(v-y)
 n+=1
counts['tv']=n
n=0
for a,b,c,d in product(q,repeat=4):
 if a>=1 or d>=1 or b*c >= (1-a)*(1-d):continue
 lo=c/(1-d); hi=(1-a)/b if b else lo+2
 z=(lo+hi)/2
 k=max(a+b*z,d+c/z)
 assert k<1
 for u,v in product(q,repeat=2):
  assert max(a*u+b*v,(c*u+d*v)/z)<=k*max(u,v/z)
  n+=1
counts['small_gain']=n
n=0
for x,y,k in product(range(21),range(21),range(6)):
 a,b=F(x,4),F(y,4); aa=min(a,k);bb=min(b,k)
 rnd=lambda z:(z+F(1,2)).numerator//(z+F(1,2)).denominator
 assert abs((rnd(bb)-rnd(aa))-(bb-aa))<=1
 n+=1
counts['quantized_difference']=n
print(json.dumps({'passed':True,'counts':counts},sort_keys=True))
