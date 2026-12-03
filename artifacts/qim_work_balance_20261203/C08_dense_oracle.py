# Independent dense Decimal reference. Verification only, not simulator runtime.
import json, sys
from decimal import Decimal as D, localcontext
from pathlib import Path
root=Path(sys.argv[1])
result={}
with localcontext() as ctx:
    ctx.prec=50
    for c in ("valley_weekday_s7","river_weekday_s17","coastal_weekend_s41"):
        p=root/c
        load=lambda f: json.loads(f.read_text(),parse_float=D)
        x=load(p/"input/manifest.json")["calendar"]
        y=load(p/"balanced/manifest.json")["calendar"]
        report=load(p/"balanced/update.json")["policy"]
        assert x["homes"]==y["homes"] and x["targets"]==y["targets"]
        t=next(t for t in x["targets"] if json.loads(x["labels"][t[0]])=="work")
        purpose,_,_,d,s,_,stock=t
        homes={h[0]:D(h[1]) for h in x["homes"]}
        cap={j:D(v) for j,v in stock if v>0}
        old={ (h,j):D(w) for h,g,row in x["destination_choice"] if g==purpose for j,w in row}
        new={ (h,j):D(w) for h,g,row in y["destination_choice"] if g==purpose for j,w in row}
        orig_other=[r for r in x["destination_choice"] if r[1]!=purpose]
        new_other=[r for r in y["destination_choice"] if r[1]!=purpose]
        assert orig_other==new_other
        before={j:D(0) for j in cap}; after=before.copy()
        l1=D(0); maxrow=D(0); minval=None
        for h,pop in homes.items():
            row0=row1=D(0)
            for j,sj in cap.items():
                w0=old.get((h,j),sj); w1=new.get((h,j),sj)
                v0=D(d)*pop*w0/(D(x["config"][0])*D(s))
                v1=D(d)*pop*w1/(D(x["config"][0])*D(s))
                before[j]+=v0; after[j]+=v1
                row0+=v0; row1+=v1
                l1+=abs(v1-v0)
                minval=v1 if minval is None else min(minval,v1)
            maxrow=max(maxrow,abs(row1-row0),abs(row1-D(d)*pop/D(x["config"][0])))
        tmin=sum(max(D(0),before[j]-cap[j]) for j in cap)
        post=sum(max(D(0),after[j]-cap[j]) for j in cap)
        tol=D("1e-10")*D(d)
        assert minval>0 and post<=tol and maxrow<=tol and abs(l1-2*tmin)<=tol
        assert abs(tmin-D(report["minimum_moved_persons"]))<=tol
        assert abs(l1-D(report["measured_l1_persons"]))<=tol
        # Compare each independently reconstructed column, not just aggregate.
        for j,sj,b,a in report["columns"]:
            assert abs(D(b)-before[j])<=tol and abs(D(a)-after[j])<=tol and D(sj)==cap[j]
        result[c]={"dense_cells":len(homes)*len(cap),"minimum_moved_persons":float(tmin),
            "l1_persons":float(l1),"after_excess_persons":float(post),"max_row_residual":float(maxrow),
            "min_cell_persons":float(minval),"l1_optimality_residual":float(abs(l1-2*tmin)),
            "nonwork_rows_unchanged":True}
print(json.dumps(result,indent=2))
