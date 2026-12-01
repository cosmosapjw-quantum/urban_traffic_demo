# Independent Fraction headwise solver, using the historical Python allocator.
import json,sys,runpy,hashlib
from fractions import Fraction as F
old=runpy.run_path('tools/research/v03_weighted_fifo_junction_exact_20261121.py')
def run(c):
    w=list(map(F,c['w']));send=list(map(F,c['send']));supply=list(map(F,c['supply']))
    free=list(map(F,c['free']));space=list(map(F,c['space']));T=F(c['horizon'])
    hs=c['heads'];p=[0]*4;rem=[F(h[0]['mass']) for h in hs];t=F(0)
    rank=[F(0)]*4;mass=[F(0)]*2;birth=[F(0)]*2;length=[F(0)]*2
    digest=hashlib.sha256();n=rows=0
    def hu(v):digest.update(int(v).to_bytes(8,'little'))
    def hf(v):
        digest.update(v.numerator.to_bytes(16,'little',signed=True))
        digest.update(v.denominator.to_bytes(16,'little',signed=True))
    while t<T:
        d=[F(0)]*4;beta=[[F(1),F(0)] for _ in range(4)];gamma=[[F(0),F(0)] for _ in range(4)];future=[]
        for i in range(4):
            if p[i]==len(hs[i]):continue
            h=hs[i][p[i]];s=h['sig']
            if s[3]>t:future.append(F(s[3]));continue
            beta[i]=[F(s[0],2),1-F(s[0],2)];gamma[i]=[beta[i][j]*s[j+1] for j in range(2)]
            d[i]=send[i]
        c_j=[supply[j] if free[j]>0 and space[j]>0 else F(0) for j in range(2)]
        v=old['solve'](w,d,beta,c_j)['flow']
        if not any(v):
            if future and min(future)<T:t=min(future);continue
            break
        dm=[sum(beta[i][j]*v[i] for i in range(4)) for j in range(2)]
        ds=[sum(gamma[i][j]*v[i] for i in range(4)) for j in range(2)]
        h=min([T-t]+[f-t for f in future]+[rem[i]/v[i] for i in range(4) if v[i]>0]+[free[j]/dm[j] for j in range(2) if dm[j]>0]+[space[j]/ds[j] for j in range(2) if ds[j]>0])
        assert h>0
        for i in range(4):
            if not v[i]:continue
            head=hs[i][p[i]];m=v[i]*h
            for j in range(2):
                z=m*beta[i][j]
                if z==0:continue
                for u in (i,p[i],j,head['sig'][j+1],head['birth'][j]):hu(u)
                for u in (t,t+h,z,z*head['birth'][j]):hf(u)
                rows+=1;mass[j]+=z;birth[j]+=z*head['birth'][j];length[j]+=z*head['sig'][j+1]
            rem[i]-=m;rank[i]+=m
            if rem[i]==0:
                p[i]+=1
                if p[i]<len(hs[i]):rem[i]=F(hs[i][p[i]]['mass'])
        for j in range(2):
            free[j]-=dm[j]*h;space[j]-=ds[j]*h
            assert free[j]>=0 and space[j]>=0
        t+=h;n+=1
    return dict(name=c['name'],end_rank=list(map(str,rank)),free=list(map(str,free)),space=list(map(str,space)),end_clock=str(t),mass=list(map(str,mass)),birth=list(map(str,birth)),length=list(map(str,length)),stream_sha256=digest.hexdigest(),explicit_intervals=n,explicit_rows=rows)
print(json.dumps([run(c) for c in json.load(open(sys.argv[1]))],indent=2))
