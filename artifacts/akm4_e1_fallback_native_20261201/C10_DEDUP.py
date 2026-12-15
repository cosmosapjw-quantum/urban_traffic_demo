"""Remove one redundant pack only after an independently verified replacement restore.

Filesystem metadata and byte-identity checks only; no scientific computation.
Usage: python3 metroflow_akm4_e1_fallback_native_dedup_20261201.py FINAL_HEAD NEW_BUNDLE_SHA
Prepared for C10 execution. Live preparation inventory: 138 prior heads,
24 prior redirects, 10 active records before creating the new backup, and
27 old non-bundle files. Every runtime inventory must still match exactly.
"""
import argparse
import hashlib
import json
import re
import shutil
from pathlib import Path

BASE = Path("/home/cosmosapjw/research_backups")
OLD = BASE / "metroflow_akm4_e8_service_native_20261201"
NEW = BASE / "metroflow_akm4_e1_fallback_native_20261201"
TARGET = OLD / "metroflow.increment.bundle"
REPLACEMENT = NEW / "metroflow.increment.bundle"
OLD_HEAD = "917250eddca6b6fd99abd7625e609525dabaed86"
OLD_SHA = "5f2fc34c388286ab6d36c65928d3ed0a1a3031a3ec91ff2baece7aa6e32050d1"
OLD_BYTES = 70652105
PREREQUISITE = "1a562195882c1c1d988cd655896d983ce0552df2"
RESEARCH_REF = "refs/heads/research/akm4-foundation-execution-20261130"
PLAN_REF = "refs/heads/planning/akm4-foundation-blockers-20261130"
PLAN_HEAD = "448c2c2984e72378dd79344b715c85f3801795f9"
BASE_BUNDLES = [
    BASE / "metroflow_akm3_k15_terminal_synthesis_20261130/metroflow.bundle",
    BASE / "metroflow_rust_backend_recovery_20261130/metroflow.increment.bundle",
]
CHECKPOINT = BASE / "metroflow_v03_adaptive_rank_20261128/original-v4-25750.bin"
CHECKPOINT_BYTES = 2159987994
CHECKPOINT_SHA = "3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0"
BACKUP_SCRIPT = Path("/home/cosmosapjw/metroflow_akm4_e1_fallback_native_backup_20261201.sh")
DEDUP_SCRIPT = Path("/home/cosmosapjw/metroflow_akm4_e1_fallback_native_dedup_20261201.py")
EXPECTED_PRIOR_HEADS = 138
EXPECTED_RESTORED_HEADS = 158
EXPECTED_PRIOR_REDIRECTS = 24
EXPECTED_ACTIVE_RECORDS = 11  # The observed 10 plus this cycle's verified backup.
EXPECTED_OLD_NONBUNDLE_FILES = 27


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    require(path.is_file() and not path.is_symlink(), f"not a regular non-symlink file: {path}")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def identity(path):
    require(path.is_file() and not path.is_symlink(), f"protected file missing or symlink: {path}")
    stat = path.stat()
    return (stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_mode)


def verify_manifest(path, allowed_root=None, exact_paths=None):
    require(path.is_file() and not path.is_symlink(), f"manifest missing or symlink: {path}")
    entries = {}
    lines = path.read_text().splitlines()
    require(bool(lines), f"empty manifest: {path}")
    for line in lines:
        match = re.fullmatch(r"([0-9a-f]{64}) [ *](.+)", line)
        require(match is not None, f"invalid SHA256SUMS line in {path}: {line!r}")
        expected, name = match.groups()
        recorded = Path(name)
        require(".." not in recorded.parts, f"parent traversal in manifest: {name}")
        candidate = recorded if recorded.is_absolute() else path.parent / recorded
        require(candidate not in entries, f"duplicate manifest entry: {candidate}")
        if allowed_root is not None:
            require(candidate.resolve().is_relative_to(allowed_root.resolve()),
                    f"manifest path outside backup: {candidate}")
        if exact_paths is not None:
            require(candidate in exact_paths, f"unexpected protected manifest path: {candidate}")
        require(digest(candidate) == expected, f"manifest hash mismatch: {candidate}")
        entries[candidate] = expected
    if exact_paths is not None:
        require(set(entries) == exact_paths, f"incomplete protected manifest: {path}")
    return entries


def atomic_json(path, value):
    temporary = path.with_name(path.name + ".e1_fallback_native_tmp_20261201")
    with temporary.open("x") as stream:
        stream.write(json.dumps(value, indent=2) + "\n")
    temporary.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("final_head", metavar="FINAL_HEAD")
    parser.add_argument("new_bundle_sha", metavar="NEW_BUNDLE_SHA")
    args = parser.parse_args()
    if re.fullmatch(r"[0-9a-fA-F]{40}", args.final_head) is None:
        parser.error("FINAL_HEAD must contain exactly 40 hexadecimal characters")
    if re.fullmatch(r"[0-9a-fA-F]{64}", args.new_bundle_sha) is None:
        parser.error("NEW_BUNDLE_SHA must contain exactly 64 hexadecimal characters")
    head, new_sha = args.final_head.lower(), args.new_bundle_sha.lower()

    require(Path(__file__).resolve() == DEDUP_SCRIPT, "unexpected dedup script identity")
    require(OLD.is_dir() and not OLD.is_symlink(), "old backup directory missing or symlink")
    require(NEW.is_dir() and not NEW.is_symlink(), "replacement backup missing or symlink")
    require(TARGET.stat().st_size == OLD_BYTES, "old pack byte count mismatch")
    require(digest(TARGET) == OLD_SHA, "old pack hash mismatch")
    require(digest(REPLACEMENT) == new_sha, "replacement pack hash mismatch")

    manifest = verify_manifest(NEW / "SHA256SUMS", allowed_root=NEW)
    required_names = {
        "metroflow.increment.bundle", "metroflow", "metroflow-akm3-k06", "metroflow-akm4-e1",
        "HEAD.txt", "BASELINE_HEAD.txt", "DEPENDENCIES.json", "SOURCE_BINARY_SHA256SUM",
        "RESTORE_VERIFY.log", "RESTORED_HEADS.txt", "STAGE_PUSH_RECEIPTS.tsv",
        "BASE_SHA256SUM", "BASE_VERIFY.log", "BUNDLE_HEADS.txt",
        "BACKUP_SCRIPT.sh", "C10_DISPOSITION.json", "R01_INPUT_PINS.txt", "PLAN_PINS.txt",
        "C10_PINS.txt", "K06_RESTORE_AUDIT.json", "K06_RESTORE_COVERAGE.json",
        "E1_RESTORE_MATRIX.json",
    }
    require({NEW / name for name in required_names} <= set(manifest),
            "replacement manifest omits required restore evidence")
    require(manifest[REPLACEMENT] == new_sha, "manifest replacement SHA differs from CLI")
    require(digest(BACKUP_SCRIPT) == manifest[NEW / "BACKUP_SCRIPT.sh"],
            "backup script differs from the verified backup copy")
    prior = json.loads((OLD / "DEPENDENCIES.json").read_text())
    current = json.loads((NEW / "DEPENDENCIES.json").read_text())
    require(prior["head"] == OLD_HEAD and prior["bundle_sha256"] == OLD_SHA
            and prior["bundle_bytes"] == OLD_BYTES and prior["restore_verified"] is True,
            "old dependency identity mismatch")
    require((NEW / "HEAD.txt").read_text().strip() == head, "new HEAD.txt mismatch")
    require((NEW / "BASELINE_HEAD.txt").read_text().strip() == OLD_HEAD,
            "new baseline text mismatch")
    require(current["head"] == head and current["bundle_sha256"] == new_sha
            and current["baseline_head"] == OLD_HEAD,
            "new dependency identity mismatch")
    require(current["bundle"] == REPLACEMENT.name and current["restore_verified"] is True
            and current["bundle_bytes"] == REPLACEMENT.stat().st_size,
            "replacement restore or byte count is not verified")
    require(current["prerequisite_head"] == prior["prerequisite_head"] == PREREQUISITE,
            "replacement prerequisite changed")
    require(current["branch"] == prior["branch"] == RESEARCH_REF.removeprefix("refs/heads/"),
            "replacement branch changed")
    require(current["previous_backup_metadata_and_unique_binaries"] == str(OLD),
            "prior unique binaries and metadata dependency missing")
    require(current["preserved_binaries"] == ["metroflow", "metroflow-akm3-k06", "metroflow-akm4-e1"],
            "new preserved binary set differs from the three required binaries")
    restore_lines = (NEW / "RESTORE_VERIFY.log").read_text().splitlines()
    required_restore_lines = {
        "RESTORE_PASS " + head,
        "TREE_MATCH 158 heads",
        "PIN_FILE_MATCH R01_INPUT_PINS.txt count=9",
        "PIN_FILE_MATCH PLAN_PINS.txt count=16",
        "K06_RECEIPT_RESTORE_BYTE_MATCH",
        "K06_RECEIPT_COVERAGE_RESTORE_BYTE_MATCH",
        "E1_AFFINE_REFINE_MATRIX_RESTORE_BYTE_MATCH workers=4 max_level=4",
    }
    require(required_restore_lines <= set(restore_lines), "required exact restore records missing")
    restored_inputs = [
        "artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json",
        "artifacts/akm2_g06_service_certificate_20261129/C07_service.json",
        "artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json",
        "artifacts/akm3_k06_timetable_20261129/C07_matrix.json",
    ]
    require({f"K06_INPUT_RESTORED {OLD_HEAD} {p}" for p in restored_inputs} <= set(restore_lines),
            "explicit baseline-input restoration records missing")

    prior_heads = prior["prior_heads_restored"] + [prior["head"]]
    require(len(prior_heads) == len(set(prior_heads)) == EXPECTED_PRIOR_HEADS,
            "prior tree set is not 138")
    restored_lines = (NEW / "RESTORED_HEADS.txt").read_text().splitlines()
    require(all(re.fullmatch(r"[0-9a-f]{40}", h) for h in restored_lines),
            "invalid restored revision")
    restored = set(restored_lines)
    require(len(restored_lines) == len(restored) == EXPECTED_RESTORED_HEADS,
            "restore set is not 158 unique trees")
    require(current["restored_tree_count"] == EXPECTED_RESTORED_HEADS,
            "new dependency restored-tree count mismatch")
    receipts = [line.split() for line in (NEW / "STAGE_PUSH_RECEIPTS.tsv").read_text().splitlines()]
    stages = [f"R{i}" for i in range(1, 11)] + [f"C{i}" for i in range(1, 11)]
    require(len(receipts) == 20 and all(len(row) == 2 for row in receipts),
            "stage receipt must contain exactly 20 pairs")
    require([row[0] for row in receipts] == stages, "stage receipt order mismatch")
    stage_heads = [row[1] for row in receipts]
    require(all(re.fullmatch(r"[0-9a-f]{40}", h) for h in stage_heads),
            "invalid stage SHA")
    require(len(set(stage_heads)) == 20 and stage_heads[-1] == head,
            "stage SHAs must be unique and end at final HEAD")
    require(not set(prior_heads).intersection(stage_heads), "new stages overlap prior restore")
    require(restored == set(prior_heads).union(stage_heads), "restore omits or adds stage trees")
    require(len(current["prior_heads_restored"]) == EXPECTED_RESTORED_HEADS - 1
            and set(current["prior_heads_restored"]) == restored - {head},
            "new dependency prior-head set differs from restored trees")
    bundle_heads = [line.split() for line in (NEW / "BUNDLE_HEADS.txt").read_text().splitlines()]
    require(len(bundle_heads) == 2 and all(len(row) == 2 for row in bundle_heads),
            "bundle must advertise exactly two refs")
    require({ref: revision for revision, ref in bundle_heads}
            == {RESEARCH_REF: head, PLAN_REF: PLAN_HEAD}, "bundle ref identity mismatch")

    expected_bases = [str(p) for p in BASE_BUNDLES]
    require(prior["required_base_bundles"] == current["required_base_bundles"] == expected_bases,
            "required two base bundles changed")
    require((NEW / "BASE_SHA256SUM").read_bytes() == (OLD / "BASE_SHA256SUM").read_bytes(),
            "base checksum authority changed")
    verify_manifest(NEW / "BASE_SHA256SUM", exact_paths=set(BASE_BUNDLES))
    checkpoints = current["required_original_checkpoints"]
    require(checkpoints == prior["required_original_checkpoints"] and len(checkpoints) == 1,
            "original checkpoint dependency changed")
    checkpoint = checkpoints[0]
    require(checkpoint["path"] == str(CHECKPOINT)
            and checkpoint["bytes"] == CHECKPOINT_BYTES
            and checkpoint["sha256"] == CHECKPOINT_SHA,
            "original checkpoint identity differs from the pinned original")
    require(CHECKPOINT.stat().st_size == CHECKPOINT_BYTES
            and digest(CHECKPOINT) == CHECKPOINT_SHA, "original checkpoint byte mismatch")
    protected = {p: identity(p) for p in BASE_BUNDLES + [CHECKPOINT]}

    redirects, active_records = [], 0
    for directory in sorted(BASE.glob("metroflow_*")):
        if not directory.is_dir():
            continue
        redirect = directory / "SUPERSEDED.json"
        value = json.loads(redirect.read_text()) if redirect.is_file() else None
        superseded = value is not None and str(value.get("status", "")).startswith("SUPERSEDED")
        if value is not None and value.get("replacement_bundle") == str(TARGET):
            require(superseded and not redirect.is_symlink(), f"invalid redirect: {redirect}")
            require(value["replacement_bundle_sha256"] == OLD_SHA
                    and value["replacement_restore_verified"] is True,
                    f"redirect old identity mismatch: {redirect}")
            redirects.append((redirect, value))
        if not superseded:
            for name in ("DEPENDENCIES.json", "DELTA_DEPENDENCIES.json"):
                metadata = directory / name
                if metadata.is_file():
                    active_records += 1
                    data = json.loads(metadata.read_text())
                    if directory != OLD:
                        encoded = json.dumps(data)
                        require(str(TARGET) not in encoded and OLD_SHA not in encoded,
                                f"external active dependency on old pack: {metadata}")
    require(len(redirects) == EXPECTED_PRIOR_REDIRECTS, "expected exactly 24 prior redirects")
    require(active_records == EXPECTED_ACTIVE_RECORDS, "expected exactly 11 active dependency records")
    new_redirect = OLD / "SUPERSEDED.json"
    require(not new_redirect.exists() and not new_redirect.is_symlink(),
            "old backup is already superseded or has a redirect symlink")
    snapshots = [path.with_name("SUPERSEDED.pre_e1_fallback_native_20261201.json")
                 for path, _ in redirects]
    for path in snapshots + [NEW / "DEDUP_RECEIPT.json", NEW / "DEDUP_SCRIPT.py",
                             NEW / "CLEANUP_SHA256SUMS"]:
        require(not path.exists() and not path.is_symlink(),
                f"cleanup output already exists: {path}")
    for path in [p for p, _ in redirects] + [new_redirect, NEW / "DEDUP_RECEIPT.json"]:
        temporary = path.with_name(path.name + ".e1_fallback_native_tmp_20261201")
        require(not temporary.exists() and not temporary.is_symlink(),
                f"atomic-write temporary already exists: {path}")
    retained_paths = [p for p in OLD.iterdir() if p != TARGET]
    require(len(retained_paths) == EXPECTED_OLD_NONBUNDLE_FILES,
            "expected all 27 old non-bundle files; stop on inventory drift")
    retained = {p.name: digest(p) for p in retained_paths}
    redirect_hashes = {path: digest(path) for path, _ in redirects}

    # All deletion gates above are read-only. Snapshot EVERY old redirect before
    # the first redirect mutation. Exclusive creation prevents snapshot overwrite.
    for (path, _), snapshot in zip(redirects, snapshots):
        require(digest(path) == redirect_hashes[path], f"redirect changed before snapshot: {path}")
        with path.open("rb") as source, snapshot.open("xb") as output:
            shutil.copyfileobj(source, output)
        require(digest(snapshot) == redirect_hashes[path], f"redirect snapshot mismatch: {snapshot}")
    for path, value in redirects:
        require(digest(path) == redirect_hashes[path], f"redirect changed before update: {path}")
        value.update(replacement_bundle=str(REPLACEMENT), replacement_bundle_sha256=new_sha,
                     replacement_restore_verified=True)
        atomic_json(path, value)
    atomic_json(new_redirect, dict(
        status="SUPERSEDED_BY_VERIFIED_CONSOLIDATED_INCREMENT",
        exact_old_head=prior["head"], old_bundle_sha256=OLD_SHA, old_bundle_bytes=OLD_BYTES,
        replacement_bundle=str(REPLACEMENT), replacement_bundle_sha256=new_sha,
        replacement_restore_verified=True, required_bases_retained=True,
        unique_binaries_retained=True, old_pack_byte_identity_preserved=False,
    ))
    all_redirects = [p for p, _ in redirects] + [new_redirect]
    require(len(all_redirects) == 25, "expected exactly 25 updated redirects")
    for path in all_redirects:
        value = json.loads(path.read_text())
        require(value["replacement_bundle"] == str(REPLACEMENT)
                and value["replacement_bundle_sha256"] == new_sha
                and value["replacement_restore_verified"] is True,
                f"updated redirect identity mismatch: {path}")
    require(digest(TARGET) == OLD_SHA and digest(REPLACEMENT) == new_sha,
            "last pack identity check failed")
    # The sole deletion: this exact, verified redundant pack. No recursive removal.
    TARGET.unlink()
    require(not TARGET.exists(), "redundant pack still exists")
    for name, expected in retained.items():
        require(digest(OLD / name) == expected, f"old retained file changed: {name}")
    for path, before in protected.items():
        require(identity(path) == before, f"protected base or checkpoint changed: {path}")

    receipt = dict(
        status="VERIFIED_REDUNDANT_PACK_REMOVED", deleted=True,
        target=str(TARGET), target_sha256=OLD_SHA, removed_pack_bytes=OLD_BYTES,
        replacement_bundle=str(REPLACEMENT), replacement_sha256=new_sha,
        replacement_head=head, replacement_restore_verified=True,
        restored_head_trees=EXPECTED_RESTORED_HEADS, redirects_updated=len(all_redirects),
        prior_redirect_snapshots=len(snapshots),
        active_dependency_records_checked=active_records, external_active_dependencies=0,
        required_bases_preserved=True, original_checkpoint_preserved=True,
        unique_prior_binaries_and_metadata_preserved=True,
        old_nonbundle_files_preserved=EXPECTED_OLD_NONBUNDLE_FILES,
    )
    atomic_json(NEW / "DEDUP_RECEIPT.json", receipt)
    shutil.copyfile(BACKUP_SCRIPT, NEW / "BACKUP_SCRIPT.sh")
    shutil.copyfile(DEDUP_SCRIPT, NEW / "DEDUP_SCRIPT.py")
    verify_manifest(NEW / "SHA256SUMS", allowed_root=NEW)
    manifest_paths = [
        NEW / "DEPENDENCIES.json", NEW / "DEDUP_RECEIPT.json",
        NEW / "BACKUP_SCRIPT.sh", NEW / "DEDUP_SCRIPT.py",
    ] + all_redirects + snapshots
    require(len(manifest_paths) == len(set(manifest_paths)) == 53,
            "cleanup manifest must contain exactly 53 distinct files")
    with (NEW / "CLEANUP_SHA256SUMS").open("x") as stream:
        stream.write("".join(f"{digest(p)}  {p}\n" for p in manifest_paths))
    verify_manifest(NEW / "CLEANUP_SHA256SUMS", exact_paths=set(manifest_paths))
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
