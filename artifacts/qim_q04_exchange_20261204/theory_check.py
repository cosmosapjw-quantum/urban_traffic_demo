from itertools import product
from fractions import Fraction as F
import json
n=0
for R0,R1,a0,a1,b0,b1 in product(range(3),repeat=6):
 for x0,y0,x1,y1 in product(range(3),repeat=4):
  if not (x0<=a0 and x1<=a1 and y0<=b0 and y1<=b1 and x0+y0<=R0 and x1+y1<=R1):continue
  maxh=min(x0,a1-x1,R1-x1-y1)
  for h in range(3):
   good=0<=x0-h<=a0 and 0<=x1+h<=a1 and x0-h+y0<=R0 and x1+h+y1<=R1
   assert good==(h<=maxh)
   if good:
    assert (x0-h)+(x1+h)==x0+x1
    assert 7*((x0-h)+(x1+h)+y0+y1)==7*(x0+x1+y0+y1)
    assert 3*(x0-h)+5*(x1+h)-3*x0-5*x1==2*h
   n+=1
reg=0
for true in product(range(4),repeat=3):
 for err in product((-1,0,1),repeat=3):
  y=[a+b for a,b in zip(true,err)]
  i=min(range(3),key=lambda i:(y[i],i))
  assert true[i]-min(true)<=2
  reg+=1
responses=0
for y0,j25,j50,s25,s50,joint in product(range(3),repeat=6):
 assert 50*(F(j50-y0,50)-F(j25-y0,25))==j50-2*j25+y0
 assert (j50-y0)+(s50-y0)+(joint-j50-s50+y0)==joint-y0
 responses+=1
print(json.dumps(dict(passed=True,exchange_cases=n,regret_cases=reg,response_cases=responses)))
