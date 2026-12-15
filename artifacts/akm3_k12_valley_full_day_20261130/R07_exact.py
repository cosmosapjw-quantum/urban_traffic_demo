import itertools,json
n=0
for cur,j,phase,ride,future,ready in itertools.product(range(3),range(2),('Done','On','Egress','Waiting'),range(2),(False,True),(False,True)):
 if (cur==2)!=(phase=='Done'):continue
 if phase!='Waiting' and (ride or ready):continue
 bins=[j<cur,j>cur and future,j>cur and not future,j==cur and phase=='On',j==cur and phase=='Egress',j==cur and phase=='Waiting' and ride>0,j==cur and phase=='Waiting' and ride==0 and future,j==cur and phase=='Waiting' and ride==0 and not future and ready,j==cur and phase=='Waiting' and ride==0 and not future and not ready]
 assert sum(bins)==1
 n+=1
part=0
for w in range(1,65):
 for a in range(w+1):
  for b in range(w-a+1):
   c=w-a-b
   assert a+b+c==w
   part+=1
print(json.dumps(dict(category_cases=n,rank_partitions=part)))
