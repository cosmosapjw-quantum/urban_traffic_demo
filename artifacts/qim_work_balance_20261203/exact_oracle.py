"""Independent finite integer audit; dense enumeration, not production."""
from itertools import product
import json
rows=[p for p in product(range(1,5),repeat=3) if sum(p)==6]
feasible=[(u,v) for u,v in product(rows,repeat=2) if all(u[j]+v[j]==4 for j in range(3))]
# The optimal integer set includes a positive minimizer from the construction.
def f(x):
    y=[list(r) for r in x]; delta=[sum(r[j] for r in x)-4 for j in range(3)]
    freed=[0,0]; t=sum(max(k,0) for k in delta); adds=0
    for j,d in enumerate(delta):
        for i in range(2):
            q=min(max(d,0),max(0,y[i][j]-2));y[i][j]-=q;freed[i]+=q;d-=q
        assert d<=0
    r=sum(v>0 for v in freed); deficits=sum(d<0 for d in delta)
    for i in range(2):
        for j in range(3):
            if delta[j]>=0: continue
            q=min(freed[i],-delta[j]);y[i][j]+=q;freed[i]-=q;delta[j]+=q
            adds+=q>0
    assert freed==[0,0] and all(sum(row)==6 for row in y)
    assert all(sum(row[j] for row in y)==4 for j in range(3)) and min(map(min,y))>0
    dist=lambda z:sum(abs(x[i][j]-z[i][j]) for i in range(2) for j in range(3))
    assert dist(y)==2*t==min(map(dist,feasible))
    assert adds<=max(0,r+deficits-1)
    return t
ts=[f(x) for x in product(rows,repeat=2)]
print(json.dumps(dict(cases=len(ts),feasible=len(feasible),nontrivial=sum(t>0 for t in ts),max_moved=max(ts))))
