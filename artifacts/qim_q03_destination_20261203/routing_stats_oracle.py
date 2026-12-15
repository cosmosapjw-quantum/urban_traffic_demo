#!/usr/bin/env python3
"""Legacy routing calculation subset, independent of Rust. Uses original
Python trip row representation, affected/unaffected masks, repeated hourly
scans, fmean and interpolated quantiles. Also checks archived reports."""
import csv,json,math,statistics,sys
from pathlib import Path
BITS={'c44':0,'c50':1,'c52':2,'c54':3,'added_link':4,'c46':5,'c48':6,'bridge':7,'c42':8,'c1582':9}
FIELDS=['trip_time_affected','trip_time_unaffected','affected_trips','switched','final_use','added_link_users_by_hour']
def pct(xs,q):
    if not xs:return None
    xs=sorted(xs);k=(len(xs)-1)*q;f=math.floor(k);c=min(f+1,len(xs)-1)
    return xs[f]+(xs[c]-xs[f])*(k-f)
def dist(xs):
    xs=[x for x in xs if not math.isnan(x)]
    if not xs:return None
    return {'n':len(xs),'mean':statistics.fmean(xs),'p50':pct(xs,.5),'p90':pct(xs,.9),'p95':pct(xs,.95),'max':max(xs)}
def calc(path):
    with open(path) as f:
        tr=[{'id':int(r['id']),'mode':int(r['mode']),'o':int(r['first_cell']),'d':int(r['last_cell']),
             'dep':int(r['dep_switch']),'enr':int(r['enroute_switches']),'release':float(r['release']),
             'complete':float(r['complete']),'om':int(r['orig_mask']),'fm':int(r['final_mask']),
             'ofree':float(r['orig_free_s']),'ffree':float(r['final_free_s'])} for r in csv.DictReader(f)]
    cars=[t for t in tr if t['mode']==0]
    aff=[t for t in cars if t['om']&1];un=[t for t in cars if not t['om']&1]
    tt=lambda ts:[t['complete']-t['release'] for t in ts]
    return {'trip_time_affected':dist(tt(aff)),'trip_time_unaffected':dist(tt(un)),
       'affected_trips':len(aff),'switched':{'trips':sum(1 for t in cars if t['dep'] or t['enr']),
       'departure':sum(1 for t in cars if t['dep']),'en_route':sum(1 for t in cars if t['enr']),
       'en_route_switches':sum(t['enr'] for t in cars),'affected_switched':sum(1 for t in aff if t['dep'] or t['enr'])},
       'final_use':{k:sum(1 for t in cars if t['fm']>>b&1) for k,b in BITS.items()},
       'added_link_users_by_hour':[(h,n) for h,n in sorted({h:sum(1 for t in cars if t['fm']>>4&1 and int(t['release']//3600)==h) for h in range(24)}.items()) if n]}
def compare(a,b,path,errors):
    if isinstance(a,dict):
        assert a.keys()==b.keys(),path
        for k in a:compare(a[k],b[k],path+'/'+k,errors)
    elif isinstance(a,(list,tuple)):
        assert len(a)==len(b),path
        for i,(x,y) in enumerate(zip(a,b)):compare(x,y,path+'/'+str(i),errors)
    elif isinstance(a,int): assert a==b,path
    elif isinstance(a,float):
        e=abs(a-b)
        assert e<=max(1e-10,1e-13*abs(a)),(path,a,b)
        errors.append(e)
    else:assert a==b,path
if sys.argv[1]=='run':
    result={Path(p).name.removesuffix('.trips.csv'):calc(p) for p in sys.argv[3:]}
    Path(sys.argv[2]).write_text(json.dumps(result,sort_keys=True))
else:
    a=json.loads(Path(sys.argv[2]).read_text());b=json.loads(Path(sys.argv[3]).read_text())
    archive=json.loads(Path(sys.argv[4]).read_text())
    errors=[]
    compare(a,b,'native_vs_python',errors)
    for key in a:
        run,dt=key.rsplit('_dt',1)
        ref={k:archive['dt'+dt][run][k] for k in FIELDS}
        compare(ref,a[key],key+'_archive',errors)
    print(json.dumps({'runs':len(a),'floating_fields_compared':len(errors),'max_absolute_error':max(errors,default=0.),'exact_counts':True,'same_archive_fields':FIELDS}))
