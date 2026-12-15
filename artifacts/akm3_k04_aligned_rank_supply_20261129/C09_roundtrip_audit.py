"""Compare preserved K02 summary with the explicit roundtrip parser result."""
import json,sys,math
from pathlib import Path
a,b=(json.loads(Path(x).read_text()) for x in sys.argv[1:])
diff=[]
def compare(a,b,p):
    assert type(a)==type(b),p
    if isinstance(a,dict):
        assert a.keys()==b.keys(),p
        for k in a:compare(a[k],b[k],p+'/'+k)
    elif isinstance(a,list):
        assert len(a)==len(b),p
        for i,(x,y) in enumerate(zip(a,b)):compare(x,y,p+'/'+str(i))
    elif a!=b:
        assert isinstance(a,float) and isinstance(b,float),p
        assert math.isclose(a,b,rel_tol=1e-10,abs_tol=1e-12),p
        diff.append(dict(path=p,archived=a,roundtrip=b,abs_delta=abs(a-b)))
compare(a,b,'')
print(json.dumps(dict(status="FLOAT_DECODE_ONLY",float_differences=len(diff),max_abs_difference=max((d["abs_delta"] for d in diff),default=0),all_nonfloat_fields_exact=True,differences=diff),indent=2))
