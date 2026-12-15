from pathlib import Path
import datetime,hashlib,json,subprocess
R=Path('/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204')
O=R/'C09_actual_prefix_valley26'
O.mkdir(exist_ok=False)
B=R/'bin_c07/metroflow-qim-luti'
S='a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5'
assert hashlib.sha256(B.read_bytes()).hexdigest()==S
argv=[str(B),'full-q04-audit','prefix',str(R/'campaign_v2/long_valley'),str(R/'bin_c05'),'7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9','26',str(O/'verified.json')]
record={'schema':'q04-native-administrative-invocation-v1','argv':argv,'validator_sha256':S,'started_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'new_physical_processes':0,'scope':'newly completed actual Valley0..26 consumed by frozen C07; whole-Q04 conjunction still pending'}
(O/'launch.json').write_text(json.dumps(record,indent=2)+'\n')
with (O/'stdout').open('xb') as out,(O/'stderr').open('xb') as err:
 p=subprocess.Popen(['/usr/bin/time','-v','-o',str(O/'native.time'),*argv],stdout=out,stderr=err)
 record['recorded_wrapper_pid']=p.pid
 code=p.wait()
(O/'exit').write_text(str(code)+'\n')
record['exit_code']=code;record['finished_utc']=datetime.datetime.now(datetime.timezone.utc).isoformat()
record['validator_unchanged']=hashlib.sha256(B.read_bytes()).hexdigest()==S
record['report_sha256']=hashlib.sha256((O/'verified.json').read_bytes()).hexdigest() if (O/'verified.json').exists() else None
(O/'provenance.json').write_text(json.dumps(record,indent=2)+'\n')
print(json.dumps(record))
raise SystemExit(code)
