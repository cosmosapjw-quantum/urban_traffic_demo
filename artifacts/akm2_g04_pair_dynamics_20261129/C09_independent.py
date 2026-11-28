"""Independent stdlib arithmetic, RK4 and complex eigenmode check for G04."""
import cmath
import json
import math
from pathlib import Path
from statistics import fmean

a=Path(__file__).parent
r=json.loads((a/"C08_lab.json").read_text())
p=r["params"];ell=p["ell_m"];T=p["target_s"];tau=p["tau_s"];cap=p["cap_mps"];s0=p["cone_s"]
assert r["reached_cases"]==52 and len(r["trajectories"])==40 and len(r["mode_cases"])==12
assert {k:v for k,v in r.items() if k!="summary"}==json.loads((a/"C07_lab.json").read_text())
def close(x,y,tol=1e-10):
    assert math.isclose(x,y,rel_tol=tol,abs_tol=tol),(x,y)
def vel(h):
    return min(cap,max(0,h/T))
def relative(v,leader):
    return [w-x for w,x in zip(v[1:]+v[:1],v)] if leader=="Ordered" else [fmean(v)-x for x in v]
def hazard(h):
    return .8*fmean([(ell/(ell+x))**2 for x in h])
def rhs(y,n,leader):
    h=y[:n];v=y[n:2*n];q,u=y[-2:]
    d=relative(v,leader);acc=[(vel(x)-z)/tau for x,z in zip(h,v)]
    return d+acc+[.4*(1-q)-hazard(h)*q,(q-u)/2]
def rk4(y,n,leader,dt):
    f=lambda x:rhs(x,n,leader)
    add=lambda x,k,b:[i+b*j for i,j in zip(x,k)]
    k1=f(y);k2=f(add(y,k1,dt/2));k3=f(add(y,k2,dt/2));k4=f(add(y,k3,dt))
    return [x+dt*(a+2*b+2*c+d)/6 for x,a,b,c,d in zip(y,k1,k2,k3,k4)]
samples=0;max_h=0.;max_v=0.;max_p=0.;max_u=0.;rk_cases=0;max_bound_residual=0.;final_rk=[]
for case in r["trajectories"]:
    assert case["status"]=="EXECUTED_FOR_RESEARCH"
    n=case["n"];leader=case["leader"];ss=case["samples"]
    assert [x["time_s"] for x in ss]==list(range(21))
    for snap in ss:
        h=snap["state"]["h_m"];v=snap["state"]["v_mps"];o=snap["observables"]
        assert len(h)==len(v)==n
        assert all(x>=0 and z>=-1e-10 and z<=cap+1e-10 and x-s0*z>=-1e-10 for x,z in zip(h,v))
        close(math.fsum(h),case["expected_gap_sum_m"])
        g=fmean(h);m=fmean(v);d=relative(v,leader);acc=[(vel(x)-z)/tau for x,z in zip(h,v)]
        dd=relative(acc,leader)
        S=fmean([(x-g)**2 for x in h]);C=fmean([(x-g)*(z-fmean(d)) for x,z in zip(h,d)])
        cv=fmean([z*z for z in d])-fmean(d)**2
        Cdot=cv+fmean([(x-g)*(w-fmean(dd)) for x,w in zip(h,dd)])
        close(o["g_m"],g);close(o["mean_v_mps"],m);close(o["density_veh_per_m"],1/(ell+g));close(o["flow_veh_per_s"],m/(ell+g))
        close(o["gap_variance_m2"],S);close(o["gap_relative_cov_m2_per_s"],C)
        close(o["gap_variance_rate_m2_per_s"],2*C);close(o["relative_variance_m2_per_s2"],cv)
        close(o["cov_rate_m2_per_s2"],Cdot);close(o["hazard_per_s"],hazard(h))
        close(o["hazard_rate_per_s2"],-.8*fmean([2*ell**2*z/(ell+x)**3 for x,z in zip(h,d)]))
        if leader=="Ordered":
            close(o["neighbor_gap_cov_m2"],fmean([(x-g)*(z-g) for x,z in zip(h,h[1:]+h[:1])]))
        else:
            assert o["neighbor_gap_cov_m2"] is None
        diff=hazard(h)/.8-(ell/(ell+g))**2
        upper=min(3*S/ell**2,1-(ell/(ell+g))**2)
        lower=3*ell**2*S/(ell+max(h))**4
        max_bound_residual=max(max_bound_residual,lower-diff,diff-upper)
        assert lower-1e-12<=diff<=upper+1e-12
        for state in (snap["passive_dynamic"],snap["passive_frozen"]):
            assert 0<=state["p"]<=1 and 0<=state["u"]<=1
        for j,trig in enumerate((math.cos,math.sin)):
            close(snap["first_gap_mode"][j],2*fmean([(x-g)*trig(math.tau*i/n) for i,x in enumerate(h)]))
        samples+=1
    if case["dt_s"]==.0625:
        initial=ss[0];y=initial["state"]["h_m"]+initial["state"]["v_mps"]+[initial["passive_dynamic"]["p"],initial["passive_dynamic"]["u"]]
        for _ in range(1280):y=rk4(y,n,leader,.015625)
        last=ss[-1]
        eh=max(abs(x-z) for x,z in zip(y[:n],last["state"]["h_m"]));ev=max(abs(x-z) for x,z in zip(y[n:2*n],last["state"]["v_mps"]))
        ep=abs(y[-2]-last["passive_dynamic"]["p"]);eu=abs(y[-1]-last["passive_dynamic"]["u"])
        assert eh<=.01 and ev<=.01,(case["scenario"],leader,eh,ev)
        max_h=max(max_h,eh);max_v=max(max_v,ev);max_p=max(max_p,ep);max_u=max(max_u,eu);rk_cases+=1
        final_rk.append(dict(scenario=case["scenario"],leader=leader,max_gap_error_m=eh,max_speed_error_mps=ev,passive_p_error=ep,passive_u_error=eu))
for x in r["mode_cases"]:
    assert x["status"]=="EXECUTED_FOR_RESEARCH"
    e=x["eigenmode"];n=e["n"];k=math.tau*e["mode"]/n
    lam=(-1+cmath.sqrt(1+4*tau*(cmath.exp(1j*k)-1)/T))/(2*tau)
    close(e["lambda_re"],lam.real);close(e["lambda_im"],lam.imag)
    close(e["phase_speed_mps"],10/T-(ell+10)*lam.imag/k)
    ratio=1/(T*(1+tau*lam));t=x["time_s"]
    expected=[.1*cmath.exp(lam*t+1j*k*i) for i in range(n)]
    exact_h=[10+y.real for y in expected];exact_v=[10/T+(ratio*y).real for y in expected]
    for z,y in zip(x["exact_final_state"]["h_m"],exact_h):close(z,y)
    for z,y in zip(x["exact_final_state"]["v_mps"],exact_v):close(z,y)
    eh=max(abs(z-y) for z,y in zip(x["final_state"]["h_m"],exact_h));ev=max(abs(z-y) for z,y in zip(x["final_state"]["v_mps"],exact_v))
    close(x["max_h_error_m"],eh);close(x["max_v_error_mps"],ev);close(x["scaled_max_error"],max(eh,ev))
for m in r["summary"]["mode_orders"]:
    errors=[x["scaled_max_error"] for x in r["mode_cases"] if x["mode"]==m["mode"]]
    assert errors==m["scaled_errors"]
    close(m["finest_order"],math.log2(errors[-2]/errors[-1]))
    assert errors[-1]<=.002 and m["finest_order"]>=1.8
assert r["summary"]["predeclared_mode_check"] and r["summary"]["predeclared_phase_check"]
assert samples==840 and rk_cases==10
print(json.dumps(dict(status="VERIFIED_SCOPED",sampled_observables=samples,independent_rk4_runs=rk_cases,independent_exact_modes=12,
    max_final_gap_error_m=max_h,max_final_speed_error_mps=max_v,max_passive_p_error=max_p,max_passive_u_error=max_u,
    max_gap_bound_violation=max_bound_residual,rk4_comparisons=final_rk,
    scope="same authored finite dynamics, independent algorithm and exact complex formula; no empirical or city verification")))
