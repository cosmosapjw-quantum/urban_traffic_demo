from fractions import Fraction as F
from itertools import product
import json
counts={}
n=0
for x in product(range(-1,2),repeat=8):
 y=[x[:4],x[4:]];w=[F(1,3),F(2,3)]
 I=lambda z:z[3]-z[2]-z[1]+z[0]
 assert I([sum(w[k]*y[k][j] for k in range(2)) for j in range(4)])==sum(w[k]*I(y[k]) for k in range(2))
 n+=1
counts['cumulative_contrast']=n
n=0
q=[F(i,4) for i in range(5)]
for r,s,*p in product(q,repeat=8):
 a,b=r,s
 for x,y in zip(p[::2],p[1::2]):a=(a+x)/2;b=(b+y)/2
 aa=r/8+sum(p[2*j]/2**(3-j) for j in range(3))
 assert a==aa
 assert abs(a-b)<=abs(r-s)/8+sum(abs(p[2*j]-p[2*j+1])/2**(3-j) for j in range(3))
 n+=1
counts['rate_memory']=n
n=0
for a,b,c,d in product(range(6),repeat=4):
 p=a+b;q=c+d
 if not p or not q:continue
 tv=(abs(F(a,p)-F(c,q))+abs(F(b,p)-F(d,q)))/2
 assert tv<=1-F(min(a,c)+min(b,d),max(p,q))
 n+=1
counts['growth_overlap']=n
n=0
rnd=lambda z:(z+F(1,2)).numerator//(z+F(1,2)).denominator
for p,p1,r,r1 in product(range(1,21),range(1,21),[F(1,8),F(1,4),F(3,8)],[F(1,8),F(1,4),F(3,8)]):
 k,k1=40-p,40-p1
 x,y=min(p*r,k),min(p1*r1,k1)
 assert abs(rnd(x)-rnd(y))<=max(F(3,8)*abs(p-p1)+min(p,p1)*abs(r-r1),abs(p-p1))+1
 n+=1
counts['quota_bound']=n
print(json.dumps({'passed':True,'counts':counts},sort_keys=True))
