"""Raw finest-grid restart identity audit. No claim about other grids."""
import pathlib,sys,json,hashlib
r=pathlib.Path(sys.argv[1]);p=r/'campaign/dt1.25/exchange_j25';o=r/'finest_restart'
def rd(p):return json.loads(p.read_bytes())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
old=rd(p/'day/day.json');s=rd(o/'save.json');d=rd(o/'resume.json')
def dig(x,t):
 a=[y['sha256'] for y in x['state_digests'] if y['time_s']==t]
 assert len(a)==1
 return a[0]
h=sha(o/'state.qim')
assert s['mode']=='--save' and s['sha256']==h==dig(old,28800) and s['state_bytes']==(o/'state.qim').stat().st_size and s['time_s']==28800
assert d['mode']=='--resume' and d['resumed_state_sha256']==h and d['resumed_from_s']==28800 and d['time_s']==86400 and dig(d,86400)==dig(old,86400)
for v in (s,d):
 assert v['schema']=='metroflow_qim_restart_receipt_v1' and v['manifest_sha256']==sha(p/'balanced/manifest.json') and v['executable_sha256']==sha(r/'bin/metroflow-qim-run')
 assert v['run_spec']==old['run_spec'] and v['model_identity']==old['model_identity'] and v['wall_s']<=7200 and v['peak_rss_bytes']<=8589934592
for k in ('persons','vehicles','cargo_kg','freight','product','multimodal','road_ledger_by_class','road_totals','offer_entry_audit','car_travel_time_s'):
 assert d[k]==old[k],k
usages={}
for k in ('save','resume'):
 wall,user,system,rss=map(float,(o/(k+'.rusage')).read_text().split())
 assert wall<=7200 and rss*1024<=8589934592
 usages[k]={'wall_s':wall,'rss_bytes':int(rss*1024)}
out={'passed':True,'policy':'exchange_j25','step_s':1.25,'checkpoint_sha256':h,'final_state_sha256':dig(d,86400),'manifest_sha256':sha(p/'balanced/manifest.json'),'mm_sha256':sha(p/'balanced/mm.json'),'save_sha256':sha(o/'save.json'),'resume_sha256':sha(o/'resume.json'),'usage':usages}
print(json.dumps(out,indent=2))
