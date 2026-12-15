"""Independent exact factor reconstruction, cut verification and paired paths.
No Rust bindings, no native simulation or replacement frontend physics.
"""
from collections import Counter, defaultdict, deque
from decimal import Decimal
from fractions import Fraction as F
from pathlib import Path
import hashlib
import json
import math

A=Path(__file__).parent
def load(name,exact=False):
    return json.loads((A/name).read_bytes(),parse_float=Decimal) if exact else json.loads((A/name).read_bytes())
def digest(name):return hashlib.sha256((A/name).read_bytes()).hexdigest()
def near(a,b):
    assert math.isclose(float(a),float(b),rel_tol=0,abs_tol=1e-7),(a,b)

m=load("valley-original.manifest.json",True)
r=load("C07_service.json");summary=load("C08_summary.json")
native=load("C01_native_support.json")
assert digest("valley-original.manifest.json")==r["manifest_sha256"]==native["manifest_sha256"]
assert digest("C07_service.json")==summary["source_sha256"]
assert digest("C01_native_support.json")==r["native_census_sha256"]
Q=r["quanta_per_person"];assert Q==4*100000*40000
c=m["calendar"];s=m["static"];labels=c["labels"]
activities={a[0]:a for a in s["activities"]}
laws={(h,d,p) for h,d,p,l in c["laws"] if l!=c["constants"][0]}
slots=defaultdict(list)
for i,o,d,t,cap,_ in s["corridors"]:
    assert int(t)==t and int(cap)==cap
    slots[(o,d)].append((int(t),i,int(cap)*Q))
for z in slots.values():z.sort()
assert len(slots)==4 and all((d,o) not in slots for o,d in slots)
batches={od:[Counter() for _ in range(4)] for od in slots}
fixed=Counter();fixed_out=Counter();fixed_return=Counter()
supported=0;total=0;intra=0;inter_legs=0;cohort_id=0;rows=0
cohorts={};group=Counter()
group_ids=defaultdict(list)
modes=[labels[x[0]] for x in c["modes"]]
assert modes==['"car"','"bus"','"noncar"']
for h,hm,stationary in c["homes"]:
    for purpose,po,pr,tot,support,external,dests in c["targets"]:
        assert not external and support==40000
        out=c["profiles"][po][0];back=c["profiles"][pr][0]
        assert len(c["profiles"][po])==len(c["profiles"][pr])==1 and out[2]==back[2]==1
        for d,dm in dests:
            if not tot*hm*dm:continue
            # Exact decimal arithmetic: no binary64 re-rounding of bus mass.
            mass=F(tot)*F(hm)*F(dm)*F(c["modes"][1][2])/(F(c["config"][0])*F(support))
            q=mass*Q;assert q.denominator==1;q=q.numerator
            o=activities[labels[h]];z=activities[labels[d]]
            od=(o[1],z[1]);bid=cohort_id+1
            cohort_id+=3;rows+=6;total+=2*q
            is_intra=(h,d,purpose) in laws
            if is_intra:intra+=2*q
            else:inter_legs+=2
            co=dict(od=od,mass=q,purpose=labels[purpose],out=out,back=back,o=o,z=z)
            assert bid not in cohorts;cohorts[bid]=co
            if not is_intra and od[0]!=od[1]:
                group[od]+=q;group_ids[od].append(bid)
            for direction,window,origin,is_return in [(od,out,o,False),(od[::-1],back,z,True)]:
                if direction not in slots:continue
                ready=math.ceil(window[1]+origin[6])
                b=batches[direction]
                b[0][0]+=q;b[1][int(window[0])]+=q;b[2][ready]+=q
                if not is_return:b[3][ready]+=q
                eligible=[j for j in slots[direction] if j[0]>=ready]
                if eligible:
                    assert len(eligible)==1 or eligible[0][0]<eligible[1][0]
                    rid=eligible[0][1];fixed[rid]+=q;supported+=1
                    (fixed_return if is_return else fixed_out)[rid]+=q
    cohort_id+=stationary
assert len(cohorts)==153036 and rows+len(c["freight"])==r["calendar_legs"]==918450
assert total==30000*Q and inter_legs==304764
assert sum(F(z[2]) for z in c["freight"])==1000
assert len(group)==50794
o=r["original"];assert o["bus_leg_count"]==2*len(cohorts)
assert o["original_direct_supported_legs"]==supported==18
assert o["original_direct_assigned_q"]==sum(fixed.values())
assert o["original_return_assigned_q"]==sum(fixed_return.values())
fixed_capacity=parent_capacity=0
for x in o["per_run"]:
    rid=x["id"];q=x["capacity_q"]
    assert x["direct_assigned_q"]==fixed[rid] and x["outward_assigned_q"]==fixed_out[rid] and x["return_assigned_q"]==fixed_return[rid]
    assert x["optimistic_served_q"]==min(q,fixed[rid])
    assert x["parent_aware_served_q"]==min(q,fixed_out[rid])
    fixed_capacity+=min(q,fixed[rid]);parent_capacity+=min(q,fixed_out[rid])
assert fixed_capacity==o["original_fixed_capacity_ceiling_q"]
assert parent_capacity==o["parent_aware_fixed_ceiling_q"]==8988060000
assert o["return_completion_ceiling_q"]==o["full_bus_activity_chain_ceiling_q"]==0
cut_count=0
totals=Counter()
for x in o["per_od"]:
    od=tuple(x["od"]);ss=slots[od]
    for i,name in enumerate(("od_only","start_only","declared_ready_all_later","outward_declared_ready")):
        d=batches[od][i];p=x[name];cap=sum(q for t,rid,q in ss)
        assert p["capacity_q"]==cap and p["demand_q"]==sum(d.values())
        cuts=[cap]+[sum(q for ready,q in d.items() if ready<=t)+sum(q for dep,rid,q in ss if dep>t) for t in sorted({z[0] for z in ss})]
        value=min(cuts)
        assert p["cut_q"]==p["served_q"]==value
        t=p["cut_after_s"]
        early=0 if t is None else sum(q for ready,q in d.items() if ready<=t)
        late=cap if t is None else sum(q for dep,rid,q in ss if dep>t)
        assert early==p["cut_early_demand_q"] and late==p["cut_late_capacity_q"] and early+late==value
        prev=0
        for xj,(dep,rid,q) in zip(p["allocations"],ss):
            available=sum(n for ready,n in d.items() if ready<=dep)-prev
            served=min(available,q);prev+=served
            assert xj==dict(id=rid,departure_s=dep,capacity_q=q,served_q=served)
        assert prev==value and p["unserved_q"]+value==sum(d.values()) and p["unused_capacity_q"]+value==cap
        totals[name]+=value;cut_count+=1
assert totals["od_only"]==o["od_only_ceiling_q"]==o["od_compatible_q"]
assert total-o["od_compatible_q"]==o["od_incompatible_q"]
assert totals["start_only"]==o["start_only_ceiling_q"]
assert totals["declared_ready_all_later"]==o["declared_ready_all_later_ceiling_q"]
assert totals["outward_declared_ready"]==o["parent_aware_relaxed_ceiling_q"]
# All-mode quantities: independently reconstructed exact decimal intent,
# car/freight direct support uses the separately rerun native owner census.
car=F(total,Q)*F(12,5);bus=F(total,Q);noncar=F(total,Q)*F(3,5)
noncar_supported=F(intra,Q)*F(3,5);bus_supported=F(parent_capacity,Q)
direct_car_loss=sum(g["direct_uncompleted_lower_bound"][0] for g in native["groups"] if g["mode"]=='"car"')
near(direct_car_loss,0)
cargo_support=sum(g["amounts"][2]-g["direct_uncompleted_lower_bound"][2] for g in native["groups"] if g["mode"]=='"freight"')
freight_vehicle_support=sum(g["amounts"][1]-g["direct_uncompleted_lower_bound"][1] for g in native["groups"] if g["mode"]=='"freight"')
assert (car,bus,noncar)==(72000,30000,18000)
assert native["unsupported_legs"]==2*len(cohorts)-supported+inter_legs+2==610820
allbound=r["original_all_mode_bound"]
want=[car+noncar_supported+bus_supported,car/F(5,4)+bus_supported/25+freight_vehicle_support,cargo_support]
for x,y,z in zip(want,allbound["optimistic_completion_ceiling"],native["windows"][-1]["optimistic_completion_ceiling"]):
    near(x,y);near(x,z)
for q,a,b in zip([120000,58801,1000],allbound["requested"],allbound["uncompleted_lower_bound"]):
    near(q,a);assert b>=0
assert [round(x,8) for x in allbound["uncompleted_lower_bound"]]==[47884.03508925,1199.97870485,1.175]

arcs={i:(a,b) for i,a,b in s["route_arcs"]}
costs={i:float(n) for i,n in s["route_costs"]}
turns=set(map(tuple,s["allowed_turns"]))
next_arcs=defaultdict(list);starts=defaultdict(list)
for a,b in sorted(turns):next_arcs[a].append(b)
for i,(a,b) in sorted(arcs.items()):starts[a].append(i)
service_nodes=defaultdict(set)
for x in s["activities"]:service_nodes[x[1]].add(x[3])
assert all(len(x)==1 for x in service_nodes.values())
service_nodes={k:next(iter(v)) for k,v in service_nodes.items()}
def bfs(od):
    src,dst=map(service_nodes.get,od)
    if src==dst:return None
    todo=deque(starts[src]);pred={x:None for x in todo}
    while todo:
        i=todo.popleft()
        if arcs[i][1]==dst:
            path=[]
            while i is not None:path.append(i);i=pred[i]
            return path[::-1]
        for j in next_arcs[i]:
            if j not in pred:pred[j]=i;todo.append(j)
    return None
def check_path(od,path,cost):
    assert arcs[path[0]][0]==service_nodes[od[0]] and arcs[path[-1]][1]==service_nodes[od[1]]
    assert all((a,b) in turns and arcs[a][1]==arcs[b][0] for a,b in zip(path,path[1:]))
    near(math.fsum(costs[x] for x in path),cost)
orig_paths=dict(s["corridor_routes"])
for x in r["original_route_checks"]:
    assert x["path"]==orig_paths[x["id"]];check_path(x["od"],x["path"],x["nominal_cost_s"])
a=r["alternative"];assert a["declared_original_runs"]==24 and a["added_runs"]==24 and a["total_declared_runs"]==48
assert set(a["original_run_ids_unused_in_witness"])==set(orig_paths)
rank=sorted(group,key=lambda od:(-min(group[od],40*Q),od))
assert [tuple(x["od"]) for x in a["selected_groups"]]==rank[:12]
assert a["positive_interzonal_groups"]==len(group)
assert len(a["considered_groups"])==12 and all(x["decision"]=="ADMITTED" for x in a["considered_groups"])
seen=set();paired=0;new_path_checks=0;min_slacks=[10**9]*3
for g in a["selected_groups"]:
    od=tuple(g["od"]);assert g["demand_q"]==group[od]
    assert g["matched_pair_q"]==min(group[od],40*Q)
    for k,direction,dep in (("outward",od,43200),("home",od[::-1],75600)):
        run=g[k];assert tuple(run["od"])==direction and run["departure_s"]==dep
        assert run["scheduled_ride_s"]==3600 and run["capacity_q"]==40*Q
        assert run["path"]==bfs(direction)
        check_path(direction,run["path"],run["nominal_cost_s"]);assert run["nominal_cost_s"]<=3600
        new_path_checks+=1
    assert [x["cohort_id"] for x in g["allocations"]]==group_ids[od]
    amount=0
    for al in g["allocations"]:
        bid=al["cohort_id"];co=cohorts[bid]
        assert bid not in seen and co["od"]==od;seen.add(bid)
        assert al["outward_leg"]==f"c{bid}:out" and al["return_leg"]==f"c{bid}:home"
        assert al["purpose"]==co["purpose"] and al["mass_q"]==co["mass"]
        amount+=al["mass_q"]
        oa=math.ceil(max(co["o"][6],max(v[0] for v in co["o"][5])))
        da=math.ceil(max(co["z"][6],max(v[0] for v in co["z"][5])))
        out_ready=int(co["out"][1])+oa;out_done=43200+3600+da
        ret_ready=max(int(co["back"][1]),out_done+3600)+da;ret_done=75600+3600+oa
        assert [al[k] for k in ("out_ready_s","out_complete_s","return_ready_s","return_complete_s")]==[out_ready,out_done,ret_ready,ret_done]
        assert out_ready<=43200 and ret_ready<=75600 and ret_done<=86400
        min_slacks=[min(x,y) for x,y in zip(min_slacks,[43200-out_ready,75600-ret_ready,86400-ret_done])]
    assert amount==g["matched_pair_q"];paired+=amount
assert len(seen)==36
assert paired==a["full_activity_chain_mass_q"] and 2*paired==a["conditional_bus_completed_trip_q"]
assert a["same_bus_demand_q"]==total==a["conditional_bus_completed_trip_q"]+a["unallocated_bus_trip_q"]
assert a["unused_added_seat_capacity_q"]+2*paired==a["added_seat_capacity_q"]==960*Q
assert min_slacks==[summary["alternative_min_outward_slack_s"],summary["alternative_min_return_slack_s"],summary["alternative_min_end_of_day_slack_s"]]
assert sum(x["loss_q"] for x in summary["nonoverlapping_loss_decomposition"])==total-parent_capacity
for p in summary["alternative_pair_prefix_values"]:
    k=p["pair_budget"]
    assert p["conditional_trip_mass_q"]==2*sum(min(group[od],40*Q) for od in rank[:k])
print(json.dumps(dict(status="VERIFIED_SCOPED",reconstructed_bus_cohorts=len(cohorts),calendar_legs=rows+len(c["freight"]),
    positive_interzonal_od_groups=len(group),exact_cut_certificates=cut_count,fixed_run_checks=len(o["per_run"]),
    original_path_checks=len(orig_paths),added_path_checks=new_path_checks,paired_cohort_checks=len(seen),
    exact_bus_parent_ceiling=str(F(parent_capacity,Q)),exact_alternative_pair_mass=str(F(paired,Q)),
    min_slacks_s=min_slacks,scope="independent exact decimal factor reconstruction, suffix min cut, parent and timetable witnesses; native census for car/freight; no physical road evolution"),indent=2))
