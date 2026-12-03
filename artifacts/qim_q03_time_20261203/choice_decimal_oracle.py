#!/usr/bin/env python3
"""Independent 60-digit reference; not imported or invoked by the Rust runtime."""
from decimal import Decimal as D, localcontext
from pathlib import Path
import json,sys
def read(p):
    return json.loads(p.read_text(),parse_float=D,parse_int=D)
def f(v): return str(v)
results=[]
with localcontext() as ctx:
    ctx.prec=60
    for city in sorted(Path(sys.argv[1]).iterdir()):
        if not (city/'choice/update.json').is_file(): continue
        a=read(city/'base-access.json'); day=read(city/'base-day.json')
        p=read(city/'choice/update.json')['policy']
        assert a['full']['choice_by_purpose_hour']==day['qim_choice_by_purpose_hour']
        for row in p['purposes']:
            hours=a['full']['choice_by_purpose_hour'][row['purpose']]
            costs=[(s+(r-n)*p['failure_cost_s'])/r if r>0 else None for r,n,s in hours]
            segments=[]
            for l,u,w in row['prior_windows']:
                for h in range(24):
                    x=max(l,D(h*3600)); y=min(u,D((h+1)*3600))
                    if y>x: segments.append((x,y,w*(y-x)/(u-l),costs[h]))
            observed=[s for s in segments if s[3] is not None]
            m=sum(s[2] for s in observed)
            z=sum(w*(-c/p['theta_s']).exp() for _,_,w,c in observed)
            q=[(l,u,w if c is None else (1-p['relaxation'])*w+p['relaxation']*m*w*(-c/p['theta_s']).exp()/z) for l,u,w,c in segments]
            actual=row['next_windows']
            # Evaluate probability mass at common partition boundaries, irrespective of original or split representation.
            def mass(windows,l,u):
                return sum(w*max(D(0),min(u,y)-max(l,x))/(y-x) for x,y,w in windows)
            errors=[abs(w-mass(actual,l,u)) for l,u,w in q]
            tv=sum(abs(w-s[2]) for (_,_,w),s in zip(q,segments))/2
            decrease=sum((s[2]-w)*s[3] for (_,_,w),s in zip(q,segments) if s[3] is not None)
            assert max(errors,default=D(0))<D('1e-14')
            assert abs(sum(w for _,_,w in actual)-1)<D('1e-14')
            assert tv<=p['relaxation']*m+D('1e-14')
            assert abs(tv-row['tv'])<D('1e-14')
            assert decrease>=-D('1e-40')
            results.append({'city':city.name,'purpose':row['purpose'],'max_mass_error':f(max(errors,default=D(0))),'tv':f(tv),'frozen_cost_decrease_s':f(decrease)})
print(json.dumps(results,indent=2))
