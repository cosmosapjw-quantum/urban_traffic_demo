"""Final rebuilt native controller: same-prior exact scientific replay."""
import pathlib,sys,json
r=pathlib.Path(sys.argv[1])
def rd(p):return json.loads(p.read_bytes())
a=rd(r/'campaign/campaign.json');b=rd(r/'reviewed_campaign/campaign.json')
assert a['passed'] and b['passed'] and a['allocations']==b['allocations'] and a['prior']==b['prior']
assert a['selection']==b['selection'] and a['directions']==b['directions']
assert (r/'campaign/candidates.json').read_bytes()==(r/'reviewed_campaign/candidates.json').read_bytes()
n=0;dig=0;rows=[]
for i,name in enumerate(('pareto_16','exchange_j25','exchange_j50','exchange_s25','exchange_s50','exchange_joint50')):
 p=r/'campaign'/name;q=r/'reviewed_campaign'/name
 files=['balanced/manifest.json','balanced/mm.json','economic.json','allocation.json','snapshot.json','state.json','day/access_0.json']
 for f in files:
  assert (p/f).read_bytes()==(q/f).read_bytes(),(name,f)
  n+=1
 x,y=rd(p/'day/day.json'),rd(q/'day/day.json')
 assert x['state_digests']==y['state_digests'];dig+=len(x['state_digests'])
 for d in (x,y):
  for h in d['hourly']:h.pop('wall_s')
  for k in ('wall_s','peak_rss_bytes','timing_s'):d.pop(k)
 assert x==y
 assert a['arms'][i]['metrics']==b['arms'][i]['metrics']
 assert a['arms'][i]['purpose_observations']==b['arms'][i]['purpose_observations']
 rows.append(dict(policy=name,byte_equal_files=len(files),scientific_fields_equal=True))
out=dict(passed=True,new_actual_days=6,byte_equal_files=n,state_digest_entries_equal=dig,scientific_fields_equal=True,rows=rows)
(r/'reviewed_parity.json').write_text(json.dumps(out,indent=2)+'\n');print(json.dumps(out))
