#!/usr/bin/env python3
"""Independent long-double dense oracle. Test only, never the scientific runtime."""
import hashlib, json, sys
from pathlib import Path
import numpy as np
F=np.longdouble
def read(p):
    return json.loads(Path(p).read_text(),parse_float=str)
def sha(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def val(x): return F(str(x))
def calc(old,new):
    a=read(old)['calendar']; b=read(new)['calendar']
    assert a['config']==b['config'] and a['homes']==b['homes']
    assert a['labels']==b['labels']
    assert b['profiles'][:len(a['profiles'])]==a['profiles']
    ta={r[0]:r for r in a['targets']}; tb={r[0]:r for r in b['targets']}
    oa={(r[0],r[1]):dict(r[2]) for r in a.get('destination_choice',[])}
    ob={(r[0],r[1]):dict(r[2]) for r in b.get('destination_choice',[])}
    sa=np.array([val(r[2]) for r in a['modes']],dtype=F)
    sb=np.array([val(r[2]) for r in b['modes']],dtype=F)
    A=sum(val(r[3]) for r in ta.values()); P=val(a['config'][0])
    total=F(0); terms=0
    for home,hm,_ in a['homes']:
        for g,t in ta.items():
            u=tb[g]
            assert t[:1]+t[2:]==u[:1]+u[2:]
            assert t[5] is False
            if val(t[3])*val(hm)==0: continue
            ds=[(i,val(s)) for i,s in t[6] if val(s)>0]
            qa=np.array([val(oa.get((home,g),{}).get(i,s))/val(t[4]) for i,s in ds],dtype=F)
            qb=np.array([val(ob.get((home,g),{}).get(i,s))/val(t[4]) for i,s in ds],dtype=F)
            assert np.all(qa>0) and np.all(qb>0)
            assert abs(qa.sum()-1)<F('1e-12') and abs(qb.sum()-1)<F('1e-12')
            wa=[[val(v) for v in w] for w in a['profiles'][t[1]]]
            wb=[[val(v) for v in w] for w in b['profiles'][u[1]]]
            endpoints=sorted(set(w[0] for w in wa+wb)|set(w[1] for w in wa+wb))
            def masses(ws):
                return np.array([sum(p*max(F(0),min(y,e)-max(x,s))/(e-s) for s,e,p in ws)
                                 for x,y in zip(endpoints,endpoints[1:])],dtype=F)
            fa=masses(wa); fb=masses(wb)
            old_cells=qa[:,None,None]*sa[None,:,None]*fa[None,None,:]
            new_cells=qb[:,None,None]*sb[None,:,None]*fb[None,None,:]
            delta=np.abs(new_cells-old_cells).sum(dtype=F)/2
            total += val(t[3])*(val(hm)/P)*delta
            terms += old_cells.size
    return total/A,terms
root=Path(sys.argv[1]); reports=[]
for case in (sys.argv[3:] or ['river_weekday_s17','coastal_weekend_s41','valley_weekday_s7']):
    prev=Path(sys.argv[2])/case/'manifest.json'
    for epoch in range(1,4):
        p=root/case/f'epoch_{epoch}'
        for label,x,y in [('joint',prev,p/'joint/manifest.json'),
                          ('capacity',p/'joint/manifest.json',p/'balanced/manifest.json'),
                          ('total',prev,p/'balanced/manifest.json')]:
            expected=read(p/f'compare_{label}.stdout')
            exact,terms=calc(x,y); err=abs(exact-val(expected['joint_tv']))
            assert err<=F('5e-12'),(case,epoch,label,str(err))
            reports.append({'case':case,'epoch':epoch,'comparison':label,
                            'dense_tv':str(exact),'native_tv':str(expected['joint_tv']),
                            'absolute_error':str(err),'dense_terms':terms,
                            'source_manifest_sha256':sha(x),'target_manifest_sha256':sha(y),
                            'native_output_sha256':sha(p/f'compare_{label}.stdout')})
        prev=p/'balanced/manifest.json'
print(json.dumps({'oracle':'independent dense long-double product integration',
                  'dtype_bits':int(np.finfo(F).nmant+1),'comparisons':reports,
                  'absolute_tolerance':'5e-12','passed':True,
                  'source_script_sha256':sha(__file__),
                  'campaign_sha256':sha(root/'campaign.json') if (root/'campaign.json').is_file() else None,
                  'input_root':str(Path(sys.argv[2]).resolve()),'campaign_root':str(root.resolve())},sort_keys=True))
