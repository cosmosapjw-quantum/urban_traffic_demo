"""Independent finite oracle for R05: exact rationals and directed f64 bounds.
This is an explicit proof/test oracle, not a MetroFlow runtime path.
"""
import bisect, json, math, random, struct
from fractions import Fraction as F
U=lambda x: math.nextafter(x,math.inf)
D=lambda x: math.nextafter(x,-math.inf)
u=2.0**-53;eta=math.ulp(0.0);EPS=1e-6

def bounds(ts,q,k):
 T=U(ts[-1]-ts[0]);e1=U(U(u*T)+eta);dm=U(T+e1)
 e2=U(U(u*U(q*dm))+eta);pm=U(U(q*dm)+e2)
 e3=U(U(u*U(pm+k))+eta);am=U(U(pm+k)+e3)
 e4=U(U(u*U(am+EPS))+eta);bc=U(U(U(q*e1)+e2)+e3);B=U(bc+e4)
 ss=[];delta=0.0
 for j,t in enumerate(ts):
  p=q*t;s=float(j)-p;lo=D(float(j)-U(p));hi=U(float(j)-D(p))
  delta=max(delta,U(s-lo),U(hi-s));ss.append(0.0 if s==0 else s)
 R=U(B+U(2.0*delta));e5=U(U(u*U(len(ts)+am))+eta);Rv=U(U(bc+e5)+U(2.0*delta))
 if not all(map(math.isfinite,ss+[B,R,Rv])):return None
 return ss,B,R,Rv

def pair(ts,q,k,a,b):
 d=ts[b]-ts[a];p=q*d;cap=p+k;lim=cap+EPS;n=float(b-a+1)
 return n>lim,n-cap,lim,cap

def check(ts,q,k):
 if not ts:return 0,0,0
 bs=bounds(ts,q,k)
 if bs is None:return 0,0,1
 ss,B,R,Rv=bs;cm=D(D(1.0-k)-EPS);cp=U(U(1.0-k)-EPS);c0=U(1.0-k)
 direct=0;best_ref=0.0;count=0;best=0.0;amb=0;checked=0;max_eval=0
 for b in range(len(ts)):
  L=D(D(ss[b]+cm)-R);H=U(U(ss[b]+cp)+R)
  cb=0
  for a in range(b+1):
   v,x,lim,cap=pair(ts,q,k,a,b)
   direct+=int(v)
   if v:best_ref=max(best_ref,x)
   exact_lim=F(q)*(F(ts[b])-F(ts[a]))+F(k)+F(EPS)
   assert abs(F(lim)-exact_lim)<=F(B),(ts,q,k,a,b,'B')
   approx=F(ss[b])-F(ss[a])+1-F(k)-F(EPS)
   assert abs(F(b-a+1)-F(lim)-approx)<=F(R),'margin'
   approx_excess=F(ss[b])-F(ss[a])+1-F(k)
   assert abs(F(x)-approx_excess)<=F(Rv),'excess'
   if ss[a]<L:
    assert v,'false violation';cb+=1
   elif ss[a]>=H:assert not v,'false safe'
   else:
    amb+=1;cb+=int(v)
    if v:best=max(best,x)
   checked+=1
  count+=cb
  if cb:
   amin=min(range(b+1),key=lambda j:ss[j]);v,x,_,_=pair(ts,q,k,amin,b);max_eval+=1
   if v:best=max(best,x)
   Q=U(U(U(ss[b]+c0)+Rv)-best)
   for a in range(b+1):
    if ss[a]<Q:
     v,x,_,_=pair(ts,q,k,a,b);max_eval+=1
     if v:best=max(best,x)
  assert count==direct
  assert struct.pack('d',best)==struct.pack('d',best_ref),(ts,q,k,b,best,best_ref)
 return checked,amb,max_eval

rng=random.Random(20261204)
streams=[([],1.,1.),([0.],0.,0.),([0.,0.,0.],1.,1.),([0.,.25,1.,1.25],1.,1.)]
for t in [1-EPS,math.nextafter(1-EPS,0.),math.nextafter(1-EPS,math.inf)]:streams.append(([0.,t],1.,1.))
for _ in range(800):
 n=rng.randrange(1,34);base=rng.choice([0.,.1,24008.433656517882,1e12,1e100])
 q=rng.choice([0.,1.,.3,.9452214196324349,2.**-500,2.**100])
 step=rng.choice([0.,.25,1.,1e-6,max(math.ulp(base),eta)])
 ts=sorted(base+step*rng.randrange(0,100) for j in range(n));k=float(rng.randrange(0,5))
 streams.append((ts,q,k))
tot=[0,0,0]
for ts,q,k in streams:
 r=check(ts,q,k);tot=[a+b for a,b in zip(tot,r)]
print(json.dumps({'status':'PASS_FINITE','streams':len(streams),'exact_rational_pair_checks':tot[0],'ambiguous_classification_pairs':tot[1],'maximum_pair_evaluations':tot[2],'seed':20261204,'scope':'binary64 threshold/count/worst equality, not universal theorem or production validation'}))
