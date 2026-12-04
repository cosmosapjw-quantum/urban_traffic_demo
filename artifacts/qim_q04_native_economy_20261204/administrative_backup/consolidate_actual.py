#!/usr/bin/env python3
"""MetroFlow administrative source/raw consolidation. No simulation calculations.

prepare REPO RAW BACKUP SOURCE_RESTORE RAW_RESTORE
cleanup BACKUP
close REPO BACKUP FINAL_SOURCE_RESTORE
restore-raw BACKUP NEW_RAW_RESTORE

prepare and close never delete old backups. cleanup removes only the exact eligible
inventory entries after independent source/raw verification and durable journaling.
All operational logs/receipts are written under BACKUP, never into RAW while archived.
"""
import argparse
from collections import defaultdict
from datetime import datetime, timezone
import fcntl
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile

BLOCK = 4 * 1024 * 1024
POINTER_FILES = {"SOURCE_RESTORE.json", "restore-source.sh", "CURRENT_RESTORE.md"}
SUPPORT_FILES = ("source_bundle_candidates.json", "restore_source.py",
                 "verify_source_coverage.py")
GIT_ENV = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
GIT_ENV.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null",
               GIT_NO_REPLACE_OBJECTS="1", GIT_TERMINAL_PROMPT="0", LC_ALL="C")


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def now():
    return datetime.now(timezone.utc).isoformat()


def digest(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for chunk in iter(lambda: stream.read(BLOCK), b""):
            h.update(chunk)
    return h.hexdigest()


def load(path):
    return json.loads(Path(path).read_text())


def sync_dir(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def sync_file_and_parent(path):
    # Git creates bundle files externally; make their data durable before receipts/deletion.
    with Path(path).open("rb") as stream:
        os.fsync(stream.fileno())
    sync_dir(Path(path).parent)


def write_bytes(path, data, mode=0o644, replace=False):
    path = Path(path)
    if replace:
        require(not path.is_symlink(), "refuse replacing symlink: " + str(path))
        temporary = path.with_name(path.name + ".tmp." + str(os.getpid()))
        write_bytes(temporary, data, mode)
        os.replace(temporary, path)
        sync_dir(path.parent)
        return
    with path.open("xb") as stream:
        stream.write(data)
        stream.flush()
        os.fchmod(stream.fileno(), mode)
        os.fsync(stream.fileno())
    sync_dir(path.parent)


def write_json(path, value, replace=False):
    write_bytes(path, (json.dumps(value, indent=2) + "\n").encode(), replace=replace)


def regular(path, expected_sha=None, expected_size=None):
    path = Path(path)
    s = path.lstat()
    require(stat.S_ISREG(s.st_mode), "not a regular file: " + str(path))
    if expected_size is not None:
        require(s.st_size == expected_size, "size mismatch: " + str(path))
    actual = digest(path)
    if expected_sha is not None:
        require(actual == expected_sha, "SHA-256 mismatch: " + str(path))
    t = path.lstat()
    require((s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_mode) ==
            (t.st_dev, t.st_ino, t.st_size, t.st_mtime_ns, t.st_mode),
            "file changed while hashing: " + str(path))
    return {"path": str(path), "bytes": s.st_size, "sha256": actual,
            "mode": stat.S_IMODE(s.st_mode), "device": s.st_dev, "inode": s.st_ino,
            "nlink": s.st_nlink, "allocated_bytes": s.st_blocks * 512}


def canonical_existing(path):
    p = Path(path).absolute()
    require(p.exists() and not p.is_symlink() and p.resolve() == p,
            "existing path must be canonical and not a symlink: " + str(p))
    return p


def new_path(path):
    p = Path(path).absolute()
    require(not p.exists() and not p.is_symlink(), "destination already exists: " + str(p))
    require(p.parent.resolve() / p.name == p, "destination has symlink/.. ancestor: " + str(p))
    return p


def disjoint(a, b):
    return not a.is_relative_to(b) and not b.is_relative_to(a)


def run(backup, label, argv, capture=False):
    logs = backup / "logs"
    logs.mkdir(exist_ok=True)
    with (logs / (label + ".log")).open("ab") as log:
        log.write((json.dumps({"utc": now(), "argv": list(map(str, argv))}) + "\n").encode())
        log.flush()
        if capture:
            p = subprocess.run(list(map(str, argv)), env=GIT_ENV,
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            log.write(p.stdout)
        else:
            p = subprocess.run(list(map(str, argv)), env=GIT_ENV, stdout=log, stderr=log)
        log.write(("\nEXIT " + str(p.returncode) + "\n").encode())
        log.flush()
        os.fsync(log.fileno())
    require(p.returncode == 0, "command failed; see " + str(logs / (label + ".log")))
    return p.stdout.decode().strip() if capture else None


def git_read(repo, *args):
    p = subprocess.run(["git", "-C", str(repo), *args], env=GIT_ENV,
                       capture_output=True, text=True)
    require(p.returncode == 0, "git read failed: " + p.stderr.strip())
    return p.stdout.strip()


def clean_identity(repo):
    require(git_read(repo, "rev-parse", "--is-bare-repository") == "false",
            "REPO must be the current working checkout")
    require(git_read(repo, "status", "--porcelain=v1", "--untracked-files=all") == "",
            "current worktree is dirty or has untracked files")
    branch = git_read(repo, "symbolic-ref", "--quiet", "HEAD")
    require(branch.startswith("refs/heads/"), "current checkout must have a named branch")
    return {"ref": branch, "commit": git_read(repo, "rev-parse", "HEAD"),
            "tree": git_read(repo, "rev-parse", "HEAD^{tree}")}


def safe_relative(value):
    p = PurePosixPath(value)
    require(value == "." or (not p.is_absolute() and ".." not in p.parts and
                            p.as_posix() == value and value != ""),
            "unsafe relative path: " + repr(value))
    return p


def scan_raw(root):
    """Full path inventory, with file content hashes; never follows symlinks."""
    rows = []
    def visit(path, rel):
        s = path.lstat()
        row = {"path": rel, "mode": stat.S_IMODE(s.st_mode)}
        if stat.S_ISDIR(s.st_mode):
            row["kind"] = "directory"
            rows.append(row)
            for child in sorted(path.iterdir(), key=lambda p: p.name):
                visit(child, child.relative_to(root).as_posix())
        elif stat.S_ISREG(s.st_mode):
            info = regular(path)
            row.update(kind="file", size=info["bytes"], sha256=info["sha256"])
            rows.append(row)
        elif stat.S_ISLNK(s.st_mode):
            target = os.readlink(path)
            require(not Path(target).is_absolute(), "absolute raw symlink is not independently relocatable: " + str(path))
            require(path.resolve(strict=True).is_relative_to(root),
                    "raw symlink escapes closure: " + str(path))
            row.update(kind="symlink", target=target, size=s.st_size)
            rows.append(row)
        else:
            raise RuntimeError("unsupported special raw file: " + str(path))
    visit(root, ".")
    return sorted(rows, key=lambda r: r["path"])


def raw_summary(entries):
    files = [e for e in entries if e["kind"] == "file"]
    unique = {}
    for e in files:
        if e["sha256"] in unique:
            require(unique[e["sha256"]] == e["size"], "content hash/size collision")
        unique[e["sha256"]] = e["size"]
    return {"paths": len(entries), "files": len(files),
            "directories": sum(e["kind"] == "directory" for e in entries),
            "symlinks": sum(e["kind"] == "symlink" for e in entries),
            "logical_file_bytes": sum(e["size"] for e in files),
            "unique_blobs": len(unique), "unique_blob_bytes": sum(unique.values())}


class HashReader:
    def __init__(self, stream):
        self.stream, self.hash = stream, hashlib.sha256()
    def read(self, size=-1):
        data = self.stream.read(size)
        self.hash.update(data)
        return data


def archive_raw(raw, backup):
    print("Capturing complete raw path/content manifest", flush=True)
    entries = scan_raw(raw)
    require(any(e["path"] == "consumed_inputs" and e["kind"] == "directory" for e in entries),
            "RAW/consumed_inputs is required for the supplied external-input closure")
    manifest = {"schema": 1, "original_root": str(raw), "captured_utc": now(),
                "format": "one blobs/SHA256 regular tar member per unique file content",
                "identity": "per-path type, file bytes, size and mode; symlink target and mode",
                "closure_scope": "entire RAW including supplied consumed_inputs; no outside files are implicitly captured",
                "summary": raw_summary(entries), "entries": entries}
    write_json(backup / "RAW_MANIFEST.json", manifest)
    blobs = {}
    for e in entries:
        if e["kind"] == "file":
            blobs.setdefault(e["sha256"], e)
    archive = backup / "raw.C09.blobs.tar.zst"
    with archive.open("xb") as out, (backup / "logs/raw_archive.log").open("ab") as log:
        p = subprocess.Popen(["zstd", "-q", "-T1", "-3", "-c"], stdin=subprocess.PIPE,
                             stdout=out, stderr=log)
        try:
            with tarfile.open(fileobj=p.stdin, mode="w|", format=tarfile.PAX_FORMAT) as tar:
                for sha, e in sorted(blobs.items()):
                    path = raw / e["path"]
                    s = path.lstat()
                    require(stat.S_ISREG(s.st_mode) and s.st_size == e["size"],
                            "raw blob changed before packing: " + str(path))
                    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
                    with os.fdopen(fd, "rb") as stream:
                        reader = HashReader(stream)
                        member = tarfile.TarInfo("blobs/" + sha)
                        member.size, member.mode, member.mtime = e["size"], 0o600, 0
                        tar.addfile(member, reader)
                        require(reader.hash.hexdigest() == sha, "raw blob changed during packing: " + str(path))
            p.stdin.close()
            require(p.wait() == 0, "zstd archive creation failed")
            out.flush()
            os.fsync(out.fileno())
        except BaseException:
            p.kill()
            p.wait()
            raise
    sync_dir(backup)
    require(scan_raw(raw) == entries, "RAW changed during snapshot; no deletion eligibility")
    return manifest


def restore_raw(backup, destination, receipt_name):
    """Restore only from the stored manifest/archive, with strict tar member validation."""
    destination = new_path(destination)
    manifest_path = backup / "RAW_MANIFEST.json"
    manifest = load(manifest_path)
    entries = manifest["entries"]
    require(len({e["path"] for e in entries}) == len(entries), "duplicate raw manifest paths")
    for e in entries:
        safe_relative(e["path"])
        require(e["kind"] in {"directory", "file", "symlink"}, "unknown raw path kind")
    require(next(e for e in entries if e["path"] == ".")["kind"] == "directory", "missing raw root")
    groups = defaultdict(list)
    for e in entries:
        if e["kind"] == "file":
            require(len(e["sha256"]) == 64 and all(c in "0123456789abcdef" for c in e["sha256"]),
                    "invalid blob SHA")
            groups[e["sha256"]].append(e)
    archive = backup / "raw.C09.blobs.tar.zst"
    # Check against preparation receipt when reusing an already verified archive.
    if (backup / "PREPARED.json").exists():
        prepared = load(backup / "PREPARED.json")
        for name in ["RAW_MANIFEST.json", "raw.C09.blobs.tar.zst"]:
            a = prepared["artifacts"][name]
            regular(backup / name, a["sha256"], a["bytes"])
    destination.mkdir(mode=0o700, parents=False)
    for e in sorted(entries, key=lambda r: len(PurePosixPath(r["path"]).parts)):
        if e["kind"] == "directory" and e["path"] != ".":
            (destination / e["path"]).mkdir(mode=0o700)
    with tempfile.TemporaryDirectory(prefix=".raw-blob-restore-", dir=backup) as temporary:
        stage = Path(temporary)
        with (backup / "logs/raw_restore.log").open("ab") as log:
            p = subprocess.Popen(["zstd", "-q", "-d", "-c", str(archive)], stdout=subprocess.PIPE, stderr=log)
            seen = set()
            try:
                with tarfile.open(fileobj=p.stdout, mode="r|") as tar:
                    for member in tar:
                        require(member.isfile() and member.name.startswith("blobs/"), "unexpected tar member")
                        sha = member.name[len("blobs/"):]
                        require(sha in groups and sha not in seen and member.name == "blobs/" + sha,
                                "unknown or duplicate tar blob")
                        require(all(e["size"] == member.size for e in groups[sha]), "tar blob size mismatch")
                        temporary_blob = stage / sha
                        h, length = hashlib.sha256(), 0
                        source = tar.extractfile(member)
                        with temporary_blob.open("xb") as output:
                            for data in iter(lambda: source.read(BLOCK), b""):
                                output.write(data)
                                h.update(data)
                                length += len(data)
                        require(length == member.size and h.hexdigest() == sha, "restored blob digest mismatch")
                        for e in groups[sha]:
                            target = destination / e["path"]
                            require(not target.exists() and not target.is_symlink(), "raw path collision")
                            shutil.copyfile(temporary_blob, target)
                            os.chmod(target, e["mode"])
                        temporary_blob.unlink()
                        seen.add(sha)
                # Drain remaining compressed stream so zstd validates its trailing checksum.
                while p.stdout.read(BLOCK):
                    pass
                p.stdout.close()
                require(p.wait() == 0, "zstd raw extraction failed")
                require(seen == set(groups), "missing archive blobs")
            except BaseException:
                p.kill()
                p.wait()
                raise
    for e in entries:
        if e["kind"] == "symlink":
            require(not Path(e["target"]).is_absolute(), "absolute symlink in raw manifest")
            os.symlink(e["target"], destination / e["path"])
    for e in sorted(entries, key=lambda r: len(PurePosixPath(r["path"]).parts), reverse=True):
        if e["kind"] == "directory":
            os.chmod(destination / e["path"], e["mode"])
    return verify_raw(backup, destination, receipt_name)


def verify_raw(backup, root, receipt_name):
    root = canonical_existing(root)
    manifest = load(backup / "RAW_MANIFEST.json")
    actual = scan_raw(root)
    require(actual == manifest["entries"], "restored raw path/hash/size/mode/link mismatch")
    receipt = {"status": "RAW_CONTENT_RESTORED_AND_VERIFIED", "verified_utc": now(),
               "restored_root": str(root), "manifest_sha256": digest(backup / "RAW_MANIFEST.json"),
               "archive_sha256": digest(backup / "raw.C09.blobs.tar.zst"),
               "summary": raw_summary(actual),
               "scope": "all stored raw paths and supplied consumed input copies; no original-root reads used"}
    write_json(backup / receipt_name, receipt)
    return receipt


def inventory_checks(backup):
    inventory = load(backup / "source_bundle_candidates.json")
    root = canonical_existing(inventory["backup_root"])
    entries = inventory["entries"]
    require(len({e["path"] for e in entries}) == len(entries), "duplicate old inventory paths")
    for e in entries:
        p = Path(e["path"])
        directory = Path(e["archive_directory"])
        require(p.is_absolute() and p.parent == directory and p.name == e["file"],
                "old inventory path/directory disagreement")
        require(directory.resolve() == directory and directory.is_dir() and directory.is_relative_to(root),
                "unsafe old archive directory")
        require(not p.is_relative_to(backup), "new backup must not be an old cleanup candidate")
    protected = [e for e in entries if not e["eligible_after_new_restore"]]
    require(len(protected) == 1 and protected[0]["path"] == inventory["protected_exact_dictionary_base"],
            "protected dictionary base inventory mismatch")
    return inventory


def historical_metadata(inventory):
    records = []
    for e in inventory["entries"]:
        for row in e["historical_metadata"]:
            require(Path(row["file"]).name == row["file"], "unsafe historical metadata filename")
            records.append(regular(Path(e["archive_directory"]) / row["file"],
                                   row["sha256"], row["bytes"]))
    return records


def protected_dictionary(inventory):
    e = next(e for e in inventory["entries"] if not e["eligible_after_new_restore"])
    base = regular(e["path"], e["sha256"], e["bytes"])
    dependencies_path = Path(e["path"]).parent / "DELTA_DEPENDENCIES.json"
    dependencies_record = regular(dependencies_path)
    dependencies = load(dependencies_path)
    require(dependencies["status"] == "ACTIVE" and dependencies["base"] == Path(e["path"]).name
            and dependencies["base_sha256"] == e["sha256"], "K15 exact dictionary dependency mismatch")
    files = [base, dependencies_record]
    for d in dependencies["dependencies"]:
        require(Path(d["archive"]).name == d["archive"] and
                Path(d["delta_filename"]).name == d["delta_filename"], "unsafe dictionary delta path")
        require(d["base_sha256"] == e["sha256"], "delta depends on another base")
        delta = Path(inventory["backup_root"]) / d["archive"] / d["delta_filename"]
        files.append(regular(delta, d["delta_sha256"], d["delta_bytes"]))
    return files


def copy_support(support, backup):
    for name in SUPPORT_FILES:
        source = support / name
        regular(source)
        write_bytes(backup / name, source.read_bytes(), stat.S_IMODE(source.stat().st_mode))
    source = Path(__file__).resolve()
    write_bytes(backup / "consolidate_actual.py", source.read_bytes(), 0o755)
    inventory = inventory_checks(backup)
    require(Path(inventory["future_backup_directory"]) == backup, "backup path differs from prepared pointers")
    kit = support / "prepared_source_pointers"
    install = load(kit / "INSTALL_MANIFEST.json")
    require(install["inventory_sha256"] == digest(backup / "source_bundle_candidates.json"),
            "pointer manifest inventory SHA mismatch")
    target_kit = backup / "prepared_source_pointers"
    target_kit.mkdir()
    write_bytes(target_kit / "INSTALL_MANIFEST.json", (kit / "INSTALL_MANIFEST.json").read_bytes())
    eligible = {e["path"]: e for e in inventory["entries"] if e["eligible_after_new_restore"]}
    require(len(install["entries"]) == len(eligible) == install["directories"],
            "pointer directory count mismatch")
    require({r["source_bundle_path"] for r in install["entries"]} == set(eligible),
            "pointer set does not exactly cover eligible old paths")
    for row in install["entries"]:
        old = eligible[row["source_bundle_path"]]
        require(row["destination_directory"] == old["archive_directory"] and row["alias"] == old["symlink"],
                "pointer destination mismatch")
        folder = Path(row["destination_directory"]).name
        require(Path(row["source_directory"]) == kit / folder, "pointer source outside prepared kit")
        destination = target_kit / folder
        destination.mkdir()
        require({f["name"] for f in row["files"]} == POINTER_FILES, "unexpected pointer files")
        for f in row["files"]:
            p = kit / folder / f["name"]
            regular(p, f["sha256"], f["bytes"])
            write_bytes(destination / f["name"], p.read_bytes(),
                        0o755 if f["name"] == "restore-source.sh" else 0o644)
        pointer = load(destination / "SOURCE_RESTORE.json")
        require(pointer["replacement"]["directory"] == str(backup) and
                pointer["replacement"]["historical_inventory_sha256"] == install["inventory_sha256"],
                "pointer replacement identity mismatch")
    return inventory


def source_restore(backup, destination, label):
    run(backup, label + "_restore",
        ["python3", backup / "restore_source.py", "CURRENT", destination])
    coverage_path = backup / (label + "_COVERAGE.json")
    run(backup, label + "_coverage",
        ["python3", backup / "verify_source_coverage.py",
         backup / "source_bundle_candidates.json", destination, coverage_path])
    coverage = load(coverage_path)
    require(coverage["status"] == "OLD_ADVERTISED_SOURCE_COVERAGE_VERIFIED" and
            coverage["inventory_sha256"] == digest(backup / "source_bundle_candidates.json") and
            coverage["alternates"] is False, "source coverage receipt mismatch")
    return coverage


def artifacts(backup):
    names = [*SUPPORT_FILES, "consolidate_actual.py", "SOURCE_BUNDLE_CHAIN.json",
             "source.C09.allrefs.bundle", "RAW_MANIFEST.json", "raw.C09.blobs.tar.zst",
             "SOURCE_C09_COVERAGE.json", "RAW_C09_VERIFY.json",
             "HISTORICAL_METADATA.json", "PROTECTED_DICTIONARY.json",
             "prepared_source_pointers/INSTALL_MANIFEST.json"]
    return {name: {"bytes": (backup / name).stat().st_size, "sha256": digest(backup / name)}
            for name in names}


def prepare(args, backup):
    repo, raw = canonical_existing(args.repo), canonical_existing(args.raw)
    source_destination, raw_destination = new_path(args.source_restore), new_path(args.raw_restore)
    require(disjoint(repo, raw) and disjoint(raw, backup) and disjoint(repo, backup),
            "REPO, RAW and BACKUP must be disjoint")
    for destination in [source_destination, raw_destination]:
        require(disjoint(destination, repo) and disjoint(destination, raw),
                "restore destination overlaps source worktree/raw")
    require(disjoint(source_destination, raw_destination), "restore destinations overlap")
    current = clean_identity(repo)
    support = Path(__file__).resolve().parent
    require(support.is_relative_to(raw), "run prepare using the script under RAW/preservation_scout")
    print("Preparing standalone Git source backup", flush=True)
    inventory = copy_support(support, backup)
    write_json(backup / "PREPARE_INPUT.json", {"utc": now(), "repo": str(repo), "raw": str(raw),
               "backup": str(backup), "source_restore": str(source_destination),
               "raw_restore": str(raw_destination), "current": current})
    refs_before = git_read(repo, "for-each-ref", "--format=%(refname) %(objectname)")
    write_bytes(backup / "C09_REF_SNAPSHOT.txt", (refs_before + "\n").encode())
    bundle = backup / "source.C09.allrefs.bundle"
    run(backup, "source_C09_bundle", ["git", "-C", repo, "bundle", "create", bundle, "--all"])
    sync_file_and_parent(bundle)
    require(clean_identity(repo) == current and
            git_read(repo, "for-each-ref", "--format=%(refname) %(objectname)") == refs_before,
            "source refs changed during all-ref bundle creation")
    chain = {"schema": 1, "inventory": "source_bundle_candidates.json",
             "inventory_sha256": digest(backup / "source_bundle_candidates.json"),
             "bundles": [{"file": bundle.name, "sha256": digest(bundle)}], "current": current}
    write_json(backup / "SOURCE_BUNDLE_CHAIN.json", chain)
    write_json(backup / "SOURCE_BUNDLE_CHAIN.C09.json", chain)
    coverage = source_restore(backup, source_destination, "SOURCE_C09")
    write_json(backup / "HISTORICAL_METADATA.json", historical_metadata(inventory))
    write_json(backup / "PROTECTED_DICTIONARY.json", protected_dictionary(inventory))
    manifest = archive_raw(raw, backup)
    print("Independently restoring and verifying raw content", flush=True)
    raw_receipt = restore_raw(backup, raw_destination, "RAW_C09_VERIFY.json")
    require(clean_identity(repo) == current, "current worktree changed before prepare completed")
    receipt = {"status": "PREPARED_SOURCE_AND_RAW_VERIFIED", "completed_utc": now(),
               "repo": str(repo), "raw": str(raw), "backup": str(backup), "current": current,
               "source_restore": str(source_destination), "raw_restore": str(raw_destination),
               "source_unique_historical_objects": coverage["unique_historical_objects"],
               "raw_summary": manifest["summary"],
               "eligible_regular_payloads": sum(e["eligible_after_new_restore"] and not e["symlink"] for e in inventory["entries"]),
               "eligible_aliases": sum(e["eligible_after_new_restore"] and e["symlink"] for e in inventory["entries"]),
               "artifacts": artifacts(backup),
               "cleanup": "NOT_EXECUTED; explicit cleanup command required",
               "raw_closure": raw_receipt["scope"]}
    write_json(backup / "PREPARED.json", receipt)
    print(json.dumps(receipt, indent=2), flush=True)


def check_prepared(backup):
    p = load(backup / "PREPARED.json")
    require(p["status"] == "PREPARED_SOURCE_AND_RAW_VERIFIED" and p["backup"] == str(backup),
            "missing verified preparation receipt")
    for name, info in p["artifacts"].items():
        safe_relative(name)
        regular(backup / name, info["sha256"], info["bytes"])
    return p


def check_old_entry(entry, full=True, identity=None):
    path = Path(entry["path"])
    s = path.lstat()
    if entry["symlink"]:
        require(stat.S_ISLNK(s.st_mode) and os.readlink(path) == entry["link_target"],
                "old alias type/target mismatch: " + str(path))
        if full:
            require(str(path.resolve(strict=True)) == entry["resolved_path"], "old alias resolution mismatch")
            regular(path.resolve(), entry["sha256"], entry["bytes"])
        actual = {"device": s.st_dev, "inode": s.st_ino, "mode": s.st_mode,
                  "size": s.st_size, "link_target": os.readlink(path)}
    else:
        info = regular(path, entry["sha256"], entry["bytes"])
        require(info["device"] == entry["device"] and info["inode"] == entry["inode"],
                "old regular payload inode/device changed: " + str(path))
        actual = {"device": s.st_dev, "inode": s.st_ino, "mode": s.st_mode,
                  "size": s.st_size, "sha256": info["sha256"]}
    if identity is not None:
        require(actual == identity, "old payload changed after preflight: " + str(path))
    return actual


def journal(backup, row):
    with (backup / "cleanup_journal.jsonl").open("a") as stream:
        stream.write(json.dumps({"utc": now(), **row}) + "\n")
        stream.flush()
        os.fsync(stream.fileno())
    sync_dir(backup)


def cleanup(backup):
    require(not (backup / "cleanup_journal.jsonl").exists() and not (backup / "CLEANUP.json").exists(),
            "cleanup already started; inspect durable journal rather than blindly retrying")
    prepared = check_prepared(backup)
    inventory = inventory_checks(backup)
    print("Rechecking independent source/raw restoration and all old identities", flush=True)
    attempt = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%f")
    source_check = "SOURCE_PRECLEANUP_COVERAGE_" + attempt + ".json"
    raw_check = "RAW_PRECLEANUP_VERIFY_" + attempt + ".json"
    run(backup, "SOURCE_PRECLEANUP_coverage",
        ["python3", backup / "verify_source_coverage.py", backup / "source_bundle_candidates.json",
         prepared["source_restore"], backup / source_check])
    verify_raw(backup, Path(prepared["raw_restore"]), raw_check)
    require(historical_metadata(inventory) == load(backup / "HISTORICAL_METADATA.json"),
            "historical metadata changed since preparation")
    require(protected_dictionary(inventory) == load(backup / "PROTECTED_DICTIONARY.json"),
            "protected K15/delta identities changed since preparation")
    entries = [e for e in inventory["entries"] if e["eligible_after_new_restore"]]
    identities = {e["path"]: check_old_entry(e) for e in entries}
    install = load(backup / "prepared_source_pointers/INSTALL_MANIFEST.json")
    require(install["inventory_sha256"] == digest(backup / "source_bundle_candidates.json"),
            "install manifest inventory mismatch")
    require({r["source_bundle_path"] for r in install["entries"]} == {e["path"] for e in entries},
            "install manifest does not match exact cleanup inventory")
    # Preflight every source/destination before creating any pointer or deleting anything.
    for row in install["entries"]:
        source = backup / "prepared_source_pointers" / Path(row["destination_directory"]).name
        require({f["name"] for f in row["files"]} == POINTER_FILES, "unexpected pointer file")
        for f in row["files"]:
            regular(source / f["name"], f["sha256"], f["bytes"])
            target = Path(row["destination_directory"]) / f["name"]
            require(not target.exists() and not target.is_symlink(), "new pointer name already exists: " + str(target))
    free_before = shutil.disk_usage(backup).free
    journal(backup, {"event": "PREFLIGHT_VERIFIED", "regular_payloads": sum(not e["symlink"] for e in entries),
                     "aliases": sum(e["symlink"] for e in entries), "pointer_directories": len(install["entries"])})
    for row in install["entries"]:
        source = backup / "prepared_source_pointers" / Path(row["destination_directory"]).name
        for f in row["files"]:
            target = Path(row["destination_directory"]) / f["name"]
            write_bytes(target, (source / f["name"]).read_bytes(),
                        0o755 if f["name"] == "restore-source.sh" else 0o644)
            regular(target, f["sha256"], f["bytes"])
        journal(backup, {"event": "POINTERS_INSTALLED", "directory": row["destination_directory"]})
    outcomes = []
    # Aliases first: later checks use their exact link text/inode, not broken-chain resolution.
    for e in sorted(entries, key=lambda row: (not row["symlink"], row["path"])):
        check_old_entry(e, full=not e["symlink"], identity=identities[e["path"]])
        path = Path(e["path"])
        st = path.lstat()
        row = {"path": e["path"], "kind": "alias" if e["symlink"] else "regular_bundle",
               "logical_bytes": 0 if e["symlink"] else st.st_size,
               "allocated_bytes_before": st.st_blocks * 512, "nlink_before": st.st_nlink,
               "sha256": e["sha256"], "link_target": e["link_target"]}
        journal(backup, {"event": "UNLINK_INTENT", **row})
        try:
            path.unlink()
            sync_dir(path.parent)
            require(not path.exists() and not path.is_symlink(), "old path still exists after unlink")
        except BaseException as exc:
            journal(backup, {"event": "UNLINK_FAILED", "error": repr(exc), **row})
            raise
        journal(backup, {"event": "UNLINKED", **row})
        outcomes.append(row)
    require(historical_metadata(inventory) == load(backup / "HISTORICAL_METADATA.json"),
            "historical metadata changed during cleanup")
    require(protected_dictionary(inventory) == load(backup / "PROTECTED_DICTIONARY.json"),
            "protected K15/delta identities changed during cleanup")
    receipt = {"status": "EXACT_INVENTORY_SOURCE_PAYLOADS_REMOVED", "completed_utc": now(),
               "regular_payloads_removed": sum(r["kind"] == "regular_bundle" for r in outcomes),
               "aliases_removed": sum(r["kind"] == "alias" for r in outcomes),
               "regular_logical_bytes_removed": sum(r["logical_bytes"] for r in outcomes),
               "observed_free_bytes_change": shutil.disk_usage(backup).free - free_before,
               "disk_accounting": "logical removed bytes are exact; free-space delta may include concurrent activity and hardlink effects",
               "protected": "K15 base, all recorded deltas, historical metadata and unique old raw archives untouched",
               "pointer_directories_installed": len(install["entries"]),
               "source_recheck": source_check, "raw_recheck": raw_check, "outcomes": outcomes}
    write_json(backup / "CLEANUP.json", receipt)
    journal(backup, {"event": "CLEANUP_COMPLETE", "receipt": "CLEANUP.json"})
    print(json.dumps(receipt, indent=2), flush=True)


def close(args, backup):
    # Immutable C09 artifacts (including old inventory and restorers) must still match.
    prepared = check_prepared(backup)
    require(not (backup / "CLOSED.json").exists(), "final source chain already closed")
    repo = canonical_existing(args.repo)
    require(str(repo) == prepared["repo"], "close repository differs from preparation")
    destination = new_path(args.final_source_restore)
    require(disjoint(destination, repo) and disjoint(destination, Path(prepared["raw"])),
            "final restore overlaps live source/raw")
    current = clean_identity(repo)
    require(current["ref"] == prepared["current"]["ref"] and
            current["commit"] != prepared["current"]["commit"], "C10 must advance the same named branch")
    run(backup, "source_C10_ancestry", ["git", "-C", repo, "merge-base", "--is-ancestor",
                                      prepared["current"]["commit"], current["commit"]])
    old_chain_bytes = (backup / "SOURCE_BUNDLE_CHAIN.json").read_bytes()
    chain = json.loads(old_chain_bytes)
    require(chain["current"] == prepared["current"], "current chain changed before C10 closure")
    require(chain["inventory_sha256"] == digest(backup / "source_bundle_candidates.json"), "inventory changed")
    for item in chain["bundles"]:
        safe_relative(item["file"])
        regular(backup / item["file"], item["sha256"])
    bundle = backup / "source.C10.increment.bundle"
    require(not bundle.exists(), "C10 incremental bundle already exists")
    run(backup, "source_C10_bundle", ["git", "-C", repo, "bundle", "create", bundle,
                                    current["ref"], "^" + prepared["current"]["commit"]])
    sync_file_and_parent(bundle)
    require(clean_identity(repo) == current, "worktree changed during final bundle creation")
    chain["bundles"].append({"file": bundle.name, "sha256": digest(bundle)})
    chain["current"] = current
    write_json(backup / "SOURCE_BUNDLE_CHAIN.C10.candidate.json", chain)
    write_json(backup / "SOURCE_BUNDLE_CHAIN.json", chain, replace=True)
    try:
        coverage = source_restore(backup, destination, "SOURCE_C10")
    except BaseException:
        write_bytes(backup / "SOURCE_BUNDLE_CHAIN.json", old_chain_bytes, replace=True)
        raise
    write_json(backup / "SOURCE_BUNDLE_CHAIN.C10.json", chain)
    receipt = {"status": "FINAL_SOURCE_CHAIN_INDEPENDENTLY_RESTORED", "completed_utc": now(),
               "current": current, "restore": str(destination),
               "chain_sha256": digest(backup / "SOURCE_BUNDLE_CHAIN.json"),
               "increment_sha256": digest(bundle),
               "historical_objects_verified": coverage["unique_historical_objects"],
               "raw": "C09 raw snapshot remains verified; post-C09 raw delta must be archived separately",
               "push": "root invokes close after push; this local admin script does not attest remote push"}
    write_json(backup / "CLOSED.json", receipt)
    print(json.dumps(receipt, indent=2), flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="command", required=True)
    a = sub.add_parser("prepare")
    for name in ["repo", "raw", "backup", "source_restore", "raw_restore"]:
        a.add_argument(name, type=Path)
    a = sub.add_parser("cleanup")
    a.add_argument("backup", type=Path)
    a = sub.add_parser("close")
    for name in ["repo", "backup", "final_source_restore"]:
        a.add_argument(name, type=Path)
    a = sub.add_parser("restore-raw")
    a.add_argument("backup", type=Path)
    a.add_argument("raw_restore", type=Path)
    args = p.parse_args()
    require(shutil.which("git") and shutil.which("zstd"), "git and zstd executables are required")
    if args.command == "prepare":
        backup = new_path(args.backup)
        # Validate live inputs before any backup directory is created.
        repo, raw = canonical_existing(args.repo), canonical_existing(args.raw)
        clean_identity(repo)
        source_destination, raw_destination = new_path(args.source_restore), new_path(args.raw_restore)
        require(disjoint(repo, raw) and disjoint(raw, backup) and disjoint(repo, backup),
                "REPO, RAW and BACKUP must be disjoint")
        require(disjoint(source_destination, raw_destination), "restore destinations overlap")
        for destination in [source_destination, raw_destination]:
            require(disjoint(destination, repo) and disjoint(destination, raw),
                    "restore destination overlaps live source/raw")
        backup.mkdir(mode=0o755)
    else:
        backup = canonical_existing(args.backup)
    (backup / "logs").mkdir(exist_ok=True)
    with (backup / "ADMIN_LOCK").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            if args.command == "prepare":
                prepare(args, backup)
            elif args.command == "cleanup":
                cleanup(backup)
            elif args.command == "close":
                close(args, backup)
            else:
                receipt_name = "RAW_MANUAL_VERIFY_" + datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%f") + ".json"
                print(json.dumps(restore_raw(backup, args.raw_restore, receipt_name), indent=2))
        except BaseException as exc:
            name = "FAILED_" + args.command + "_" + datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%f") + ".json"
            write_json(backup / name, {"utc": now(), "command": args.command,
                                      "error_type": type(exc).__name__, "error": str(exc),
                                      "cleanup_journal": "inspect cleanup_journal.jsonl if cleanup started"})
            raise


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print("ADMIN CONSOLIDATION FAILED: " + str(exc), file=sys.stderr)
        sys.exit(1)
