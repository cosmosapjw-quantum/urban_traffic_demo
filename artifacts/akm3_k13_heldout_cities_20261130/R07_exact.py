from fractions import Fraction as F
import itertools,json,hashlib
from pathlib import Path
root=Path('artifacts/akm3_k11_original_preflight_20261130/manifests')
rows=[]
for f in sorted(root.glob('*.dt10.json')):
 m=json.loads(f.read_text());c=m['calendar'];h=sum(int(x[1]) for x in c['homes']);assert h==100000
 n=0;s=0
 for t in c['targets']:
  assert sum(int(x[1]) for x in t[6])==int(t[4])==40000
  for _,hm,_ in c['homes']:
   for _,dm in t[6]:
    z=int(t[3])*int(hm)*int(dm)
    if z:n+=1;s+=z;assert z*12%5==z*3%5==0
 assert F(2*s,16000000000)==F(sum(int(t[3]) for t in c['targets']),2)
 rows.append(dict(case=f.name,sha256=hashlib.sha256(f.read_bytes()).hexdigest(),positive=n,calendar=6*n+len(c['freight']),person_legs=[str(F(2*s,16000000000)*v) for v in (F(12,5),F(1),F(3,5))]))
a=0
for d in range(1,65):
 for s in range(1,d+1):
  for c in range(s+1):
   assert F(s,d)*F(c,s)==F(c,d);a+=1
b=0
for f,g,m,c in itertools.product(range(1,9),range(1,9),range(1,41),range(1,6)):
 k=min(c,m//(f+g))*(f+g);assert k<=m;b+=1
print(json.dumps(dict(sources=rows,ratio_cases=a,law_cases=b),indent=2))
