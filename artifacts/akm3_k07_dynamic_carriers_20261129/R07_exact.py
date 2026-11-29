from itertools import product
import json
n=0
for w in range(1,25):
 for a in range(w+1):
  for b in range(a,w+1):
   p=set(range(b,w));l=set(range(a,b));d=set(range(a))
   for k in range(len(l)+1):
    m=set(sorted(l)[:k]);assert len(p|l|d)==w and not (p&l or p&d or l&d)
    assert len(p|(l-m)|(d|m))==w
    assert (len(d|m)==w)==(not p and not(l-m))
    n+=1
lag=0
for t,d,s,a in product(range(8),repeat=4):
 ready=max(s,t+max(1,d))+a;assert ready>t and ready>=s;lag+=1
print(json.dumps(dict(partition_checks=n,strict_parent_checks=lag)))
