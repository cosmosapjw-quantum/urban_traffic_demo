"""Exact run-specific identities and separate semantic equality for two-step reruns."""
import pathlib,sys,json,hashlib,copy
r=pathlib.Path(sys.argv[1])
def rd(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
a=rd(r/'campaign/campaign.json');b=rd(r/'reviewed_campaign/campaign.json')
assert a['passed'] and b['passed'] and a['contrasts']==b['contrasts']
rows=[];n=0;dig=0
for mask in range(4):
 assert a['arms'][mask]['observations']==b['arms'][mask]['observations']
 for ep in (10,11):
  p=r/'campaign'/f'arm_{mask}'/f'epoch_{ep}';q=r/'reviewed_campaign'/f'arm_{mask}'/f'epoch_{ep}'
  files=['balanced/manifest.json','balanced/mm.json','economic.json','state.json','snapshot.json','day/access_0.json']
  equal=[f for f in files if (p/f).read_bytes()==(q/f).read_bytes()]
  n+=len(equal)
  assert 'balanced/manifest.json' in equal and 'snapshot.json' in equal
  if ep==10:assert len(equal)==len(files)
  for d in (p,q):
   prev=d.parent/f'epoch_{ep-1}' if ep==11 else r/'checkpoint'
   rc=rd(d/'receipt.json');e=rd(d/'economic.json');mm=rd(d/'balanced/mm.json');st=rd(d/'state.json');day=rd(d/'day/day.json');ac=rd(d/'day/access_0.json')
   assert rc['prior']['day_sha256']==sha(prev/'day/day.json') and e['prior']==rc['prior']
   assert e['parent_economic_identity']==rd(prev/'economic.json')['identity']
   assert rc['economic_sha256']==sha(d/'economic.json')==mm['q04_dynamic_choice']['economic_sha256']
   assert rc['economic_identity']==e['identity']==mm['q04_dynamic_choice']['economic_identity']
   assert mm['q04_dynamic_choice']['prior']==rc['prior']
   assert st['chain'][ep-1]==rd(d/'growth.json') and st['chain'][ep-1]['economic_identity']==e['identity']
   assert mm['lineage']['chain_sha256'][ep-1]==sha(d/'growth.json')
   assert st['mm_identity']==mm['identity']==day['multimodal']['input_identity']
   assert day['run_spec'].endswith('mm='+mm['identity']) and ac['binding']['run_spec']==day['run_spec']
   assert mm['work_capacity_choice']['prior_sidecar_sha256']==sha(d/'proposal/mm.json')
   assert mm['work_capacity_choice']['prior_mm_identity']==rd(d/'proposal/mm.json')['identity']
  x,y=[rd(d/'day/day.json') for d in (p,q)]
  same=x['state_digests']==y['state_digests'];dig+=int(same)
  # Runtime is not part of the comparison of physical observables. For the
  # second step the run-specific prior SHA legitimately propagates into identity.
  for v in (x,y):
   for h in v['hourly']:h.pop('wall_s')
   for k in ('wall_s','peak_rss_bytes','timing_s'):v.pop(k)
   if ep==11:
    for k in ('model_identity','run_spec'):v.pop(k)
    v['multimodal'].pop('input_identity')
    for z in v['state_digests']:z.pop('sha256')
  assert x==y,(mask,ep,[k for k in x if x[k]!=y[k]])
  e1,e2=[rd(d/'economic.json') for d in (p,q)]
  ac1,ac2=[rd(d/'day/access_0.json') for d in (p,q)]
  st1,st2=[rd(d/'state.json') for d in (p,q)]
  mm1,mm2=[rd(d/'balanced/mm.json') for d in (p,q)]
  if ep==11:
   for e in (e1,e2):e.pop('identity');e['prior'].pop('day_sha256')
   for ac in (ac1,ac2):ac['binding'].pop('model_identity');ac['binding'].pop('run_spec')
   for st in (st1,st2):
    st.pop('mm_identity');st['chain'][ep-1]['prior'].pop('day_sha256');st['chain'][ep-1].pop('economic_identity')
   for mm in (mm1,mm2):
    mm.pop('identity');mm['lineage']['chain_sha256'][ep-1]='PROVENANCE'
    c=mm['q04_dynamic_choice'];c.pop('economic_identity');c.pop('economic_sha256');c['prior'].pop('day_sha256')
    c=mm['work_capacity_choice'];c.pop('prior_mm_identity');c.pop('prior_sidecar_sha256')
  for name,u,v in [('economic',e1,e2),('access',ac1,ac2),('state',st1,st2),('mm',mm1,mm2)]:
   assert u==v,(mask,ep,name,[k for k in u if u[k]!=v[k]])
  rows.append(dict(mask=mask,epoch=ep,byte_equal_files=len(equal),state_digest_set_equal=same,scientific_fields_equal=True))
out=dict(passed=True,new_actual_days=8,byte_equal_files=n,compared_files=48,state_digest_equal_days=dig,scientific_fields_equal=True,provenance_links_verified=True,rows=rows)
(r/'reviewed_parity.json').write_text(json.dumps(out,indent=2)+'\n');print(json.dumps(out))
