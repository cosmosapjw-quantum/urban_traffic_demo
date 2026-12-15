"""Independent exact-cut enumeration and person-chain arithmetic; no solver replay."""
from pathlib import Path
from fractions import Fraction as F
from collections import Counter
import hashlib,json,math
a=Path(__file__).parent;root=a.parents[1]
raw=(a/'C07_terminal.json').read_bytes();r=json.loads(raw);s=json.loads((a/'C08_summary.json').read_bytes())
assert hashlib.sha256(raw).hexdigest()==s['source_sha256']
assert r['window_count']==82 and r['score_observations']==164 and r['automatic_next'] is False
for x in r['sources']:
 b=(root/x['path']).read_bytes();assert len(b)==x['bytes'] and hashlib.sha256(b).hexdigest()==x['sha256']
g09=root/'artifacts/akm2_g09_p1_activity_integration_20261129'
g10=root/'artifacts/akm2_g10_heldout_scale_20261129'
g06=json.loads((root/'artifacts/akm2_g06_service_certificate_20261129/C07_service.json').read_bytes())
def near(a,b):assert math.isclose(a,b,rel_tol=0,abs_tol=2e-10),(a,b)
def read(p):return json.loads(p.read_bytes())
count=Counter()
rows=[]
for dataset,src in [('G09',read(g09/'C07_lab.json')),('G10_HELDOUT',read(g10/'C07_heldout.json'))]:
 for c in src['cases']:
  for i,e in enumerate(c['case']['epochs']):
   w=e['window'] if dataset=='G09' else e['window']['data']
   rows.append((dataset,c['config'] if dataset=='G09' else c['spec'],i,w,e))
for n in (48,192,768,3072):
 w=read(g10/f'C07_stress_{n}.json')['window'];rows.append(('G10_STRESS',w['spec'],0,w['data'],None))
def score(ps,h,out):
    pairs=[]
    for p in ps:
        def value(l):
            if l['done_tick'] is None or l['done_tick']>=h:return None
            assert l['unsupported'] is None and l['done_tick']>=l['request_tick']
            return math.exp(-(l['done_tick']-l['request_tick'])/1920)
        x,y=value(p['out']),value(p['home'])
        assert y is None or x is not None
        pairs.append((x,y))
    n=len(ps);both=sum(x is not None and y is not None for x,y in pairs);one=sum(x is not None and y is None for x,y in pairs)
    A=math.fsum((x or 0)+(y or 0) for x,y in pairs)/(2*n)
    J=math.fsum(math.exp(-((p['out']['done_tick']-p['out']['request_tick'])+(p['home']['done_tick']-p['home']['request_tick']))/3840)
      for p,(x,y) in zip(ps,pairs) if x is not None and y is not None)/n
    L=math.fsum(x for x,y in pairs if x is not None and y is None)/(2*n)
    I=math.fsum((math.sqrt(x)-math.sqrt(y))**2 for x,y in pairs if x is not None and y is not None)/(2*n)
    p=(2*both+one)/(2*n);q=both/n
    assert (out['population'],out['completed_legs'],out['complete_chains'],out['out_only'],out['neither'])==(n,2*both+one,both,one,n-both-one)
    for k,v in [('leg_score',A),('chain_score',J),('oneway_loss',L),('imbalance_loss',I),('leg_completion',p),('chain_completion',q)]:near(out[k],v)
    for k,v in [('leg_quality',A/p if p else None),('chain_quality',J/q if q else None),('leg_effective_s',-120*math.log(A) if A else None),('chain_effective_s',-120*math.log(J) if J else None)]:
        if v is None:assert out[k] is None
        else:near(out[k],v)
    near(A-J,L+I);assert J<=A+1e-12 and q<=p
    count['score_groups']+=1;count['person_score_records']+=n
def cut(w,h,out):
    ready=[max(p['home']['request_tick'],p['out']['done_tick']+960) for p in w['persons'] if p['mode']=='Bus' and p['out']['done_tick'] is not None and p['out']['done_tick']<h]
    runs=[(d['tick'],d['seats'],d['done_tick'],d['riders']) for d in w['dispatches'] if d['mode']=='Bus' and d['back'] and d['tick']<h]
    def enum(rs):
        ss=[(t,c) for t,c,_,_ in rs];ts=set(ready+[t for t,_ in ss])
        cuts=[len(ready),sum(c for _,c in ss)]+[sum(t0<=t for t0 in ready)+sum(c for t0,c in ss if t0>t) for t in ts]
        count['enumerated_cut_values']+=len(cuts)
        return min(cuts)
    c=sum(c for _,c,_,_ in runs);n=len(ready);e=min(n,c);m=enum(runs);ar=enum([x for x in runs if x[2] is not None and x[2]<h])
    b=sum(len(rs) for _,_,_,rs in runs);d=sum(len(rs) for _,_,t,rs in runs if t is not None and t<h)
    expected=dict(eligible_parents=n,seat_capacity=c,capacity_upper=e,dispatch_upper=m,arrival_upper=ar,boarded=b,completed=d,
        capacity_deficit=n-e,timing_deficit=e-m,policy_gap=m-b,boarded_not_completed=b-d,absent_return_service=not runs,conditional_on_actual_parent_and_run_times=True)
    assert expected==out,(expected,out)
    assert n-d==(n-e)+(e-m)+(m-b)+(b-d)
    if h==28800:assert b==m
    count['seat_cuts']+=1
    count['parent_observations']+=n
seen={}
for (dataset,spec,i,w,e),o in zip(rows,r['windows'],strict=True):
    assert (o['dataset'],o['spec'],o['epoch'])==(dataset,spec,i)
    ps=w['persons'];assert len(ps)==w['population']
    for p in ps:
        l=p['home'];q=p['out']
        if l['carrier'] is not None:assert q['done_tick'] is not None and l['dispatch_tick']>=q['done_tick']+960
        count['owner_records']+=1
    for h,key,prior in [(16000,'at_cutoff','access'),(28800,'at_end','final_access')]:
        z=o[key];score(ps,h,z['score']);near(z['score']['leg_score'],w[prior]['realized'])
        for m,group in z['by_mode'].items():score([p for p in ps if p['mode']==m],h,group)
        cut(w,h,z['return_cut'])
        count['whole_observations']+=1
    last=w['fleet']['samples'][-1];assert o['pending_carriers']==last['pending'] and o['resident_carriers']==last['resident']
    if e is not None and e['after'] is not None:
        g=o['growth'];z=o['at_cutoff']['score']
        assert g['actual_leg_eligible']==(z['leg_score']>=math.exp(-1)) and g['retrospective_chain_eligible']==(z['chain_score']>=math.exp(-1))
        assert g['observed_stamp_s']<g['update_s'] and g['placed_before']+g['pending_before']+12==g['placed_after']+g['pending_after']
        count['growth_checks']+=1
    else:assert o['growth'] is None
    if dataset=='G09':seen[(spec['service'],spec['information'],spec['step_ticks'],i)]=o
for x in r['matched_service_comparisons']:
    key=x['reference']['information'],x['reference']['step_ticks'],x['epoch']
    a0=seen[('OutOnly',*key)]['at_cutoff']['score'];b0=seen[('Paired',*key)]['at_cutoff']['score']
    for name in ('leg','chain'):
        p,q=a0[name+'_completion'],a0[name+'_quality'];u,v=b0[name+'_completion'],b0[name+'_quality']
        assert q is not None and v is not None
        z=x[name+'_decomposition']
        near(z['completion_component'],(u-p)*(v+q)/2)
        near(z['quality_component'],(v-q)*(u+p)/2)
        near(z['total'],u*v-p*q);near(x[name+'_delta'],b0[name+'_score']-a0[name+'_score'])
        count['matched_decompositions']+=1
g=g06['original'];orig=r['original'];exact=F(g['parent_aware_fixed_ceiling_q'],g['bus_person_demand_q'])
near(orig['bus_leg_score_upper'],float(exact));assert orig['bus_chain_score_upper']==0 and g['full_bus_activity_chain_ceiling_q']==0
near(orig['all_person_leg_score_upper'],g06['original_all_mode_bound']['optimistic_completion_ceiling'][0]/120000)
near(orig['hypothetical_bus_effective_cost_lower_s_T120'],-120*math.log(float(exact)))
assert len(rows)==82 and count['whole_observations']==164 and count['growth_checks']==52
print(json.dumps(dict(status='VERIFIED_SCOPED',**count,pinned_sources=len(r['sources']),original_bus_fraction=str(exact),
  scope='all archived person score and integer cut enumeration; no independent regeneration of transport trajectories, no production admission'),indent=2))
