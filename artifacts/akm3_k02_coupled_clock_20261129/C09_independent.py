"""Independent K02 ring RK4 and conditional cell event replay, no native calls."""
from pathlib import Path
from collections import Counter, defaultdict, deque
import hashlib, heapq, json, math, statistics

A=Path(__file__).parent
ROOT=A.parents[1]
raw=json.loads((A/'C07_matrix.json').read_bytes())
summary=json.loads((A/'C07_summary.json').read_bytes())
bench=json.loads((A/'C08_bench.json').read_bytes())
old=json.loads((ROOT/'artifacts/akm3_k01_order_conditional_20261129/C07_matrix.json').read_bytes())
T=[(8,2,5,6,4,.75),(12,3,5,6,4,.75),(16,2.5,8,4,5,.5),(6,1,8,4,5,.5),(28,4,5,6,4,.75),(4,.5,8,4,5,.5),(10,2.5,5,6,4,.75),(14,2.5,5,6,4,.75),(6,2.5,5,6,4,.75)]
U=[5,7,13,15];ELL=[5,8,8,5];Q=320;S=10**9;TICKS=16
C=Counter();max_float=0.;max_clock=0
def near(a,b,tol=3e-9):
    global max_float
    assert math.isfinite(a) and math.isfinite(b) and abs(a-b)<=tol*(1+max(abs(a),abs(b))),(a,b)
    max_float=max(max_float,abs(a-b));C['scalar_checks']+=1
def vectors(a,b):
    for x,y in zip(a,b,strict=True):near(x,y)
def nu(h,n,ells):
    N=sum(n)
    return sum(w*.8*(l/(l+x))*(l/(l+x)) for x,w,l in zip(h,n,ells) if w)/N if N else 0.
def stage(h,v,p,n,par,leader,dt):
    hh=[];vv=[]
    for i,(x,y,w) in enumerate(zip(h,v,n)):
        e,u,t,tau=par[i]
        hh.append(x+dt*(leader(i,v)-y) if w else 0.)
        vv.append((1-dt/tau)*y+dt/tau*(p*min(u,max(0.,x/t))) if w else 0.)
    return hh,vv,p+dt*(.4-(.4+nu(h,n,[x[0] for x in par]))*p)
def ss(h,v,p,n,par,leader,dt,s):
    h1,v1,p1=stage(h,v,p,n,par,leader,dt)
    h2,v2,p2=stage(h1,v1,p1,n,par,leader,dt)
    hn=[(x+y)*.5 for x,y in zip(h,h2)];vn=[(x+y)*.5 for x,y in zip(v,v2)];pn=.5*(p+p2)
    for hh,vv,pp in [(h1,v1,p1),(h2,v2,p2),(hn,vn,pn)]:
        assert 1/3-1e-10<=pp<=1+1e-10
        assert all(x>=s*y-1e-9 and -1e-10<=y<=a[1]+1e-10 for x,y,a in zip(hh,vv,par))
        near(sum(x*w for x,w in zip(hh,n)),sum(x*w for x,w in zip(h,n)),1e-10)
        C['cone_states']+=1
    return hn,vn,pn,[dt*(.5*x+.5*y) for x,y in zip(v,v1)],v1
cases={c['name']:c['types'] for c in old['cases']}
def graph(types,arm):
    keys=[];ids=[]
    for i,t in enumerate(types):
        k=(i,) if arm=='Ordered' else (t,types[(i+1)%len(types)]) if arm=='Context' else (t,)
        if k not in keys:keys.append(k)
        ids.append(keys.index(k))
    ns=[ids.count(i) for i in range(len(keys))]
    ts=[types[ids.index(i)] for i in range(len(keys))]
    c=Counter(zip(ids,ids[1:]+ids[:1]))
    def leader(i,v):
        if arm=='Annealed':return sum(w*x for w,x in zip(ns,v))/sum(ns)
        row=[(j,c[i,j]) for j in range(len(ns)) if c[i,j]]
        if len(row)==1:return v[row[0][0]]
        return sum(w*v[j] for j,w in row)/ns[i]
    return ids,ns,ts,leader
def check_ring(r):
    ids,n,ts,lead=graph(cases[r['scenario']],r['arm']);g=r['graph']
    assert (ids,n,ts)==(g['owners'],g['weights'],g['types'])
    par=[T[t][2:] for t in ts];h=[T[t][0] for t in ts];v=[T[t][1] for t in ts];p=1.;d=[0.]*len(n);arr=[None]*len(n);dt=r['dt']
    for j in range(round(32/dt)+1):
        t=j*dt
        if j%round(1/dt)==0:
            x=r['samples'][round(t)];assert x['t']==t
            vectors(x['field']['h'],h);vectors(x['field']['v'],v);near(x['field']['p'],p);vectors(x['d'],d);near(x['nu'],nu(h,n,[a[0] for a in par]))
            for a,b in zip(x['arrivals'],arr,strict=True):
                assert (a is None)==(b is None)
                if a is not None:near(a,b)
            hh=[h[i] for i in ids];vv=[v[i] for i in ids];mu=math.fsum(hh)/len(ids)
            near(x['obs']['gap_variance'],math.fsum((a-mu)**2 for a in hh)/len(ids))
            near(x['obs']['flow_veh_s'],math.fsum(vv)/g['ring_length_m'])
            C['ring_samples']+=1
        if t==32:break
        hn,vn,pn,dx,v1=ss(h,v,p,n,par,lead,dt,2)
        for i,x in enumerate(dx):
            if arr[i] is None and d[i]+x>=20:
                rem=20-d[i];acc=(v1[i]-v[i])/dt
                arr[i]=t+2*rem/(v[i]+math.sqrt(max(0,v[i]**2+2*acc*rem)))
            d[i]+=x
        for i in range(len(n)):
            near(hn[i]-T[ts[i]][0],lead(i,d)-d[i])
        h,v,p=hn,vn,pn
    for i,m in enumerate(r['marks']):
        assert (m['owner'],m['group'],m['atom'],m['birth_s'],m['route'])==(i,ids[i],cases[r['scenario']][i],-(i%4),i%2)
        near(m['arrival_s'],arr[ids[i]]);C['ring_mark_checks']+=1
    C['ring_replays']+=1
for r in raw['ring']:check_ring(r)
# Independent continuous ODE reference: classical RK4, different event interpolation.
rk=[]
for name,types in cases.items():
    r=next(x for x in raw['ring'] if x['scenario']==name and x['arm']=='Ordered' and x['dt']==.0625)
    N=len(types);par=[T[t][2:] for t in types];dt=1/128
    y=[T[t][0] for t in types]+[T[t][1] for t in types]+[0.]*N+[1.]
    arr=[None]*N;err=[0.]*4
    def f(y):
        h=y[:N];v=y[N:2*N];p=y[-1]
        return [v[(i+1)%N]-v[i] for i in range(N)]+[(p*min(a[1],max(0,h[i]/a[2]))-v[i])/a[3] for i,a in enumerate(par)]+v+[.4-(.4+nu(h,[1]*N,[a[0] for a in par]))*p]
    def add(y,k,c):return [x+c*z for x,z in zip(y,k)]
    for j in range(4097):
        if j%128==0:
            x=r['samples'][j//128];ref=x['field']['h']+x['field']['v']+x['d']
            for k in range(3):err[k]=max(err[k],max(abs(a-b) for a,b in zip(y[k*N:(k+1)*N],ref[k*N:(k+1)*N])))
            err[3]=max(err[3],abs(y[-1]-x['field']['p']))
        if j==4096:break
        a=f(y);b=f(add(y,a,dt/2));c=f(add(y,b,dt/2));d=f(add(y,c,dt))
        q=[x+dt*(u+2*w+2*z+s)/6 for x,u,w,z,s in zip(y,a,b,c,d)]
        for i in range(N):
            if arr[i] is None and q[2*N+i]>=20:
                arr[i]=j*dt+dt*(20-y[2*N+i])/(q[2*N+i]-y[2*N+i])
        y=q
    rk.append(dict(scenario=name,max_gap_m=err[0],max_speed_mps=err[1],max_distance_m=err[2],max_p=err[3],max_arrival_s=max(abs(x['arrival_s']-a) for x,a in zip(r['marks'],arr))))
    C['independent_rk4']+=1

def mark(m):return tuple(m[k] for k in ('birth','route','class','speed'))
def grp(m):return {(0,5):0,(1,7):1,(1,13):2,(0,15):3}[m[2:]]
def ell(m):return [5,8][m[2]]
def ceildiv(a,b):return (a+b-1)//b
def matrix(n):
    M=sum(n);off=[0]
    for x in n:off.append(off[-1]+x)
    shift=min(Q,M//2)
    c=[[sum(max(0,min(off[i+1]+shift,off[j+1]+k)-max(off[i]+shift,off[j]+k)) for k in (0,M)) for j in range(4)] for i in range(4)]
    assert all(sum(c[i])==n[i]==sum(c[j][i] for j in range(4)) for i in range(4))
    return c
def fieldcheck(raw,h,v,p):
    vectors(raw['h'],h);vectors(raw['v'],v);near(raw['p'],p)
def cell_replay(r,i,L):
    global max_clock
    phys=r['physical'];k=phys['config']['step_ticks'];end=phys['horizon_ticks'];clock=r['clocks'][i];z=clock['conditional']
    cap=L*Q;dt=k/16;delay=ceildiv(L*16,k*5)*k
    n=[0]*4;prev=n.copy();h=[0.]*4;v=[0.]*4;p=1.;cs=[0]*4
    c=matrix(n);par=list(zip(ELL,U,[1.]*4,[.25]*4));law=r['law']
    travel={};heaps=[[] for _ in range(4)];ready={};rh=[];credits=Counter();available=cap;occupied=0;inflight=0
    ev=defaultdict(list);taken=Counter();added=Counter();sample={x['tick']:x for x in z['samples']};phys_sample={x['tick']:x for x in phys['samples']};renewals=0;max_projection=0.;first_absorb=None;promoted=0
    for t,m,w,due in z['events']:ev[t].append((mark(m),w,due))
    for t in range(0,end,k):
        credit=credits.pop(t,0);inflight-=credit;available+=credit
        for a in range(4):
            while heaps[a] and heaps[a][0][0]<=cs[a]:
                key=heapq.heappop(heaps[a]);w=travel.pop(key);q=(t,key[1])
                if q not in ready:heapq.heappush(rh,q)
                ready[q]=ready.get(q,0)+w;promoted+=1
        for m,w,due in ev[t]:
            a=grp(m);used=w*ell(m);assert w>0 and m[0]<=t
            if due is not None:
                assert used<=available
                expected=cs[a]+ceildiv(L*S,m[3]);assert abs(expected-due)<=1,(expected,due)
                key=(due,m)
                if key not in travel:heapq.heappush(heaps[a],key)
                travel[key]=travel.get(key,0)+w
                available-=used;occupied+=used;n[a]+=w;added[t,m]+=w
            else:
                assert rh and rh[0][1]==m and ready[rh[0]]>=w,(r['name'],i,t,m,rh[:1])
                key=rh[0];ready[key]-=w
                if ready[key]==0:del ready[key];heapq.heappop(rh)
                occupied-=used;inflight+=used;credits[t+delay]+=used;n[a]-=w;taken[t,m]+=w
            C['events']+=1
        assert occupied==sum(x*l for x,l in zip(n,ELL)) and min(available,occupied,inflight)>=0 and available+occupied+inflight==cap
        if t in phys_sample:assert phys_sample[t]['credits'][i]==[available,occupied,inflight]
        if n!=prev:
            M=sum(n);G=cap-occupied
            if not M:h=[0.]*4;v=[0.]*4
            else:
                g=G/M;h=[0. if not n[j] else g if not prev[j] else h[j] for j in range(4)]
                total=sum(x*w for x,w in zip(h,n))
                h=[(x*(G/total) if total else g) if n[j] else 0. for j,x in enumerate(h)]
                vn=[0. if not n[j] else p*min(U[j],h[j]) if not prev[j] else min(v[j],2*h[j],U[j]) for j in range(4)]
                max_projection=max([max_projection]+[abs(v[j]-vn[j]) for j in range(4) if prev[j] and n[j]])
                v=vn
            prev=n.copy();c=matrix(n);renewals+=1
        if occupied==cap and not ready and inflight==0 and travel and all(x==0 for x in h+v):
            if first_absorb is None:first_absorb=t
        if t in sample:
            x=sample[t];assert x['counts']==n and x['occupied']==occupied
            fieldcheck(x['pre'],h,v,p);near(x['nu'],nu(h,n,ELL))
            for a,b in zip(cs,x['before']):max_clock=max(max_clock,abs(a-b));assert abs(a-b)<=1
        M=sum(n)
        def leader(a,vs):
            if not n[a]:return 0.
            return sum(x*w for x,w in zip(vs,n))/M if law=='Annealed' else sum(x*w for x,w in zip(vs,c[a]))/n[a]
        h,v,p,dx,_=ss(h,v,p,n,par,leader,dt,.5)
        cs=[x+math.floor(d/u*S+.5) for x,d,u in zip(cs,dx,U)]
        if t in sample:
            x=sample[t];fieldcheck(x['post'],h,v,p)
            for a,b in zip(cs,x['after']):max_clock=max(max_clock,abs(a-b));assert abs(a-b)<=1
            C['cell_samples']+=1
        C['cell_ticks']+=1
    assert z['counts']==n and z['renewals']==renewals and clock['promoted_rows']==promoted
    fieldcheck(z['field'],h,v,p);near(z['max_projection_mps'],max_projection)
    for a,b in zip(cs,z['clocks']):max_clock=max(max_clock,abs(a-b));assert abs(a-b)<=1
    assert travel=={(x['due_clock'],mark(x['mark'])):x['mass'] for x in clock['travelling']}
    assert phys['samples'][-1]['credits'][i]==[available,occupied,inflight]
    remain=Counter()
    for (_,m),w in travel.items():remain[None,m]+=w
    for (t,m),w in ready.items():remain[t,m]+=w
    expected=Counter()
    for x in phys['remaining']:
        if x['cell']==i:expected[x['due'],mark(x['mark'])]+=x['mass']
    assert remain==expected
    assert [(i,t,w) for t,w in sorted(credits.items()) if w]==[tuple(x) for x in phys['inflight_credit'] if x[0]==i]
    assert n==[sum(w for (_,m),w in remain.items() if grp(m)==j) for j in range(4)]
    C['cell_replays']+=1
    return added,taken,first_absorb
def releases(pulse):
    r=Counter()
    if pulse:
        for t in (0,48):
            for speed in (5,15):r[(t,0,0,speed)]+=40
    else:
        for t in range(0,4800,16):
            for route in (0,1):
                for c,s in [(0,5),(0,15),(1,7),(1,13)]:r[t,route,c,s]+=40
    return r
def ledger(r):
    p=r['physical'];pulse=r['name']=='pulse';src=releases(pulse);x=Counter()
    for a in p['completions']:x[mark(a['mark'])]+=a['mass'];assert a['tick']>=a['mark']['birth']
    for a in p['remaining']:x[mark(a['mark'])]+=a['mass']
    assert src==x and sum(src.values())==p['released']
    assert sum(a['mass'] for a in p['completions'])==p['completed']
    assert sum((a['tick']-a['mark']['birth'])*a['mass'] for a in p['completions'])==p['completed_age_tick_quanta']
    caps=[100*Q] if pulse else [100*Q,150*Q,80*Q]
    for s in p['samples']:
        assert s['released']==s['completed']+s['pending']+s['resident']
        assert s['released_birth']==s['completed_birth']+s['pending_birth']+s['resident_birth']
        assert [sum(x) for x in s['credits']]==caps
        C['global_samples']+=1
    C['network_ledgers']+=1
    return src
def source_check(src,adds,route,pulse):
    q=deque()
    births=defaultdict(list)
    for m,w in src.items():
        if m[1]==route:births[m[0]].append((m,w))
    times=defaultdict(list)
    # Native adds preserve event insertion order in Counter (ordered dict).
    for (t,m),w in adds.items():times[t].append((m,w))
    for t in sorted(set(births)|set(times)):
        q.extend(births[t])
        for m,w in times[t]:
            assert q and q[0][0]==m and q[0][1]>=w,(t,m,q[0] if q else None)
            a,b=q.popleft()
            if b>w:q.appendleft((a,b-w))
    return Counter(dict(q))
deadlocks=[]
for r in raw['network']:
    src=ledger(r);p=r['physical'];pulse=r['name']=='pulse';step=p['config']['step_ticks']
    if r['law'] not in ('Conditional','Annealed'):continue
    cells=[cell_replay(r,i,L) for i,L in enumerate([100] if pulse else [100,150,80])]
    pending=Counter()
    for route in range(1 if pulse else 2):pending.update(source_check(src,cells[route][0],route,pulse))
    assert pending==Counter({mark(x['mark']):x['mass'] for x in p['remaining'] if x['cell'] is None})
    if not pulse:assert cells[0][1]+cells[1][1]==cells[2][0]
    assert cells[-1][1]==Counter({(x['tick'],mark(x['mark'])):x['mass'] for x in p['completions']})
    for i,(a,b,jam) in enumerate(cells):
        ai=Counter();bi=Counter()
        for (t,m),w in a.items():ai[t]+=w
        for (t,m),w in b.items():bi[t]+=w
        nominal=(160 if pulse else 24)*step
        assert all(w<=nominal for w in ai.values())
        assert all(w<=(7*step if r['incident'] and not pulse and i==2 and 1920<=t<3200 else nominal) for t,w in bi.items())
    deadlocks.append(dict(name=r['name'],law=r['law'],step=step,first_absorbing_ticks=[x[2] for x in cells],completed=p['completed'],released=p['released']))
    C['network_event_replays']+=1
# Independent marked quantile integral on drained pairs.
def w1(a,b,marked):
    if any(x['completed']!=x['released'] for x in (a,b)) or a['released']!=b['released']:return None
    ds=defaultdict(Counter)
    for p,sgn in ((a,1),(b,-1)):
        for x in p['completions']:ds[mark(x['mark']) if marked else ()][x['tick']]+=sgn*x['mass']
    area=0
    for d in ds.values():
        prev=0;c=0
        for t,w in sorted(d.items()):area+=(t-prev)*abs(c);c+=w;prev=t
        assert c==0
    return area/(a['released']*16)
by={(r['name'],r['law'],r['physical']['config']['step_ticks']):r['physical'] for r in raw['network']}
for x in summary['network_comparisons']:
    n=x['name'];c=by[n,'Conditional',1]
    for key,other,marked in [('conditional_vs_annealed_marked_w1_s',by[n,'Annealed',1],True),('conditional_adjacent_marked_w1_s',by[n,'Conditional',2],True),('conditional_vs_original_marked_w1_s',by[n,'P1Pre',1],True),('conditional_vs_post_marked_w1_s',by[n,'P1Post',1],True),('conditional_vs_original_arrival_w1_s',by[n,'P1Pre',1],False)]:
        a=w1(c,other,marked);b=x[key]
        assert (a is None)==(b is None)
        if a is not None:near(a,b)
        C['w1_checks']+=1
    near(w1(by[n,'P1Pre',1],by[n,'P1Post',1],True),x['original_vs_post_marked_w1_s'])
# Same frozen ring gate, independently recomputed.
rby={(r['scenario'],r['arm'],r['dt']):r for r in raw['ring']}
agg=[]
for arm,dt in [('Ordered',.125),('Annealed',.0625),('Context',.0625)]:
    vals=[]
    for name in ['pair_a','pair_b','mixed_holdout']:
        a=rby[name,'Ordered',.0625];b=rby[name,arm,dt];g=a['samples'][0]['obs']['mean_gap'];f=len(a['marks'])/a['graph']['ring_length_m']*6
        v=[sum(abs(x['obs'][k]-y['obs'][k])/s for x,y in zip(a['samples'],b['samples']))/33 for k,s in [('gap_variance',g*g),('flow_veh_s',f)]]
        v.append(sum(abs(x['nu']-y['nu'])/.8 for x,y in zip(a['samples'],b['samples']))/33)
        v.append(sum(abs(x['arrival_s']-y['arrival_s'])/32 for x,y in zip(a['marks'],b['marks']))/len(a['marks']))
        vals.append(v)
    agg.append([sum(v)/3 for v in zip(*vals)])
for x,y in zip(agg,summary['ring_aggregates']):vectors(x,y['errors'])
assert all(agg[1][j]-agg[2][j]>agg[0][j] for j in (0,1,3))
assert not summary['all_fine_network_drained'] and not summary['network_discriminator'] and summary['status']=='BOUNDED_P1_FALLBACK'
assert len(bench['trials'])==6 and len({x['physics_sha256'] for x in bench['trials']})==1
for x in bench['trials']:assert x['completed']==168 and x['released']==96000
print(json.dumps(dict(status='VERIFIED_SCOPED',**C,max_same_law_absolute_difference=max_float,max_clock_delta_units=max_clock,rk4=rk,deadlocks=deadlocks,
 benchmark_medians={m:statistics.median(x['wall_s'] for x in bench['trials'] if x['promotion']==m) for m in ('Scan','Indexed')},
 scope='all63 ring SSPRK replays, seven independent RK4; all36 integer ledgers; 18 conditional/annealed network event-journal replays incl independent continuous field, threshold readiness, FIFO and exact credits; old P1 raw replay separate; not independent greedy network re-simulation'),indent=2))
