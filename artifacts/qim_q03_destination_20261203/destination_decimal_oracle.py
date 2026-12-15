#!/usr/bin/env python3
"""Independent 60-digit per-row reference on actual native OD observations.
Not a runtime dependency. Verify all represented destinations, including frozen
unobserved cells; derive normalized TV and fluid-person redistribution independently.
"""
from collections import defaultdict
from decimal import Decimal as D, localcontext
from pathlib import Path
import json,sys

def load(p):
    return json.loads(p.read_text(),parse_float=D,parse_int=D)

def block(labels,i):
    return json.loads(labels[int(i)])["block_id"]

with localcontext() as ctx:
    ctx.prec=60
    summaries=[]
    for case in sorted(Path(sys.argv[1]).iterdir()):
        if not (case/'choice/update.json').is_file(): continue
        old=load(case/'input/manifest.json')['calendar']
        new=load(case/'choice/manifest.json')['calendar']
        acc=load(case/'base-access.json')['full']
        day=load(case/'base-day.json')
        pol=load(case/'choice/update.json')['policy']
        assert old['targets']==new['targets']
        assert acc['choice_by_purpose_od']==day['qim_choice_by_purpose_od']
        labels=old['labels']; pop=old['config'][0]
        homes={block(labels,i):(i,m) for i,m,_ in old['homes']}
        purposes={labels[int(t[0])]:t[0] for t in old['targets']}
        stock={}
        for g,_,_,demand,W,external,ds in old['targets']:
            assert not external and sum(w for _,w in ds)==W
            stock[g]=(demand,W,{block(labels,i):(i,w) for i,w in ds})
        prior=defaultdict(dict)
        for h,g,ds in old.get('destination_choice',[]):
            prior[h,g]=dict(ds)
        revised={}
        for h,g,ds in new['destination_choice']:
            assert (h,g) not in revised
            revised[h,g]=dict(ds)
            assert len(revised[h,g])==len(ds)
        groups=defaultdict(dict)
        count=0
        rtot=ntot=D(0)
        for o,d,p,r,n,s in acc['choice_by_purpose_od']:
            h,_=homes[o];g=purposes[p];di,j=stock[g][2][d]
            assert r>0 and 0<=n<=r and 0<=s<=n*pol['failure_cost_s'] and j>0
            assert di not in groups[h,g]
            groups[h,g][di]=(s+(r-n)*pol['failure_cost_s'])/r
            rtot+=r;ntot+=n;count+=1
        assert rtot==acc['totals']['requested']==pol['requested']
        assert ntot==acc['totals']['completed']==pol['completed']
        home_mass={i:m for i,m in homes.values()}
        max_err=D(0);max_tv=D(0);peak_res=D(0);moved=D(0);decrease=D(0)
        all_keys=set(groups)|set(prior)
        assert set(revised)<=all_keys
        for h,g in sorted(all_keys):
            demand,W,dest_by_block=stock[g]
            js={i:w for i,w in dest_by_block.values()}
            obs=groups[h,g]
            old_row=prior[h,g]
            actual=revised.get((h,g),{})
            keys=set(obs)|set(old_row)
            assert set(actual)<=keys
            before={i:old_row.get(i,js[i]) for i in keys}
            E=sorted(obs)
            M=sum(before[i] for i in E)
            factors={i:(-obs[i]/pol['theta_s']).exp() for i in E}
            z=sum(before[i]*factors[i] for i in E)
            a=pol['relaxation']
            expect={i:((1-a)*w+a*M*w*factors[i]/z if i in obs else w) for i,w in before.items()}
            tv=D(0);descent=D(0)
            for i in keys:
                q=actual.get(i,js[i]);w=before[i]
                assert q>0 and abs(q-expect[i])/W<D('1e-13')
                if i not in obs: assert q==w
                max_err=max(max_err,abs(q-expect[i])/W)
                tv+=abs(q-w)/(2*W)
                if i in obs: descent+=(w-q)*obs[i]/W
            residual=abs(sum(actual.values())-sum(js[i] for i in actual))/W
            peak_res=max(peak_res,residual)
            assert residual<D('1e-12')
            assert tv<=a*M/W+D('1e-13')
            assert descent>=-D('1e-8')
            max_tv=max(max_tv,tv);moved+=tv*demand*home_mass[h]/pop
            decrease+=descent*demand*home_mass[h]/pop
        assert abs(moved-pol['redistributed_fluid_persons'])<D('1e-7')
        assert abs(max_tv-pol['max_row_tv'])<D('1e-13')
        assert abs(decrease-pol['frozen_cost_decrease_person_s'])<D('1e-5')
        summaries.append({'city':case.name,'observed_cells':count,'rows_checked':len(all_keys),
          'override_entries':sum(len(x) for x in revised.values()),'max_normalized_weight_error':str(max_err),
          'max_normalized_row_residual':str(peak_res),'max_row_tv':str(max_tv),
          'redistributed_fluid_persons':str(moved),'frozen_cost_decrease_person_s':str(decrease)})
    assert len(summaries)==(int(sys.argv[2]) if len(sys.argv)>2 else 3)
    print(json.dumps(summaries,indent=2))
