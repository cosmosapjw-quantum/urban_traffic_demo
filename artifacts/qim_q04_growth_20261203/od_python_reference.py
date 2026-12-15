import csv,json,math,statistics,sys,pathlib
def pct(a,p):
    if not a:return None
    a=sorted(a);x=(len(a)-1)*p;i=math.floor(x);j=math.ceil(x)
    return a[i]+(a[j]-a[i])*(x-i)
out={}
for p in sys.argv[2:]:
    by={}
    with open(p) as fp:
        rd=csv.reader(fp);next(rd)
        for t,o,d,c,f in rd:
            by.setdefault(float(t),[]).append((int(o),int(d),float(c),float(f)))
    acc={}
    for t,xs in sorted(by.items()):
        ratio=[c/f for o,d,c,f in xs if f>0]
        within={}
        for o,d,c,f in xs:
            within.setdefault(o,[0,0])
            within[o][0]+=c<=900.
            within[o][1]+=f<=900.
        acc[str(int(t))]={'od_pairs':len(xs),'mean_cost_over_free':statistics.fmean(ratio) if ratio else None,'p95_cost_over_free':pct(ratio,.95),'max_cost_over_free':max(ratio) if ratio else None,'mean_destinations_within_15min':statistics.fmean(v[0] for v in within.values()),'mean_destinations_within_15min_free':statistics.fmean(v[1] for v in within.values())}
    out[pathlib.Path(p).name.removesuffix('.od.csv')]=acc
with open(sys.argv[1],'x') as fp:json.dump(out,fp,allow_nan=False,sort_keys=True)
