"""One-time explicit legacy parity oracle, never native runtime input production."""
from dataclasses import asdict,replace
from pathlib import Path
import json,sys,time
from metroflow.active_meso import ActiveMeso,MesoLink,DriverGroup,MesoConfig
D=Path(sys.argv[1]);out=[]
def case(name,links,groups,cfg,ticks,offer,controls=lambda i: {},green=lambda i:{},initial=None,sample=1):
 m=ActiveMeso(links,groups,cfg);s=m.initial_state()
 if initial:s=replace(s,**initial)
 frames=[];states=[]
 start=time.perf_counter()
 for i in range(ticks):
  a=offer(i);c=controls(i);g=green(i)
  frames.append(dict(arrivals=list(a),scales=[c.get(e.key,1.) for e in links],green=[g.get(e.key,True) for e in links]))
  s=m.step(s,a,capacity_scale=c,green=g)
  if (i+1)%sample==0 or i+1==ticks:states.append(dict(state=asdict(s),diagnostics=m.diagnostics(s)))
 out.append(dict(name=name,links=[asdict(x) for x in links],groups=[asdict(x) for x in groups],config=asdict(cfg),frames=frames,sample_every=sample,initial=initial,routes=[list(p) for _,p,_ in m.routes],state_values=m.state_values,expected=states,oracle_s=time.perf_counter()-start))
L=MesoLink;G=DriverGroup;C=MesoConfig
case("pulse",[L("a","s","t",150,15,1,30)],[G("normal","s","t",braking_rate=0)],C(),32,lambda i:(1. if i==0 else 0.,))
case("overload",[L("a","s","t",150,15,1,30)],[G("normal","s","t",braking_rate=0)],C(),100,lambda i:(100000. if i==0 else 0.,),sample=5)
case("closure",[L("a","s","t",150,15,1,30)],[G("normal","s","t",braking_rate=0)],C(),60,lambda i:(10. if i==0 else 0.,),lambda i:{"a":0. if 5<=i<30 else 1.})
case("merge_residual",[L("i1","s1","j",15,15,10,100),L("i2","s2","j",15,15,10,100),L("o1","j","t1",15,15,10,100),L("o2","j","t2",15,15,10,100)],[G("a","s1","t1",braking_rate=0),G("b","s1","t2",braking_rate=0),G("c","s2","t1",braking_rate=0)],C(max_paths=1),5,lambda i:(0.,0.,0.),initial={"ready":[10.,0.,10.,0.,10.,0.],"released":[10.,10.,10.]})
links=[L("sa","s","a",150,15,.5,25),L("at","a","t",300,15,.3,45),L("sb","s","b",240,15,.5,35),L("bt","b","t",240,15,.6,35)]
groups=[G("normal","s","t",15,.2,.03),G("cautious","s","t",12,.12,.04)]
for dt in (2.,1.,.5):
 case(f"diamond_{dt}",links,groups,C(dt=dt,route_every=round(10/dt),max_paths=2),round(1500/dt),lambda i:(.45*dt,.2*dt) if i*dt<600 else (0.,0.),lambda i:{"at":0. if 200<=i*dt<400 else 1.},sample=round(25/dt))
for dt in (10.,5.,2.5,1.):
 case(f"signal_{dt}",[L("a","s","t",1500,15,.05,225)],[G("g","s","t",braking_rate=0)],C(dt=dt),round(600/dt),lambda i:(0.,),green=lambda i:{"a":i*dt%60<30},initial={"ready":[160.],"released":[160.]},sample=round(30/dt))
case("pool_miss",[L("a","s","t",150,15,1,30),L("b","s","t",180,15,1,30)],[G("g","s","t")],C(max_paths=1),10,lambda i:(10. if i==0 else 0.,),lambda i:{"a":0.})
(D/"parity_fixture.json").write_text(json.dumps({"schema":"legacy_two_speed_parity_v1","cases":out},separators=(",",":"),allow_nan=False)+"\n")
print("ORACLE",len(out),sum(len(x["frames"]) for x in out),sum(len(x["expected"]) for x in out))
