"""Independent exact-rational preimplementation check of real frozen profiles."""
import json
from fractions import Fraction as F
from pathlib import Path
import sys
root=Path(sys.argv[1])
for case in ('valley_weekday_s7','river_weekday_s17','coastal_weekend_s41'):
    path=root/('a_'+case)/case/'full_0'/'manifest_0.dt5.json'
    cal=json.loads(path.read_text(),parse_float=F)['calendar']
    rows=[]
    for t in cal['targets']:
        windows=cal['profiles'][t[1]]
        segments=[]
        for a,b,p in windows:
            for h in range(24):
                x,y=max(a,h*3600),min(b,(h+1)*3600)
                if y>x:
                    q=p*(y-x)/(b-a)
                    assert q/(y-x)==p/(b-a)
                    segments.append(q)
        assert sum(segments)==sum(w[2] for w in windows)==1
        rows.append({'purpose':json.loads(cal['labels'][t[0]]),'segments':len(segments),'mass':str(sum(segments))})
    print(json.dumps({'case':case,'rows':rows}))
