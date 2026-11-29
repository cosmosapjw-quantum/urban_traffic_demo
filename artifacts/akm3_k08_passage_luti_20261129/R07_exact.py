import json,itertools
n=0
for w in range(1,25):
 for p,l,d in itertools.product(range(w+1),repeat=3):
  if p+l+d!=w:continue
  assert (l==w)==(p==d==0)
  n+=1
lag=0
for s,l,d,t in itertools.product(range(9),repeat=4):
 if s+l+d<=t:assert s<=t
 lag+=1
stock=0
for a,b,p,x,m in itertools.product(range(5),repeat=5):
 if x<=p and m<=a:
  assert (a-m)+(b+x+m)+(p-x)==a+b+p
  stock+=1
print(json.dumps(dict(full_span_partitions=n,causal_visibility=lag,stock_transfers=stock)))
