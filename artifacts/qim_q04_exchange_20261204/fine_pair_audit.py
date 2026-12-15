"""Independent audit of actual full-day finer runs; not a convergence certificate."""
import pathlib,sys,json,hashlib
r=pathlib.Path(sys.argv[1]);rows=[]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rd(p):return json.loads(p.read_bytes())
for name,arm in [('base','pareto_16'),('selected','exchange_j50')]:
 d=r/'fine_pair'/name;prior=r/'campaign'/arm/'balanced'
 day=rd(d/'day.json');a=rd(d/'access_0.json');mm=rd(d/'mm.json');m=rd(d/'manifest.json');t=a['full']['totals']
 x,y=rd(prior/'manifest.json'),rd(d/'manifest.json')
 assert x['static']['step_s']==5 and y['static']['step_s']==2.5
 for v in (x,y):v['static'].pop('step_s');v['static'].pop('identity')
 assert x==y
 x,y=rd(prior/'mm.json'),rd(d/'mm.json')
 for v in (x,y):v.pop('identity');v.pop('manifest_static_identity')
 assert x==y
 assert day['step_s']==2.5 and day['threads']==1 and day['time_s']==86400 and day['manifest_sha256']==sha(d/'manifest.json') and day['executable_sha256']==sha(r/'bin/metroflow-qim-run')
 assert day['multimodal']['input_identity']==mm['identity'] and a['binding']['model_identity']==day['model_identity'] and a['binding']['run_spec']==day['run_spec'] and a['binding']['manifest_static_identity']==m['static']['identity']
 assert a['full']['choice_by_purpose_od']==day['qim_choice_by_purpose_od'] and a['full']['choice_by_purpose_hour']==day['qim_choice_by_purpose_hour']
 assert t['requested']==t['completed']+t['unreachable']+t['unfinished']+t['unsupported'] and t['unfinished']==t['unsupported']==t['stranded']==0
 n=sum(v[3] for v in m['calendar']['targets'])
 assert abs(n-t['requested'])<=1+1e-9
 assert abs(day['calendar_totals_fluid'][0]-2*n)<1e-5
 assert abs(day['cargo_kg']['requested']-day['cargo_kg']['delivered'])<1e-7
 wall,user,system,rss=map(float,(d/'run.rusage').read_text().split());assert wall<=7200 and rss*1024<=8589934592
 rows.append(dict(policy=name,requested=int(t['requested']),completed=int(t['completed']),failures=int(t['unreachable']),wait_vehicle_s=sum(x[2]+x[3] for x in day['road_ledger_by_class']),wall_s=wall,rss_bytes=int(rss*1024),manifest_sha256=sha(d/'manifest.json'),mm_sha256=sha(d/'mm.json'),day_sha256=sha(d/'day.json'),access_sha256=sha(d/'access_0.json')))
a,b=rows;gain=a['wait_vehicle_s']-b['wait_vehicle_s']
good=b['failures']<=a['failures'] and b['failures']*a['requested']<=a['failures']*b['requested']
out=dict(passed=True,scope='diagnostic full day dt2.5 pair, not a global error bound',rows=rows,improvement_vehicle_s=gain,completion_constraint=good,dt5_choice_reproduces_criterion=good and gain>=3600)
assert out==rd(r/'fine_pair/metrics.json')
print(json.dumps(out))
