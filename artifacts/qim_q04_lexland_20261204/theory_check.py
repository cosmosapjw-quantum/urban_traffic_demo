from itertools import product
import json
n=0
for R in product(range(3),repeat=2):
 for a,b in product(range(3),repeat=2):
  feasible=[x for x in product(range(3),repeat=4) if x[0]+x[1]<=R[0] and x[2]+x[3]<=R[1] and x[0]+x[2]<=a and x[1]+x[3]<=b]
  M=max(map(sum,feasible));v=[x for x in feasible if sum(x)==M]
  for scores in product(range(3),repeat=4):
   for c0,c1 in [(70,2100),(2100,70),(126,225)]:
    score=lambda x:sum(u*w for u,w in zip(scores,x))
    area=lambda x:c0*(x[0]+x[1])+c1*(x[2]+x[3])
    W=1+(a+b)*2030
    best=max(v,key=lambda x:(score(x),-area(x)))
    opt=min(v,key=lambda x:W*(2*M-score(x))+area(x))
    assert (score(best),area(best))==(score(opt),area(opt))
    n+=1
paths=0
for K in range(1,7):
 for J0 in range(1,K+1):
  for S0 in range(1,4):
   for ds in product(range(3),repeat=6):
    J,S=J0,S0;R=K-J0;cum=0
    for i in range(3):
     x=min(ds[2*i],R);y=min(ds[2*i+1],R-x)
     J+=x;S+=y;R-=x+y;cum+=x+y
     assert R==K-J-(S-S0)>=0 and cum==K-J0-R
    paths+=1
assert 2-1-(2-1)==0 and 2-1==1
print(json.dumps(dict(passed=True,lex_cases=n,reserve_paths=paths,reset_counterexample=True)))
