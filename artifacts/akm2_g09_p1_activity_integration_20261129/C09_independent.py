"""Independent G09 ledger/choice/seat checks and one P1 road replay.
Replays all physical sample ledgers from actual passages, and one complete
coarse window with independent mobility and threshold implementation.
"""
from pathlib import Path
from collections import defaultdict,Counter,deque
from fractions import Fraction as F
import hashlib,json,math
A=Path(__file__).parent
ROOT=A.parents[1]
raw=(A/'C07_lab.json').read_bytes();r=json.loads(raw);s=json.loads((A/'C08_summary.json').read_bytes())
assert hashlib.sha256(raw).hexdigest()==s['source_sha256']
g06=(ROOT/'artifacts/akm2_g06_service_certificate_20261129/C07_service.json').read_bytes()
g08=(ROOT/'artifacts/akm2_g08_marked_clock_selection_20261129/C10_DECISION.json').read_bytes()
assert hashlib.sha256(g06).hexdigest()==r['original_service_sha256']
assert hashlib.sha256(g08).hexdigest()==r['selection_sha256']
assert r['original_all_mode_bound']==json.loads(g06)['original_all_mode_bound']
assert r['original_unsupported_legs']==json.loads(g06)['source_unsupported_legs_native']
assert r['model_identity']==json.loads(g08)['selected_identity']==s['model_identity']
assert r['cases_reached']==12 and s['case_count']==12
T=16;Q=320;S=10**9;H=1000*T;END=1800*T
L=[150,60,60,130,130,80]*2
IDS=['approach','bridge','upper_exit','long','lower_exit','exit','r_approach','r_bridge','r_upper_exit','r_long','r_lower_exit','r_exit']
PATHS=[[0,1,2,5],[0,3,4,5],[11,8,7,6],[11,10,9,6]]
heads=['x','u','z','v','z','d','s','x','u','x','v','z']
xy={'s':(0,0),'x':(150,0),'u':(200,30),'v':(200,-80),'z':(250,0),'d':(330,0)}
caps=[l*Q for l in L];count=Counter();max_increment_diff=0
def near(a,b,eps=1e-9):
    assert math.isclose(a,b,rel_tol=0,abs_tol=eps),(a,b)
def mark(m):return (m['birth'],m['route'],m['class'],m['speed'])
def ell(m):return (5,8)[m[2]]*Q
def mode(i):return ['Car','Car','Car','Bus','Bus','Noncar'][i%6]
def rank(i,seed):
    mask=(1<<64)-1;x=(i+seed+0x9e3779b97f4a7c15)&mask
    x=((x^(x>>30))*0xbf58476d1ce4e5b9)&mask;x=((x^(x>>27))*0x94d049bb133111eb)&mask
    return ((x^(x>>31))>>11)/2**53
def mobility(p,u,phi,h):
    x=(1-phi)*.8;nu=.8*phi*phi*(1+x*x)/(1-x*x)**2
    k=.4+nu;l=.5;pe=.4/k
    ek=math.exp(-k*h);el=math.exp(-l*h);z=(l-k)*h
    cv=l*h*el*(1+z/2+z*z/6+z**3/24) if abs(z)<1e-6 else l*(ek-el)/(l-k)
    pn=pe+(p-pe)*ek;un=pe+(u-pe)*el+(p-pe)*cv
    di=pe*h+(p-pe)*(-math.expm1(-k*h))/k-2*(un-u)
    return pn,un,math.floor(di*S+.5),nu
def ck(c):return (c['service'],c['information'],c['step_ticks'],c['seed'])
def score(w,h,field):
    ps=w['persons'];ls=[l for p in ps for l in (p['out'],p['home']) if l['unsupported'] is None]
    a=[(l['done_tick']-l['request_tick'])/T for l in ls if l['done_tick'] is not None and l['done_tick']<h]
    tail=[(h-l['request_tick'])/T for l in ls if l['done_tick'] is None or l['done_tick']>=h]
    n=2*len(ps);z=w[field];v=math.fsum(math.exp(-x/120) for x in a)/n
    u=v+math.fsum(math.exp(-x/120) for x in tail)/n
    assert (z['requested'],z['supported'],z['unavailable'],z['completed'],z['unfinished_supported'])==(n,len(ls),n-len(ls),len(a),len(tail))
    near(z['realized'],v);near(z['eventual_upper'],u);near(z['restricted_exposure_veh_s'],sum(a)+sum(tail))
    if a:
        near(z['conditional_mean_s'],sum(a)/len(a));near(z['effective_cost_s'],-120*math.log(v))
        assert len(a)/n*math.exp(-sum(a)/len(a)/120)<=v+1e-12
    else:assert z['effective_cost_s'] is None and z['conditional_mean_s'] is None
    count['score_checks']+=1
def verify_window(w,prior_away):
    global max_increment_diff
    c=w['config'];j=c['step_ticks'];ps=w['persons'];n=w['population'];f=w['fleet'];ds=w['dispatches']
    assert len(ps)==n and len(ds)==len(f['carriers'])
    assert [p['id'] for p in ps]==list(range(n))
    assert f['drained'] and f['credit_drained'] and f['shared_class_ticks']>0
    assert f['checked_ticks']==END//j
    count['ticks']+=f['checked_ticks']
    for p in ps:
        i=p['id'];assert p['mode']==mode(i) and p['initial_away']==(i in prior_away)
        out,home=p['out'],p['home'];assert (out['request_tick'],home['request_tick'])==(2*i*T,(400+2*i)*T)
        base='PRIOR_AWAY' if i in prior_away else 'NONCAR_UNSUPPORTED' if mode(i)=='Noncar' else None
        assert out['unsupported']==base
        assert home['unsupported']==(base or ('NO_RETURN_SERVICE' if mode(i)=='Bus' and c['service']=='OutOnly' else None))
        for l in (out,home):
            if l['unsupported'] is not None:assert l['carrier'] is l['dispatch_tick'] is l['done_tick'] is None
            if l['done_tick'] is not None:assert l['request_tick']<=l['dispatch_tick']<=l['done_tick']<END
        if home['done_tick'] is not None:assert out['done_tick'] is not None and home['dispatch_tick']>=out['done_tick']+60*T
        count['person_checks']+=1
    # Independently reconstruct every slot and boarding choice from actual arrival times.
    assigned=set();by_dispatch=defaultdict(list)
    for d in ds:by_dispatch[d['tick']].append(d)
    for t in range(0,END,T):
        expected=[]
        for back in (False,True):
            k='home' if back else 'out'
            for m in ('Car','Bus'):
                if m=='Bus' and (t//T not in ((440,600,760) if back else (60,140,240)) or (back and c['service']=='OutOnly')):continue
                eligible=[]
                for p in ps:
                    l=p[k];i=p['id']
                    if p['mode']!=m or l['unsupported'] is not None or (i,back) in assigned:continue
                    if back and p['out']['done_tick'] is None:continue
                    ready=max(l['request_tick'],p['out']['done_tick']+60*T) if back else l['request_tick']
                    if ready<=t:eligible.append((ready,i))
                riders=[i for _,i in sorted(eligible)[:(1 if m=='Car' else 8)]]
                if m=='Car' and not riders:continue
                found=[d for d in by_dispatch[t] if d['mode']==m and d['back']==back]
                assert len(found)==1,(t,m,back,riders,found)
                d=found[0];expected.append(d['carrier'])
                assert d['riders']==riders and d['seats']==(1 if m=='Car' else 8)
                assert d['done_tick'] is not None
                if m=='Bus':
                    assert d['route']==(2 if back else 0) and d['speed']==7
                    count['bus_slots']+=1
                else:assert d['carrier']==2*riders[0]+int(back) and d['speed']==(5 if riders[0]%2==0 else 15)
                for i in riders:
                    l=ps[i][k];assert (i,back) not in assigned
                    assigned.add((i,back))
                    assert (l['carrier'],l['dispatch_tick'],l['done_tick'])==(d['carrier'],t,d['done_tick'])
                    count['rider_assignments']+=1
        assert sorted(expected)==sorted(d['carrier'] for d in by_dispatch[t])
    assert sum(p[k]['carrier'] is not None for p in ps for k in ('out','home'))==len(assigned)
    away=[p['id'] for p in ps if p['initial_away'] or (p['out']['done_tick'] is not None and p['home']['done_tick'] is None)]
    assert away==w['final_away']
    chains=[p for p in ps if p['out']['done_tick'] is not None and p['home']['done_tick'] is not None]
    assert len(chains)==w['completed_chains'] and sum(p['mode']=='Bus' for p in chains)==w['bus_completed_chains']
    reasons=Counter();done_modes=Counter()
    for p in ps:
        for k in ('out','home'):
            l=p[k]
            reason='COMPLETED' if l['done_tick'] is not None else l['unsupported'] or ('CARRIER_NOT_COMPLETED' if l['carrier'] is not None else 'PARENT_NOT_COMPLETED' if k=='home' and p['out']['done_tick'] is None else 'NO_SEAT_OR_MISSED_SLOT' if p['mode']=='Bus' else 'NOT_DISPATCHED')
            reasons[reason]+=1
            if reason=='COMPLETED':done_modes[p['mode']]+=1
    assert reasons==w['leg_status'] and done_modes==w['mode_completed']
    score(w,H,'access');score(w,END,'final_access')
    # Rebuild occupancy and travelling credits from actual entry/exit events.
    by_car=defaultdict(list);enter=defaultdict(list);leave=defaultdict(list)
    for x in f['passages']:
        m=mark(x['mark']);i=x['edge'];t=x['entered'];u=x['exited']
        assert t%T==u%T==0 and u-t>=math.ceil(F(L[i]*T,m[3]))
        if i==1:assert not 80*T<=t<160*T
        by_car[x['id']].append(x);enter[t,i].append(x);leave[u,i].append(x)
        count['passage_checks']+=1
    assert all(len(x)==1 for x in enter.values()) and all(len(x)==1 for x in leave.values())
    dmap={d['carrier']:d for d in ds};assert len(dmap)==len(ds)
    assert len(set(mark(x['mark']) for x in f['carriers']))==len(ds)
    for x in f['carriers']:
        d=dmap[x['id']];m=mark(x['mark'])
        assert m==(d['tick'],d['route'],int(d['mode']=='Bus'),d['speed'])
        p=by_car[x['id']];assert [z['edge'] for z in p]==PATHS[m[1]]
        assert all(a['exited']==b['entered'] for a,b in zip(p,p[1:]))
        assert p[0]['entered']>=m[0] and p[-1]['exited']==x['done']==d['done_tick']
        count['carrier_checks']+=1
    # Entry/exit event prefixes reproduce exact stock and credit at sampled ticks.
    clocks=f['clocks'];assert len(clocks)==12
    for i,cc in enumerate(clocks):
        assert cc['arm']=='P1Eta8' and cc['updates']==END//j and cc['min_u']>=1/3-1e-12 and cc['min_p']>=1/3-1e-12
        assert cc['min_increment']>0 and cc['max_increment']<=j*S//T and not cc['travelling']
        count['clock_updates']+=cc['updates']
        for z in cc['samples']:
            t=z['tick'];pre=sum(ell(mark(p['mark'])) for p in f['passages'] if p['edge']==i and p['entered']<t<=p['exited'])
            assert z['pre_occupied']==pre
            phi=pre/caps[i];close=mobility(z['p'],z['u'],phi,j/T)
            near(z['phi'],phi);near(z['nu_per_s'],close[3]);near(z['next_p'],close[0]);near(z['next_u'],close[1])
            diff=abs(z['increment']-close[2]);assert diff<=1;max_increment_diff=max(diff,max_increment_diff)
            assert z['clock_after']==z['clock_before']+z['increment']
            count['clock_samples']+=1
    for z in f['samples']:
        t=z['tick'];credits=[]
        for i,K in enumerate(caps):
            occ=sum(ell(mark(p['mark'])) for p in f['passages'] if p['edge']==i and p['entered']<=t<p['exited'])
            delay=j*math.ceil(F(L[i]*T,5*j))
            inflight=sum(ell(mark(p['mark'])) for p in f['passages'] if p['edge']==i and p['exited']<=t<p['exited']+delay)
            credits.append([K-occ-inflight,occ,inflight])
        assert credits==z['credits'] and all(min(x)>=0 for x in credits)
        released=sum(d['tick']<=t for d in ds);completed=sum(d['done_tick']<=t for d in ds)
        pending=sum(d['tick']<=t<by_car[d['carrier']][0]['entered'] for d in ds)
        assert (z['released'],z['completed'],z['pending'],z['resident'])==(released,completed,pending,released-completed-pending)
        count['sample_ledgers']+=1
    # All completed car link reports and latest delivered observation at actual departure.
    expected=defaultdict(list)
    for p in f['passages']:
        if p['mark']['class']==0:
            stamp=(p['exited']//(20*T)+1)*20*T
            if stamp<END:expected[stamp,p['edge']].append(p)
    rep=defaultdict(list)
    for z in w['reports']:
        p=z['observation'];i=IDS.index(p['key']['id']);t=int(p['stamp_s']*T);rows=expected.pop((t,i))
        assert z['channel']=='server' and p['key']['class']=='car' and p['sensor_xy']==list(xy[heads[i]])
        assert p['mass_veh']==len(rows)
        near(p['seconds'],sum(x['exited']-x['entered'] for x in rows)/T/len(rows))
        assert p['start_s']==min(x['entered'] for x in rows)/T and p['end_s']==max(x['exited'] for x in rows)/T
        assert p['end_s']<p['stamp_s']
        rep[i].append(p);count['report_checks']+=1
    assert not expected
    R=1000 if c['information']=='Wide' else 120
    for d in ds:
        if d['mode']=='Bus':assert d['route_decision'] is None;continue
        z=d['route_decision'];o=z['snapshot'];t=d['tick']/T;node='d' if d['back'] else 's'
        assert o['time_s']==t and o['decision']=='origin'
        assert [v['key']['id'] for v in o['costs']]==IDS
        costs={};got=0
        for i,v in enumerate(o['costs']):
            es=[]
            for p in rep[i]:
                distance=math.dist(xy[node],p['sensor_xy']);arr=p['stamp_s']+40+distance/10
                if distance<=R and arr<=t and t-p['stamp_s']<=80:es.append((p['stamp_s'],p,arr))
            if es:
                _,p,arr=max(es,key=lambda x:x[0])
                assert v['stamp_s']==p['stamp_s'] and v['source']=='server:'+p['source'] and v['population']==p['population']
                near(v['delivered_s'],arr);near(v['age_s'],t-p['stamp_s']);near(v['seconds'],p['seconds']);got+=1
            else:
                assert v['stamp_s'] is None and v['source']=='DECLARED_PRIOR';near(v['seconds'],L[i]/10+4)
            costs[i]=v['seconds'];count['delivered_key_checks']+=1
        near(o['coverage_fraction'],got/12)
        alts=z['decision']['alternatives'];want=PATHS[2:] if d['back'] else PATHS[:2]
        assert {tuple(a['commitment']['links']) for a in alts}=={tuple(IDS[i] for i in p) for p in want}
        uses=Counter(i for p in want for i in p);weights=[]
        for a in alts:
            path=[IDS.index(k) for k in a['commitment']['links']]
            length=sum(L[i] for i in path);size=sum(L[i]/uses[i] for i in path)/length;cost=sum(costs[i] for i in path)
            near(a['path_size'],size);near(a['generalized_cost_s'],cost)
            weights.append(size*math.exp(-cost/12))
        u=rank(d['carrier'],c['seed']);near(z['rank'],u);cumulative=0.;chosen=alts[-1]
        for a,x in zip(alts,weights):
            near(a['probability'],x/sum(weights));cumulative+=a['probability']
            if u<cumulative:chosen=a;break
        assert [IDS[i] for i in PATHS[d['route']]]==chosen['commitment']['links']
        count['route_checks']+=1
    count['windows']+=1
    return set(away)

cases={}
for x in r['cases']:
    assert x['status']=='EXECUTED_FOR_RESEARCH'
    c=x['case'];cases[ck(c['config'])]=c;away=set();p=90;pending=0;req=done=0
    for i,e in enumerate(c['epochs']):
        w=e['window'];assert e['index']==i and w['population']==p
        away=verify_window(w,away);req+=2*p;done+=w['final_access']['completed']
        o=e['observed'];b=e['before'];n=e['after']
        assert o['stamp_s']==3600*i+1000 and o['city_identity']==e['city_identity']
        near(o['costs'][0][1],w['access']['effective_cost_s'])
        assert b['allocations']==[p] and b['pending_increment']==pending
        if i<2:
            pending+=12
            assert w['access']['effective_cost_s']>120 # observed negative growth discriminator
            assert n['allocations']==[p] and n['pending_increment']==pending and n['added']==[0]
            assert n['epoch_s']==3600*(i+1) and n['consumed_access_stamp_s']==o['stamp_s']<n['epoch_s']
            assert p+pending==90+12*(i+1)
            count['growth_updates']+=1
        else:assert n is None
    assert sorted(away)==c['final_away'] and (req,done,req-done)==(c['cumulative_requested'],c['cumulative_completed'],c['cumulative_unmet'])
    assert c['final_growth']['allocations']==[90] and c['final_growth']['pending_increment']==24
assert len(cases)==12 and count['windows']==36 and count['growth_updates']==24
for x in s['comparisons']:
    m=x['matched'];a=cases[ck(x['reference'])]['epochs'][m['epoch']]['window'];b=cases[ck(x['comparison'])]['epochs'][m['epoch']]['window']
    delta=[];ages=[];a_only=b_only=0
    for u,v in zip(a['persons'],b['persons']):
        assert u['id']==v['id']
        for k in ('out','home'):
            p=u[k];q=v[k]
            assert p['request_tick']==q['request_tick']
            f=p['done_tick'] if p['done_tick'] is not None and p['done_tick']<H else None
            g=q['done_tick'] if q['done_tick'] is not None and q['done_tick']<H else None
            a_only+=int(f is not None and g is None);b_only+=int(g is not None and f is None)
            benefit=lambda t,l:0 if t is None else math.exp(-(t-l['request_tick'])/T/120)
            delta.append(benefit(g,q)-benefit(f,p))
            if f is not None and g is not None:ages.append((g-f)/T)
    assert m['reference_only_completed']==a_only and m['comparison_only_completed']==b_only
    assert (m['score_better_legs'],m['score_worse_legs'],m['score_same_legs'])==(sum(z>0 for z in delta),sum(z<0 for z in delta),sum(z==0 for z in delta))
    near(m['score_gain_sum'],math.fsum(z for z in delta if z>0));near(m['score_harm_sum'],-math.fsum(z for z in delta if z<0))
    near(m['common_population_score_delta'],math.fsum(delta)/len(delta))
    near(m['both_completed_mean_age_delta_s'],sum(ages)/len(ages));near(m['both_completed_max_abs_age_delta_s'],max(map(abs,ages)))
    count['paired_legs']+=len(delta);count['paired_comparisons']+=1
# Independent full P1 road replay for one coarse paired/wide window, with
# fixed archived dispatch inputs, not a separate closed-loop policy run.
w=cases['Paired','Wide',8,7]['epochs'][0]['window'];f=w['fleet'];j=8
ds=defaultdict(list)
for d in w['dispatches']:ds[d['tick']].append(d)
av=caps.copy();travel=[{} for _ in L];ready=[{} for _ in L];credits=[Counter() for _ in L]
clock=[0]*12;prob=[1.]*12;mob=[1.]*12;pending=deque();owner={};passages=[];completed=set()
sample={z['tick']:z for z in f['samples']}
cs=[{z['tick']:z for z in x['samples']} for x in f['clocks']]
def occ(i):return sum(ell(m) for _,m in travel[i])+sum(ell(m) for _,m in ready[i])
def admit(i,m,t):
    assert av[i]>=ell(m);av[i]-=ell(m)
    due=clock[i]+math.ceil(F(L[i]*S,m[3]));travel[i][due,m]=1
    owner[m][2]=t
def check(t):
    z=sample[t];assert z['credits']==[[av[i],occ(i),sum(credits[i].values())] for i in range(12)],t
    assert z['released']==len(owner) and z['completed']==len(completed) and z['pending']==len(pending)
for t in range(0,END,j):
    pre=[occ(i) for i in range(12)]
    for d in sorted(ds[t],key=lambda d:(t,d['route'],int(d['mode']=='Bus'),d['speed'])):
        m=(t,d['route'],int(d['mode']=='Bus'),d['speed']);owner[m]=[d['carrier'],0,None];pending.append(m)
    for i in range(12):
        for due in list(credits[i]):
            if due<=t:av[i]+=credits[i].pop(due)
        for due,m in sorted(travel[i]):
            if due<=clock[i]:del travel[i][due,m];ready[i][t,m]=1
    if t%T==0:
        recv=[True]*12
        if 80*T<=t<160*T:recv[1]=False
        for i in range(12):
            if not ready[i]:continue
            key=min(ready[i]);due,m=key
            if due>t:continue
            ident,pos,entered=owner[m];path=PATHS[m[1]];assert path[pos]==i
            nxt=path[pos+1] if pos+1<len(path) else None
            if nxt is not None and (not recv[nxt] or av[nxt]<ell(m)):continue
            del ready[i][key];credits[i][t+j*math.ceil(F(L[i]*T,5*j))]+=ell(m)
            passages.append((ident,i,entered,t,m))
            if nxt is None:completed.add(ident)
            else:owner[m][1]+=1;admit(nxt,m,t);recv[nxt]=False
        retained=deque();blocked=set()
        while pending:
            m=pending.popleft();i=PATHS[m[1]][0]
            if i in blocked or not recv[i] or av[i]<ell(m):blocked.add(i);retained.append(m);continue
            admit(i,m,t);recv[i]=False
        pending=retained
    if t in sample:check(t)
    for i in range(12):
        pn,un,inc,nu=mobility(prob[i],mob[i],pre[i]/caps[i],j/T)
        if t in cs[i]:
            z=cs[i][t];assert z['pre_occupied']==pre[i]
            near(z['p'],prob[i]);near(z['u'],mob[i]);assert abs(z['clock_before']-clock[i])<=2
        prob[i]=pn;mob[i]=un;clock[i]+=inc
check(END)
assert passages==[(p['id'],p['edge'],p['entered'],p['exited'],mark(p['mark'])) for p in f['passages']]
assert all(abs(x['clock']-y)<=2 for x,y in zip(f['clocks'],clock))
print(json.dumps(dict(status='VERIFIED_SCOPED',**count,max_sample_increment_difference_units=max_increment_diff,
    independent_road_replays=1,independent_road_passages=len(passages),
    scope='all actual carrier/seat/location/credit and causal source decisions; all sample clock and access checks; one independent P1 road replay using archived dispatches, not independent full closed-loop trajectories'),indent=2))
