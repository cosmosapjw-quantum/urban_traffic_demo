from fractions import Fraction as F
from itertools import product
import json
def run(f,b,c,src,sink):
    K=[c*(x+y) for x,y in zip(f,b)]
    k=len(f);h=[[0] for _ in range(k+1)]
    at=lambda i,t:h[i][t] if t>0 else 0
    for t,(s,d) in enumerate(zip(src,sink),1):
        z=[min(c,s,K[0]+at(1,t-b[0])-h[0][-1])]
        for i in range(1,k):
            z.append(min(c,at(i-1,t-f[i-1])-h[i][-1],K[i]+at(i+1,t-b[i])-h[i][-1]))
        z.append(min(c,d,at(k-1,t-f[-1])-h[k][-1]))
        assert min(z)>=0
        for i,x in enumerate(z):h[i].append(h[i][-1]+x)
        for i in range(k):
            assert 0<=h[i][-1]-h[i+1][-1]<=K[i]
            assert h[i+1][-1]<=at(i,t-f[i])
            assert h[i][-1]<=K[i]+at(i+1,t-b[i])
    for i in range(1,k):
        for t in range(len(src)+1):
            assert h[i][t]==min(at(0,t-sum(f[:i])),at(k,t-sum(b[i:]))+sum(K[i:]))
    return h[0],h[-1]
cases=0;jam=0
for a,b in product(range(64),repeat=2):
    src=[2*((a>>(j%6))&1) for j in range(30)]
    sink=[2*((b>>(j%6))&1) for j in range(30)]
    x=run([3],[6],2,src,sink)
    assert x==run([1,2],[2,4],2,src,sink)==run([1,1,1],[2,2,2],2,src,sink)
    cases+=1
    jam+=any(u-v==18 for u,v in zip(*x))
fv=0
for i,j,k in product(range(11),repeat=3):
    l,m,r=map(lambda x:F(x,10),(i,j,k))
    C=F(10,3)
    flux=lambda a,b:min(10*a,C,5*(1-b))
    for dt_dx in [F(1,10),F(1,20),F(1,40)]:
        y=m+dt_dx*(flux(l,m)-flux(m,r))
        assert 0<=y<=1
        fv+=1
print(json.dumps(dict(status="VERIFIED_SCOPED",calendar_pairs=cases,full_storage_pairs=jam,chain_cases=cases*3,finite_volume_cone_cases=fv,ceil_counterexample=[3,4],shock_speed=str((F(1)-2)/(F(4,5)-F(1,5)))),indent=2))
