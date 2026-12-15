"""Independent rational check: actual three manifests and analytic sparse row example."""
from fractions import Fraction as F
from pathlib import Path
import json,sys
root=Path(sys.argv[1])
for city in sorted(root.iterdir()):
    p=city/'choice/manifest.json'
    if not p.is_file(): continue
    c=json.loads(p.read_text(),parse_float=F)['calendar']
    labels=[json.loads(x) for x in c['labels']]
    homes=[labels[r[0]]['block_id'] for r in c['homes']]
    assert len(homes)==len(set(homes))
    assert sum(r[1] for r in c['homes'])==c['config'][0]
    out=[]
    for t in c['targets']:
        ds=[labels[i]['block_id'] for i,w in t[6]]
        assert len(ds)==len(set(ds))
        assert sum(w for i,w in t[6])==t[4]
        assert all(w>=0 for i,w in t[6])
        out.append([labels[t[0]],len(ds),str(t[4]),str(t[3])])
    print(json.dumps({'city':city.name,'homes':len(homes),'targets':out}))
w=[F(2),F(3),F(5)]; f=[F(1),F(1,3)]
m=sum(w[:2]); z=sum(w[i]*f[i] for i in range(2))
v=[(w[i]+m*w[i]*f[i]/z)/2 for i in range(2)]+w[2:]
assert v==[F(8,3),F(7,3),F(5)]
assert sum(v)==sum(w)
print(json.dumps({'example':[str(x) for x in v]}))
