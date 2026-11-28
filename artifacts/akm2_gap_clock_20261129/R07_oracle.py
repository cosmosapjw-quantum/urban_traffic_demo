from fractions import Fraction as F
import json
count=0; max_delta=F(0)
for i in range(17):
 p=F(i,16)
 for j in range(16):
  e=F(j,16);x=(1-p)*e
  direct=(p*p/(1-x)**2+p*p/(1+x)**2)/2
  closed=p*p*(1+x*x)/(1-x*x)**2
  assert direct==closed and p*p<=direct<=1
  assert direct-p*p==p*p*x*x*(3-x*x)/(1-x*x)**2
  if 0<p<1 and e>0: assert direct>p*p
  max_delta=max(max_delta,direct-p*p);count+=1
for h in (F(1),F(1,2),F(1,4)):
 # Exact shared clock with entries at boundary 0 and 3s.
 due=[F(100),F(130)]
 times=[next(k*h for k in range(100) if 10*k*h>=d) for d in due]
 assert times==[10,13]
for n in range(1,17):
 m=F(n,16);birth=F(7)
 for k in range(n+1):
  sent=F(k,16)
  assert sent*birth+(m-sent)*birth==m*birth
assert (F(100,5)+F(100,15))/2==F(40,3)
print(json.dumps(dict(status="PASS",gap_cases=count,max_normalized_gap_increment=float(max_delta),free_flow_ready_s=[10,13],mixed_speed_mean_first_passage_s=str(F(40,3)),scope="exact rational finite grid and simple clock; no global proof")))
