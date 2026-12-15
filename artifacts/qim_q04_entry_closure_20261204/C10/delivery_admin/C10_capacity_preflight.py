#!/usr/bin/env python3
"""One post-C10 read-only capacity measurement; writes only its external receipt."""
import argparse, datetime, hashlib, importlib.util, json, os, stat, subprocess, sys
from pathlib import Path
sys.dont_write_bytecode = True
HOME = Path("/home/cosmosapjw")
REPO = HOME / "metroflow_q04_entry_closure_20261204"
RAW = HOME / "metroflow_q04_entry_closure_raw_20261204"
ARCHIVE = HOME / "research_backups/metroflow_q04_entry_closure_20261204"
COPIES = HOME / "metroflow_q04_entry_closure_consumed_inputs_20261204"
PLAN = RAW / "blocker_diagnosis/backup_plan"
GIB = 1 << 30
MIB = 1 << 20

def require(x, message):
    if not x: raise RuntimeError(message)

def sha(p):
    h = hashlib.sha256()
    with Path(p).open("rb") as f:
        for b in iter(lambda: f.read(4*MIB), b""): h.update(b)
    return h.hexdigest()

def git(*args):
    return subprocess.check_output(["git", "-C", str(REPO), *args],
        text=True, env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"}).strip()

def rounded(n, block):
    return ((n+block-1)//block)*block

def source_tree_allocation(root):
    total = 0
    for p in [root, *root.rglob("*")]:
        s = p.lstat()
        require(stat.S_ISREG(s.st_mode) or stat.S_ISDIR(s.st_mode), "unexpected bare-source special file")
        total += s.st_blocks*512
    return total

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--c10-sha", required=True)
    a = parser.parse_args()
    require(len(a.c10_sha)==40 and all(c in "0123456789abcdef" for c in a.c10_sha), "exact C10 SHA required")
    require(git("rev-parse","HEAD")==a.c10_sha, "C10 HEAD differs")
    require(git("status","--porcelain=v1","--untracked-files=all")=="", "source must be clean after C10 push")
    out = ARCHIVE / "C10_CAPACITY_CHECK.json"
    require(not os.path.lexists(out), "capacity result already exists; preserve it")
    require(not os.path.lexists(COPIES/"INPUTS.C10.json"), "C10 copy refresh already started")
    sc = json.loads((ARCHIVE/"SOURCE_CHAIN.C09.json").read_text())
    rc = json.loads((ARCHIVE/"RAW_CHAIN.C09.json").read_text())
    sr = json.loads((ARCHIVE/"SOURCE_C09_RESTORE.json").read_text())
    rr = json.loads((ARCHIVE/"RAW_C09_RESTORE.json").read_text())
    require(sr["status"]=="SOURCE_CHAIN_ACTUALLY_RESTORED"
            and rr["status"]=="RAW_BASE_DELTA_ACTUALLY_RESTORED", "actual C09 restores required")
    require(sr["source_chain_sha256"]==sha(ARCHIVE/"SOURCE_CHAIN.C09.json")
            and rr["raw_chain_sha256"]==sha(ARCHIVE/"RAW_CHAIN.C09.json"), "C09 receipts stale")
    mp = ARCHIVE/rc["final_manifest"]
    require(sha(mp)==rc["final_manifest_sha256"], "C09 manifest changed")
    old = json.loads(mp.read_text())
    roots = rc["roots"]
    require(roots==["metroflow_q04_entry_closure_raw_20261204",
                    "metroflow_q04_nodewait_raw_20261204",
                    "metroflow_q04_entry_closure_consumed_inputs_20261204"], "capture roots changed")
    require(sha(PLAN/"copy_consumed_inputs.py")=="d72bdbe83045841e7d143a5dea06bd924d207a47a95218767bd3672f542d4c3a", "collector changed")
    sys.path.insert(0, str(PLAN))
    from copy_consumed_inputs import collect
    data, records = collect(PLAN/"closure_inputs.json",
        [RAW/"completion_v2/SCIENTIFIC_GATE.json", RAW/"completion_v2/resource_audit.json"])
    oldmap_path = COPIES/"INPUTS.C09.json"
    oldmap = json.loads(oldmap_path.read_text())
    bypath = {v["original_path"]:v for v in oldmap["inputs"]}
    require(set(records)==set(bypath), "C10 consumed inventory differs; recalculate copy budget")
    copy_hash_reads = 0
    for name, row in records.items():
        prior = bypath[name]
        p = Path(name).resolve(strict=True); s = p.stat()
        require(str(p)==prior["resolved_path"] and s.st_size==prior["size"]
                and stat.S_IMODE(s.st_mode)==prior["mode"], "consumed metadata changed: "+name)
        require(row.get("expected_sha256")==prior["expected_sha256"]
                and row.get("authority",[])==prior["authority"], "consumed authority changed: "+name)
        expected = row.get("expected_sha256")
        if expected is None:
            require(sha(p)==prior["sha256"], "unfixed consumed source changed: "+name)
        else:
            require(expected==prior["sha256"], "consumed expected hash changed: "+name)
        if "copy_relative_path" in prior:
            copy = COPIES/prior["copy_relative_path"]
            require(copy.is_file() and not copy.is_symlink() and sha(copy)==prior["sha256"],
                    "existing consumed copy needs replacement; recalculate budget")
            copy_hash_reads += 1
    # Successful unchanged refresh has the same records and fixed-width hashes.
    # It creates INPUTS.C10.json only. Extra1MiB covers encoding/metadata margin.
    block = max(4096, os.statvfs(ARCHIVE).f_frsize)
    map_budget = rounded(oldmap_path.stat().st_size + MIB, block)
    files = dirs = links = 0
    logical = padded = allocation = sparse_overhead = 0
    longest = 0
    current_paths = set()
    for name in roots:
        root = HOME/name
        require(root.is_dir() and not root.is_symlink(), "capture root is not canonical")
        for p in [root, *root.rglob("*")]:
            s=p.lstat(); rel=p.relative_to(HOME)
            current_paths.add(str(rel))
            longest=max(longest,len(os.fsencode(str(rel))))
            require(len(os.fsencode(str(rel)))<=1024, "path exceeds header allowance domain")
            if stat.S_ISREG(s.st_mode):
                files+=1; logical+=s.st_size
                padded+=rounded(s.st_size,512)
                allocation+=rounded(s.st_size,block)
                if s.st_size and s.st_blocks*512<s.st_size:
                    # Worst-case GNU sparse extent metadata, without sparse saving.
                    sparse_overhead+=rounded(((s.st_size+511)//512)*24,512)+512
            elif stat.S_ISDIR(s.st_mode): dirs+=1
            elif stat.S_ISLNK(s.st_mode):
                links+=1
                require(len(os.fsencode(os.readlink(p)))<=1024, "link target exceeds allowance domain")
            else: raise RuntimeError("special capture entry: "+str(p))
    entries=files+dirs+links
    # Includes every regular file, independent of .snar mtime/ctime selection.
    #16KiB per current/removed entry covers GNU headers, long names/link names,
    # complete dumpdir strings and rename bookkeeping; payloads are512B-padded.
    removed_count=len({x["path"] for x in old["entries"]}-current_paths)
    header_budget=16384*(entries+removed_count+2)
    tar_upper=padded+map_budget+header_budget+sparse_overhead+256*1024
    # Installed zstd.h ZSTD_COMPRESSBOUND formula, with8MiB extra CLI framing margin.
    zstd_bound=tar_upper+(tar_upper>>8)+(max(0,131072-tar_upper)>>11)
    archive_upper=zstd_bound+8*MIB
    restore_upper=allocation+map_budget+max(16384,block)*(dirs+links+4)+64*MIB
    tips=set()
    for b in sc["bundles"]:
        lines=subprocess.check_output(["git","bundle","list-heads",b["path"]],text=True)
        tips.update(line.split()[0] for line in lines.splitlines())
    listing=git("rev-list","--objects","--all",*["^"+x for x in sorted(tips)])
    oids=[line.split()[0] for line in listing.splitlines() if line]
    new_bytes=0
    if oids:
        result=subprocess.run(["git","-C",str(REPO),"cat-file","--batch-check=%(objectsize)"],
            input="\n".join(oids)+"\n",text=True,capture_output=True,check=True,
            env={**os.environ,"GIT_OPTIONAL_LOCKS":"0"})
        new_bytes=sum(int(x) for x in result.stdout.splitlines())
    base_source=source_tree_allocation(Path(sr["destination"]))
    # Observed whole C09 restoration + retained new increment/new object packs
    # +1GiB for pack/index temporaries +64MiB for refs/receipts/logs.
    source_upper=base_source+4*new_bytes+GIB+64*MIB
    reserve=GIB
    required=archive_upper+restore_upper+source_upper+map_budget+reserve
    sv=os.statvfs(ARCHIVE);free=sv.f_bavail*sv.f_frsize
    receipt={
        "schema":"q04-c10-full-data-capacity-check-v1",
        "checked_utc":datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "c10_commit":a.c10_sha,"helper_path":str(Path(__file__).resolve()),"helper_sha256":sha(__file__),
        "bound_uses_full_data_delta":True,"compression_savings_assumed":False,
        "snar_changed_file_filter_used":False,
        "retained_c09_source_and_raw_restore":True,
        "actual_current":{"files":files,"directories":dirs,"symlinks":links,"logical_bytes":logical,
          "padded512_bytes":padded,"full_allocation_bytes":allocation,"restore_block_bytes":block,"max_relative_path_bytes":longest,
          "source_c09_allocated_bytes":base_source,"source_new_objects":len(oids),
          "source_new_object_uncompressed_bytes":new_bytes,"consumed_records":len(records),
          "existing_external_copies_rehashed":copy_hash_reads},
        "bounds_bytes":{"input_map_and_live_copy_growth":map_budget,"gnu_headers_dumpdirs":header_budget,
          "sparse_metadata_no_sparse_credit":sparse_overhead,"tar_stream":tar_upper,
          "zstd_compressBound":zstd_bound,"raw_delta_archive":archive_upper,
          "second_fresh_raw_restore":restore_upper,"source_increment_second_restore_temporaries":source_upper,
          "held_free_reserve":reserve,"total_additional_required":required},
        "available_bytes":free,"margin_bytes":free-required,
        "capacity_supported":free>=required,
        "scope":"Finite administrative operating bound for unchanged prepared capture commands and measured input sizes. Filesystem reserve is explicit; unrelated writers can consume capacity.",
        "archive_created":False,"restore_performed":False,"deletion_performed":False,
        "source_or_raw_written":False,"science_or_native_metroflow_called":False,
    }
    with out.open("x") as f:
        json.dump(receipt,f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
    print(json.dumps({"receipt":str(out),"sha256":sha(out),"capacity_supported":free>=required,
                      "required_bytes":required,"available_bytes":free,"margin_bytes":free-required}))
    if free<required: raise SystemExit(2)

if __name__=="__main__": main()
