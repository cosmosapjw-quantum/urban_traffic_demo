#!/usr/bin/env python3
"""Prepare new source-restoration pointer files in this raw directory only."""
import hashlib
import json
from pathlib import Path
import shlex

here=Path(__file__).resolve().parent
inventory_path=here/"source_bundle_candidates.json"
inventory_bytes=inventory_path.read_bytes()
inventory=json.loads(inventory_bytes)
replacement=Path(inventory["future_backup_directory"])
output=here/"prepared_source_pointers"
output.mkdir(exist_ok=True)
record=[]
for entry in inventory["entries"]:
    if not entry["eligible_after_new_restore"]:
        continue
    old_dir=Path(entry["archive_directory"])
    target=output/old_dir.name
    target.mkdir(exist_ok=True)
    data={
        "schema":1,
        "restoration_contract":"Git commit/tree content identity; original bundle bytes are not reproduced",
        "old_source_bundle":{k:entry[k] for k in ["path","bytes","sha256","symlink","link_target","resolved_path"]},
        "advertised_historical_heads":entry["heads"],
        "default_ref":entry["default_ref"],"default_commit":entry["default_commit"],
        "default_basis":entry["default_basis"],
        "historical_metadata_unchanged":entry["historical_metadata"],
        "replacement":{"directory":str(replacement),
            "restore_program":str(replacement/"restore_source.py"),
            "bundle_chain_manifest":str(replacement/"SOURCE_BUNDLE_CHAIN.json"),
            "historical_inventory":str(replacement/"source_bundle_candidates.json"),
            "historical_inventory_sha256":hashlib.sha256(inventory_bytes).hexdigest(),
            "invocation":["python3",str(replacement/"restore_source.py"),str(old_dir),"NEW_DESTINATION"],
            "hash_policy":"The central restore program validates the inventory and each actual bundle SHA from the chain manifest before creating the destination."},
        "raw_evidence":"Unique raw archives and their original manifests/extraction procedures remain unchanged; source restoration does not validate or restore raw evidence.",
        "installation_gate":"Install these three new files only after independent full source restore, fsck and complete old advertised object/tree coverage. Preserve every historical script/manifest byte."
    }
    (target/"SOURCE_RESTORE.json").write_text(json.dumps(data,indent=2)+"\n")
    script="#!/bin/sh\nset -eu\nexec python3 "+shlex.quote(str(replacement/"restore_source.py"))+" "+shlex.quote(str(old_dir))+' "$@"\n'
    (target/"restore-source.sh").write_text(script)
    (target/"restore-source.sh").chmod(0o755)
    notice=f"""# Current MetroFlow source restoration

The original source-bundle payload for this directory is superseded by the
verified central source backup at:

{replacement}

Restore the exact historical source revision advertised by this directory:

    ./restore-source.sh NEW_BARE_DESTINATION
    ./restore-source.sh NEW_WORKTREE_DESTINATION --worktree

Optional --ref HISTORICAL_REF selects another ref advertised by the original
bundle. SOURCE_RESTORE.json records the old bundle byte identity and exact
historical commits/trees. The replacement preserves Git content identity;
it does not recreate the old bundle byte encoding.

The central restore program verifies its immutable historical inventory and
the actual bundle hashes in SOURCE_BUNDLE_CHAIN.json before creating the new
destination, pins old refs to their recorded commits, and runs full strict fsck.

Original restore.sh, RESTORE.md and checksum/dependency manifests remain
unchanged historical records. An original integrated restore.sh may depend on
retired source-bundle payloads or predecessor scripts and is historical for
that source step. Use restore-source.sh for source restoration.

Unique raw evidence, raw archives/offload links and their original
raw-specific verification/extraction procedures remain unchanged. Apply those
raw steps separately. An old mixed SHA256SUMS may also list the retired source
bundle; verify the retained raw members explicitly or use its raw-specific
manifest. Do not claim a full old checksum manifest passes by ignoring missing
source files.

Only the original source-bundle restoration steps are retired. No scientific
raw evidence is superseded by this source consolidation.
"""
    (target/"CURRENT_RESTORE.md").write_text(notice)
    record.append({"source_directory":str(target),"destination_directory":str(old_dir),
                   "files":[{"name":f.name,"bytes":f.stat().st_size,"sha256":hashlib.sha256(f.read_bytes()).hexdigest()}
                            for f in sorted(target.iterdir())],
                   "source_bundle_path":entry["path"],"alias":entry["symlink"]})
result={"status":"PREPARED_IN_RAW_ONLY_NOT_INSTALLED","directories":len(record),
        "inventory_sha256":hashlib.sha256(inventory_bytes).hexdigest(),
        "installation_gate":"Root performs only after actual C09 restore/fsck/all-old-tree coverage; preserve historical metadata bytes.",
        "entries":record}
(output/"INSTALL_MANIFEST.json").write_text(json.dumps(result,indent=2)+"\n")
print(json.dumps({"status":result["status"],"directories":len(record),"output":str(output),
                  "inventory_sha256":result["inventory_sha256"]},indent=2))
