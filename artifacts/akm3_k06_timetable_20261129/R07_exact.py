from itertools import product,combinations
import json
n=0
for masses in product(range(4),repeat=3):
 for mask in product((0,1),repeat=3):
  valid=[m*e for m,e in zip(masses,mask)]
  for caps in product(range(4),repeat=4):
   u=min(sum(valid),*caps)
   best=max(sum(x) for x in product(*(range(v+1) for v in valid)) if sum(x)<=min(caps))
   rem=min(caps); chosen=[]
   for v in valid:
    x=min(v,rem);chosen.append(x);rem-=x
   assert sum(chosen)==best==u
   n+=1
top=0
for a in product(range(4),repeat=5):
 for k in range(6):
  assert sum(sorted(a,reverse=True)[:k])==max(sum(a[i] for i in q) for q in combinations(range(5),k))
  top+=1
assert 270+160<=20*32<846+160
assert 846+160<60*32
print(json.dumps({'chain_exhaustive_cases':n,'top_k_exhaustive_cases':top,'tight_clear_true_red_false':True,'strict_lag':True}))
