"""Independent full-grid input/ledger and finite decision verification.
No assertion of a continuum error bound. Existing engine receipts are source data.
"""
import pathlib,sys,json,hashlib,math
from fractions import Fraction
from collections import defaultdict
r=pathlib.Path(sys.argv[1]);cp=r/'checkpoint';d=r/'campaign'
def rd(p):return json.loads(p.read_bytes())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def near(x,y,t=1e-6):assert abs(x-y)<=t,(x,y,t)
lock=rd(pathlib.Path(__file__).with_name('checkpoint_sources.json'))
for f,h in lock['files'].items():assert sha(cp/f)==h,f
for f,h in lock['bins'].items():assert sha(r/'bin'/f)==h,f
c=rd(d/'campaign.json');assert c['passed'] and c['new_full_days']==12
names=('pareto_16','exchange_j25','exchange_j50','exchange_s25','exchange_s50','exchange_joint50')
labels=('dt5','dt2.5','dt1.25');steps=(5,2.5,1.25)
grid=[];part=[];execs=[]
for j,(label,step) in enumerate(zip(labels,steps)):
 rows=[]
 for i,name in enumerate(names):
  old=cp/name;p=old if not j else d/label/name
  m=rd(p/'balanced/manifest.json');mm=rd(p/'balanced/mm.json')
  om=rd(old/'balanced/manifest.json');ox=rd(old/'balanced/mm.json')
  assert m['static']['step_s']==step
  for x in (m,om):x['static'].pop('identity');x['static'].pop('step_s')
  assert m==om
  for x in (mm,ox):x.pop('identity');x.pop('manifest_static_identity')
  assert mm==ox
  day=rd(p/'day/day.json');ac=rd(p/'day/access_0.json');t=ac['full']['totals'];row=c['levels'][j][i]
  assert row['passed'] and row['policy']==name and row['step_s']==step
  for k,f in [('manifest_sha256','balanced/manifest.json'),('mm_sha256','balanced/mm.json'),('day_sha256','day/day.json'),('access_sha256','day/access_0.json')]:assert row[k]==sha(p/f)
  m=rd(p/'balanced/manifest.json');mm=rd(p/'balanced/mm.json')
  assert day['manifest_sha256']==row['manifest_sha256'] and day['executable_sha256']==lock['bins']['metroflow-qim-run']
  assert day['multimodal']['input_identity']==mm['identity'] and day['run_spec'].endswith(';mm='+mm['identity'])
  assert ac['binding']['manifest_static_identity']==m['static']['identity'] and ac['binding']['city_identity']==mm['city_identity'] and ac['binding']['model_identity']==day['model_identity'] and ac['binding']['run_spec']==day['run_spec']
  assert day['time_s']==86400 and day['step_s']==step and day['steps']==86400/step and day['threads']==1
  assert ac['full']['choice_by_purpose_od']==day['qim_choice_by_purpose_od'] and ac['full']['choice_by_purpose_hour']==day['qim_choice_by_purpose_hour']
  assert day['calendar_totals_fluid']==rd(old/'day/day.json')['calendar_totals_fluid']
  assert t['requested']==t['completed']+t['unreachable']+t['unfinished']+t['unsupported'] and t['unfinished']==t['unsupported']==t['stranded']==0
  n,k=int(t['requested']),int(t['completed']);assert n==t['requested'] and k==t['completed'] and row['requested']==n and row['completed']==k and row['failures']==n-k
  total=sum(x[3] for x in m['calendar']['targets']);assert abs(n-total)<=1+1e-9 and abs(day['calendar_totals_fluid'][0]-2*total)<1e-5
  per=defaultdict(lambda:[0,0]);seen=set()
  for o,dd,g,N,K,C in ac['full']['choice_by_purpose_od']:
   assert (o,dd,g) not in seen;seen.add((o,dd,g))
   assert N==int(N) and K==int(K) and 0<=K<=N and N>0
   z=per[json.loads(g)];z[0]+=int(N);z[1]+=int(K)
  assert dict(per)==row['purposes'] and sum(z[0] for z in per.values())==n and sum(z[1] for z in per.values())==k
  # Exact binary64 values as rational numbers; no shared reduction implementation.
  led=day['road_ledger_by_class'];parts=[sum(Fraction.from_float(float(v[z])) for v in led) for z in (2,3,4)]
  y=float(parts[0]+parts[1]);h=float(parts[2])
  for a0,b0 in zip(led,day['vehicles']['offered']):assert a0[0]==a0[1]==b0
  assert day['vehicles']['offered']==day['vehicles']['completed'] and day['vehicles']['on_road']==day['vehicles']['pending_entry']==0
  near(row['wait_vehicle_s'],y);near(row['source_wait_vehicle_s'],float(parts[0]));near(row['node_wait_vehicle_s'],float(parts[1]));near(row['transfer_hold_vehicle_s'],h)
  near(row['wait_plus_hold_vehicle_s'],y+h)
  near(day['road_totals'][4],float(parts[0]),1e-5);near(day['road_totals'][5],h,1e-5)
  assert abs(day['cargo_kg']['requested']-day['cargo_kg']['delivered'])<1e-7
  fr=day['freight'];assert fr['plan']['max_truck_load_kg']<=2000 and fr['consignments']==fr['consignments_delivered'] and fr['trucks_dispatched']==fr['trucks_completed'] and fr['truck_legs_on_road_or_pending']==0
  ex=rd(p/'day/run.execution.json');assert ex==row['execution'] and ex['exit']==0 and ex['sha256']==lock['bins']['metroflow-qim-run'] and 0<=ex['wall_s']<=7200 and 0<ex['peak_rss_bytes']<=8589934592
  if j:execs.append(ex)
  rows.append((n,n-k,row['wait_vehicle_s']))
  part.append(dict(policy=name,step_s=step,wait_vehicle_s=row['wait_vehicle_s'],source=float(parts[0]),node=float(parts[1]),hold=h,car_wait=sum(led[0][2:4]),transfer_events=sum(v['transfers'] for v in day['hourly'])))
 grid.append(rows)
def qualify(rows,i):
 n,f,y=rows[i];n0,f0,y0=rows[0];return f<=f0 and f*n0<=f0*n and y0-y>=3600
def best(rows,inds):
 return min([0]+[i for i in inds if qualify(rows,i)],key=lambda i:(rows[i][2],i))
a=c['analysis'];ranks=[sorted(range(6),key=lambda i:(g[i][2],i)) for g in grid]
assert a['rankings']==ranks
w=[best(g,range(6)) for g in grid];assert a['grid_best_indices']==w
q=[i for i in range(1,6) if qualify(grid[1],i) and qualify(grid[2],i)]
def gain(j,i):return grid[j][0][2]-grid[j][i][2]
common=max([0]+q,key=lambda i:(min(gain(1,i),gain(2,i)),-i))
assert a['empirical_selected_index']==common and a['empirical_selected_policy']==names[common]
near(a['min_observed_gain_vehicle_s'],min(gain(1,common),gain(2,common)))
for i,row in enumerate(a['candidate_gains']):
 g=[gain(j,i) for j in range(3)]
 assert row['gain_vehicle_s']==g and row['qualified_on_two_fine']==(i in q)
 tol=max(3600,.05*max(abs(g[1]),abs(g[2])))
 near(row['magnitude_tolerance_vehicle_s'],tol);assert row['magnitude_consistent']==(abs(g[2]-g[1])<=tol)
for v,(i,j) in zip(a['pair_reversals'],((0,1),(1,2),(0,2))):
 rev=[];ties=[]
 for x in range(6):
  for y in range(x+1,6):
   z=grid[i][x][2]-grid[i][y][2];t=grid[j][x][2]-grid[j][y][2]
   if z*t<0:rev.append([x,y])
   elif z==0 or t==0:ties.append([x,y])
 assert v==dict(levels=[i,j],reversed_pairs=rev,tied_pairs=ties)
for j,v in enumerate(a['screening']):
 keep=[0]+[i for i in ranks[j] if i and qualify(grid[j],i)][:2]
 jj=best(grid[2],keep);assert v['retained_indices']==keep and v['finest_selected_index']==jj and v['full_finest_index']==w[2]
 near(v['finest_regret_vehicle_s'],grid[2][jj][2]-grid[2][w[2]][2]);assert v['certified']==False
 near(v['counterfactual_avoided_fine_child_wall_s_sum'],sum(c['levels'][2][i]['execution']['wall_s'] for i in range(6) if i not in keep))
# Independent existing mean/curve refinement criteria applied across full horizon.
passes=0;maxmean=0;maxcurve=0
for i,name in enumerate(names):
 ds=[rd((cp/name if j==0 else d/labels[j]/name)/'day/day.json') for j in range(3)]
 for j in range(2):
  x,y=ds[j:j+2];ref=c['full_day_refinements'][i]['pairs'][j];ok=True
  for k in ('outward_release_to_completion','return_release_to_completion','road_offer_to_exit'):
   p=x['car_travel_time_s'][k];q=y['car_travel_time_s'][k]
   if not p['count'] and not q['count'] and k!='outward_release_to_completion':continue
   assert p['count']>0 and q['count']>0
   diff=abs(p['mean']-q['mean']);tol=max(1,.02*q['mean']);maxmean=max(maxmean,diff);ok &= diff<=tol
   near(ref['means'][k]['difference_s'],diff)
  dx=[];a0=b0=0.
  for xx,yy in zip(x['hourly'],y['hourly']):
   a0+=xx['sinks'];b0+=yy['sinks'];dx.append(abs(a0-b0))
  f=max(dx)/sum(y['vehicles']['offered']);maxcurve=max(maxcurve,f);ok &= f<=.02
  near(ref['curve_fraction'],f,1e-12);assert ref['passed']==bool(ok);passes+=int(ok)
# Actual reference pair full physics same, timing omitted only.
for n,name in [('base','pareto_16'),('selected','exchange_j50')]:
 p=cp/'fine_pair'/n;q=d/'dt2.5'/name
 assert sha(p/'manifest.json')==sha(q/'balanced/manifest.json') and sha(p/'mm.json')==sha(q/'balanced/mm.json') and sha(p/'access_0.json')==sha(q/'day/access_0.json')
 x,y=rd(p/'day.json'),rd(q/'day/day.json')
 for v in (x,y):
  for h in v['hourly']:h.pop('wall_s')
  for k in ('wall_s','peak_rss_bytes','timing_s'):v.pop(k)
 assert x==y
assert len(execs)==12 and a['certified_error_bounds_available']==False
out=dict(passed=True,actual_new_days=len(execs),coarse_days=6,grid_best_indices=w,empirical_selected_index=common,full_day_mean_curve_passes=passes,full_day_mean_curve_pairs=12,max_mean_difference_s=maxmean,max_curve_fraction=maxcurve,max_child_wall_s=max(x['wall_s'] for x in execs),max_child_rss_bytes=max(x['peak_rss_bytes'] for x in execs),sum_child_wall_s=sum(x['wall_s'] for x in execs),partition=part)
print(json.dumps(out,indent=2))
