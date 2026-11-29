import itertools,json
n=0
for m,start,j in itertools.product(range(1,13),range(24),range(37)):
 a=list(range(m));b=a.copy();v=99
 for k in range(1,j+1):a[(start+k)%m]=v
 if j>=m:b=[v]*m
 else:
  for k in range(1,j+1):b[(start+k)%m]=v
 assert a==b;n+=1
def s(x):return (x^128)-256 if (x^128)>=128 else x^128
m=0
for a,b in itertools.product(range(256),repeat=2):
 assert (a>b)==(s(a)>s(b));assert min(a,b)==(b if s(a)>s(b) else a);m+=1
print(json.dumps(dict(ring_cases=n,unsigned_compare_cases=m)))
