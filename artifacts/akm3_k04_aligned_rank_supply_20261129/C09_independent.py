"""Independent exact FV and full-history marked rank network oracle. Not runtime."""
from collections import Counter, deque
from fractions import Fraction as F
import hashlib
import json
import struct
import sys
from pathlib import Path

def mark(x):
    return tuple(x[k] for k in ("birth", "route", "class", "speed"))

def factor(m):
    return (8,5)[m[2]]

def mv(m):
    return dict(zip(("birth","route","class","speed"),m))

def rows(q):
    return (sum(r for m,r in q),sum(r*factor(m) for m,r in q),sum(r*factor(m)*m[0] for m,r in q))

def append(q,m,r):
    if q and q[-1][0]==m:
        q[-1]=(m,q[-1][1]+r)
    else:
        q.append((m,r))

def take(q,r):
    m,a=q.popleft()
    assert 0<r<=a
    if r<a:
        q.appendleft((m,a-r))
    return m

def replay(run):
    case,k,step=run["case"],run["segments"],run["step_ticks"]
    pulse=case=="pulse"; merge=case.startswith("merge"); diverge=case.startswith("diverge")
    lens=[100] if pulse else [100,150,80]
    n=len(lens)*k; nl=len(lens); horizon=(60 if pulse else 900)*32
    stride=(5 if pulse else 20)*32
    f=[L*32//(10*k*step) for L in lens for _ in range(k)]
    b=[2*x for x in f]; C=200*step; K=[C*(x+y) for x,y in zip(f,b)]
    A=[[0] for _ in range(n)]; B=[[0] for _ in range(n)]
    q=[deque() for _ in range(n)]; pending=[deque() for _ in lens]
    p=run["physical"]; sample={s["tick"]:s for s in p["snapshots"]}
    released=Counter(); completed=Counter(); hash_=hashlib.sha256(); events=0
    R=M=RB=CR=CM=CB=PR=PM=PB=AGE=0
    occ=[0]*n; count=[0]*n; births=[0]*n
    maxocc=[0]*nl; maxelig=[0]*nl; minvac=[1920*L for L in lens]
    maxrecv=[0]*nl; maxcount=[0]*nl; maxrows=0
    checks=0; prefix_checks=0
    def event(end,j,side,m,r):
        nonlocal events
        hash_.update(struct.pack("<8Q",end,j,side,*m,r));events+=1
    def at(h,t):
        return h[t] if t>0 else 0
    def observe(s):
        nonlocal checks
        end=s*step
        if end not in sample:return
        actual=dict(tick=end,released_rank=R,completed_rank=CR,pending_rank=PR,resident_rank=sum(occ),
            released_count=M,completed_count=CM,pending_count=PM,resident_count=sum(count),
            released_birth=RB,completed_birth=CB,pending_birth=PB,resident_birth=sum(births),
            boundary=[dict(a=A[j*k][s],b=B[(j+1)*k-1][s]) for j in range(nl)],
            eligible=[at(A[j*k],s-f[j*k]*k)-B[(j+1)*k-1][s] for j in range(nl)],
            vacancy=[1920*L+at(B[(j+1)*k-1],s-b[j*k]*k)-A[j*k][s] for j,L in enumerate(lens)])
        assert actual==sample[end], (case,k,step,end)
        assert all(rows(q[i])==(occ[i],count[i],births[i]) for i in range(n))
        assert tuple(sum(rows(x)[i] for x in pending) for i in range(3))==(PR,PM,PB)
        checks+=1
    observe(0)
    nominal=(19200 if pulse else 2880)*step
    for s in range(horizon//step):
        t=s*step;end=t+step
        # Reconstruct the original G05 release calendar independently.
        if t%2==0:
            calendar=[]
            if pulse and t in (0,96):
                calendar=[((t//2,0,0,v),1200) for v in (5,15)]
            elif not pulse and t%32==0 and t<9600:
                calendar=[((t//2,route,cl,v),240*(5 if cl==0 else 8))
                    for route in (0,1) for cl,v in ((0,5),(0,15),(1,7),(1,13))]
            for m,r in calendar:
                c=r*factor(m); z=c*m[0]
                R+=r;M+=c;RB+=z;PR+=r;PM+=c;PB+=z
                released[m]+=r;append(pending[m[1] if merge else 0],m,r)
        d=[min(C,at(A[i],s+1-f[i])-B[i][s]) for i in range(n)]
        v=[min(C,K[i]+at(B[i],s+1-b[i])-A[i][s]) for i in range(n)]
        assert min(d+v)>=0
        outgoing=[0]*n;incoming=[0]*n;transfers=[[] for _ in range(n)]
        sc=[840*step if case=="merge_incident" and j==2 and 3840<=t<6400 else nominal for j in range(nl)]
        rc=[nominal]*nl
        for i in range(n-1,-1,-1):
            j=i//k;physical=i%k==k-1
            while d[i]:
                m,r=q[i][0];g=factor(m)
                dest=i+1 if not physical else (2*k if merge and j<2 else ((m[1]+1)*k if diverge and j==0 else None))
                if physical and case=="diverge_red" and j==0 and m[1]==1 and 3840<=t<6400:break
                r=min(r,d[i])
                if physical:r=min(r,sc[j]//g)
                if dest is not None:
                    r=min(r,v[dest])
                    if physical:r=min(r,rc[dest//k]//g)
                if not r:break
                assert take(q[i],r)==m
                d[i]-=r;outgoing[i]+=r
                c=r*g;z=c*m[0];occ[i]-=r;count[i]-=c;births[i]-=z
                if physical:
                    sc[j]-=c;event(end,j,1,m,r)
                if dest is not None:
                    v[dest]-=r;incoming[dest]+=r;transfers[dest].append((m,r))
                    if physical:
                        rc[dest//k]-=c;event(end,dest//k,0,m,r)
                else:
                    CR+=r;CM+=c;CB+=z;AGE+=(end-2*m[0])*c
                    completed[end,m]+=r
        for j in range(nl):
            i=j*k
            while pending[j]:
                m,r=pending[j][0];g=factor(m)
                r=min(r,v[i],rc[j]//g)
                if not r:break
                assert take(pending[j],r)==m
                c=r*g;PR-=r;PM-=c;PB-=c*m[0]
                v[i]-=r;rc[j]-=c;incoming[i]+=r;transfers[i].append((m,r));event(end,j,0,m,r)
        for i in range(n):
            A[i].append(A[i][-1]+incoming[i]);B[i].append(B[i][-1]+outgoing[i])
            assert incoming[i]<=C and outgoing[i]<=C
            assert B[i][-1]<=at(A[i],s+1-f[i]) and A[i][-1]<=K[i]+at(B[i],s+1-b[i])
            for m,r in transfers[i]:
                append(q[i],m,r);c=r*factor(m);occ[i]+=r;count[i]+=c;births[i]+=c*m[0]
            assert 0<=occ[i]<=K[i] and occ[i]==A[i][-1]-B[i][-1]
        assert (R,M,RB)==(CR+PR+sum(occ),CM+PM+sum(count),CB+PB+sum(births))
        maxrows=max(maxrows,sum(map(len,q)))
        for j,L in enumerate(lens):
            first=j*k;last=(j+1)*k-1
            a=A[first][-1];z=B[last][-1]
            maxocc[j]=max(maxocc[j],a-z)
            maxelig[j]=max(maxelig[j],at(A[first],s+1-f[first]*k)-z)
            minvac[j]=min(minvac[j],1920*L+at(B[last],s+1-b[first]*k)-a)
            maxrecv[j]=max(maxrecv[j],incoming[first]);maxcount[j]=max(maxcount[j],nominal-rc[j])
            # Independently check the composition formula at every internal face.
            for i in range(1,k):
                target=min(at(A[first],s+1-i*f[first]),at(B[last],s+1-(k-i)*b[first])+(k-i)*K[first])
                assert B[first+i-1][-1]==target==A[first+i][-1]
                prefix_checks+=1
        observe(s+1)
    res=Counter()
    for z in pending:
        for m,r in z:res[-1,m]+=r
    for i,z in enumerate(q):
        for m,r in z:res[i//k,m]+=r
    actual=Counter()
    for (_,m),r in completed.items():actual[m]+=r
    for (_,m),r in res.items():actual[m]+=r
    assert actual==released
    assert [dict(tick=t,mark=mv(m),rank=r) for (t,m),r in sorted(completed.items())]==p["completions"]
    assert [dict(link=None if j==-1 else j,mark=mv(m),rank=r) for (j,m),r in sorted(res.items())]==p["residual"]
    assert (hash_.hexdigest(),events,AGE)==(p["boundary_sha256"],p["physical_mark_events"],p["completed_age_tick_count"])
    for name,value in (("peak_occupied",maxocc),("peak_eligible",maxelig),("min_vacancy",minvac),("peak_receive_rank",maxrecv),("peak_receive_count",maxcount)):
        assert p[name]==value,(name,case,k,step)
    assert maxrows==run["peak_cell_rows"]
    return dict(case=case,segments=k,step_ticks=step,cell_ticks=n*horizon//step,mark_events=events,snapshot_checks=checks,internal_formula_checks=prefix_checks)

def fv_oracle(r):
    l,z={"free":(F(1,10),F(2,10)),"congested":(F(6,10),F(8,10)),"shock":(F(2,10),F(8,10))}[r["name"]]
    k=r["cells"];step=r["step_ticks"];dx=F(160,k);dt=F(step,32)
    flux=lambda x,y:min(10*x,F(10,3),5*(1-y))
    def average(i,x):
        a=max(F(0),min(dx,x-i*dx))/dx
        return a*l+(1-a)*z
    u=[average(i,F(80)) for i in range(k)]
    m0=sum(u)*dx;net=F(0)
    for _ in range(128//step):
        uext=[l]+u+[z];faces=[flux(a,b) for a,b in zip(uext,uext[1:])]
        u=[a+dt/dx*(p-q) for a,p,q in zip(u,faces,faces[1:])]
        assert all(0<=x<=1 for x in u);net+=dt*(faces[0]-faces[-1])
    assert sum(u)*dx==m0+net
    s=(flux(z,z)-flux(l,l))/(z-l);x=80+4*s
    err=max(abs(float(a)-b) for a,b in zip(u,r["density"]))
    ref=[average(i,x) for i in range(k)]
    l1=sum(max(F(0),min(dx,x-i*dx))*abs(u[i]-l)+(dx-max(F(0),min(dx,x-i*dx)))*abs(u[i]-z) for i in range(k))
    assert err<1e-12 and abs(float(l1)-r["l1_profile_m"])<1e-10
    assert max(abs(float(a)-b) for a,b in zip(ref,r["exact_average"]))<1e-12
    assert abs(float(sum(abs(a-b) for a,b in zip(u,ref))*dx)-r["l1_cell_average_m"])<1e-10
    return err

def main(a):
    m=json.loads((a/"C07_matrix.json").read_text());s=json.loads((a/"C07_summary.json").read_text())
    net=m["network"];fvs=m["finite_volume"];assert len(net)==60 and len(fvs)==36
    for r in net:
        p=r["physical"];b=next(x for x in net if x["case"]==r["case"] and x["step_ticks"]==r["step_ticks"] and x["segments"]==1)
        assert p==b["physical"]
        for t in p["snapshots"]:
            for name in ("rank","count","birth"):
                assert t["released_"+name]==sum(t[q+"_"+name] for q in ("completed","resident","pending"))
        assert p["released_count"]==p["completed_count"]== (38400 if r["case"]=="pulse" else 23040000)
    checks=[replay(r) for r in net if r["segments"]==1 or (r["segments"]==8 and r["step_ticks"]==1)]
    maxerr=max(map(fv_oracle,fvs))
    print(json.dumps(dict(status="VERIFIED_SCOPED",full_history_replays=len(checks),native_spatial_arms_checked=len(net),exact_fraction_fv_runs=len(fvs),max_fv_density_error=maxerr,cell_ticks=sum(r["cell_ticks"] for r in checks),mark_events=sum(r["mark_events"] for r in checks),snapshot_checks=sum(r["snapshot_checks"] for r in checks),internal_formula_checks=sum(r["internal_formula_checks"] for r in checks),cases=checks),indent=2))
if __name__=="__main__":main(Path(sys.argv[1]))
