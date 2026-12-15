from functools import lru_cache
from itertools import product
from fractions import Fraction
import json

def greedy(d,c):
    q=served=0
    for x,y in zip(d,c):
        q+=x
        f=min(q,y)
        q-=f;served+=f
    return served

def cut(d,c):
    return min(sum(d[:k])+sum(c[k:]) for k in range(len(c)+1))

def brute(d,c):
    arrivals=tuple(t for t,m in enumerate(d) for _ in range(m))
    @lru_cache(None)
    def visit(i,cap):
        if i==len(arrivals):return 0
        best=visit(i+1,cap)
        for j,n in enumerate(cap):
            if j>=arrivals[i] and n>0:
                x=list(cap);x[j]-=1
                best=max(best,1+visit(i+1,tuple(x)))
        return best
    return visit(0,tuple(c))

n=0
for d in product(range(3),repeat=3):
    for c in product(range(3),repeat=3):
        assert greedy(d,c)==cut(d,c)==brute(d,c)
        n+=1
top=0
for a in product(range(4),repeat=4):
    for k in range(5):
        from itertools import combinations
        assert sum(sorted(a,reverse=True)[:k])==max(sum(a[i] for i in s) for s in combinations(range(4),k))
        top+=1
assert Fraction(30000,960)==Fraction(125,4)
assert 24*40==960
assert 30000-960==29040
E={(79,45),(45,134),(134,221),(221,79)}
assert not any((v,u) in E for u,v in E)
print(json.dumps(dict(status="VERIFIED_SCOPED",suffix_brute_cut_cases=n,top_k_exchange_cases=top,seat_capacity=960,seat_deficit=29040,source_denominator=16000000000,reverse_edges=0)))
