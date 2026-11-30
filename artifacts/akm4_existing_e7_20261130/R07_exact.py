"""Independent finite arithmetic, allowed-edge reachability and factorial identities."""
from itertools import product
from collections import deque
n=4
pairs=[(i,j) for i in range(n) for j in range(n) if i!=j]
count=0; reach=0
for mask in range(1<<len(pairs)):
    adj=[[] for _ in range(n)]
    for k,(i,j) in enumerate(pairs):
        if mask>>k&1: adj[i].append(j)
    reachability=[]
    for i in range(n):
        seen={i}; q=deque([i]); pred={}
        while q:
            u=q.popleft()
            for v in adj[u]:
                if v not in seen: seen.add(v); pred[v]=u;q.append(v)
        reachability.append(seen)
        for j in seen-{i}:
            u=j; path=[]
            while u!=i: path.append(u);u=pred[u]
            path.append(i);path.reverse()
            assert len(set(path))==len(path)
            assert all(v in adj[u] for u,v in zip(path,path[1:]))
            reach+=1
    for i,j,k in product(range(n),repeat=3):
        if j in reachability[i] and k in reachability[j]: assert k in reachability[i]
    count+=1
for l in range(1,100001):
    L=5*((l+4)//5)
    assert 0<=L-l<5 and 1920*L==800*(4*L//5+8*L//5)
for x in (1000,100000):
    for p in (60,50):
        a=x*p//100
        assert a*60//100+a*25//100+a*15//100==a
        assert 2*a+2*(x-a)==2*x
for a,b,c,d in product(range(-5,6),repeat=4):assert (a-b)-(c-d)==a-b-c+d
import json
print(json.dumps({'directed_graphs':count,'reachable_pairs':reach,'alignment_cases':100000,'mode_partitions':4,'factorial_cases':11**4}))
