"""Independent K03 oracle: analytic Decimal local roots, float reference roots,
and independent greedy G05 transport replay using recorded frozen targets only.
No import of runtime backend, no simulation by Python in production.
"""
import collections as C
from decimal import Decimal as D, localcontext
import heapq
import json
import math
from pathlib import Path
import sys
Q,T=320,16
def key(m):
    return (m["birth"],m["route"],m["class"],m["speed"])
def ell(m):
    return (5,8)[m[2]]
def close(a,b,tol=1e-9):
    assert abs(a-b)<=tol*max(1.,abs(a),abs(b)),(a,b)
def motion(v,w,t):
    # Independent direct integrated exponential, rather than Rust's positive tail.
    cap=2. if w>=v else 4.
    ac=cap if w>=v else -cap
    s=min(t,max(0.,(abs(w-v)-2*cap)/cap))
    vs=v+ac*s
    r=t-s
    e=math.exp(-r/2.)
    return v*s+ac*s*s/2.+w*r+(vs-w)*2.*(-math.expm1(-r/2.)),w+(vs-w)*e
def dmotion(v,w,t):
    cap=D(2) if w>=v else D(4)
    ac=cap if w>=v else -cap
    s=min(t,max(D(0),(abs(w-v)-2*cap)/cap))
    vs=v+ac*s
    r=t-s
    e=(-r/2).exp()
    return v*s+ac*s*s/2+w*r+(vs-w)*2*(1-e),w+(vs-w)*e
def independent_root(v,w,L,stop,decimal=False):
    if decimal:
        v,w,L=map(lambda x:D(str(x)),(v,w,L))
        zero,one=D(0),D(1); fn=dmotion
    else: zero,one=0.,1.;fn=motion
    initial=v*v/8 if stop else zero
    if L==initial: return zero,v/4 if stop else zero,v
    assert L>initial
    def fun(t):
        x,u=fn(v,w,t);return x+(u*u/8 if stop else zero)
    lo=zero;hi=one
    for _ in range(256):
        if fun(hi)>=L:break
        hi*=2
    else:raise AssertionError("no root")
    for _ in range(160 if decimal else 64):
        mid=(lo+hi)/2
        if mid in (lo,hi):break
        if fun(mid)>=L:hi=mid
        else:lo=mid
    _,u=fn(v,w,hi)
    return hi,u/4 if stop else zero,u
def check_plan(p,decimal=False):
    assert p["limits"]=={"tau_s":2.,"accel_mps2":2.,"brake_mps2":4.}
    v,w,L=p["initial_v_mps"],p["target_mps"],p["length_m"]
    stop=p["mode"]=="Stop"
    s,b,u=independent_root(v,w,L,stop,decimal)
    s,b,u=map(float,(s,b,u))
    err=abs(p["arrival_s"]-(s+b))
    close(p["arrival_s"],s+b,2e-11)
    close(p["free_s"],s,2e-11)
    close(p["brake_s"],b,2e-11)
    close(p["brake_start_v_mps"],u,2e-11)
    close(p["exit_v_mps"],0. if stop else u,2e-11)
    x,y=motion(v,w,p["free_s"])
    close(x+(y*y/8 if stop else 0.),L,1e-9)
    xl,yl=motion(v,w,p["root_lo_s"])
    assert xl+(yl*yl/8 if stop else 0.)<=L+1e-10*max(1,L)
    assert x+(y*y/8 if stop else 0.)>=L-1e-10*max(1,L)
    return err, s+b
def w1(a,b,marked):
    if a["completed"]!=a["released"] or b["completed"]!=b["released"] or a["released"]!=b["released"]:return None
    groups=C.defaultdict(C.Counter)
    for p,sgn in [(a,1),(b,-1)]:
        for e in p["completions"]:groups[key(e["mark"]) if marked else ()][e["tick"]]+=sgn*e["mass"]
    s=0
    for g in groups.values():
        c=0;last=0
        for t,n in sorted(g.items()):s+=abs(c)*(t-last);c+=n;last=t
        assert c==0
    return s/(T*a["released"])
def physical_ledger(p):
    for s in p["samples"]:
        assert s["released"]==s["completed"]+s["resident"]+s["pending"]
        assert s["released_birth"]==s["completed_birth"]+s["resident_birth"]+s["pending_birth"]
        assert all(min(x)>=0 for x in s["credits"])
    assert p["completed"]==sum(e["mass"] for e in p["completions"])
    assert p["released"]==p["completed"]+sum(e["mass"] for e in p["remaining"])
    assert p["completed_age_tick_quanta"]==sum((e["tick"]-e["mark"]["birth"])*e["mass"] for e in p["completions"])
    assert p["completed_birth_tick_quanta"]==sum(e["mark"]["birth"]*e["mass"] for e in p["completions"])
    assert p["released_birth_tick_quanta"]==p["completed_birth_tick_quanta"]+sum(e["mark"]["birth"]*e["mass"] for e in p["remaining"])
class Cell:
    def __init__(self,L,dt):
        self.L=L;self.cap=L*Q;self.A=self.cap;self.O=self.D=0
        self.ready={};self.heap=[];self.credits={};self.p=1.
        self.delay=math.ceil(L*T/(dt*5))*dt
    def insert(self,k,n):
        if k not in self.ready:heapq.heappush(self.heap,k);self.ready[k]=0
        self.ready[k]+=n
    def mature(self,t):
        for s in [k for k in self.credits if k<=t]:
            n=self.credits.pop(s);self.A+=n;self.D-=n
    def take(self,t,q,A):
        out=[]
        while q and self.heap:
            k=self.heap[0];due,m=k
            if due>t:break
            n=min(q,self.ready[k],A//ell(m))
            if not n:break
            self.ready[k]-=n
            if self.ready[k]==0:del self.ready[k];heapq.heappop(self.heap)
            f=n*ell(m);q-=n;A-=f;self.O-=f;self.D+=f
            self.credits[t+self.delay]=self.credits.get(t+self.delay,0)+f
            out.append((m,n))
        return out
    def masses(self):
        return sum(self.ready.values()),sum(m[0]*n for (_,m),n in self.ready.items())
def replay(case):
    p=case["physical"];cfg=p["config"];dt=cfg["step_ticks"];end=p["horizon_ticks"]
    pulse=cfg["geometry"]=="Pulse";Ls=[100] if pulse else [100,150,80]
    cells=[Cell(L,dt) for L in Ls]
    events=[iter(g["events"]) for g in case["gates"]]
    assert [g["length_m"] for g in case["gates"]]==Ls
    queued=[C.deque() for _ in range(1 if pulse else 2)]
    sample={s["tick"]:s for s in p["samples"]}
    clock_samples=[{s["tick"]:s for s in c["samples"]} for c in case["clocks"]]
    released=C.Counter();completed=C.Counter()
    completed_n=completed_b=0
    admissions=takes=checks=0;max_p_err=max_root_err=0.;ambiguous=0;min_tick_slack=float("inf")
    def take(i,t,q,A):
        nonlocal takes
        out=cells[i].take(t,q,A)
        for m,n in out:
            e=next(events[i]);assert e["event"]=="Take" and e["tick"]==t and key(e["mark"])==m and e["mass"]==n
            takes+=1
        return out
    def admit(i,t,rows):
        nonlocal admissions,max_p_err,max_root_err,ambiguous,min_tick_slack
        c=cells[i]
        for m,n in rows:
            e=next(events[i]);assert e["event"]=="Admit" and e["tick"]==t and key(e["mark"])==m and e["mass"]==n
            max_p_err=max(max_p_err,abs(e["p"]-c.p));close(e["p"],c.p,2e-12)
            plan=e["plan"];assert plan["mode"]=="Stop" and plan["initial_v_mps"]==plan["exit_v_mps"]==0.
            assert plan["length_m"]==c.L
            close(plan["target_mps"],m[3]*e["p"],1e-14)
            err,root=check_plan(plan);max_root_err=max(max_root_err,err)
            due=t+math.ceil(root*T/dt)*dt
            if due!=e["due"]:
                assert abs(root*T/dt-round(root*T/dt))<1e-8 and abs(due-e["due"])==dt
                ambiguous+=1
            slack=(e["due"]-t)/T-root;assert slack>=-1e-9
            min_tick_slack=min(min_tick_slack,slack)
            assert e["due"]==t+math.ceil(plan["arrival_s"]*T/dt)*dt
            f=n*ell(m);assert f<=c.A;c.A-=f;c.O+=f;c.insert((e["due"],m),n)
            admissions+=1
    def observe(t):
        nonlocal checks
        if t not in sample:return
        s=sample[t];mass=[c.masses() for c in cells]
        assert s["released"]==sum(released.values())
        assert s["released_birth"]==sum(m[0]*n for m,n in released.items())
        assert s["completed"]==completed_n and s["completed_birth"]==completed_b
        assert s["resident"]==sum(m[0] for m in mass)
        assert s["resident_birth"]==sum(m[1] for m in mass)
        assert s["pending"]==sum(n for q in queued for m,n in q)
        assert s["pending_birth"]==sum(m[0]*n for q in queued for m,n in q)
        assert s["credits"]==[[c.A,c.O,c.D] for c in cells]
        checks+=1
    for t in range(0,end,dt):
        pre=[c.O for c in cells]
        for c in cells:c.mature(t)
        if pulse and t in (0,48):
            for u in (5,15):
                m=(t,0,0,u);queued[0].append((m,40));released[m]+=40
        elif not pulse and t%16==0 and t<4800:
            for r in (0,1):
                for cl,u in [(0,5),(0,15),(1,7),(1,13)]:
                    m=(t,r,cl,u);queued[r].append((m,40));released[m]+=40
        nom=(160 if pulse else 24)*dt;recv=[nom]*len(cells)
        for i in reversed(range(len(cells))):
            quota=7*dt if not pulse and i==2 and case["incident"] and 1920<=t<3200 else nom
            if not pulse and i<2:
                rows=take(i,t,min(quota,recv[2]),cells[2].A)
                recv[2]-=sum(n for m,n in rows);admit(2,t,rows)
            else:
                for m,n in take(i,t,quota,2**64-1):
                    completed[t,m]+=n;completed_n+=n;completed_b+=m[0]*n
        for i,queue in enumerate(queued):
            c=cells[i];q=recv[i];A=c.A;rows=[]
            while q and queue:
                m,n=queue[0];k=min(q,n,A//ell(m))
                if k==0:break
                if k==n:queue.popleft()
                else:queue[0]=(m,n-k)
                q-=k;A-=ell(m)*k;rows.append((m,k))
            admit(i,t,rows)
        for c in cells:assert min(c.A,c.O,c.D)>=0 and c.A+c.O+c.D==c.cap
        observe(t)
        for i,(c,O) in enumerate(zip(cells,pre)):
            if t in clock_samples[i]:
                s=clock_samples[i][t];assert s["pre_occupied"]==O;close(c.p,s["p"],2e-12)
            phi=O/c.cap;x=(1-phi)*.8;nu=.4*((phi/(1-x))**2+(phi/(1+x))**2)
            k=.4+nu;pe=.4/k;c.p=pe+(c.p-pe)*math.exp(-k*dt/T)
    observe(end)
    assert all(next(it,None) is None for it in events)
    assert completed==C.Counter({(e["tick"],key(e["mark"])):e["mass"] for e in p["completions"]})
    residual=C.Counter()
    for queue in queued:
        for m,n in queue:residual[None,None,m]+=n
    for i,c in enumerate(cells):
        for (due,m),n in c.ready.items():residual[i,due,m]+=n
        close(c.p,case["clocks"][i]["p"],2e-12)
    other=C.Counter()
    for e in p["remaining"]:other[e["cell"],e["due"],key(e["mark"])]+=e["mass"]
    assert residual==other
    assert sorted((i,t,n) for i,c in enumerate(cells) for t,n in c.credits.items())==sorted(map(tuple,p["inflight_credit"]))
    per_mark=C.Counter()
    for (_,m),n in completed.items():per_mark[m]+=n
    for (_,_,m),n in residual.items():per_mark[m]+=n
    assert per_mark==released
    return dict(name=case["name"],step_ticks=dt,admissions=admissions,takes=takes,samples=checks,cell_ticks=len(cells)*end//dt,max_p_error=max_p_err,max_arrival_error_s=max_root_err,tick_ambiguities=ambiguous,min_tick_slack_s=min_tick_slack)
def main():
    a=Path(sys.argv[1])
    m=json.loads((a/"C07_matrix.json").read_text())
    s=json.loads((a/"C07_summary.json").read_text())
    max_local=0.;local_legs=0
    with localcontext() as ctx:
        ctx.prec=60
        for r in m["local"]:
            t=r["mark"]["birth"]/T;v=r["initial_v_mps"]
            assert r["mass"]==40
            for i,leg in enumerate(r["legs"]):
                p=leg["plan"];close(leg["entry_s"],t)
                expected=p["target_mps"] if r["reset"] and i else v
                close(p["initial_v_mps"],expected);close(leg["velocity_jump_mps"],abs(expected-v))
                assert leg["parent_leg"]==(i-1 if i else None)
                err,_=check_plan(p,True);max_local=max(max_local,err);local_legs+=1
                close(leg["exit_s"],t+p["arrival_s"])
                if leg["hold_s"]:assert p["mode"]=="Stop" and p["exit_v_mps"]==0.
                t=leg["exit_s"]+leg["hold_s"];v=p["exit_v_mps"]
            close(r["arrival_s"],t);close(r["exit_v_mps"],v)
        expected=["Unreachable","Unreachable","Unreachable","Infeasible","Reached","Reached","Reached","Unreachable"]
        assert [x["outcome"]["kind"] for x in m["limits"]]==expected
        for x in m["limits"]:
            if x["outcome"]["kind"]=="Reached":check_plan(x["outcome"]["plan"],True)
    result=[]
    # Baseline full physical ledger plus exact K02 equality for identical fixtures.
    prior=json.loads((a.parent/"akm3_k02_coupled_clock_20261129"/"C07_matrix.json").read_text())
    for c in m["network"]:
        physical_ledger(c["physical"])
        if c["law"]=="GateStop":result.append(replay(c))
        else:
            old=next(x for x in prior["network"] if x["name"]==c["name"] and x["law"]=="P1Pre" and x["physical"]["config"]["step_ticks"]==c["physical"]["config"]["step_ticks"])
            assert c["physical"]==old["physical"] and c["clocks"]==old["clocks"]
    def get(n,l,d):return next(x["physical"] for x in m["network"] if x["name"]==n and x["law"]==l and x["physical"]["config"]["step_ticks"]==d)
    for r in s["network_comparisons"]:
        n=r["name"];a1=get(n,"GateStop",1);b=get(n,"P1Pre",1)
        for name,x,y,marked in [("gate_vs_p1_marked_w1_s",a1,b,True),("gate_vs_p1_arrival_w1_s",a1,b,False),("gate_adjacent_marked_w1_s",a1,get(n,"GateStop",2),True),("gate_coarse_marked_w1_s",a1,get(n,"GateStop",4),True)]:
            q=w1(x,y,marked)
            assert (q is None)==(r[name] is None)
            if q is not None:close(q,r[name],1e-12)
    totals={k:sum(r[k] for r in result) for k in ["admissions","takes","samples","cell_ticks","tick_ambiguities"]}
    print(json.dumps(dict(status="VERIFIED_SCOPED",local_decimal_routes=len(m["local"]),local_decimal_legs=local_legs,max_local_arrival_error_s=max_local,typed_limits=8,network_ledgers=18,independent_greedy_gate_replays=len(result),p1_k02_exact_cases=9,marked_arrival_comparisons=12,**totals,max_p_error=max(r["max_p_error"] for r in result),max_gate_arrival_error_s=max(r["max_arrival_error_s"] for r in result),min_tick_slack_s=min(r["min_tick_slack_s"] for r in result),cases=result,scope="independent greedy discrete credit/owner-mark replay and root reference; no individual collision geometry or continuous junction proof"),indent=2))
if __name__=="__main__":main()
