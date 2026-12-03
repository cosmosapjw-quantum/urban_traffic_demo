"""Compare scientific payload and exact run-specific provenance separately."""
import pathlib,sys,json,hashlib,copy
r=pathlib.Path(sys.argv[1])
def read(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
a=read(r/'campaign/campaign.json');b=read(r/'reviewed_campaign/campaign.json')
assert a['passed'] and b['passed'] and a['comparisons']==b['comparisons']
n=0;dig=0;rows=[]
for arm in ('s0','s1'):
 assert a[arm]['observations']==b[arm]['observations']
 for ep in (7,8):
  p=r/'campaign'/arm/f'epoch_{ep}';q=r/'reviewed_campaign'/arm/f'epoch_{ep}'
  fs=['balanced/manifest.json','balanced/mm.json','state.json','snapshot.json','day/access_0.json','investment.json']
  equal=[f for f in fs if (p/f).read_bytes()==(q/f).read_bytes()]
  n+=len(equal)
  for f in ('balanced/manifest.json','snapshot.json','investment.json'):assert f in equal
  assert len(equal)==(6 if ep==7 else 3)
  # Independently validate the run-specific links before comparison.
  for d in (p,q):
   m=read(d/'balanced/mm.json');s=read(d/'state.json');v=read(d/'day/day.json');ac=read(d/'day/access_0.json')
   pp=d.parent/f'epoch_{ep-1}' if ep==8 else r/'checkpoint'
   prior=read(d/'receipt.json')['prior'];assert prior['day_sha256']==sha(pp/'day/day.json')
   assert m['q04_supply_choice']['prior']['day_sha256']==prior['day_sha256']
   assert m['q04_supply_choice']['growth_sha256']==sha(d/'growth.json')
   assert m['lineage']['chain_sha256'][ep-1]==sha(d/'growth.json')
   assert s['mm_identity']==m['identity']==v['multimodal']['input_identity']
   assert s['chain'][ep-1]['prior']['day_sha256']==prior['day_sha256']
   assert v['run_spec'].endswith('mm='+m['identity']) and ac['binding']['run_spec']==v['run_spec']
   assert m['work_capacity_choice']['prior_sidecar_sha256']==sha(d/'proposal/mm.json')
   assert m['work_capacity_choice']['prior_mm_identity']==read(d/'proposal/mm.json')['identity']
  # Explicit metadata exclusions (not a generic key-name filter).
  mm1,mm2=[read(d/'balanced/mm.json') for d in (p,q)]
  s1,s2=[read(d/'state.json') for d in (p,q)]
  x,y=[read(d/'day/day.json') for d in (p,q)]
  ac1,ac2=[read(d/'day/access_0.json') for d in (p,q)]
  same_digest=x['state_digests']==y['state_digests']
  dig+=int(same_digest)
  assert same_digest==(ep==7)
  if ep==8:
   for m in (mm1,mm2):
    m.pop('identity');m['lineage']['chain_sha256'][7]='PROVENANCE'
    m['q04_supply_choice'].pop('growth_sha256');m['q04_supply_choice']['prior'].pop('day_sha256')
    m['work_capacity_choice'].pop('prior_mm_identity');m['work_capacity_choice'].pop('prior_sidecar_sha256')
   for s in (s1,s2):
    s.pop('mm_identity');s['chain'][7]['prior'].pop('day_sha256')
   for ac in (ac1,ac2):
    ac['binding'].pop('model_identity');ac['binding'].pop('run_spec')
  assert mm1==mm2 and s1==s2 and ac1==ac2
  for d in (x,y):
   for h in d['hourly']:h.pop('wall_s')
   for k in ('wall_s','peak_rss_bytes','timing_s'):d.pop(k)
   if ep==8:
    for k in ('model_identity','run_spec'):d.pop(k)
    d['multimodal'].pop('input_identity')
    for z in d['state_digests']:z.pop('sha256')
  assert x==y
  rows.append(dict(arm=arm,epoch=ep,byte_equal_files=len(equal),state_digests_equal=same_digest,scientific_fields_equal=True))
v={'passed':True,'new_actual_days':4,'byte_equal_files':n,'compared_files':24,'final_state_digest_equal_days':dig,'all_observations_equal':True,'all_scientific_fields_equal':True,'provenance_links_verified':True,'rows':rows,'scope':'final reviewed binary; epoch8 identity differs through previous runtime-bearing day report SHA; exact physical fields equal'}
(r/'reviewed_parity.json').write_text(json.dumps(v,indent=2)+'\n');print(json.dumps(v))
