"""Independent marked ledger, quantile matching and active clock merge replay."""
from collections import Counter, defaultdict, deque
from fractions import Fraction as F
from pathlib import Path
import hashlib, json, math

A=Path(__file__).parent
ROOT=A.parents[1]
raw=(A/'C07_lab.json').read_bytes()
r=json.loads(raw);s=json.loads((A/'C08_summary.json').read_bytes())
oldraw=(ROOT/'artifacts/akm2_g05_certified_transport_20261129/C07_lab.json').read_bytes()
old=json.loads(oldraw)
assert hashlib.sha256(raw).hexdigest()==s['source_sha256']
assert hashlib.sha256(oldraw).hexdigest()==s['reference_sha256']==r['reference_sha256']
assert (r['reached'],r['reference_parity_count'],r['reference_parity_failures'])==(168,72,0)
Q=320;T=16;S=10**9
def close(a,b,eps=1e-9):
    assert math.isclose(a,b,rel_tol=0,abs_tol=eps),(a,b)
def mark(m):return (m['birth'],m['route'],m['class'],m['speed'])
def footprint(m):return (5,8)[m[2]]
def releases(g,t):
    if g=='Pulse' and t in (0,48):return [((t,0,0,v),40) for v in (5,15)]
    if g=='Merge' and t%16==0 and t<4800:return [((t,a,c,v),40) for a in (0,1) for c,v in ((0,5),(0,15),(1,7),(1,13))]
    return []
def source(g):
    out=Counter()
    for t in range(960 if g=='Pulse' else 14400):out.update(dict(releases(g,t)))
    return out
sources={g:source(g) for g in ('Pulse','Merge')}
def key(arm,c):return arm,c['geometry'],c['segments'],c['step_ticks']
def caplength(g,k):return [l for l in ([100] if g=='Pulse' else [100,150,80]) for _ in range(k)]
def advance(p,u,phi,arm,h):
    eta=.8 if arm.endswith('Eta8') else 0.
    beta=0. if arm.endswith('Vacuum') else .8
    x=(1-phi)*eta
    nu=beta*phi*phi*(1+x*x)/((1-x*x)**2)
    k=.4+nu;l=.5;pe=.4/k
    ek=math.exp(-k*h);el=math.exp(-l*h)
    # Independent analytic expression with a series near the repeated root.
    z=(l-k)*h
    cv=l*h*el*(1+z/2+z*z/6+z*z*z/24) if abs(z)<1e-6 else l*(ek-el)/(l-k)
    pn=pe+(p-pe)*ek
    un=pe+(u-pe)*el+(p-pe)*cv
    di=pe*h+(p-pe)*(-math.expm1(-k*h))/k-2*(un-u)
    return pn,un,di,nu
def inc(di):return math.floor(di*S+.5)
def quantile(a,b):
    # Independent monotone mass matching, rather than CDF integration.
    x=iter(sorted(a.items()));y=iter(sorted(b.items()))
    i=next(x,None);j=next(y,None);distance=0
    while i is not None and j is not None:
        t,n=i;u,m=j;k=min(n,m);distance+=k*abs(t-u)
        i=(t,n-k) if n>k else next(x,None)
        j=(u,m-k) if m>k else next(y,None)
    assert i is None and j is None
    return distance
oldcases={(x['config']['geometry'],x['config']['segments'],x['config']['step_ticks'],x['config']['model']):x['physical'] for x in old['cases']}
data={};count=Counter();undrained=[];max_inc_diff=0
for x in r['cases']:
    assert x['status']=='EXECUTED_FOR_RESEARCH'
    arm,g,k,j=key(x['arm'],x['config']);c=x['case'];p=c['physical']
    assert c['arm']==arm and p['config']==x['config']
    model='Mean' if arm.startswith('P2') else 'Exact'
    assert p['config']['model']==model
    H=960 if g=='Pulse' else 14400;stride=80 if g=='Pulse' else 320
    assert p['horizon_ticks']==H and p['checked_ticks']==H//j
    count['ticks']+=p['checked_ticks']
    lengths=caplength(g,k);caps=[l*Q//k for l in lengths]
    actual=Counter();marg=Counter();joint=defaultdict(Counter);age=0;birth=0
    for z in p['completions']:
        m=mark(z['mark']);t=z['tick'];n=z['mass'];assert n>0 and m[0]<=t<H and t%j==0
        route_lengths=[100] if g=='Pulse' else [[100,80],[150,80]][m[1]]
        v=10 if model=='Mean' else m[3]
        lower=sum(k*j*math.ceil(F(L*16,k*j*v)) for L in route_lengths)
        assert t-m[0]>=lower,(arm,g,k,j,m,t,lower)
        actual[m]+=n;marg[t]+=n;joint[m][t]+=n;age+=(t-m[0])*n;birth+=m[0]*n
        count['completion_records']+=1
    for z in p['remaining']:actual[mark(z['mark'])]+=z['mass']
    assert actual==sources[g] and sum(actual.values())==p['released']
    assert sum(marg.values())==p['completed'] and age==p['completed_age_tick_quanta'] and birth==p['completed_birth_tick_quanta']
    assert p['released_birth_tick_quanta']==sum(m[0]*n for m,n in sources[g].items())
    if p['completed']==p['released']:
        assert not p['remaining'];close(x['full_mean_age_s'],age/(p['completed']*T))
    else:
        assert x['full_mean_age_s'] is None
        undrained.append(dict(arm=arm,config=p['config'],released=p['released'],completed=p['completed'],remaining=sum(z['mass'] for z in p['remaining'])))
    close(x['conditional_mean_age_s'],age/(p['completed']*T))
    assert [z['tick'] for z in p['samples']]==list(range(0,H,stride))+[H]
    for z in p['samples']:
        assert z['released']==z['completed']+z['pending']+z['resident']
        assert z['released_birth']==z['completed_birth']+z['pending_birth']+z['resident_birth']
        assert len(z['credits'])==len(caps)
        assert all(sum(v)==K and min(v)>=0 for v,K in zip(z['credits'],caps))
        count['sample_ledgers']+=1
    assert sum(z['mass'] for z in p['remaining'])==p['samples'][-1]['pending']+p['samples'][-1]['resident']
    assert all(v<=K for v,K in zip(p['max_occupied'],caps))
    if arm in ('P3Static','P1Vacuum','P2Vacuum'):
        ref=oldcases[g,k,j,model]
        assert {k:v for k,v in p.items() if k!='peak_rows'}=={k:v for k,v in ref.items() if k!='peak_rows'}
        assert x['old_g05_physical_parity'] is True
        count['old_reference_parity']+=1
    else:assert x['old_g05_physical_parity'] is None
    if arm=='P3Static':assert not c['clocks']
    else:
        assert len(c['clocks'])==len(caps)
        pending_travel=Counter((z['cell'],mark(z['mark']),z['mass']) for z in p['remaining'] if z['cell'] is not None and z['due'] is None)
        actual_travel=Counter((i,mark(z['mark']),z['mass']) for i,cc in enumerate(c['clocks']) for z in cc['travelling'])
        assert pending_travel==actual_travel
        for i,(cc,K) in enumerate(zip(c['clocks'],caps)):
            assert cc['arm']==arm and cc['updates']==H//j
            count['clock_updates']+=cc['updates']
            assert cc['min_p']>=1/3-1e-12 and cc['min_u']>=1/3-1e-12 and cc['min_increment']>0
            assert H*S//T/3-1<=cc['clock']<=H*S//T
            assert cc['max_increment']<=j*S//16
            assert [z['tick'] for z in cc['samples']]==list(range(0,H,stride))
            prev=0
            for z in cc['samples']:
                assert 0<=z['pre_occupied']<=K
                phi=z['pre_occupied']/K;close(z['phi'],phi)
                pn,un,di,nu=advance(z['p'],z['u'],phi,arm,j/T)
                close(z['nu_per_s'],nu);close(z['next_p'],pn);close(z['next_u'],un)
                diff=abs(z['increment']-inc(di));assert diff<=1,(arm,g,k,j,i,z,diff)
                max_inc_diff=max(max_inc_diff,diff)
                assert z['clock_before']>=prev and z['clock_before']+z['increment']==z['clock_after']
                prev=z['clock_after'];count['clock_sample_checks']+=1
            assert cc['clock']>=prev
    data[(arm,g,k,j)]=(p,marg,joint)
assert len(data)==168 and len(undrained)==1
assert count['old_reference_parity']==72
for group in ('physical_comparisons','time_comparisons','space_comparisons'):
    for row in s[group]:
        a=row['reference'];b=row['comparison']
        p,x,xx=data[key(a['arm'],a['config'])];q,y,yy=data[key(b['arm'],b['config'])]
        if p['completed']==p['released'] and q['completed']==q['released']:
            assert xx.keys()==yy.keys()
            m=quantile(x,y)/(p['released']*T)
            z=sum(quantile(xx[i],yy[i]) for i in xx)/(p['released']*T)
            close(row['arrival_w1_s'],m);close(row['marked_w1_s'],z);assert z+1e-10>=m
            count['distance_checks']+=1
        else:
            assert row['arrival_w1_s'] is None and row['marked_w1_s'] is None
            count['censored_distance_refusals']+=1
        assert (row['reference_completed_quanta'],row['comparison_completed_quanta'])==(p['completed'],q['completed'])
# Independent actual coarse active merge, full arrivals and sample state.
g='Merge';arm='P1Eta8';j=8;k=1;H=14400;lengths=[100,150,80]
p=data[arm,g,k,j][0]
rawcase=next(x['case'] for x in r['cases'] if key(x['arm'],x['config'])==(arm,g,k,j))
cap=[l*Q for l in lengths];avail=cap.copy();ready=[Counter() for _ in lengths];trav=[Counter() for _ in lengths];credits=[Counter() for _ in lengths]
clock=[0]*3;prob=[1.]*3;mob=[1.]*3;pending=[deque(),deque()];complete=Counter();released=Counter()
snap={z['tick']:z for z in p['samples']}
cs=[{z['tick']:z for z in c['samples']} for c in rawcase['clocks']]
def occ(i):return sum(footprint(m)*n for (_,m),n in ready[i].items())+sum(footprint(m)*n for (_,m),n in trav[i].items())
def admit(i,rows,t):
    for m,n in rows:
        avail[i]-=footprint(m)*n
        trav[i][(clock[i]+math.ceil(F(lengths[i]*S,m[3])),m)]+=n
def take(i,t,q,room):
    out=[]
    for (due,m),n in sorted(ready[i].items()):
        if due>t or q<=0:break
        x=min(n,q,room//footprint(m))
        if not x:break
        if x==n:del ready[i][due,m]
        else:ready[i][due,m]-=x
        q-=x;room-=x*footprint(m);out.append((m,x))
        credits[i][t+j*math.ceil(F(lengths[i]*T,5*j))]+=x*footprint(m)
        if x<n:break
    return out
def check(t):
    z=snap[t]
    assert z['credits']==[[avail[i],occ(i),sum(credits[i].values())] for i in range(3)],t
    assert z['released']==sum(released.values()) and z['completed']==sum(complete.values())
    assert z['pending']==sum(n for a in pending for _,n in a)
    assert z['resident']==sum(sum(q.values()) for q in ready+trav)
for t in range(0,H,j):
    pre=[occ(i) for i in range(3)]
    for i in range(3):
        for due in list(credits[i]):
            if due<=t:avail[i]+=credits[i].pop(due)
        for due,m in sorted(trav[i]):
            if due<=clock[i]:ready[i][t,m]+=trav[i].pop((due,m))
    for m,n in releases(g,t):released[m]+=n;pending[m[1]].append((m,n))
    quota=24*j;recv=quota
    for m,n in take(2,t,7*j if 1920<=t<3200 else quota,10**18):complete[t,m]+=n
    for i in (1,0):
        rows=take(i,t,min(quota,recv),avail[2]);recv-=sum(n for m,n in rows);admit(2,rows,t)
    for i in (0,1):
        room=avail[i];q=quota;rows=[]
        while pending[i] and q:
            m,n=pending[i][0];x=min(n,q,room//footprint(m))
            if not x:break
            pending[i].popleft()
            if x<n:pending[i].appendleft((m,n-x))
            rows.append((m,x));q-=x;room-=x*footprint(m)
        admit(i,rows,t)
    if t in snap:check(t)
    for i in range(3):
        pn,un,di,nu=advance(prob[i],mob[i],pre[i]/cap[i],arm,j/T)
        step=inc(di)
        if t in cs[i]:
            z=cs[i][t];assert pre[i]==z['pre_occupied']
            close(prob[i],z['p']);close(mob[i],z['u'])
            assert abs(clock[i]-z['clock_before'])<=2,(t,i,clock[i],z['clock_before'])
        prob[i]=pn;mob[i]=un;clock[i]+=step
check(H)
assert complete==Counter({(z['tick'],mark(z['mark'])):z['mass'] for z in p['completions']})
for i,c in enumerate(rawcase['clocks']):
    assert abs(clock[i]-c['clock'])<=2
    close(prob[i],c['p']);close(mob[i],c['u'])
w=s['witness_p1']['rows'];assert [z['birth_moment_veh_s'] for z in w]==[0.,4.] and [z['exited_mass_quanta'] for z in w]==[160,160]
assert all(z['exited_mass_quanta']==0 for z in s['witness_p2']['rows'])
D=s['precommitted_discriminator']
assert D['p1_vs_p3_marked_w1_s']>D['p1_adjacent_marked_w1_s'] and D['p1_vs_p2_marked_w1_s']>D['p1_adjacent_marked_w1_s']
assert all(D[x] for x in ('positive_clock','active_response','d13_mark_check','effects_exceed_adjacent_difference'))
assert s['proposed_candidate']=='P1'
print(json.dumps(dict(status='VERIFIED_SCOPED',**count,undrained=undrained,max_sample_increment_difference_units=max_inc_diff,
 independent_active_merge_replays=1,independent_active_merge_completion_records=len(complete),
 scope='all archived exact marks, sampled clocks and quantile distances, one independent active coarse merge replay; not all trajectories independently generated'),indent=2))
