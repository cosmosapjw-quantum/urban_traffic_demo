#!/usr/bin/env python3
"""Administrative final raw delta; no scientific computation.

capture RAW BACKUP NEW_RESTORE
restore BACKUP NEW_RESTORE

Preserves C09 raw archives/manifests. Every delta application starts by restoring
and verifying C09 into a nonexistent destination; no original RAW reads in restore.
"""
import sys
sys.dont_write_bytecode = True
import argparse
from collections import defaultdict
from datetime import datetime, timezone
import fcntl
import hashlib
import importlib.util
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import tarfile
import tempfile

A = None
BASE_MANIFEST = "RAW_MANIFEST.json"
BASE_ARCHIVE = "raw.C09.blobs.tar.zst"
FINAL_MANIFEST = "RAW_FINAL_MANIFEST.json"
DELTA_MAPPING = "RAW_C10_DELTA.json"
DELTA_ARCHIVE = "raw.C10.delta.blobs.tar.zst"
FINAL_RECEIPT = "RAW_FINAL_RECEIPT.json"
FINAL_VERIFY = "RAW_FINAL_VERIFY.json"
HELPER = "finalize_raw_delta.py"
ARTIFACTS = (BASE_MANIFEST, BASE_ARCHIVE, FINAL_MANIFEST, DELTA_MAPPING, DELTA_ARCHIVE,
             "CLOSED.json", "SOURCE_BUNDLE_CHAIN.json", "consolidate_actual.py",
             HELPER, FINAL_VERIFY)


def initial_digest(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for data in iter(lambda: stream.read(4 * 1024 * 1024), b""):
            h.update(data)
    return h.hexdigest()


def import_admin(backup):
    """Validate the immutable C09 helper before loading it; suppress all pycache."""
    prepared = json.loads((backup / "PREPARED.json").read_text())
    if prepared["status"] != "PREPARED_SOURCE_AND_RAW_VERIFIED":
        raise RuntimeError("C09 preparation is not verified")
    path = backup / "consolidate_actual.py"
    expected = prepared["artifacts"]["consolidate_actual.py"]
    s = path.lstat()
    if not stat.S_ISREG(s.st_mode) or s.st_size != expected["bytes"] or initial_digest(path) != expected["sha256"]:
        raise RuntimeError("copied C09 admin helper identity mismatch")
    spec = importlib.util.spec_from_file_location("metroflow_c09_admin_primitives", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def source_binding(backup):
    closed = A.load(backup / "CLOSED.json")
    chain = A.load(backup / "SOURCE_BUNDLE_CHAIN.json")
    A.require(closed["status"] == "FINAL_SOURCE_CHAIN_INDEPENDENTLY_RESTORED",
              "source close must complete before final raw capture")
    A.require(A.digest(backup / "SOURCE_BUNDLE_CHAIN.json") == closed["chain_sha256"]
              and chain["current"] == closed["current"], "CLOSED source chain mismatch")
    return {"closed_receipt_sha256": A.digest(backup / "CLOSED.json"),
            "source_chain_sha256": closed["chain_sha256"], "current": closed["current"],
            "source_status": closed["status"]}


def verify_base(backup):
    prepared = A.load(backup / "PREPARED.json")
    # Deliberately do not call check_prepared: the source chain has advanced to C10.
    for name in [BASE_MANIFEST, BASE_ARCHIVE]:
        expected = prepared["artifacts"][name]
        A.regular(backup / name, expected["sha256"], expected["bytes"])
    return A.load(backup / BASE_MANIFEST)


def indexed(entries):
    result = {}
    for row in entries:
        A.safe_relative(row["path"])
        A.require(row["path"] not in result, "duplicate manifest path")
        A.require(row["kind"] in {"directory", "file", "symlink"}, "unknown raw path kind")
        if row["kind"] == "symlink":
            A.require(not Path(row["target"]).is_absolute(), "absolute raw symlink")
        result[row["path"]] = row
    A.require(result.get(".", {}).get("kind") == "directory", "manifest root is not a directory")
    return result


def blob_index(entries):
    result = {}
    for row in entries:
        if row["kind"] == "file":
            sha = row["sha256"]
            A.require(len(sha) == 64 and all(c in "0123456789abcdef" for c in sha), "invalid content hash")
            if sha in result:
                A.require(result[sha]["size"] == row["size"], "same hash has different sizes")
            else:
                result[sha] = row
    return result


def changes(base_entries, final_entries):
    old, new = indexed(base_entries), indexed(final_entries)
    return {"added": sorted(set(new) - set(old)),
            "removed": sorted(set(old) - set(new)),
            "changed": sorted(p for p in old.keys() & new.keys() if old[p] != new[p])}


def artifact_records(backup):
    return {name: {"bytes": (backup / name).stat().st_size, "sha256": A.digest(backup / name)}
            for name in ARTIFACTS}


def guard_destination(backup, destination, base_manifest):
    destination = A.new_path(destination)
    # Path comparisons only: recovery never opens the original RAW or repository.
    original_raw = Path(base_manifest["original_root"])
    original_repo = Path(A.load(backup / "PREPARED.json")["repo"])
    for protected in [backup, original_raw, original_repo]:
        A.require(A.disjoint(destination, protected), "new restore overlaps backup/original source/raw")
    return destination


def write_delta_archive(raw, backup, novel):
    archive = backup / DELTA_ARCHIVE
    with archive.open("xb") as out, (backup / "logs/raw_C10_delta_archive.log").open("ab") as log:
        process = subprocess.Popen(["zstd", "-q", "-T1", "-3", "-c"],
                                   stdin=subprocess.PIPE, stdout=out, stderr=log)
        try:
            with tarfile.open(fileobj=process.stdin, mode="w|", format=tarfile.PAX_FORMAT) as tar:
                for sha, row in sorted(novel.items()):
                    path = raw / row["path"]
                    s = path.lstat()
                    A.require(stat.S_ISREG(s.st_mode) and s.st_size == row["size"],
                              "raw delta source changed before packing: " + str(path))
                    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
                    with os.fdopen(fd, "rb") as stream:
                        reader = A.HashReader(stream)
                        member = tarfile.TarInfo("blobs/" + sha)
                        member.size, member.mode, member.mtime = row["size"], 0o600, 0
                        tar.addfile(member, reader)
                        A.require(reader.hash.hexdigest() == sha, "raw delta changed while packing")
            process.stdin.close()
            A.require(process.wait() == 0, "zstd delta archive creation failed")
            out.flush()
            os.fsync(out.fileno())
        except BaseException:
            process.kill()
            process.wait()
            raise
    A.sync_dir(backup)


def load_delta(backup, receipt_required):
    base = verify_base(backup)
    final = A.load(backup / FINAL_MANIFEST)
    mapping = A.load(backup / DELTA_MAPPING)
    binding = source_binding(backup)
    A.require(final["original_root"] == base["original_root"], "final/base raw roots differ")
    A.require(final["closed_source"] == mapping["closed_source"] == binding, "final raw/source binding mismatch")
    A.require(mapping["base_manifest_sha256"] == A.digest(backup / BASE_MANIFEST)
              and mapping["base_archive_sha256"] == A.digest(backup / BASE_ARCHIVE)
              and mapping["final_manifest_sha256"] == A.digest(backup / FINAL_MANIFEST),
              "base/final manifest hashes do not match delta mapping")
    A.regular(backup / DELTA_ARCHIVE, mapping["delta_archive_sha256"], mapping["delta_archive_bytes"])
    expected_changes = changes(base["entries"], final["entries"])
    A.require(mapping["paths"] == expected_changes, "delta path mapping is inconsistent")
    old_blobs, final_blobs = blob_index(base["entries"]), blob_index(final["entries"])
    novel = {sha: row for sha, row in final_blobs.items() if sha not in old_blobs}
    A.require(mapping["novel_blobs"] == {sha: row["size"] for sha, row in sorted(novel.items())},
              "delta novel-blob mapping is inconsistent")
    expected_sources = {sha: "C09" if sha in old_blobs else "C10" for sha in sorted(final_blobs)}
    A.require(mapping["final_content_sources"] == expected_sources, "final content source mapping mismatch")
    if receipt_required:
        receipt = A.load(backup / FINAL_RECEIPT)
        A.require(receipt["status"] == "FINAL_RAW_BASE_DELTA_INDEPENDENTLY_RESTORED",
                  "final raw capture is not verified")
        A.require(receipt["closed_source"] == binding and set(receipt["artifacts"]) == set(ARTIFACTS),
                  "final raw receipt binding/artifact mismatch")
        for name, info in receipt["artifacts"].items():
            A.regular(backup / name, info["sha256"], info["bytes"])
    return base, final, mapping, novel


def extract_novel(backup, stage, novel):
    expected, seen = {sha: row["size"] for sha, row in novel.items()}, set()
    with (backup / "logs/raw_C10_delta_restore.log").open("ab") as log:
        process = subprocess.Popen(["zstd", "-q", "-d", "-c", str(backup / DELTA_ARCHIVE)],
                                   stdout=subprocess.PIPE, stderr=log)
        try:
            with tarfile.open(fileobj=process.stdout, mode="r|") as tar:
                for member in tar:
                    A.require(member.isfile() and member.name.startswith("blobs/"), "unexpected delta tar member")
                    sha = member.name[len("blobs/"):]
                    A.require(sha in expected and sha not in seen and member.size == expected[sha],
                              "unknown, duplicate or mis-sized delta blob")
                    source = tar.extractfile(member)
                    h, size = hashlib.sha256(), 0
                    with (stage / sha).open("xb") as output:
                        for data in iter(lambda: source.read(A.BLOCK), b""):
                            output.write(data)
                            h.update(data)
                            size += len(data)
                    A.require(size == expected[sha] and h.hexdigest() == sha, "delta blob SHA mismatch")
                    seen.add(sha)
            while process.stdout.read(A.BLOCK):
                pass
            process.stdout.close()
            A.require(process.wait() == 0 and seen == set(expected), "delta archive incomplete or corrupt")
        except BaseException:
            process.kill()
            process.wait()
            raise


def guarded_path(root, rel, root_identity):
    A.safe_relative(rel)
    s = root.lstat()
    A.require(stat.S_ISDIR(s.st_mode) and (s.st_dev, s.st_ino) == root_identity,
              "fresh restore root identity changed")
    parts = PurePosixPath(rel).parts
    parent = root
    for part in parts[:-1]:
        parent = parent / part
        t = parent.lstat()
        A.require(stat.S_ISDIR(t.st_mode), "non-directory/symlink in fresh restore parent path")
    return root.joinpath(*parts)


def apply_delta(backup, destination, base, final, mapping, novel):
    old, new = indexed(base["entries"]), indexed(final["entries"])
    old_blobs = blob_index(base["entries"])
    changeset = set(mapping["paths"]["added"]) | set(mapping["paths"]["changed"])
    writes = [new[p] for p in sorted(changeset) if new[p]["kind"] == "file"]
    needed = {row["sha256"] for row in writes}
    s = destination.lstat()
    identity = (s.st_dev, s.st_ino)
    with tempfile.TemporaryDirectory(prefix=".raw-C10-apply-", dir=backup) as temporary:
        stage = Path(temporary)
        # Cache before any removal; a new path can reuse content whose old path is removed.
        for sha in sorted(needed & old_blobs.keys()):
            row = old_blobs[sha]
            source = guarded_path(destination, row["path"], identity)
            A.regular(source, sha, row["size"])
            shutil.copyfile(source, stage / sha)
        extract_novel(backup, stage, novel)
        A.require(needed <= {p.name for p in stage.iterdir()}, "missing staged final file content")

        # Only this newly restored tree is writable; restore exact final directory modes last.
        for row in sorted(old.values(), key=lambda e: len(PurePosixPath(e["path"]).parts)):
            if row["kind"] == "directory":
                target = guarded_path(destination, row["path"], identity)
                A.require(stat.S_ISDIR(target.lstat().st_mode), "old directory type changed")
                os.chmod(target, row["mode"] | 0o700)
        remove = set(mapping["paths"]["removed"])
        for path in mapping["paths"]["changed"]:
            if old[path]["kind"] != new[path]["kind"] or old[path]["kind"] != "directory":
                remove.add(path)
        A.require("." not in remove, "refuse deleting the fresh restore root")
        for rel in sorted(remove, key=lambda p: (len(PurePosixPath(p).parts), p), reverse=True):
            row = old[rel]
            target = guarded_path(destination, rel, identity)
            t = target.lstat()
            if row["kind"] == "directory":
                A.require(stat.S_ISDIR(t.st_mode), "old directory type changed before removal")
                target.rmdir()
            elif row["kind"] == "file":
                A.regular(target, row["sha256"], row["size"])
                A.require(stat.S_IMODE(t.st_mode) == row["mode"], "old file mode changed")
                target.unlink()
            else:
                A.require(stat.S_ISLNK(t.st_mode) and os.readlink(target) == row["target"]
                          and stat.S_IMODE(t.st_mode) == row["mode"], "old symlink changed")
                target.unlink()
            A.sync_dir(target.parent)

        directories = [r for r in new.values() if r["kind"] == "directory"]
        for row in sorted(directories, key=lambda e: len(PurePosixPath(e["path"]).parts)):
            target = guarded_path(destination, row["path"], identity)
            if not target.exists():
                target.mkdir(mode=0o700)
            A.require(stat.S_ISDIR(target.lstat().st_mode), "new directory path collision")
        for row in writes:
            target = guarded_path(destination, row["path"], identity)
            with (stage / row["sha256"]).open("rb") as source, target.open("xb") as output:
                shutil.copyfileobj(source, output, A.BLOCK)
                output.flush()
                os.fchmod(output.fileno(), row["mode"])
                os.fsync(output.fileno())
            A.sync_dir(target.parent)
        for rel in sorted(changeset):
            row = new[rel]
            if row["kind"] == "symlink":
                target = guarded_path(destination, rel, identity)
                A.require(not Path(row["target"]).is_absolute(), "absolute new symlink")
                os.symlink(row["target"], target)
                A.sync_dir(target.parent)
        for row in sorted(directories, key=lambda e: len(PurePosixPath(e["path"]).parts), reverse=True):
            target = guarded_path(destination, row["path"], identity)
            os.chmod(target, row["mode"])
            A.sync_dir(target)


def restore_final(backup, destination, receipt_required, verify_name):
    base, final, mapping, novel = load_delta(backup, receipt_required)
    destination = guard_destination(backup, destination, base)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%f")
    # This helper checks only the two C09 raw artifact hashes, not historical source-chain hashes.
    base_receipt = A.restore_raw(backup, destination, "RAW_C10_BASE_VERIFY_" + stamp + ".json")
    apply_delta(backup, destination, base, final, mapping, novel)
    actual = A.scan_raw(destination)
    A.require(actual == final["entries"], "complete final raw type/hash/size/mode/symlink verification failed")
    receipt = {"status": "FINAL_RAW_TREE_VERIFIED", "verified_utc": A.now(),
               "restored_root": str(destination), "closed_source": source_binding(backup),
               "base_manifest_sha256": A.digest(backup / BASE_MANIFEST),
               "base_archive_sha256": A.digest(backup / BASE_ARCHIVE),
               "delta_mapping_sha256": A.digest(backup / DELTA_MAPPING),
               "delta_archive_sha256": A.digest(backup / DELTA_ARCHIVE),
               "final_manifest_sha256": A.digest(backup / FINAL_MANIFEST),
               "base_verified_root": base_receipt["restored_root"],
               "summary": A.raw_summary(actual),
               "scope": "independent C09 base plus C10 delta restore; no original RAW reads"}
    A.write_json(backup / verify_name, receipt)
    return receipt


def capture(raw, backup, destination):
    raw = A.canonical_existing(raw)
    base = verify_base(backup)
    A.require(raw == Path(base["original_root"]) and A.disjoint(raw, backup),
              "RAW must be the original C09 raw root, disjoint from backup")
    destination = guard_destination(backup, destination, base)
    for name in [FINAL_MANIFEST, DELTA_MAPPING, DELTA_ARCHIVE, FINAL_RECEIPT, FINAL_VERIFY]:
        A.require(not (backup / name).exists() and not (backup / name).is_symlink(),
                  "final raw output already exists; inspect prior attempt: " + name)
    A.require(A.digest(Path(__file__).resolve()) == A.digest(backup / HELPER),
              "run the exact helper copied into backup")
    A.sync_file_and_parent(backup / HELPER)
    binding = source_binding(backup)
    entries = A.scan_raw(raw)
    old_blobs, final_blobs = blob_index(base["entries"]), blob_index(entries)
    novel = {sha: row for sha, row in final_blobs.items() if sha not in old_blobs}
    path_changes = changes(base["entries"], entries)
    final = {"schema": 1, "original_root": str(raw), "captured_utc": A.now(),
             "identity": "per-path type, file bytes, size and mode; relative symlink target and mode",
             "closed_source": binding, "summary": A.raw_summary(entries), "entries": entries}
    A.write_json(backup / FINAL_MANIFEST, final)
    write_delta_archive(raw, backup, novel)
    A.require(A.scan_raw(raw) == entries, "RAW changed while capturing final delta")
    mapping = {"schema": 1, "base_manifest_sha256": A.digest(backup / BASE_MANIFEST),
               "base_archive_sha256": A.digest(backup / BASE_ARCHIVE),
               "final_manifest_sha256": A.digest(backup / FINAL_MANIFEST),
               "delta_archive_sha256": A.digest(backup / DELTA_ARCHIVE),
               "delta_archive_bytes": (backup / DELTA_ARCHIVE).stat().st_size,
               "closed_source": binding, "paths": path_changes,
               "novel_blobs": {sha: row["size"] for sha, row in sorted(novel.items())},
               "final_content_sources": {sha: "C09" if sha in old_blobs else "C10" for sha in sorted(final_blobs)}}
    A.write_json(backup / DELTA_MAPPING, mapping)
    verification = restore_final(backup, destination, False, FINAL_VERIFY)
    A.require(A.scan_raw(raw) == entries, "RAW changed before independent final verification completed")
    A.require(source_binding(backup) == binding, "closed source binding changed during raw capture")
    receipt = {"status": "FINAL_RAW_BASE_DELTA_INDEPENDENTLY_RESTORED", "completed_utc": A.now(),
               "closed_source": binding, "raw_snapshot": str(raw), "restored_root": str(destination),
               "summary": final["summary"],
               "changes": {name: len(paths) for name, paths in path_changes.items()},
               "novel_blobs": len(novel), "novel_blob_bytes": sum(r["size"] for r in novel.values()),
               "delta_archive_bytes": mapping["delta_archive_bytes"], "artifacts": artifact_records(backup),
               "independent_verification": verification["status"],
               "scope": "C09 base plus complete final RAW snapshot delta; C09 artifacts preserved unchanged",
               "late_changes": "files written into RAW after this completed capture are outside this snapshot"}
    A.write_json(backup / FINAL_RECEIPT, receipt)
    print(json.dumps(receipt, indent=2), flush=True)


def main():
    global A
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("capture")
    p.add_argument("raw", type=Path)
    p.add_argument("backup", type=Path)
    p.add_argument("new_restore", type=Path)
    p = sub.add_parser("restore")
    p.add_argument("backup", type=Path)
    p.add_argument("new_restore", type=Path)
    args = parser.parse_args()
    backup = args.backup.absolute()
    if not backup.is_dir() or backup.is_symlink() or backup.resolve() != backup:
        raise RuntimeError("BACKUP must be the existing canonical backup directory")
    A = import_admin(backup)
    A.require(shutil.which("zstd"), "zstd executable is required")
    with (backup / "ADMIN_LOCK").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            if args.command == "capture":
                capture(args.raw, backup, args.new_restore)
            else:
                A.require(A.digest(Path(__file__).resolve()) == A.digest(backup / HELPER),
                          "run the exact helper copied into backup")
                stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%f")
                receipt = restore_final(backup, args.new_restore, True, "RAW_FINAL_VERIFY_" + stamp + ".json")
                print(json.dumps(receipt, indent=2), flush=True)
        except BaseException as exc:
            stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%f")
            A.write_json(backup / ("FAILED_raw_final_" + args.command + "_" + stamp + ".json"),
                         {"utc": A.now(), "error_type": type(exc).__name__, "error": str(exc),
                          "scope": "existing user directories are never delta destinations"})
            raise


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print("FINAL RAW DELTA FAILED: " + str(exc), file=sys.stderr)
        sys.exit(1)
