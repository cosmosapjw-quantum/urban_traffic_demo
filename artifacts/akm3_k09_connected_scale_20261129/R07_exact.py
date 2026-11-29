import itertools,json
n=0
for a,b,r in itertools.product(range(8),repeat=3):
 for x in range(min(a,r)+1):
  y=min(b,r-x)
  assert x+y<=r and (a-x)+(b-y)+x+y==a+b
  n+=1
m=0
for flags in itertools.product(range(4),repeat=5):
 for r in range(4):
  full=[i for i,f in enumerate(flags) if f==r]
  indexed=sorted(i for i,f in enumerate(flags) if f==r)
  assert full==indexed
  m+=1
print(json.dumps(dict(shared_receiver_cases=n,ordered_index_cases=m)))
