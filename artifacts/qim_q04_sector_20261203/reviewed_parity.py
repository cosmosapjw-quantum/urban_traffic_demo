"""Compare the reviewed 8-vertex replay to the original one-step campaign."""
import pathlib,sys,json,hashlib
r=pathlib.Path(sys.argv[1])
def rd(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
a=rd(r/'campaign/campaign.json');b=rd(r/'reviewed_campaign/campaign.json')
assert a['passed'] and b['passed'] and a['contrasts']==b['contrasts']
rows=[];n=0;dig=0
for i in range(8):
 p=r/'campaign'/f'arm_{i}';q=r/'reviewed_campaign'/f'arm_{i}'
 files=['balanced/manifest.json','balanced/mm.json','economic.json','state.json','snapshot.json','work_payload.json','day/access_0.json']
 for f in files:
  assert (p/f).read_bytes()==(q/f).read_bytes(),(i,f)
  n+=1
 x,y=rd(p/'day/day.json'),rd(q/'day/day.json')
 assert x['state_digests']==y['state_digests'];dig+=len(x['state_digests'])
 for d in (x,y):
  for h in d['hourly']:h.pop('wall_s')
  for k in ('wall_s','peak_rss_bytes','timing_s'):d.pop(k)
 assert x==y
 assert a['arms'][i]['metrics']==b['arms'][i]['metrics']
 assert a['arms'][i]['purpose_observations']==b['arms'][i]['purpose_observations']
 rows.append(dict(mask=i,files_equal=len(files),state_digests_equal=True,scientific_fields_equal=True))
out=dict(passed=True,new_actual_days=8,byte_equal_files=n,state_digest_entries_equal=dig,all_scientific_fields_equal=True,rows=rows)
(r/'reviewed_parity.json').write_text(json.dumps(out,indent=2)+'\n')
print(json.dumps(out))
