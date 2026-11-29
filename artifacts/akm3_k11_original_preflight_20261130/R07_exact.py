import itertools,json
count=0
for w in range(1,33):
 for a in range(w+1):
  for b in range(w-a+1):
   c=w-a-b
   assert a+b+c==w
   for x in (0,b):assert a+(b-x)+(c+x)==w
   count+=1
laws=0
for f,b,M,C in itertools.product(range(1,9),range(1,9),range(1,41),range(1,6)):
 c=min(C,M//(f+b))
 if c:
  k=c*(f+b);assert k<=M and c<=C;laws+=1
print(json.dumps(dict(rank_partitions=count,projected_laws=laws)))
