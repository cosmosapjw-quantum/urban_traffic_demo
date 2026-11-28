"""Exact finite assertions, independent of Rust; not a global theorem substitute."""
from fractions import Fraction as F
from itertools import product
import cmath,math,json

def mean(x):return sum(x)/len(x)
def moments(h,v,mode):
 w=v[1:]+v[:1] if mode=="O" else [mean(v)]*len(v)
 d=[a-b for a,b in zip(w,v)]
 g=mean(h)
 C=mean([(a-g)*b for a,b in zip(h,d)])
 S=mean([(a-g)**2 for a in h])
 nu=F(4,5)*mean([(F(5)/(5+x))**2 for x in h])
 dn=F(4,5)*mean([-50*y/(x+5)**3 for x,y in zip(h,d)])
 # equivalent denominator h+5, exact arithmetic
 return S,2*C,nu,dn
examples=[([12,8,12,8],[3,2,3,2]),([12,12,8,8],[3,3,2,2]),([12,8,12,8],[2,3,2,3])]
witness=[]
for h,v in examples:
 h=list(map(F,h));v=list(map(F,v))
 witness.append([list(map(str,moments(h,v,m))) for m in ["O","A"]])
assert [x[0][1] for x in witness]==["-4","-2","4"]
assert witness[0][0][3]==str(2*F(witness[1][0][3]))
assert witness[0][1]==witness[1][1]
tau,T,s0,U=F(3,4),F(4),F(2),F(6)
def euler(y,dt,mode):
 h,v=y
 w=v[1:]+v[:1] if mode=="O" else [mean(v)]*len(v)
 return ([a+dt*(b-c) for a,b,c in zip(h,w,v)],[(1-dt/tau)*b+(dt/tau)*min(U,a/T) for a,b in zip(h,v)])
def check(y,g):
 h,v=y
 assert sum(h)==g and all(0<=b<=U and a>=s0*b for a,b in zip(h,v))
count=0
for speeds in product(map(F,[0,1,3,6]),repeat=3):
 for slacks in product(map(F,[0,1,10]),repeat=3):
  y=([s0*v+s for v,s in zip(speeds,slacks)],list(speeds));g=sum(y[0])
  for dt in [F(1,8),F(1,2),tau]:
   for mode in ["O","A"]:
    p=euler(y,dt,mode);q=euler(p,dt,mode);r=tuple([(x+z)/2 for x,z in zip(a,b)] for a,b in zip(y,q))
    for state in [p,q,r]:check(state,g)
    count+=1
# Exact discriminant identity checked as rational cos c, no trig needed.
disc=0
for r,c in product([F(1,8),F(1,4),F(1,2),F(3,4),F(1),F(2)],[F(k,8) for k in range(-8,8)]):
 A=1-4*r*(1-c);B2=16*r*r*(1-c*c)
 assert (2-A)**2-A*A-B2==16*r*(1-c)*(1-r*(1+c))
 disc+=1
# Independent complex-root numerical mode signs including threshold-excluding test cases.
spectral=0
for N in [3,4,8,16,32,64]:
 for j in range(1,N):
  k=2*math.pi*j/N
  for r in [.125,.25,.5,.75,1.25]:
   z=(-1+cmath.sqrt(1+4*r*(cmath.exp(1j*k)-1)))/(8*r)
   target=1-r*(1+math.cos(k))
   if abs(target)>1e-12:assert (z.real<0)==(target>0)
   spectral+=1
print(json.dumps(dict(status="VERIFIED_SCOPED",exact_cone_cases=count,exact_discriminant_cases=disc,numeric_spectral_cases=spectral,witness=witness,scope="rational finite grid, analytic ODE proof separate")))
