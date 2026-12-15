"""Independent receipt arithmetic and causal selection oracle; not road reintegration."""
from pathlib import Path
from collections import defaultdict, Counter
from itertools import product
import hashlib,json,math

a=Path(__file__).parent
raw=(a/'C07_lab.json').read_bytes()
d=json.loads(raw);s=json.loads((a/'C08_summary.json').read_bytes())
assert hashlib.sha256(raw).hexdigest()==s['source_sha256']
assert d['fast_cases_reached']==32 and d['slow_cases_reached']==4
L=[150,60,60,130,130,100,80]
ids=['approach','bridge','upper_exit','long','lower_exit','bypass','exit']
idx={k:i for i,k in enumerate(ids)}
tail=['s','x','u','x','v','x','z'];head=['x','u','z','v','z','z','d']
xy={'s':(0,0),'x':(150,0),'u':(200,30),'v':(200,-80),'z':(250,0),'d':(330,0)}
paths=[['approach','bridge','upper_exit','exit'],['approach','long','lower_exit','exit'],['approach','bypass','exit']]
params={'Wide':(1000,40,80),'Narrow':(120,40,80),'Fast':(1000,0,80),'ShortMemory':(1000,40,60)}
count=Counter()
def near(x,y,tol=1e-9):
    assert math.isclose(x,y,rel_tol=0,abs_tol=tol),(x,y)
def score(r,h,key):
    b=r['births'];done=r['done'];n=r['requested']
    ages=[z-x for x,z in zip(b,done) if z is not None and z<=h]
    future=[h-x for x,z in zip(b,done) if z is None or z>h]
    A=math.fsum(math.exp(-x/120) for x in ages)/n
    u=A+math.fsum(math.exp(-x/120) for x in future)/n
    p=len(ages)/n
    x=r[key]
    assert (x['requested'],x['supported'],x['unavailable'],x['completed'],x['unfinished_supported'],x['cutoff_s'])==(n,len(b),n-len(b),len(ages),len(future),h)
    near(x['realized'],A);near(x['eventual_upper'],u)
    near(x['restricted_exposure_veh_s'],sum(ages)+sum(future))
    assert A<=p+1e-12 and u<=len(b)/n+1e-12
    if ages:
        m=sum(ages)/len(ages);near(x['conditional_mean_s'],m);near(x['effective_cost_s'],-120*math.log(A))
        assert A+1e-12>=p*math.exp(-m/120)
    else:assert x['conditional_mean_s'] is None and x['effective_cost_s'] is None
    count['score_checks']+=1

def rank(i,seed):
    mask=(1<<64)-1;x=(i+seed+0x9e3779b97f4a7c15)&mask
    x=((x^(x>>30))*0xbf58476d1ce4e5b9)&mask
    x=((x^(x>>27))*0x94d049bb133111eb)&mask
    return ((x^(x>>31))>>11)/2**53
def number(x):return math.inf if x=='+inf' else x
def cfgkey(c):return (c['bypass'],c['incident'],c['reroute'],c['information'],c['seed'])

def check_run(r):
    c=r['config'];b=r['births'];done=r['done'];n=r['requested'];B=n*5//6
    assert b==[600*i//B for i in range(B)] and len(done)==len(r['owners'])==B
    assert all(z is not None and x<=z<=1800 for x,z in zip(b,done))
    score(r,600,'access');score(r,1800,'final_access')
    assert r['access']['realized']<=r['final_access']['realized']+1e-12<=r['access']['eventual_upper']+1e-12
    assert r['final_sample']['completed']==B and r['final_sample']['pending']==r['final_sample']['on_road']==0
    assert r['physical']['stock_integral']==sum(z-x for x,z in zip(b,done))
    assert r['cutoff_sample']['completed']==r['access']['completed']
    assert r['cutoff_sample']['pending']+r['cutoff_sample']['on_road']==r['access']['unfinished_supported']
    for x in r['samples']:
        t=x['time_s'];released=sum(z<t for z in b);completed=sum(z<=t for z in done)
        assert (x['released'],x['completed'])==(released,completed)
        assert released==completed+x['pending']+x['on_road']
        assert all(0<=z<=1.5*l+1e-8 for z,l in zip(x['stock_m'],L))
        count['sample_checks']+=1
    assert all(r['physical'][k]<=1+1e-8 for k in ['peak_storage','peak_send','peak_receive','peak_metre'])
    ps=defaultdict(list);by_owner=defaultdict(list)
    for p in r['physical']['passages']:
        i=p['link'];assert 0<=i<len(ids)
        assert p['entered']>=b[p['owner']] and p['exited']-p['entered']>=L[i]/10
        if c['incident'] and i==1:assert not 360<p['entered']<=480
        ps[(math.ceil(p['exited']/20)*20,i)].append(p)
        by_owner[p['owner']].append(p)
        count['passage_checks']+=1
    rr=defaultdict(list)
    for x in r['reroutes']:
        assert c['reroute'];rr[x['owner']].append(x)
    reports=defaultdict(list)
    installed=[True]*7;installed[5]=False
    events={x['time']:x for x in r['graph_events']}
    med={m['time_s']:m for m in r['medium']}
    assert list(med)==list(range(0,1800,20))
    R,lag,age=params[c['information']]
    def check_snapshot(o,node,t,installed):
        assert o['time_s']==t
        assert [x['key']['id'] for x in o['costs']]==[x for x,v in zip(ids,installed) if v]
        hits=0
        for v in o['costs']:
            i=idx[v['key']['id']]
            eligible=[]
            for p in reports[i]:
                distance=math.dist(xy[node],p['sensor_xy'])
                arrival=p['stamp_s']+lag+distance/10
                if distance<=R and arrival<=t+1e-12 and t-p['stamp_s']<=age:
                    eligible.append((p['stamp_s'],p,arrival))
            if not eligible:
                assert v['stamp_s'] is None and v['source']=='DECLARED_PRIOR'
                near(v['seconds'],L[i]/10+4)
                assert v['population'] is None
            else:
                _,p,arrival=max(eligible,key=lambda z:z[0]);hits+=1
                assert v['stamp_s']==p['stamp_s'] and v['population']==p['population']
                assert v['source']=='server:'+p['source'] and v['version']==p['version']
                assert v['seconds']==p['seconds'];near(v['delivered_s'],arrival);near(v['age_s'],t-p['stamp_s'])
            count['delivered_key_checks']+=1
        near(o['coverage_fraction'],hits/len(o['costs']))
        count['snapshot_checks']+=1
    for t,m in med.items():
        if t in events and events[t]['accepted']:
            installed[5]=events[t]['action']=='add:bypass'
        assert m['installed']==installed
        pub={}
        for x in m['published']:
            p=x['observation'];i=idx[p['key']['id']]
            assert x['channel']=='server' and i not in pub and installed[i]
            assert p['stamp_s']==p['end_s']==t and p['version']==m['graph_id']
            assert p['mass_veh']>0 and p['population']==f"G07:{i}:{t}:{int(p['mass_veh'])}"
            assert not 420<=t<540
            if p['source']=='completed_link_passage':
                rows=ps[t,i];assert len(rows)==p['mass_veh']
                near(p['seconds'],sum(z['exited']-z['entered'] for z in rows)/len(rows))
                assert p['start_s']==min(z['entered'] for z in rows)
                assert p['sensor_xy']==list(xy[head[i]])
                count['completed_report_checks']+=1
            else:
                assert p['source']=='observed_no_entry' and c['incident'] and i==1 and 360<=t<480
                assert p['seconds']=='+inf' and p['sensor_xy']==list(xy[tail[i]]) and p['start_s']==t
                count['closure_report_checks']+=1
            reports[i].append(p);pub[i]=p
        if not 420<=t<540:
            assert all(i in pub for i in range(7) if installed[i] and ps[t,i])
        check_snapshot(m['origin'],'s',t,installed)
        for v in m['boundaries']:
            assert c['reroute'] and v['owners'] and len(set(v['owners']))==len(v['owners'])
            check_snapshot(v['snapshot'],v['node'],t,installed)
        # Independently reconstruct available legal paths, path-size and logit.
        costs={x['key']['id']:number(x['seconds']) for x in m['origin']['costs']}
        alts=m['source']['alternatives']
        expected=[p for p in paths if all(k in costs and math.isfinite(costs[k]) for k in p)]
        assert {tuple(x['commitment']['links']) for x in alts}=={tuple(p) for p in expected}
        uses=Counter(k for p in expected for k in p)
        weights=[]
        for x in alts:
            p=x['commitment']['links'];length=sum(L[idx[k]] for k in p)
            psiz=sum(L[idx[k]]/uses[k] for k in p)/length
            cost=sum(costs[k] for k in p)
            near(x['length_m'],length);near(x['path_size'],psiz);near(x['generalized_cost_s'],cost)
            weights.append(psiz*math.exp(-cost/12))
        for x,w in zip(alts,weights):near(x['probability'],w/sum(weights))
        count['source_decision_checks']+=1
    for i,o in enumerate(r['owners']):
        assert o['id']==i and o['birth']==b[i] and o['done']==done[i] and o['phase']==2
        assert o['moment']['birth']==b[i] and abs(sum(o['moment']['m'])-1)<1e-10
        t=b[i]//20*20;alts=med[t]['source']['alternatives'];u=rank(i,c['seed']);cum=0.;chosen=alts[-1]
        for x in alts:
            cum+=x['probability']
            if u<cum:chosen=x;break
        path=chosen['commitment']['links'];assert o['initial_branch']==path[1]
        prev=-1e9
        for x in rr[i]:
            t=int(x['time']);pos=x['position'];assert x['birth']==b[i] and t-prev>=40
            assert x['old']==path and x['new'] in paths and x['new'][:pos+1]==path[:pos+1]
            node=head[idx[path[pos]]]
            snap=next(v['snapshot'] for v in med[t]['boundaries'] if v['node']==node and i in v['owners'])
            costs={v['key']['id']:number(v['seconds']) for v in snap['costs']}
            oldcost=sum(costs[k] for k in path[pos+1:]);newcost=sum(costs[k] for k in x['new'][pos+1:])
            assert math.isfinite(newcost)
            if x['hard']:assert math.isinf(oldcost)
            else:near(x['gain_s'],oldcost-newcost);assert x['gain_s']>5
            path=x['new'];prev=t;count['reroute_checks']+=1
        assert o['route']['links']==path
        passages=by_owner[i];assert [ids[x['link']] for x in passages]==path
        assert all(x['exited']==y['entered'] for x,y in zip(passages,passages[1:]))
        assert passages[-1]['exited']==done[i]
        count['owner_checks']+=1
    count['windows']+=1

fast={}
for case in d['fast']:
    assert case['status']=='EXECUTED_FOR_RESEARCH'
    r=case['run'];check_run(r);fast[cfgkey(case['config'])]=r
assert len(fast)==32
for x in s['comparisons']:
    u=fast[cfgkey(x['reference'])];v=fast[cfgkey(x['comparison'])]
    assert u['births']==v['births']
    for h,key in [(600,'restricted_600'),(1800,'restricted_1800')]:
        delta=[min(h,y)-min(h,x) for x,y in zip(u['done'],v['done'])]
        p=x[key];assert p['better']==sum(z<0 for z in delta) and p['worse']==sum(z>0 for z in delta) and p['same']==sum(z==0 for z in delta)
        assert p['gain_veh_s']==sum(-z for z in delta if z<0) and p['harm_veh_s']==sum(z for z in delta if z>0)
        assert p['net_delta_veh_s']==sum(delta)
        assert p['reference_completed']==sum(z<=h for z in u['done']) and p['comparison_completed']==sum(z<=h for z in v['done'])
        assert p['reference_only_completed']==sum(x<=h<y for x,y in zip(u['done'],v['done']))
        assert p['comparison_only_completed']==sum(y<=h<x for x,y in zip(u['done'],v['done']))
        count['paired_owner_checks']+=len(delta)
    near(x['access_delta'],v['access']['realized']-u['access']['realized'])
    count['paired_comparisons']+=1
assert count['paired_comparisons']==72
for c in d['slow']:
    assert c['status']=='EXECUTED_FOR_RESEARCH'
    r=c['run'];p=180;pending=0;housing=180;req=0;B=0;U=0
    for i,e in enumerate(r['epochs']):
        t=e['traffic'];check_run(t)
        assert (e['index'],e['requested'],e['supported'],e['unavailable'])==(i,p,p*5//6,p-p*5//6)
        before=e['growth_before'];after=e['growth_after']
        assert before['allocations']==[p] and before['pending_increment']==pending
        assert before['epoch_s']==3600*i and p+pending==180+25*i
        o=e['access_used'];assert o['city_identity']==e['city_identity'] and o['stamp_s']==3600*i+600
        metric='conditional_mean_s' if c['config']['metric']=='ConditionalMean' else 'effective_cost_s'
        near(o['costs'][0][1],t['access'][metric])
        req+=p;B+=e['supported'];U+=e['unavailable']
        if i<2:
            pending+=25
            if t['access'][metric]<=100:
                housing=230
                new=min(pending,housing-p);p+=new;pending-=new
            assert after['allocations']==[p] and after['pending_increment']==pending
            assert after['epoch_s']==3600*(i+1) and after['consumed_access_stamp_s']==o['stamp_s']<after['epoch_s']
            assert p<=housing and p+pending==180+25*(i+1)
            count['slow_transition_checks']+=1
        else:assert after is None
    assert (r['cumulative_requested'],r['cumulative_supported'],r['cumulative_unavailable'],r['cumulative_completed'])==(req,B,U,B)
    assert r['growth']['allocations']==[p] and r['growth']['pending_increment']==pending
assert count['windows']==44 and count['slow_transition_checks']==8
print(json.dumps(dict(status='VERIFIED_SCOPED',**count,scope='independent receipt arithmetic, completed passage reports, spatial latest-selection, source logit/rank, actual reroute prefix and matched ledgers; closure affected count and full road trajectories not independently regenerated'),indent=2))
