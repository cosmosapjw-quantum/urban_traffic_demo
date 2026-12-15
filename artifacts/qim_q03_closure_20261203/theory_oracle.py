#!/usr/bin/env python3
"""Independent exact finite oracle, never a production runtime."""
from fractions import Fraction as F
from itertools import product
import json

def tv(a,b): return sum(abs(x-y) for x,y in zip(a,b))/2

def tensor(q,s,t): return [x*y*z for x in q for y in s for z in t]

def repair(x):
    y=[r[:] for r in x]; caps=[F(4)]*3
    sums=[sum(r[j] for r in x) for j in range(3)]
    surplus=[max(F(0),s-c) for s,c in zip(sums,caps)]
    slack=[max(F(0),c-s) for s,c in zip(sums,caps)]
    freed=[F(0)]*2
    for j,u in enumerate(surplus):
        for i in range(2):
            take=min(u,max(F(0),y[i][j]-2))
            y[i][j]-=take; freed[i]+=take; u-=take
        assert u==0
    fills=0
    for i,r in enumerate(freed):
        for j in range(3):
            v=min(r,slack[j])
            if v: fills+=1
            y[i][j]+=v; r-=v; slack[j]-=v
        assert r==0
    return y,sum(surplus),fills

rows=[[F(v) for v in r] for r in product(range(1,5),repeat=3) if sum(r)==6]
feasible=[list(map(list,x)) for x in product(rows,repeat=2) if all(sum(r[j] for r in x)==4 for j in range(3))]
mode0=[F(1,2),F(1,3),F(1,6)]; mode1=[F(3,5),F(1,5),F(1,5)]
time0=[F(1,6),F(1,6),F(0),F(2,3)]; time1=[F(1,6),F(1,3),F(0),F(1,2)]
checked=0; maxerr=F(0); maxfill=0
for aa,bb in product(rows,repeat=2):
    x=[aa[:],bb[:]]; y,T,nfill=repair(x)
    l1=sum(abs(y[i][j]-x[i][j]) for i in range(2) for j in range(3))
    best=min(sum(abs(z[i][j]-x[i][j]) for i in range(2) for j in range(3)) for z in feasible)
    assert l1==best==2*T
    assert all(sum(r)==6 and all(v>0 for v in r) for r in y)
    assert all(sum(r[j] for r in y)<=4 for j in range(3))
    old=[]; proposal=[]; final=[]
    for i in range(2):
        q0=[F(1,3)]*3; q1=[v/6 for v in x[i]]; q2=[v/6 for v in y[i]]
        p=tensor(q0,mode0,time0); q=tensor(q1,mode1,time1); z=tensor(q2,mode1,time1)
        old += [v/2 for v in p]; proposal += [v/2 for v in q]; final += [v/2 for v in z]
        u=[j for j in range(3) if q0[j]!=q1[j]]
        cq0=[q0[j] for j in u]+[sum(q0[j] for j in range(3) if j not in u)]
        cq1=[q1[j] for j in u]+[sum(q1[j] for j in range(3) if j not in u)]
        dense=tv(p,q); sparse=tv(tensor(cq0,mode0,time0),tensor(cq1,mode1,time1))
        assert sparse==dense
        marg=[tv(q0,q1),tv(mode0,mode1),tv(time0,time1)]
        assert max(marg)<=dense<=1-(1-marg[0])*(1-marg[1])*(1-marg[2])
    assert tv(proposal,final)==T/12
    assert tv(old,final)<=min(1,tv(old,proposal)+T/12)
    checked+=1; maxfill=max(maxfill,nfill)
p=F(3,5); tilted=(p/16)/(p/16+1-p); relaxed=(p+tilted)/2
old=p*p+(1-p)**2; new=relaxed**2+(1-relaxed)**2
assert tilted==F(3,35) and relaxed==F(12,35) and new-old==F(36,1225)
print(json.dumps({'oracle':'exact Fraction enumeration, independent test only','matrices':checked,'feasible_comparators':len(feasible),'min_L1_pass':True,'product_sparse_dense_pass':True,'composed_T_over_A_pass':True,'partial_time_gap_included':True,'max_refill_cells':maxfill,'counterexample_increase':str(new-old)},sort_keys=True))
