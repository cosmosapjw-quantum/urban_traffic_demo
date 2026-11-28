"""Independent exact rational recomputation of finite D13 diagnostics, not traffic simulation."""
from fractions import Fraction as F
from itertools import combinations
from pathlib import Path
import json, hashlib

root=Path(__file__).resolve().parents[2]
base="artifacts/akm_d13_synthesis_20261129/"
def load(path):
    return json.loads((root/path).read_text(),parse_float=F)
def close(x,y):
    assert abs(x-y)<=F(1,10**9)*max(1,abs(x),abs(y)), (x,y)
def main():
    for line in (root/(base+"S01_inputs.sha256")).read_text().splitlines():
        digest,path=line.split("  ",1)
        assert hashlib.sha256((root/path).read_bytes()).hexdigest()==digest
    r=load(base+"S06_synthesis.json")
    n=0;gaps=[]
    for l,h in combinations([F(k,4) for k in range(5)],2):
        for a,d in combinations(range(0,9,2),2):
            x=[(F(1,2),h,a),(F(1,2),l,d)]
            y=[(F(1,2),h,d),(F(1,2),l,a)]
            proj=lambda z:tuple(sum(w*u**k for w,u,b in z) for k in range(3))+(sum(w*b for w,u,b in z),)
            assert proj(x)==proj(y)
            for c in [F(k,4) for k in range(1,5)]:
                X,Y=(sum(w*c*u*b for w,u,b in z) for z in (x,y))
                m,j,z,B=proj(x); pred=c*j*B/m
                gap=Y-X
                assert gap==c*(h-l)*(d-a)/2
                assert max(abs(pred-X),abs(pred-Y))==gap/2
                gaps.append(gap);n+=1
    assert n==r["marked_transport"]["cases"]==400
    close(max(gaps),r["marked_transport"]["max_exact_birth_flux_gap_veh_s"])
    close(max(gaps)/2,r["marked_transport"]["max_minimax_error_veh_s"])
    pairs=0
    for x in r["routing"]["comparisons"]:
        gap=x["gap_s"]
        def arm(name):
            q=load(f"artifacts/akm_d07_causal_routing_20261128/S06_{gap}_{name}.json")
            out={i["id"]:(i["birth"],i["done"]-i["birth"]) for i in q["owners"]}
            assert len(out)==len(q["owners"])
            return out
        a,b,c=map(arm,("baseline","bypass","reroute"))
        for old,new,k in ((a,b,"bypass_vs_baseline"),(b,c,"reroute_vs_bypass")):
            assert old.keys()==new.keys()
            ds=[]
            for i,(birth,age) in old.items():
                assert new[i][0]==birth
                ds.append(new[i][1]-age)
            h=sum(max(0,d) for d in ds);g=sum(max(0,-d) for d in ds)
            z=x[k]
            assert z["n"]==len(ds) and z["worse"]==sum(d>0 for d in ds)
            assert z["better"]==sum(d<0 for d in ds) and z["same"]==sum(d==0 for d in ds)
            close(h,z["harm_veh_s"]);close(g,z["gain_veh_s"]);close(h-g,z["net_veh_s"])
            close(sum(ds)/len(ds),z["mean_delta_s"])
            pairs+=len(ds)
    ns=[];ss=[]
    for b,e in [(0,0),(0,1),(1,0),(1,1)]:
        arm=load(f"artifacts/akm_d08_rust_luti_20261128/S05_b{b}_e{e}.json")
        n=s=0
        for i,x in enumerate(arm["epochs"]):
            act=x["activity"];tr=x["traffic"]
            assert act["residents_requested"]==act["residents_placed"]+act["residents_pending"]
            assert act["residents_placed"]==act["work_trips"]+act["inactive_placed"]
            assert len(act["births"])==len(tr["done"])==act["work_trips"]
            s+=sum(y-x for x,y in zip(act["births"],tr["done"]));n+=len(tr["done"])
            if i<2:
                g=x["growth_after"]
                assert g["consumed_access_stamp_s"]==x["access"]["stamp_s"]<g["epoch_s"]
        ns.append(n);ss.append(s)
    for i,z in enumerate(r["luti"]["arms"]):
        assert ns[i]==z["trips"];close(ss[i],z["stock_veh_s"])
    assert ns[3]-ns[2]-ns[1]+ns[0]==r["luti"]["interaction_trips"]
    close(ss[3]-ss[2]-ss[1]+ss[0],r["luti"]["interaction_veh_s"])
    z=r["luti"]["bypass_endogenous_vs_frozen"]
    close((ns[3]-ns[2])*ss[2]/ns[2],z["extensive_veh_s"])
    close(ns[3]*(ss[3]/ns[3]-ss[2]/ns[2]),z["intensive_veh_s"])
    assert r["candidate_selected"] is None and r["original_v03_status"]=="BLOCKED"
    assert r["new_city_simulations"]==0
    p=F(2,5); var=p*(1-p)/(1+(F(1,5)+F(3,10))*2)
    close(p,r["kinetic"]["stationary_mean"]);close(var,r["kinetic"]["stationary_variance"])
    print(json.dumps({"status":"VERIFIED_SCOPED","exact_atom_pairs":400,"matched_owner_differences":pairs,
        "luti_trip_ages":sum(ns),"luti_arms":4,"luti_windows":12,"input_manifest":"verified",
        "scope":"independent rational arithmetic from raw archived decimals and exact two-atom witness; no new city trajectory"}))
if __name__=="__main__":
    main()
