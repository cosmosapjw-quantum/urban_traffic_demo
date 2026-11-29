"""Independent G10 owner, gate, macro-report, clock, score and product audit."""
from pathlib import Path
from collections import defaultdict, Counter, deque
from fractions import Fraction as F
import json, hashlib, math

A=Path(__file__).parent; ROOT=A.parents[1]
T=16;Q=320;S=10**9;H=1000*T;END=1800*T
L=[80,40,40,80,80,40]*2
IDS=['approach','bridge','upper_exit','long','lower_exit','exit','r_approach','r_bridge','r_upper_exit','r_long','r_lower_exit','r_exit']
PATHS=[[0,1,2,5],[0,3,4,5],[11,8,7,6],[11,10,9,6]]
heads=['x','u','z','v','z','d','s','x','u','x','v','z']
xy={'s':(0,0),'x':(80,0),'u':(110,20),'v':(110,-60),'z':(140,0),'d':(180,0)}
C=Counter();max_inc=0
def near(a,b,tol=1e-9):assert math.isclose(a,b,rel_tol=0,abs_tol=tol),(a,b)
def load(name):
    raw=(A/name).read_bytes();return json.loads(raw),hashlib.sha256(raw).hexdigest()
def mark(m):return (m['birth'],m['route'],m['class'],m['speed'])
def ell(m):return (5,8)[m[2]]*Q
def mode(i):return ['Car','Car','Car','Bus','Bus','Noncar'][i%6]
def preferred(i):return [5,7,9,11,13,15][(i//6+i%6)%6]
def represented(v,typ):
    b={'Exact':1,'Bin2':2,'Bin4':4}[typ]
    lo=v//b*b;hi=lo+b
    return max(1,lo) if v-lo<=hi-v else hi
def rank(i,seed):
    mask=(1<<64)-1;x=(i+seed+0x9e3779b97f4a7c15)&mask
    x=((x^(x>>30))*0xbf58476d1ce4e5b9)&mask;x=((x^(x>>27))*0x94d049bb133111eb)&mask
    return ((x^(x>>31))>>11)/2**53
def mobility(p,u,phi,h):
    x=(1-phi)*.8;nu=.8*phi*phi*(1+x*x)/(1-x*x)**2
    k=.4+nu;l=.5;pe=.4/k;ek=math.exp(-k*h);el=math.exp(-l*h);z=(l-k)*h
    cv=l*h*el*(1+z/2+z*z/6+z**3/24) if abs(z)<1e-6 else l*(ek-el)/(l-k)
    pn=pe+(p-pe)*ek;un=pe+(u-pe)*el+(p-pe)*cv
    di=pe*h+(p-pe)*(-math.expm1(-k*h))/k-2*(un-u)
    return pn,un,math.floor(di*S+.5),nu
def bound(p,h):return 2*(min(p//2,h)+min(p//3,24))
def spec_key(s):return s['profile'],s['step_ticks'],s['segments'],s['velocity'],s['seed']
def score(w,h,field):
    ls=[l for p in w['persons'] for l in (p['out'],p['home']) if l['unsupported'] is None]
    a=[(l['done_tick']-l['request_tick'])/T for l in ls if l['done_tick'] is not None and l['done_tick']<h]
    tail=[(h-l['request_tick'])/T for l in ls if l['done_tick'] is None or l['done_tick']>=h]
    n=2*w['population'];z=w[field];v=math.fsum(math.exp(-x/120) for x in a)/n
    u=v+math.fsum(math.exp(-x/120) for x in tail)/n
    assert (z['requested'],z['supported'],z['unavailable'],z['completed'],z['unfinished_supported'])==(n,len(ls),n-len(ls),len(a),len(tail))
    near(z['realized'],v);near(z['eventual_upper'],u);near(z['restricted_exposure_veh_s'],sum(a)+sum(tail))
    if a:near(z['conditional_mean_s'],sum(a)/len(a));near(z['effective_cost_s'],-120*math.log(v))
    else:assert z['effective_cost_s'] is None and z['conditional_mean_s'] is None
    assert z['completed']<=bound(w['population'],h//T)
    C['score_checks']+=1
def verify(wrap,prior_away):
    global max_inc
    w=wrap['data'];spec=wrap['spec'];j=spec['step_ticks'];k=spec['segments'];p=w['population'];ps=w['persons'];f=w['fleet'];ds=w['dispatches']
    weekday=spec['profile']=='Weekday';span,offset=(120,240) if weekday else (240,300)
    slots=((40,80,140),(260,340,420)) if weekday else ((60,150,260),(340,460,580))
    assert len(ps)==p and len(ds)==len(f['carriers'])
    assert wrap['cutoff_completion_upper']==bound(p,1000) and wrap['final_completion_upper']==bound(p,1800)
    assert f['checked_ticks']==END//j;C['ticks']+=f['checked_ticks']
    assert wrap['location_ledger_valid']==f['drained']
    assigned=set();dmap={d['carrier']:d for d in ds};assert len(dmap)==len(ds)
    bydispatch=defaultdict(list)
    for d in ds:bydispatch[d['tick'],d['mode'],d['back']].append(d)
    expected_keys=set()
    for i,x in enumerate(ps):
        assert x['id']==i and x['mode']==mode(i) and x['initial_away']==(i in prior_away)
        o,h=x['out'],x['home'];assert (o['request_tick'],h['request_tick'])==(span*i//p*T,(offset+span*i//p)*T)
        base='PRIOR_AWAY' if i in prior_away else 'NONCAR_UNSUPPORTED' if mode(i)=='Noncar' else None
        assert o['unsupported']==h['unsupported']==base
        for l in (o,h):
            if l['unsupported'] is not None:assert l['carrier'] is l['dispatch_tick'] is l['done_tick'] is None
            if l['done_tick'] is not None:assert l['request_tick']<=l['dispatch_tick']<=l['done_tick']<END
        if h['dispatch_tick'] is not None:assert o['done_tick'] is not None and h['dispatch_tick']>=max(h['request_tick'],o['done_tick']+60*T)
        C['person_checks']+=1
    # Reconstruct earliest eligible queue from actual observed parent completion.
    for back in (False,True):
      for m in ('Car','Bus'):
        name='home' if back else 'out';ready=[]
        for x in ps:
            l=x[name]
            if x['mode']!=m or l['unsupported'] is not None:continue
            if back and x['out']['done_tick'] is None:continue
            r=max(l['request_tick'],x['out']['done_tick']+60*T) if back else l['request_tick']
            ready.append((r,x['id']))
        q=deque(sorted(ready))
        for t in (range(0,END,T) if m=='Car' else (x*T for x in slots[back])):
            riders=[]
            while q and q[0][0]<=t and len(riders)<(1 if m=='Car' else 8):riders.append(q.popleft()[1])
            if m=='Car' and not riders:continue
            z=bydispatch[t,m,back];assert len(z)==1,(t,m,back,riders)
            d=z[0];expected_keys.add((t,m,back));assert d['riders']==riders and d['seats']==(1 if m=='Car' else 8)
            if m=='Bus':
                assert d['route']==(2 if back else 0) and d['speed']==7 and d['route_decision'] is None;C['bus_slots']+=1
            else:assert d['carrier']==2*riders[0]+int(back) and d['speed']==represented(preferred(riders[0]),spec['velocity'])
            for i in riders:
                l=ps[i][name];assert (i,back) not in assigned;assigned.add((i,back))
                assert (l['carrier'],l['dispatch_tick'],l['done_tick'])==(d['carrier'],t,d['done_tick'])
                C['rider_assignments']+=1
    assert set(bydispatch)==expected_keys
    assert sum(p[l]['carrier'] is not None for p in ps for l in ('out','home'))==len(assigned)
    assert dict(wrap['original_preferred_speed'])=={d['carrier']:preferred(d['riders'][0]) for d in ds if d['mode']=='Car'}
    away=[x['id'] for x in ps if x['initial_away'] or x['out']['done_tick'] is not None and x['home']['done_tick'] is None]
    assert away==w['final_away']
    chains=[x for x in ps if x['out']['done_tick'] is not None and x['home']['done_tick'] is not None]
    assert len(chains)==w['completed_chains'] and sum(x['mode']=='Bus' for x in chains)==w['bus_completed_chains']
    reasons=Counter()
    for x in ps:
        for l in ('out','home'):
            v=x[l];why='COMPLETED' if v['done_tick'] is not None else v['unsupported'] or ('CARRIER_NOT_COMPLETED' if v['carrier'] is not None else 'PARENT_NOT_COMPLETED' if l=='home' and x['out']['done_tick'] is None else 'NO_SEAT_OR_MISSED_SLOT' if x['mode']=='Bus' else 'NOT_DISPATCHED')
            reasons[why]+=1
    assert reasons==w['leg_status']
    score(w,H,'access');score(w,END,'final_access')
    cells=[l for l in L for _ in range(k)];caps=[l*Q//k for l in cells]
    paths=[[i*k+r for i in path for r in range(k)] for path in PATHS]
    bycar=defaultdict(list);entries=Counter();exits=Counter();intervals=defaultdict(list);out_events=defaultdict(list)
    macro=[];first={}
    for z in f['passages']:
        m=mark(z['mark']);i=z['edge'];a=z['entered'];b=z['exited']
        assert a%T==b%T==0 and b-a>=math.ceil(F(cells[i]*T,k*m[3]))
        if weekday and i==k:assert not 40*T<=a<100*T
        bycar[z['id']].append(z);entries[a,i]+=1;exits[b,i]+=1
        intervals[i].append((a,b,ell(m)));out_events[i].append((b,ell(m)))
        if i%k==0:first[z['id']]=a
        if i%k==k-1:
            macro.append(dict(id=z['id'],mark=z['mark'],edge=i//k,entered=first.pop(z['id']),exited=b))
        C['passage_checks']+=1
    pending=[];live=[];done=[]
    for z in f['carriers']:
        d=dmap[z['id']];m=mark(z['mark']);path=paths[m[1]];rows=bycar[z['id']]
        assert m==(d['tick'],d['route'],int(d['mode']=='Bus'),d['speed'])
        assert [x['edge'] for x in rows]==path[:len(rows)]
        assert all(x['exited']==y['entered'] for x,y in zip(rows,rows[1:]))
        if z['done'] is not None:
            assert len(rows)==len(path) and z['done']==rows[-1]['exited']==d['done_tick'];done.append(z)
        elif z['entered'] is None:
            assert not rows and d['done_tick'] is None;pending.append(z)
        else:
            i=path[len(rows)];assert z['position']==len(rows) and d['done_tick'] is None
            assert not rows or rows[-1]['exited']==z['entered']
            intervals[i].append((z['entered'],END+T,ell(m)));entries[z['entered'],i]+=1;live.append(z)
            if weekday and i==k:assert not 40*T<=z['entered']<100*T
        C['carrier_checks']+=1
    assert all(v==1 for v in entries.values()) and all(v==1 for v in exits.values())
    assert len({mark(x['mark']) for x in f['carriers']})==len(ds)
    assert f['drained']==(not pending and not live)
    assert wrap['macro_passages']==(macro if k>1 else [])
    for z in f['samples']:
        t=z['tick'];at=min(t,END-j);credit=[]
        for i,K in enumerate(caps):
            occ=sum(n for a,b,n in intervals[i] if a<=at<b)
            delay=j*math.ceil(F(cells[i]*T,k*5*j))
            inflight=sum(n for b,n in out_events[i] if b<=at<b+delay)
            credit.append([K-occ-inflight,occ,inflight])
        assert credit==z['credits'],(spec,p,t,credit,z['credits'])
        assert all(min(x)>=0 for x in credit)
        released=sum(d['tick']<=at for d in ds);completed=sum(d['done_tick'] is not None and d['done_tick']<=at for d in ds)
        pending_count=sum(d['tick']<=at and (not bycar[d['carrier']] and next(x for x in f['carriers'] if x['id']==d['carrier'])['entered'] is None or
            (bycar[d['carrier']][0]['entered'] if bycar[d['carrier']] else next(x for x in f['carriers'] if x['id']==d['carrier'])['entered']) is not None and
            at<(bycar[d['carrier']][0]['entered'] if bycar[d['carrier']] else next(x for x in f['carriers'] if x['id']==d['carrier'])['entered'])) for d in ds)
        assert (z['released'],z['completed'],z['pending'],z['resident'])==(released,completed,pending_count,released-completed-pending_count)
        C['sample_ledgers']+=1
    for i,c in enumerate(f['clocks']):
        assert c['arm']=='P1Eta8' and c['updates']==END//j and c['min_u']>=1/3-1e-12 and c['min_p']>=1/3-1e-12
        assert c['min_increment']>0 and c['max_increment']<=j*S//T;C['clock_updates']+=c['updates']
        for z in c['samples']:
            t=z['tick'];pre=sum(n for a,b,n in intervals[i] if a<t<=b)
            assert pre==z['pre_occupied'],(spec,p,t,i,pre,z['pre_occupied'])
            phi=pre/caps[i];pn,un,di,nu=mobility(z['p'],z['u'],phi,j/T)
            near(z['phi'],phi);near(z['nu_per_s'],nu);near(z['next_p'],pn);near(z['next_u'],un)
            e=abs(di-z['increment']);assert e<=1;max_inc=max(e,max_inc)
            assert z['clock_before']+z['increment']==z['clock_after'];C['clock_samples']+=1
    expected=defaultdict(list)
    for z in macro:
        if z['mark']['class']==0:
            t=(z['exited']//(20*T)+1)*20*T
            if t<END:expected[t,z['edge']].append(z)
    reports=defaultdict(list)
    for z in w['reports']:
        o=z['observation'];i=IDS.index(o['key']['id']);t=int(o['stamp_s']*T);rows=expected.pop((t,i))
        assert o['mass_veh']==len(rows) and o['sensor_xy']==list(xy[heads[i]]) and o['end_s']<o['stamp_s']
        near(o['seconds'],sum(x['exited']-x['entered'] for x in rows)/T/len(rows))
        assert o['start_s']==min(x['entered'] for x in rows)/T and o['end_s']==max(x['exited'] for x in rows)/T
        reports[i].append(o);C['report_checks']+=1
    assert not expected
    for d in ds:
        if d['mode']!='Car':continue
        z=d['route_decision'];o=z['snapshot'];t=d['tick']/T;node='d' if d['back'] else 's'
        assert o['time_s']==t;costs={};hits=0
        for i,v in enumerate(o['costs']):
            assert v['key']['id']==IDS[i]
            valid=[]
            for r in reports[i]:
                distance=math.dist(xy[node],r['sensor_xy']);arr=r['stamp_s']+40+distance/10
                if distance<=1000 and arr<=t and t-r['stamp_s']<=80:valid.append((r['stamp_s'],r,arr))
            if valid:
                _,r,arr=max(valid,key=lambda x:x[0]);assert v['stamp_s']==r['stamp_s'] and v['population']==r['population']
                near(v['delivered_s'],arr);near(v['age_s'],t-r['stamp_s']);near(v['seconds'],r['seconds']);hits+=1
            else:assert v['stamp_s'] is None and v['source']=='DECLARED_PRIOR';near(v['seconds'],L[i]/10+4)
            costs[i]=v['seconds'];C['delivered_key_checks']+=1
        near(o['coverage_fraction'],hits/12);alts=z['decision']['alternatives'];want=PATHS[2:] if d['back'] else PATHS[:2]
        assert {tuple(a['commitment']['links']) for a in alts}=={tuple(IDS[i] for i in x) for x in want}
        uses=Counter(i for x in want for i in x);weights=[]
        for a in alts:
            x=[IDS.index(y) for y in a['commitment']['links']];size=sum(L[i]/uses[i] for i in x)/sum(L[i] for i in x);cost=sum(costs[i] for i in x)
            near(a['path_size'],size);near(a['generalized_cost_s'],cost);weights.append(size*math.exp(-cost/12))
        u=rank(d['carrier'],spec['seed']);near(z['rank'],u)
        for a,x in zip(alts,weights):near(a['probability'],x/sum(weights))
        cum=0.;chosen=alts[-1]
        for a in alts:
            cum+=a['probability']
            if u<cum:chosen=a;break
        assert chosen['commitment']['links']==[IDS[i] for i in PATHS[d['route']]]
        C['route_checks']+=1
    C['windows']+=1
    return set(away)

raw,rawsha=load('C07_heldout.json');summary,_=load('C08_summary.json')
assert summary['heldout_source_sha256']==rawsha and summary['binding']==raw['binding']
for field,path in [('original_service_sha256','artifacts/akm2_g06_service_certificate_20261129/C07_service.json'),('selection_sha256','artifacts/akm2_g08_marked_clock_selection_20261129/C10_DECISION.json'),('integration_sha256','artifacts/akm2_g09_p1_activity_integration_20261129/C10_DISPOSITION.json')]:
    assert hashlib.sha256((ROOT/path).read_bytes()).hexdigest()==raw['binding'][field]
assert raw['binding']['original_all_mode_bound']==json.loads((ROOT/'artifacts/akm2_g06_service_certificate_20261129/C07_service.json').read_bytes())['original_all_mode_bound']
cases={}
for x in raw['cases']:
    assert x['status']=='EXECUTED_FOR_RESEARCH'
    c=x['case'];cases[spec_key(x['spec'])]=c;p=48;away=set();pending=0;housing=48;requested=completed=0
    for i,e in enumerate(c['epochs']):
        w=e['window'];assert e['index']==i and w['data']['population']==p
        away=verify(w,away);z=w['data']['access'];requested+=2*p;completed+=w['data']['final_access']['completed']
        assert e['before']['allocations']==[p] and e['before']['pending_increment']==pending
        assert e['observed']['stamp_s']==3600*i+1000;near(e['observed']['costs'][0][1],z['effective_cost_s'])
        if i<2:
            pending+=12
            if z['effective_cost_s']<=120:
                housing=72;admit=min(housing-p,pending);p+=admit;pending-=admit
            a=e['after'];assert a['allocations']==[p] and a['pending_increment']==pending
            assert a['epoch_s']==3600*(i+1) and a['consumed_access_stamp_s']<a['epoch_s']
            assert p+pending==48+12*(i+1);C['growth_updates']+=1
        else:assert e['after'] is None
    assert c['final_growth']['allocations']==[p] and c['final_growth']['pending_increment']==pending and c['final_away']==sorted(away)
    assert (requested,completed,requested-completed)==(c['cumulative_requested'],c['cumulative_completed'],c['cumulative_unmet'])
for r in summary['refinement_comparisons']:
    a=cases[spec_key(r['reference'])]['epochs'][0]['window']['data'];b=cases[spec_key(r['comparison'])]['epochs'][0]['window']['data']
    delta=[];bounds=[];ages=[];onlya=onlyb=0
    for x,y in zip(a['persons'],b['persons']):
        for key in ('out','home'):
            l,m=x[key],y[key];assert l['request_tick']==m['request_tick']
            u=l['done_tick'] if l['done_tick'] is not None and l['done_tick']<H else None
            v=m['done_tick'] if m['done_tick'] is not None and m['done_tick']<H else None
            value=lambda t,q:0 if t is None else math.exp(-(t-q['request_tick'])/T/120)
            delta.append(value(v,m)-value(u,l))
            if u is not None and v is not None:ages.append(abs(u-v)/T);bounds.append(min(1,ages[-1]/120))
            elif (u is None)!=(v is None):bounds.append(1);onlya+=int(u is not None);onlyb+=int(v is not None)
            else:bounds.append(0)
    near(r['score_delta'],math.fsum(delta)/len(delta));near(r['score_abs_bound'],sum(bounds)/len(delta))
    near(r['mean_abs_common_completed_age_delta_s'],sum(ages)/len(ages));near(r['max_abs_common_completed_age_delta_s'],max(ages))
    assert (r['reference_only_completed'],r['comparison_only_completed'])==(onlya,onlyb);C['matched_legs']+=len(delta)
stress={}
for n in (48,192,768,3072):
    x,h=load(f'C07_stress_{n}.json');assert x['binding']==raw['binding'] and x['status']=='EXECUTED_FOR_RESEARCH'
    verify(x['window'],set());stress[n]=x['window']
    assert next(z for z in summary['stress'] if z['population']==n)['source_sha256']==h
assert not stress[3072]['data']['fleet']['drained']
assert stress[3072]['data']['fleet']['samples'][-1]['pending']==781
assert stress[3072]['data']['fleet']['samples'][-1]['resident']==42
previous=[]
for n in (1,16,128,512,2048):
    x,h=load(f'C07_scale_{n}.json');rows=x['districts']
    assert len(rows)==n and rows[:len(previous)]==previous and x['districts_reached']==n
    for i,z in enumerate(rows):
        assert z['index']==i and z['spec']['seed']==1000+i and z['spec']['profile']==('Weekday' if i%2==0 else 'Weekend')
        assert z['status']=='EXECUTED_FOR_RESEARCH' and z['drained'] and len(z['full_receipt_sha256'])==64
    for k in ['requested','completed','cutoff_completed','carriers','passages','checked_ticks','clock_updates']:
        assert x[k]==sum(z[k] for z in rows)
    near(x['access'],math.fsum(z['access']*z['requested'] for z in rows)/x['requested'])
    assert x['residents']==48*n and x['directed_links']==12*n
    assert next(z for z in summary['scale'] if z['districts']==n)['source_sha256']==h
    previous=rows;C['product_component_receipts']+=len(rows)
serial,_=load('C07_scale_16_serial.json');p16,_=load('C07_scale_16.json')
assert serial['districts']==p16['districts'] and serial['threads']==1 and p16['threads']==4

# Independent complete coarse physical replay with fixed actual dispatches (not full closed-loop replay).
w=stress[48]['data'];f=w['fleet'];j=8;cap=[l*Q for l in L]
ds=defaultdict(list)
for d in w['dispatches']:ds[d['tick']].append(d)
av=cap.copy();travel=[{} for _ in L];ready=[{} for _ in L];credit=[Counter() for _ in L]
clock=[0]*12;prob=[1.]*12;mob=[1.]*12;pending=deque();owner={};passages=[];done=set()
def occ(i):return sum(ell(m) for _,m in travel[i])+sum(ell(m) for _,m in ready[i])
def admit(i,m,t):
    assert av[i]>=ell(m);av[i]-=ell(m);travel[i][clock[i]+math.ceil(F(L[i]*S,m[3])),m]=1;owner[m][2]=t
for t in range(0,END,j):
    pre=[occ(i) for i in range(12)]
    for d in sorted(ds[t],key=lambda d:(t,d['route'],int(d['mode']=='Bus'),d['speed'])):
        m=(t,d['route'],int(d['mode']=='Bus'),d['speed']);owner[m]=[d['carrier'],0,None];pending.append(m)
    for i in range(12):
        for a in list(credit[i]):
            if a<=t:av[i]+=credit[i].pop(a)
        for a,m in sorted(travel[i]):
            if a<=clock[i]:del travel[i][a,m];ready[i][t,m]=1
    if t%T==0:
        recv=[True]*12
        if 40*T<=t<100*T:recv[1]=False
        for i in range(12):
            if not ready[i]:continue
            a,m=min(ready[i]);ident,pos,entered=owner[m];path=PATHS[m[1]];assert path[pos]==i
            nxt=path[pos+1] if pos+1<len(path) else None
            if nxt is not None and (not recv[nxt] or av[nxt]<ell(m)):continue
            del ready[i][a,m];credit[i][t+j*math.ceil(F(L[i]*T,5*j))]+=ell(m)
            passages.append((ident,i,entered,t,m))
            if nxt is None:done.add(ident)
            else:owner[m][1]+=1;admit(nxt,m,t);recv[nxt]=False
        retained=deque();blocked=set()
        while pending:
            m=pending.popleft();i=PATHS[m[1]][0]
            if i in blocked or not recv[i] or av[i]<ell(m):blocked.add(i);retained.append(m);continue
            admit(i,m,t);recv[i]=False
        pending=retained
    for i in range(12):
        pn,un,di,nu=mobility(prob[i],mob[i],pre[i]/cap[i],j/T);prob[i]=pn;mob[i]=un;clock[i]+=di
assert passages==[(p['id'],p['edge'],p['entered'],p['exited'],mark(p['mark'])) for p in f['passages']]
assert all(abs(x['clock']-y)<=2 for x,y in zip(f['clocks'],clock))
assert C['windows']==46 and C['growth_updates']==28 and len(cases)==14
print(json.dumps(dict(status='VERIFIED_SCOPED',**C,max_sample_increment_difference_units=max_inc,independent_road_replay_passages=len(passages),
    serial_parallel_components=16,scope='all retained heldout/stress owner, gate, sampled credit/clock, macro report and route receipts; one independent coarse fixed-dispatch P1 replay; compact product summaries, not independent regeneration of all product trajectories'),indent=2))
