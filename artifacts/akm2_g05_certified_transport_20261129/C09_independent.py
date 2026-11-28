"""Independent receipt arithmetic, quantile coupling and one full coarse merge rerun."""
from collections import Counter,defaultdict,deque
from fractions import Fraction as F
from math import ceil,isclose
from pathlib import Path
import hashlib,json
a=Path(__file__).parent
raw=(a/'C07_lab.json').read_bytes();d=json.loads(raw);s=json.loads((a/'C08_summary.json').read_text())
assert hashlib.sha256(raw).hexdigest()==s['source_sha256']
assert d['case_pairs_reached']==96 and len(d['cases'])==96 and len(d['probes'])==32
Q=320;T=16
def mark(m):return (m['birth'],m['route'],m['class'],m['speed'])
def release(g,t):
    if g=='Pulse' and t in (0,48):return [((t,0,0,v),40) for v in (5,15)]
    if g=='Merge' and t%16==0 and t<4800:return [((t,r,c,v),40) for r in (0,1) for c,v in ((0,5),(0,15),(1,7),(1,13))]
    return []
def effective(v,m):
    if m=='Mean':return 10
    if m=='Exact':return v
    k=int(m[-1]);return max(1,min((k*(v//k),k*(v//k+1)),key=lambda z:(abs(z-v),z)))
def expected(g):
    z=Counter()
    for t in range(960 if g=='Pulse' else 14400):z.update(dict(release(g,t)))
    return z
expect={g:expected(g) for g in ('Pulse','Merge')}
def key(c):return c['geometry'],c['segments'],c['step_ticks'],c['model']
data={};sample_count=0;completion_count=0;tick_count=0
for r in d['cases']:
    assert r['status']=='EXECUTED_FOR_RESEARCH' and r['same_discrete_physics'] is True
    g,k,j,m=key(r['config']);p=r['physical'];assert p['config']==r['config']
    assert p['checked_ticks']==p['horizon_ticks']//j;tick_count+=p['checked_ticks']
    actual=Counter();marg=Counter();joint=defaultdict(Counter);age=0;birth=0
    for x in p['completions']:
        b,route,c,v=mk=mark(x['mark']);t=x['tick'];n=x['mass']
        assert n>0 and b<=t<p['horizon_ticks'] and t%j==0 and b%16==0
        lengths=[100] if g=='Pulse' else [[100,80],[150,80]][route]
        travel=sum(k*j*ceil(F(L*16,k*j*effective(v,m))) for L in lengths)
        assert t-b>=travel
        if g=='Pulse':assert t-b==travel
        actual[mk]+=n;marg[t]+=n;joint[mk][t]+=n;age+=(t-b)*n;birth+=b*n
        completion_count+=1
    for x in p['remaining']:actual[mark(x['mark'])]+=x['mass']
    assert actual==expect[g] and sum(actual.values())==p['released']
    assert sum(marg.values())==p['completed'] and birth==p['completed_birth_tick_quanta']
    assert age==p['completed_age_tick_quanta'] and sum(z[0]*n for z,n in expect[g].items())==p['released_birth_tick_quanta']
    assert p['completed']==p['released'] and not p['remaining']
    assert isclose(r['full_mean_age_s'],age/(16*p['completed']),abs_tol=1e-11)
    caps=[L*320//k for L in ([100] if g=='Pulse' else [100,150,80]) for _ in range(k)]
    prev=-1;last=0
    for z in p['samples']:
        assert z['tick']>prev;prev=z['tick']
        assert z['released']==z['completed']+z['pending']+z['resident']
        assert z['released_birth']==z['completed_birth']+z['pending_birth']+z['resident_birth']
        assert all(sum(x)==cap and min(x)>=0 for x,cap in zip(z['credits'],caps))
        assert len(z['credits'])==len(caps) and z['completed']>=last;last=z['completed']
        sample_count+=1
    assert all(x<=cap for x,cap in zip(p['max_occupied'],caps))
    for name in ('direct_work','certified_work'):
        w=r[name];assert w['output_rows']==r['direct_work']['output_rows']
    assert r['certified_work']['divisions']<=r['direct_work']['divisions']+8*r['certified_work']['calls']
    data[key(r['config'])]=(p,marg,joint)
def distance(a,b):
    # Greedy mass matching, independently of Rust CDF integration.
    x=iter(sorted(a.items()));y=iter(sorted(b.items()))
    i=next(x,None);j=next(y,None);dist=0
    while i is not None and j is not None:
        t,u=i;z,v=j;n=min(u,v);dist+=n*abs(t-z)
        i=(t,u-n) if u>n else next(x,None);j=(z,v-n) if v>n else next(y,None)
    assert i is None and j is None
    return dist
comparisons=0
for group in ('physical_comparisons','time_comparisons','space_comparisons'):
    for r in s[group]:
        p,x,jx=data[key(r['reference'])];q,y,jy=data[key(r['comparison'])]
        assert jx.keys()==jy.keys()
        un=distance(x,y)/(16*p['released'])
        marked=sum(distance(jx[k],jy[k]) for k in jx)/(16*p['released'])
        assert isclose(un,r['arrival_w1_s'],abs_tol=1e-11) and isclose(marked,r['marked_w1_s'],abs_tol=1e-11)
        assert marked+1e-11>=un;comparisons+=1
for r in d['probes']:
    n=r['n'];expected_steps=[ceil(F(r['length_m']*16,r['step_ticks']*v)) for v in r['speeds']]
    assert expected_steps==r['ready_steps'] and r['same']
    assert r['direct']['divisions']==n and r['certified']['divisions']<=n+8 and r['certified']['probe_divisions']<=8
# Independent coarse merge: Python dict/Counter, no Rust incremental ledgers or certificate.
j=8;k=1
p=data[('Merge',1,8,'Exact')][0]
lengths=[100,150,80];cap=[L*Q for L in lengths];available=cap.copy()
queue=[Counter() for _ in lengths];credit=[Counter() for _ in lengths];pending=[deque(),deque()]
completed=Counter();released=Counter();sample_by={x['tick']:x for x in p['samples']}
def ell(z):return (5,8)[z[2]]
def admit(i,rows,t):
    for z,n in rows:
        available[i]-=ell(z)*n
        queue[i][(t+j*ceil(F(lengths[i]*16,j*z[3])),z)]+=n
def take(i,t,q,room):
    out=[]
    for (due,z),n in sorted(queue[i].items()):
        if due>t or q<=0:break
        m=min(n,q,room//ell(z))
        if not m:break
        queue[i][(due,z)]-=m
        if queue[i][(due,z)]==0:del queue[i][(due,z)]
        q-=m;room-=ell(z)*m;out.append((z,m))
        credit[i][t+j*ceil(F(lengths[i]*16,j*5))]+=ell(z)*m
        if m<n:break
    return out
def check(t):
    x=sample_by[t]
    actual=[[available[i],sum(ell(z)*n for (_,z),n in queue[i].items()),sum(credit[i].values())] for i in range(3)]
    assert actual==x['credits'], (t,actual,x['credits'])
    assert sum(released.values())==x['released'] and sum(completed.values())==x['completed']
    assert sum(n for q in pending for z,n in q)==x['pending']
    assert sum(sum(q.values()) for q in queue)==x['resident']
for t in range(0,14400,j):
    for i in range(3):
        for due in list(credit[i]):
            if due<=t:available[i]+=credit[i].pop(due)
    for z,n in release('Merge',t):
        released[z]+=n;pending[z[1]].append((z,n))
    q=24*j;recv=q
    for z,n in take(2,t,7*j if 1920<=t<3200 else q,10**18):completed[(t,z)]+=n
    for i in (1,0):
        rows=take(i,t,min(q,recv),available[2]);recv-=sum(n for z,n in rows);admit(2,rows,t)
    for i in (0,1):
        room=available[i];quota=q;rows=[]
        while pending[i] and quota:
            z,n=pending[i][0];m=min(n,quota,room//ell(z))
            if not m:break
            pending[i].popleft()
            if m<n:pending[i].appendleft((z,n-m))
            room-=ell(z)*m;quota-=m;rows.append((z,m))
        admit(i,rows,t)
    if t in sample_by:check(t)
check(14400)
assert completed==Counter({(x['tick'],mark(x['mark'])):x['mass'] for x in p['completions']})
print(json.dumps(dict(status="VERIFIED_SCOPED",physical_pairs=96,independent_sample_checks=sample_count,completion_records=completion_count,
    checked_ticks_per_backend=tick_count,independent_quantile_comparisons=comparisons,probe_cases=32,
    independent_merge_replays=1,independent_merge_step_ticks=8,independent_merge_completion_records=len(completed),
    scope="all archived mark ledgers and arrivals; one independent coarse merge, not independent generation of every trajectory")))
