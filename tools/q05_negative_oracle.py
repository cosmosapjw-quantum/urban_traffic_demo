"""Independent malformed-input oracle; no simulation or scientific runtime."""
import copy, hashlib, json, pathlib, subprocess, tempfile
repo=pathlib.Path("/home/cosmosapjw/metroflow_q05_replay_20261205")
binpath=pathlib.Path("/home/cosmosapjw/metroflow_q05_replay_target_20261205/release/metroflow")
source=repo/"artifacts/q05_native_stream_20261205/full"
city=pathlib.Path("/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_10/snapshot.json")
manifest=city.parent/"balanced/manifest.json"
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
records=[json.loads(x) for x in (source/"stream.jsonl").read_text().splitlines()]
results=[]
with tempfile.TemporaryDirectory(prefix="metroflow-q05-malformed-") as raw:
    folder=pathlib.Path(raw)
    for label in ["wrong_end_time","wrong_end_schema","missing_end","wrong_link_registry","broken_conservation"]:
        rows=copy.deepcopy(records)
        if label=="wrong_end_time":rows[-1]["time_s"]=86399
        elif label=="wrong_end_schema":rows[-1]["schema"]="incorrect"
        elif label=="missing_end":rows.pop()
        elif label=="wrong_link_registry":rows[0]["link_ids_sha256"]="0"*64
        elif label=="broken_conservation":rows[1]["rows"][0][0]+=1
        path=folder/(label+".jsonl")
        path.write_text("".join(json.dumps(x,separators=(",",":"))+"\n" for x in rows))
        output=folder/label
        cmd=[str(binpath),"qim-review",str(city),sha(city),str(manifest),sha(manifest),str(source/"day.json"),sha(source/"day.json"),str(path),sha(path),str(output),label]
        run=subprocess.run(cmd,text=True,capture_output=True)
        assert run.returncode==2,(label,run.returncode,run.stdout,run.stderr)
        assert not output.exists(),label
        results.append({"case":label,"exit":run.returncode,"diagnostic":run.stderr.strip(),"no_partial_output":True})
report={"status":"VERIFIED","oracle":"independent Python malformed-input generator; production validation is Rust","producer_sha256":sha(binpath),"cases":results}
target=repo/"artifacts/q05_integration_20261205/projector_negative_checks.json"
target.write_text(json.dumps(report,indent=2)+"\n")
print(json.dumps(report))
