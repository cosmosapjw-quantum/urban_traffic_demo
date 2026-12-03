"""Exact rerun comparison with separate validation of runtime-dependent lineage."""
import pathlib,sys,json,hashlib
r=pathlib.Path(sys.argv[1])
def rd(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
a=rd(r/'campaign/campaign.json');b=rd(r/'reviewed_campaign/campaign.json')
assert a['passed'] and b['passed'] and a['prior']==b['prior'] and a['origin_sha256']==b['origin_sha256']
assert (r/'campaign/reserve_origin.json').read_bytes()==(r/'reviewed_campaign/reserve_origin.json').read_bytes()
rows=[];n=0;dig=0
for idx,name in enumerate(('score_only','lex_area')):
 assert a['arms'][idx]['policy']==b['arms'][idx]['policy']==name
 for ep in (13,14):
  pe=r/'campaign'/name/f'epoch_{ep}';qe=r/'reviewed_campaign'/name/f'epoch_{ep}'
  p=pe/'actual';q=qe/'actual'
  c,d=rd(pe/'candidates.json'),rd(qe/'candidates.json')
  if ep==14:
   c['prior'].pop('day_sha256');d['prior'].pop('day_sha256')
  assert c==d
  files=['allocation.json','balanced/manifest.json','balanced/mm.json','economic.json','state.json','snapshot.json','day/access_0.json']
  equal=[f for f in files if (p/f).read_bytes()==(q/f).read_bytes()]
  n+=len(equal)
  assert set(equal)==(set(files) if ep==13 else {'allocation.json','balanced/manifest.json','snapshot.json'})
  for path in (p,q):
   prev=path.parent.parent/f'epoch_{ep-1}'/'actual' if ep==14 else r/'checkpoint'
   rc=rd(path/'receipt.json');e=rd(path/'economic.json');mm=rd(path/'balanced/mm.json');st=rd(path/'state.json');day=rd(path/'day/day.json');ac=rd(path/'day/access_0.json')
   assert rc['prior']['day_sha256']==sha(prev/'day/day.json') and e['prior']==rc['prior']
   assert e['parent_economic_identity']==rd(prev/'economic.json')['identity']
   assert rc['economic_sha256']==sha(path/'economic.json')==mm['q04_land_choice']['economic_sha256']
   assert e['identity']==mm['q04_land_choice']['economic_identity']
   assert rc['allocation_sha256']==sha(path/'allocation.json')==e['reserve_sha256']==mm['q04_land_choice']['reserve_sha256']
   assert rc['reserve_origin_sha256']==e['reserve_origin_sha256']==mm['q04_land_choice']['reserve_origin_sha256']==a['origin_sha256']
   assert mm['q04_land_choice']['prior']==rc['prior']
   assert st['chain'][ep-1]==rd(path/'growth.json') and st['chain'][ep-1]['economic_identity']==e['identity']
   assert mm['lineage']['chain_sha256'][ep-1]==sha(path/'growth.json')
   assert st['mm_identity']==mm['identity']==day['multimodal']['input_identity']
   assert day['run_spec'].endswith('mm='+mm['identity']) and ac['binding']['run_spec']==day['run_spec']
   assert mm['work_capacity_choice']['prior_sidecar_sha256']==sha(path/'proposal/mm.json')
   assert mm['work_capacity_choice']['prior_mm_identity']==rd(path/'proposal/mm.json')['identity']
  x,y=[rd(v/'day/day.json') for v in (p,q)]
  same=x['state_digests']==y['state_digests'];dig+=int(same)
  assert same==(ep==13)
  for v in (x,y):
   for h in v['hourly']:h.pop('wall_s')
   for k in ('wall_s','peak_rss_bytes','timing_s'):v.pop(k)
   if ep==14:
    for k in ('model_identity','run_spec'):v.pop(k)
    v['multimodal'].pop('input_identity')
    for z in v['state_digests']:z.pop('sha256')
  assert x==y,(name,ep,[k for k in x if x[k]!=y[k]])
  e1,e2=[rd(v/'economic.json') for v in (p,q)]
  ac1,ac2=[rd(v/'day/access_0.json') for v in (p,q)]
  st1,st2=[rd(v/'state.json') for v in (p,q)]
  mm1,mm2=[rd(v/'balanced/mm.json') for v in (p,q)]
  if ep==14:
   for e in (e1,e2):e.pop('identity');e['prior'].pop('day_sha256')
   for ac in (ac1,ac2):ac['binding'].pop('model_identity');ac['binding'].pop('run_spec')
   for st in (st1,st2):
    st.pop('mm_identity');st['chain'][ep-1]['prior'].pop('day_sha256');st['chain'][ep-1].pop('economic_identity')
   for mm in (mm1,mm2):
    mm.pop('identity');mm['lineage']['chain_sha256'][ep-1]='PROVENANCE'
    c=mm['q04_land_choice'];c.pop('economic_identity');c.pop('economic_sha256');c['prior'].pop('day_sha256')
    c=mm['work_capacity_choice'];c.pop('prior_mm_identity');c.pop('prior_sidecar_sha256')
  for field,u,v in [('economic',e1,e2),('access',ac1,ac2),('state',st1,st2),('mm',mm1,mm2)]:
   assert u==v,(name,ep,field,[k for k in u if u[k]!=v[k]])
  u,v=rd(pe/'transition.json'),rd(qe/'transition.json')
  assert u['receipt']['purpose_observations']==v['receipt']['purpose_observations']
  for z in (u,v):z.pop('receipt')
  assert u==v
  rows.append(dict(policy=name,epoch=ep,byte_equal_files=len(equal),state_digest_set_equal=same,scientific_fields_equal=True))
out=dict(passed=True,new_actual_days=4,byte_equal_files=n,compared_files=28,state_digest_equal_days=dig,scientific_fields_equal=True,provenance_links_verified=True,rows=rows)
(r/'reviewed_parity.json').write_text(json.dumps(out,indent=2)+'\n');print(json.dumps(out))
