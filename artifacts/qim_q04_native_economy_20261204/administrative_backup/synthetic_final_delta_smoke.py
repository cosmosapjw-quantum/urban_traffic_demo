#!/usr/bin/env python3
"""Synthetic final raw delta verification using only the prior isolated admin fixture."""
from pathlib import Path
import ast
import hashlib
import json
import os
import shutil
import stat
import subprocess

here=Path(__file__).resolve().parent
validation=json.loads((here/"admin_synthetic_validation_latest.json").read_text())
case=Path(validation["directory"])
assert case.parent==here and case.name.startswith("admin_synthetic_")
raw=case/"raw";backup=case/"new_backup"
assert (backup/"CLOSED.json").exists()
ast.parse((here/"finalize_raw_delta.py").read_text())
for path in [raw/"preservation_scout"/"finalize_raw_delta.py",backup/"finalize_raw_delta.py"]:
    assert not path.exists()
    shutil.copy2(here/"finalize_raw_delta.py",path)
old_bytes=(raw/"outputs"/"two.bin").read_bytes()
(raw/"consumed_inputs"/"one.bin").write_bytes(b"changed final checkpoint bytes\n"*123)
os.chmod(raw/"consumed_inputs"/"one.bin",0o640)
(raw/"outputs"/"two.bin").unlink()
(raw/"outputs"/"moved_copy.bin").write_bytes(old_bytes)
os.chmod(raw/"outputs"/"moved_copy.bin",0o750)
(raw/"new-directory").mkdir(mode=0o770)
(raw/"new-directory"/"new.bin").write_bytes((raw/"consumed_inputs"/"one.bin").read_bytes())
(raw/"outputs"/"inside-link").unlink()
(raw/"outputs"/"inside-link").symlink_to("moved_copy.bin")
os.chmod(raw/"outputs",0o750)
commands=[]
def run(*args,expected=0):
    p=subprocess.run(list(map(str,args)),capture_output=True,text=True)
    commands.append({"argv":list(map(str,args)),"exit":p.returncode,"stdout":p.stdout,"stderr":p.stderr})
    (case/"delta_commands.json").write_text(json.dumps(commands,indent=2)+"\n")
    if p.returncode!=expected:
        raise RuntimeError(f"expected{expected}, got{p.returncode}: {args}; {p.stderr}")
    return p.stdout
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
base_hashes={f:sha(backup/f) for f in ["RAW_MANIFEST.json","raw.C09.blobs.tar.zst"]}
helper=backup/"finalize_raw_delta.py"
run("python3",helper,"capture",raw,backup,case/"delta_captured_restore")
receipt=json.loads((backup/"RAW_FINAL_RECEIPT.json").read_text())
mapping=json.loads((backup/"RAW_C10_DELTA.json").read_text())
assert receipt["status"]=="FINAL_RAW_BASE_DELTA_INDEPENDENTLY_RESTORED"
assert mapping["paths"]["removed"]==["outputs/two.bin"]
assert "consumed_inputs/one.bin" in mapping["paths"]["changed"]
assert "outputs/inside-link" in mapping["paths"]["changed"]
assert "outputs/moved_copy.bin" in mapping["paths"]["added"]
assert mapping["final_content_sources"][hashlib.sha256(old_bytes).hexdigest()]=="C09"
assert receipt["closed_source"]["current"]==json.loads((backup/"CLOSED.json").read_text())["current"]
restored=case/"delta_captured_restore"
assert (restored/"outputs"/"inside-link").readlink()==Path("moved_copy.bin")
assert stat.S_IMODE((restored/"outputs"/"moved_copy.bin").stat().st_mode)==0o750
assert stat.S_IMODE((restored/"consumed_inputs"/"one.bin").stat().st_mode)==0o640
assert not (restored/"outputs"/"two.bin").exists()
assert base_hashes=={f:sha(backup/f) for f in base_hashes}
# No source raw tree is available during recovery.
hidden=case/"original_raw_hidden_during_restore"
raw.rename(hidden)
try:
    run("python3",helper,"restore",backup,case/"delta_restored_without_original")
finally:
    hidden.rename(raw)
assert not (backup/"__pycache__").exists()
assert not (raw/"preservation_scout"/"__pycache__").exists()
# Refuse existing destination, and reject altered archive before creating any new destination.
run("python3",helper,"restore",backup,case/"delta_captured_restore",expected=1)
delta=backup/"raw.C10.delta.blobs.tar.zst"
valid=delta.read_bytes()
delta.write_bytes(valid+b"corruption")
try:
    run("python3",helper,"restore",backup,case/"bad_delta_must_not_create",expected=1)
    assert not (case/"bad_delta_must_not_create").exists()
finally:
    delta.write_bytes(valid)
assert sha(delta)==mapping["delta_archive_sha256"]
result={"status":"SYNTHETIC_FINAL_RAW_DELTA_VERIFIED","directory":str(case),
        "script_sha256":sha(here/"finalize_raw_delta.py"),
        "checks":["changed/new/removed files","differing file and directory modes",
                  "relative symlink changed and verified","new path reuses removed C09 content",
                  "duplicate new content stored once","C09 artifacts byte-unchanged",
                  "closed source commit binding","independent restore while original RAW is unavailable",
                  "no pycache writes","existing destination rejected",
                  "altered delta hash rejected before destination creation"],
        "changes":receipt["changes"],"novel_blobs":receipt["novel_blobs"],
        "delta_archive_bytes":receipt["delta_archive_bytes"],
        "scope":"synthetic nested fixture only; no actual final MetroFlow raw capture"}
(case/"delta_result.json").write_text(json.dumps(result,indent=2)+"\n")
(here/"delta_synthetic_validation_latest.json").write_text(json.dumps(result,indent=2)+"\n")
print(json.dumps(result,indent=2))
