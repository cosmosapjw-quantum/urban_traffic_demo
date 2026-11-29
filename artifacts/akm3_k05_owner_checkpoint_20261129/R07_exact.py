from itertools import product
import json
checks=0
for n in range(1,17):
 for a in range(n):
  for b in range(a+1,n+1):
   for k in range(b-a+1):
    seq=list(range(a,b))
    assert seq[:k]+seq[k:]==seq
    for w in (5,8,10):
     assert k*w+(b-a-k)*w==(b-a)*w
     checks+=1
ready=0
for p,s,d in product(range(8),repeat=3):
 t=max(s,p+d,p+1)
 assert t>p and t>=p+d and t>=s
 ready+=1
assert [0,1][:1]!=[1,0][:1] and sorted([0,1])==sorted([1,0])
print(json.dumps(dict(split_weight_checks=checks,readiness_checks=ready,moment_counterexample=True)))
