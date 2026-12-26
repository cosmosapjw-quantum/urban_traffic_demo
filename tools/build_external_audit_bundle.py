#!/usr/bin/env python3
"""Build an integrity-checked Metroflow audit archive with normalized ZIP layout."""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
import platform
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from datetime import UTC, date, datetime
from pathlib import Path, PurePosixPath
from typing import Any, Sequence


REPO_ROOT = Path(__file__).resolve().parents[1]
AUDIT_RELATIVE = Path("docs/audit/metroflow_external_audit_20260711")
DEFAULT_AUDIT_DATE = "2026-07-11"
DEFAULT_ADMIT_THRESHOLD_BYTES = 64 * 1024 * 1024
_CACHE_INDEX_NAME = ".external_audit_cache_index.json"

_MARKDOWN_INLINE_LINK = re.compile(
    r"(?P<open>!?\[[^\]\n]*\]\()"
    r"(?P<destination><[^>\n]+>|[^)\s\n]+)"
    r"(?P<close>(?:[ \t]+(?:\"[^\"\n]*\"|'[^'\n]*'|\([^)]*\)))?[ \t]*\))"
)
_URI_SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")


def _run(
    args: Sequence[str],
    *,
    cwd: Path,
    check: bool = True,
    input_text: str | None = None,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        list(args),
        cwd=cwd,
        check=check,
        input=input_text,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )


def _git(repo_root: Path, *args: str, check: bool = True) -> str:
    return _run(("git", *args), cwd=repo_root, check=check).stdout.strip()


def _git_bytes(repo_root: Path, *args: str) -> bytes:
    process = subprocess.run(
        ("git", *args),
        cwd=repo_root,
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    return process.stdout


def _parse_audit_date(value: str) -> date:
    try:
        parsed = date.fromisoformat(value)
    except ValueError as exc:
        raise ValueError("audit_date must use canonical YYYY-MM-DD format") from exc
    if parsed.isoformat() != value:
        raise ValueError("audit_date must use canonical YYYY-MM-DD format")
    return parsed


def _sha256_bytes(content: bytes) -> str:
    return hashlib.sha256(content).hexdigest()


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def _sha256_stream(stream: Any) -> tuple[int, str]:
    digest = hashlib.sha256()
    total = 0
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        digest.update(block)
        total += len(block)
    return total, digest.hexdigest()


def _canonical_json(value: Any) -> bytes:
    return (
        json.dumps(
            value,
            allow_nan=False,
            ensure_ascii=False,
            separators=(",", ":"),
            sort_keys=True,
        )
        + "\n"
    ).encode("utf-8")


def _atomic_write_bytes(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = path.parent / f".{path.name}.tmp-{os.getpid()}"
    try:
        tmp_path.write_bytes(data)
        with tmp_path.open("rb") as stream:
            os.fsync(stream.fileno())
        os.replace(tmp_path, path)
    finally:
        tmp_path.unlink(missing_ok=True)


def _check_disk_admission(estimated_peak_bytes: int, *, cwd: Path, threshold_bytes: int) -> None:
    if estimated_peak_bytes < threshold_bytes:
        return
    storage = Path.home() / ".local" / "bin" / "research-storage"
    if not storage.is_file():
        return
    proc = _run((str(storage), "admit", str(estimated_peak_bytes)), cwd=cwd, check=False)
    if proc.returncode != 0:
        raise RuntimeError(
            f"disk admission deferred (rc={proc.returncode}, peak={estimated_peak_bytes} B): "
            f"{proc.stdout.strip()}"
        )


def _estimated_tracked_bytes(repo_root: Path, commit: str, tracked_paths: Sequence[str]) -> int:
    total = 0
    raw = _git_bytes(repo_root, "ls-tree", "-rlz", "--full-tree", commit)
    for record in raw.split(b"\0"):
        if not record:
            continue
        header, sep, _ = record.partition(b"\t")
        if not sep:
            continue
        fields = header.split()
        if len(fields) == 4 and fields[3].isdigit():
            total += int(fields[3])
    return total if total > 0 else len(tracked_paths) * 1024


def _compute_bundle_cache_keys(
    *,
    repo_root: Path,
    commit: str,
    refs_text: str,
    status_text: str,
    allow_dirty: bool,
    audit_relative: Path,
    audit_date_iso: str,
    tool_versions: dict[str, str],
) -> tuple[str, str]:
    dirty_sha = ""
    if status_text and allow_dirty:
        diff_bytes = _git_bytes(repo_root, "diff", "HEAD")
        dirty_sha = _sha256_bytes(status_text.encode("utf-8") + b"\0" + diff_bytes)
    lock_path = repo_root / "Cargo.lock"
    cargo_lock_sha = _sha256(lock_path) if lock_path.is_file() else ""
    content_payload = {
        "allow_dirty": bool(allow_dirty),
        "audit_relative": audit_relative.as_posix(),
        "builder_sha256": _sha256(Path(__file__).resolve()),
        "cargo_lock_sha256": cargo_lock_sha,
        "dirty_diff_sha256": dirty_sha,
        "packaged_commit": commit,
        "refs_sha256": _sha256_bytes(refs_text.encode("utf-8")),
        "schema": "metroflow.external-audit-cache-key.v1",
        "tools": tool_versions,
    }
    content_key = _sha256_bytes(_canonical_json(content_payload))
    target_key = _sha256_bytes(f"{content_key}:{audit_date_iso}".encode("utf-8"))
    return content_key, target_key


def _load_cache_index(output_dir: Path) -> dict[str, Any]:
    path = output_dir / _CACHE_INDEX_NAME
    if not path.is_file():
        return {"entries": {}, "schema": "metroflow.external-audit-cache-index.v1"}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError, UnicodeDecodeError):
        return {"entries": {}, "schema": "metroflow.external-audit-cache-index.v1"}
    if not isinstance(data, dict) or not isinstance(data.get("entries"), dict):
        return {"entries": {}, "schema": "metroflow.external-audit-cache-index.v1"}
    return data


def _read_verified_sidecar(zip_path: Path, digest_path: Path) -> str | None:
    if not zip_path.is_file() or not digest_path.is_file():
        return None
    try:
        sidecar = digest_path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None
    parts = sidecar.strip().split()
    if len(parts) != 2 or len(parts[0]) != 64 or parts[1] != zip_path.name:
        return None
    try:
        observed = _sha256(zip_path)
    except OSError:
        return None
    return observed if observed == parts[0] else None


def _write_text(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content.rstrip() + "\n", encoding="utf-8")


def _command_version(command: Sequence[str], *, cwd: Path) -> str:
    try:
        return _run(command, cwd=cwd, check=False).stdout.strip()
    except OSError as exc:
        return f"unavailable: {exc}"


def _validate_symlink_target(link_path: str, raw_target: bytes) -> str:
    if not raw_target or b"\x00" in raw_target:
        raise RuntimeError(f"invalid empty or NUL symlink target at {link_path!r}")
    try:
        target = raw_target.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise RuntimeError(f"non-UTF-8 symlink target at {link_path!r}") from exc
    if "\n" in target or "\r" in target or "\\" in target:
        raise RuntimeError(f"unsafe symlink target characters at {link_path!r}: {target!r}")
    if target.startswith("/"):
        raise RuntimeError(f"absolute symlink target escapes repository at {link_path!r}: {target!r}")
    parts: list[str] = list(PurePosixPath(link_path).parent.parts)
    for seg in target.split("/"):
        if not seg or seg == ".":
            continue
        if seg == "..":
            if not parts:
                raise RuntimeError(f"relative symlink target escapes repository root at {link_path!r}: {target!r}")
            parts.pop()
        else:
            parts.append(seg)
    return target


def _tracked_entries(repo_root: Path, commit: str) -> tuple[tuple[str, str, str], ...]:
    raw = _git_bytes(repo_root, "ls-tree", "-rz", "--full-tree", commit)
    entries: list[tuple[str, str, str]] = []
    seen: set[str] = set()
    for record in raw.split(b"\0"):
        if not record:
            continue
        header, separator, encoded = record.partition(b"\t")
        if not separator:
            raise RuntimeError("unable to parse git tree entry")
        fields = header.split()
        if len(fields) != 3:
            raise RuntimeError("unable to parse git tree entry header")
        mode_b, object_type, oid_b = fields
        if mode_b == b"160000" or object_type == b"commit":
            raise RuntimeError("gitlink (160000 submodule) entries are rejected by audit packaging")
        if mode_b not in {b"100644", b"100755", b"120000"} or object_type != b"blob":
            raise RuntimeError(
                f"unsupported git tree entry mode/type: {mode_b!r}/{object_type!r}"
            )
        try:
            value = encoded.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise RuntimeError("tracked paths must be valid UTF-8 for audit packaging") from exc
        _validate_checksum_path(value)
        if value in seen:
            raise RuntimeError(f"duplicate tracked path in tree: {value!r}")
        seen.add(value)
        entries.append((value, mode_b.decode("ascii"), oid_b.decode("ascii")))
    return tuple(entries)


def _tracked_paths(repo_root: Path, commit: str) -> tuple[str, ...]:
    return tuple(path for path, _, _ in _tracked_entries(repo_root, commit))


def _read_git_blobs_batch(
    repo_root: Path,
    entries: Sequence[tuple[str, str, str]],
) -> dict[str, bytes]:
    if not entries:
        return {}
    proc = subprocess.Popen(
        ("git", "cat-file", "--batch"),
        cwd=repo_root,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    assert proc.stdin is not None and proc.stdout is not None and proc.stderr is not None
    blobs: dict[str, bytes] = {}
    unique_oids = list(dict.fromkeys(oid for _, _, oid in entries))
    try:
        for oid in unique_oids:
            proc.stdin.write(f"{oid}\n".encode("ascii"))
            proc.stdin.flush()
            header = proc.stdout.readline()
            if not header:
                raise RuntimeError(f"git cat-file --batch ended early at {oid}")
            parts = header.decode("ascii").strip().split()
            if len(parts) != 3 or parts[0] != oid or parts[1] != "blob":
                raise RuntimeError(f"unexpected git cat-file header for {oid}: {header!r}")
            size = int(parts[2])
            data = proc.stdout.read(size)
            if len(data) != size:
                raise RuntimeError(f"short git blob read for {oid}: {len(data)} != {size}")
            lf = proc.stdout.read(1)
            if lf != b"\n":
                raise RuntimeError(f"missing LF delimiter after git blob {oid}")
            blobs[oid] = data
        proc.stdin.close()
        stderr_out = proc.stderr.read().decode("utf-8", errors="replace").strip()
        rc = proc.wait()
        if rc != 0:
            raise RuntimeError(f"git cat-file --batch failed rc={rc}: {stderr_out}")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
    return blobs


def _validate_checksum_path(value: str) -> None:
    if not value or "\n" in value or "\r" in value or "\\" in value:
        raise RuntimeError(
            "audit package paths must be non-empty and contain no newline, carriage return, "
            "or backslash"
        )
    path = PurePosixPath(value)
    if path.is_absolute() or ".." in path.parts:
        raise RuntimeError(f"unsafe audit package path: {value!r}")


def _local_markdown_target(destination: str) -> tuple[PurePosixPath, str, str] | None:
    """Return a safe package-local Markdown target and its textual components."""

    wrapped = destination.startswith("<") and destination.endswith(">")
    raw = destination[1:-1] if wrapped else destination
    if not raw or raw.startswith(("#", "?", "//")) or _URI_SCHEME.match(raw):
        return None
    if raw.startswith("/"):
        raise RuntimeError(f"absolute Markdown link is not portable in audit package: {raw!r}")

    split_at = len(raw)
    for separator in ("?", "#"):
        position = raw.find(separator)
        if position >= 0:
            split_at = min(split_at, position)
    path_text = raw[:split_at]
    suffix = raw[split_at:]
    _validate_checksum_path(path_text)
    return PurePosixPath(path_text), suffix, "angle" if wrapped else "plain"


def _rewrite_audit_entrypoint(markdown: str) -> str:
    """Rebase package-local links from the source audit directory to reports/."""

    def replace(match: re.Match[str]) -> str:
        destination = match.group("destination")
        target = _local_markdown_target(destination)
        if target is None:
            return match.group(0)
        path, suffix, style = target
        rewritten = f"reports/{path.as_posix()}{suffix}"
        if style == "angle":
            rewritten = f"<{rewritten}>"
        return f"{match.group('open')}{rewritten}{match.group('close')}"

    return _MARKDOWN_INLINE_LINK.sub(replace, markdown)


def _verify_packaged_entrypoint_links(
    archive: zipfile.ZipFile,
    *,
    names: set[str],
    prefix: str,
) -> None:
    entrypoint_relative = PurePosixPath("AUDIT_START_HERE.md")
    entrypoint_member = f"{prefix}{entrypoint_relative.as_posix()}"
    if entrypoint_member not in names:
        raise RuntimeError("ZIP is missing AUDIT_START_HERE.md")
    markdown = archive.read(entrypoint_member).decode("utf-8")
    for match in _MARKDOWN_INLINE_LINK.finditer(markdown):
        target = _local_markdown_target(match.group("destination"))
        if target is None:
            continue
        path, _, _ = target
        relative = entrypoint_relative.parent / path
        member = f"{prefix}{relative.as_posix()}"
        if member not in names:
            raise RuntimeError(
                "AUDIT_START_HERE.md references missing package member: "
                f"{relative.as_posix()}"
            )


def _extract_git_entries(
    snapshot_root: Path,
    *,
    entries: Sequence[tuple[str, str, str]],
    blobs: dict[str, bytes],
) -> tuple[dict[str, str], dict[str, str]]:
    """Populate regular files only on disk (never dereferencing symlinks); return (sha256_map, mode_map)."""
    snapshot_root.mkdir(parents=True, exist_ok=True)
    hashes: dict[str, str] = {}
    modes: dict[str, str] = {}
    for rel_path, mode, oid in entries:
        data = blobs[oid]
        if mode == "120000":
            _validate_symlink_target(rel_path, data)
            hashes[rel_path] = _sha256_bytes(data)
            modes[rel_path] = mode
            continue
        dest = snapshot_root / rel_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        posix_mode = 0o755 if mode == "100755" else 0o644
        os.chmod(dest, posix_mode)
        hashes[rel_path] = _sha256_bytes(data)
        modes[rel_path] = mode
    return hashes, modes


def _zip_datetime(commit_epoch: int) -> tuple[int, int, int, int, int, int]:
    value = datetime.fromtimestamp(commit_epoch, tz=UTC)
    if value.year < 1980:
        value = datetime(1980, 1, 1, tzinfo=UTC)
    return value.year, value.month, value.day, value.hour, value.minute, value.second


def _package_files(package_root: Path) -> list[Path]:
    return sorted(
        item for item in package_root.rglob("*") if item.is_file() and not item.is_symlink()
    )


def _normalized_regular_mode(path: Path, tracked_mode: str | None) -> int:
    if tracked_mode == "100755":
        return 0o100755
    if tracked_mode == "100644":
        return 0o100644
    st_mode = stat.S_IMODE(path.lstat().st_mode)
    # Explicitly strip group/other write bits (guarantee 0 world-writable files).
    return 0o100000 | (st_mode & 0o755)


def _write_normalized_zip(
    source_root: Path,
    output: Path,
    commit_epoch: int,
    *,
    symlink_entries: dict[str, bytes] | None = None,
    tracked_modes: dict[str, str] | None = None,
) -> None:
    timestamp = _zip_datetime(commit_epoch)
    symlinks = symlink_entries or {}
    modes = tracked_modes or {}
    pkg_prefix = source_root.name
    # Collect unified sorted list of (zip_rel_path, kind, payload)
    items: list[tuple[str, str, Path | bytes]] = []
    for path in _package_files(source_root):
        rel = path.relative_to(source_root.parent).as_posix()
        _validate_checksum_path(rel)
        items.append((rel, "file", path))
    for repo_rel, target_bytes in symlinks.items():
        rel = f"{pkg_prefix}/repository/{repo_rel}"
        _validate_checksum_path(rel)
        items.append((rel, "symlink", target_bytes))
    items.sort(key=lambda row: row[0])

    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(
        output,
        mode="w",
        compression=zipfile.ZIP_DEFLATED,
        compresslevel=9,
    ) as archive:
        for rel, kind, payload in items:
            info = zipfile.ZipInfo(rel, date_time=timestamp)
            info.create_system = 3
            if kind == "symlink":
                assert isinstance(payload, bytes)
                info.compress_type = zipfile.ZIP_STORED
                info.external_attr = 0o120777 << 16
                archive.writestr(info, payload)
            else:
                assert isinstance(payload, Path)
                repo_prefix = f"{pkg_prefix}/repository/"
                t_mode = modes.get(rel.removeprefix(repo_prefix)) if rel.startswith(repo_prefix) else None
                info.compress_type = zipfile.ZIP_DEFLATED
                info.external_attr = _normalized_regular_mode(payload, t_mode) << 16
                with payload.open("rb") as src, archive.open(info, mode="w") as dst:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)


def _inventory(
    snapshot_root: Path,
    *,
    repo_root: Path,
    tracked_paths: Sequence[str],
    ref_tips: Sequence[str],
    symlink_count: int = 0,
) -> dict[str, int]:
    def count(pattern: str, root: Path) -> int:
        if not root.exists():
            return 0
        return sum(1 for item in root.rglob(pattern) if item.is_file() and not item.is_symlink())

    return {
        "tracked_file_count": len(tracked_paths),
        "tracked_symlink_count": symlink_count,
        "python_source_file_count": count("*.py", snapshot_root / "src"),
        "python_test_file_count": count("test_*.py", snapshot_root / "tests"),
        "rust_source_file_count": count("*.rs", snapshot_root / "crates"),
        "commit_count_all_refs": int(
            _git(repo_root, "rev-list", "--count", *sorted(set(ref_tips)))
        ),
    }


def _write_checksums(
    package_root: Path,
    *,
    symlink_entries: dict[str, bytes] | None = None,
) -> None:
    symlinks = symlink_entries or {}
    pairs: list[tuple[str, str]] = []
    for path in _package_files(package_root):
        if path == package_root / "SHA256SUMS":
            continue
        relative = path.relative_to(package_root).as_posix()
        _validate_checksum_path(relative)
        pairs.append((relative, _sha256(path)))
    for repo_rel, target_bytes in symlinks.items():
        relative = f"repository/{repo_rel}"
        _validate_checksum_path(relative)
        pairs.append((relative, _sha256_bytes(target_bytes)))
    pairs.sort(key=lambda row: row[0])
    entries = [f"{digest}  {relative}" for relative, digest in pairs]
    _write_text(package_root / "SHA256SUMS", "\n".join(entries))


def _verify_zip_integrity(
    zip_path: Path,
    *,
    package_name: str,
    expected_commit: str,
) -> None:
    prefix = f"{package_name}/"
    checksum_member = f"{prefix}SHA256SUMS"
    with zipfile.ZipFile(zip_path) as archive:
        bad_member = archive.testzip()
        if bad_member is not None:
            raise RuntimeError(f"ZIP CRC check failed at {bad_member}")
        infos = [info for info in archive.infolist() if not info.is_dir()]
        raw_names = [info.filename for info in infos]
        if len(raw_names) != len(set(raw_names)):
            raise RuntimeError("ZIP contains duplicate member names")
        names = set(raw_names)
        info_by_name = {info.filename: info for info in infos}
        for info in infos:
            name = info.filename
            if not name.startswith(prefix):
                raise RuntimeError(f"ZIP member escapes package root: {name}")
            _validate_checksum_path(name)
            unix_mode = (info.external_attr >> 16) & 0xFFFF
            if stat.S_ISLNK(unix_mode):
                if info.compress_type != zipfile.ZIP_STORED:
                    raise RuntimeError(f"ZIP symlink must use ZIP_STORED: {name}")
                rel_in_repo = name.removeprefix(f"{prefix}repository/")
                _validate_symlink_target(rel_in_repo, archive.read(name))
            else:
                if (unix_mode & 0o002) != 0:
                    raise RuntimeError(f"ZIP regular file is world-writable: {name} mode={oct(unix_mode)}")
        _verify_packaged_entrypoint_links(
            archive,
            names=names,
            prefix=prefix,
        )
        modes_member = f"{prefix}provenance/tracked-files-modes.json"
        if modes_member in names:
            mode_map = json.loads(archive.read(modes_member))
            for repo_rel, expected_mode in mode_map.items():
                member = f"{prefix}repository/{repo_rel}"
                if member not in info_by_name:
                    raise RuntimeError(f"mode map references missing member: {repo_rel}")
                m_info = info_by_name[member]
                umode = (m_info.external_attr >> 16) & 0xFFFF
                if expected_mode == "120000":
                    if not stat.S_ISLNK(umode) or m_info.compress_type != zipfile.ZIP_STORED:
                        raise RuntimeError(f"symlink mode/compression mismatch: {repo_rel}")
                elif expected_mode == "100755":
                    if stat.S_ISLNK(umode) or (umode & 0o777) != 0o755:
                        raise RuntimeError(f"executable mode mismatch: {repo_rel} got {oct(umode)}")
                elif expected_mode == "100644":
                    if stat.S_ISLNK(umode) or (umode & 0o777) != 0o644:
                        raise RuntimeError(f"regular mode mismatch: {repo_rel} got {oct(umode)}")
                else:
                    raise RuntimeError(f"unexpected mode in mode map: {expected_mode}")
        if checksum_member not in names:
            raise RuntimeError("ZIP is missing SHA256SUMS")
        listed: set[str] = set()
        for line in archive.read(checksum_member).decode("utf-8").splitlines():
            digest, separator, relative = line.partition("  ")
            if not separator or len(digest) != 64:
                raise RuntimeError(f"invalid SHA256SUMS entry: {line!r}")
            _validate_checksum_path(relative)
            member = f"{prefix}{relative}"
            if member not in names:
                raise RuntimeError(f"checksum references missing ZIP member: {relative}")
            with archive.open(member) as stream:
                _, member_digest = _sha256_stream(stream)
            if member_digest != digest:
                raise RuntimeError(f"ZIP SHA-256 mismatch: {relative}")
            listed.add(member)
        expected = names - {checksum_member}
        if listed != expected:
            raise RuntimeError("SHA256SUMS does not cover every non-checksum ZIP member")

        manifest_member = f"{prefix}MANIFEST.json"
        if manifest_member not in names:
            raise RuntimeError("ZIP is missing MANIFEST.json")
        manifest = json.loads(archive.read(manifest_member))
        if manifest.get("packaged_commit") != expected_commit:
            raise RuntimeError("manifest packaged_commit does not match the snapshot commit")
        if manifest.get("entry_exclusions") != ["MANIFEST.json", "SHA256SUMS"]:
            raise RuntimeError("manifest entry exclusions are invalid")
        manifest_entries = manifest.get("entries")
        if not isinstance(manifest_entries, list):
            raise RuntimeError("manifest entries must be a list")
        observed_entries: dict[str, tuple[int, str]] = {}
        for entry in manifest_entries:
            if not isinstance(entry, dict):
                raise RuntimeError("manifest entry must be an object")
            relative = entry.get("path")
            if not isinstance(relative, str):
                raise RuntimeError("manifest entry path must be a string")
            _validate_checksum_path(relative)
            if relative in observed_entries:
                raise RuntimeError(f"duplicate manifest entry: {relative}")
            member = f"{prefix}{relative}"
            if member not in names:
                raise RuntimeError(f"manifest references missing ZIP member: {relative}")
            with archive.open(member) as stream:
                observed_size, observed_digest = _sha256_stream(stream)
            expected_size = entry.get("bytes")
            expected_digest = entry.get("sha256")
            if expected_size != observed_size or expected_digest != observed_digest:
                raise RuntimeError(f"manifest metadata mismatch: {relative}")
            observed_entries[relative] = (observed_size, observed_digest)
        expected_manifest_paths = {
            name.removeprefix(prefix)
            for name in names
            if name not in {manifest_member, checksum_member}
        }
        if set(observed_entries) != expected_manifest_paths:
            raise RuntimeError("manifest does not cover every declared payload member")


def _parse_ref_map(text: str) -> dict[str, str]:
    refs: dict[str, str] = {}
    for line in text.splitlines():
        object_id, separator, ref_name = line.partition(" ")
        if not separator or not object_id or not ref_name or ref_name in refs:
            raise RuntimeError(f"invalid or duplicate ref listing: {line!r}")
        refs[ref_name] = object_id
    if not refs:
        raise RuntimeError("audit history requires at least one Git ref")
    return refs


def _repo_state(repo_root: Path) -> dict[str, str]:
    return {
        "status": _git(repo_root, "status", "--short"),
        "head": _git(repo_root, "rev-parse", "HEAD"),
        "refs": _git(repo_root, "show-ref", "--head"),
        "branch": _git(repo_root, "branch", "--show-current"),
    }


def build_bundle(
    output_dir: Path,
    *,
    audit_date: str,
    allow_dirty: bool,
    repo_root: Path = REPO_ROOT,
    audit_relative: Path = AUDIT_RELATIVE,
    reuse_verified: bool = True,
    reference_identical: bool = False,
    admit_threshold_bytes: int = DEFAULT_ADMIT_THRESHOLD_BYTES,
) -> dict[str, Any]:
    parsed_date = _parse_audit_date(audit_date)
    repo_root = repo_root.resolve()
    _validate_checksum_path(audit_relative.as_posix())
    if _git(repo_root, "rev-parse", "--is-shallow-repository") == "true":
        raise RuntimeError("shallow repository cannot provide complete reachable history")

    initial_state = _repo_state(repo_root)
    initial_ref_map = _parse_ref_map(initial_state["refs"])
    status = initial_state["status"]
    if status and not allow_dirty:
        raise RuntimeError(
            "working tree is dirty; commit intended audit files before packaging\n" + status
        )

    commit = initial_state["head"]
    tracked_entries = _tracked_entries(repo_root, commit)
    tracked_paths = tuple(path for path, _, _ in tracked_entries)
    short_commit = commit[:12]
    commit_epoch = int(_git(repo_root, "show", "-s", "--format=%ct", commit))
    date_slug = parsed_date.strftime("%Y%m%d")
    package_name = f"metroflow_external_audit_{date_slug}_{short_commit}"
    tool_versions = {
        "cargo": _command_version(("cargo", "--version"), cwd=repo_root),
        "git": _command_version(("git", "--version"), cwd=repo_root),
        "python": platform.python_version(),
        "rustc": _command_version(("rustc", "--version"), cwd=repo_root),
    }
    content_key, target_key = _compute_bundle_cache_keys(
        repo_root=repo_root,
        commit=commit,
        refs_text=initial_state["refs"],
        status_text=status,
        allow_dirty=allow_dirty,
        audit_relative=audit_relative,
        audit_date_iso=parsed_date.isoformat(),
        tool_versions=tool_versions,
    )

    output_dir = output_dir.resolve()
    output_dir.mkdir(parents=True, exist_ok=True)
    output_zip = output_dir / f"{package_name}.zip"
    digest_path = output_zip.with_suffix(output_zip.suffix + ".sha256")
    lock_path = output_dir / f"{_CACHE_INDEX_NAME}.lock"
    temporary_zip = output_dir / f".{package_name}.zip.tmp-{os.getpid()}"
    temporary_sidecar = output_dir / f".{package_name}.zip.sha256.tmp-{os.getpid()}"

    with lock_path.open("a+b") as lock_stream:
        fcntl.flock(lock_stream.fileno(), fcntl.LOCK_EX)
        cache_index = _load_cache_index(output_dir)
        entries = cache_index["entries"]

        if reuse_verified:
            existing_sha = _read_verified_sidecar(output_zip, digest_path)
            if existing_sha is not None:
                try:
                    _verify_zip_integrity(
                        output_zip,
                        package_name=package_name,
                        expected_commit=commit,
                    )
                    indexed = entries.get(output_zip.name)
                    matched_key = isinstance(indexed, dict) and indexed.get("target_key") == target_key
                    if not matched_key:
                        with zipfile.ZipFile(output_zip) as existing_archive:
                            meta = json.loads(
                                existing_archive.read(
                                    f"{package_name}/provenance/package_metadata.json"
                                )
                            )
                        matched_key = meta.get("target_key") == target_key
                    if matched_key:
                        return {
                            "zip": str(output_zip),
                            "sha256_file": str(digest_path),
                            "sha256": existing_sha,
                            "packaged_commit": commit,
                            "bytes": output_zip.stat().st_size,
                            "bytes_written": 0,
                            "reused": True,
                            "cache_key": target_key,
                            "content_key": content_key,
                        }
                except (OSError, RuntimeError, ValueError, KeyError, zipfile.BadZipFile, json.JSONDecodeError):
                    pass

        if reference_identical:
            for existing_name, meta in sorted(entries.items()):
                if not isinstance(meta, dict) or meta.get("content_key") != content_key:
                    continue
                ref_zip = output_dir / existing_name
                ref_sidecar = ref_zip.with_suffix(ref_zip.suffix + ".sha256")
                ref_sha = _read_verified_sidecar(ref_zip, ref_sidecar)
                if ref_sha is None:
                    continue
                try:
                    _verify_zip_integrity(
                        ref_zip,
                        package_name=ref_zip.stem,
                        expected_commit=commit,
                    )
                except (OSError, RuntimeError, ValueError, KeyError, zipfile.BadZipFile, json.JSONDecodeError):
                    continue
                ref_path = output_dir / f"{package_name}.ref.json"
                ref_payload = {
                    "cache_key": target_key,
                    "content_key": content_key,
                    "packaged_commit": commit,
                    "referenced_zip": ref_zip.name,
                    "referenced_zip_path": str(ref_zip),
                    "schema_version": "metroflow.external-audit-reference.v1",
                    "sha256": ref_sha,
                }
                _atomic_write_bytes(ref_path, _canonical_json(ref_payload))
                return {
                    "zip": str(ref_zip),
                    "sha256_file": str(ref_sidecar),
                    "reference_file": str(ref_path),
                    "sha256": ref_sha,
                    "packaged_commit": commit,
                    "bytes": ref_zip.stat().st_size,
                    "bytes_written": ref_path.stat().st_size,
                    "reused": True,
                    "referenced": True,
                    "cache_key": target_key,
                    "content_key": content_key,
                }

        estimated_peak = int(_estimated_tracked_bytes(repo_root, commit, tracked_paths) * 2.2)
        _check_disk_admission(
            estimated_peak,
            cwd=repo_root,
            threshold_bytes=admit_threshold_bytes,
        )

        try:
            with tempfile.TemporaryDirectory(prefix="metroflow-audit-") as temp_dir:
                package_root = Path(temp_dir) / package_name
                snapshot_root = package_root / "repository"
                history_root = package_root / "history"
                provenance_root = package_root / "provenance"
                history_root.mkdir(parents=True)
                provenance_root.mkdir(parents=True)

                blobs = _read_git_blobs_batch(repo_root, tracked_entries)
                tracked_hashes, tracked_modes = _extract_git_entries(
                    snapshot_root,
                    entries=tracked_entries,
                    blobs=blobs,
                )
                symlink_entries = {
                    rel: blobs[oid] for rel, mode, oid in tracked_entries if mode == "120000"
                }
                audit_snapshot = snapshot_root / audit_relative
                if not audit_snapshot.is_dir():
                    raise RuntimeError(f"audit documents are missing from commit: {audit_relative}")

                reports_root = package_root / "reports"
                shutil.copytree(audit_snapshot, reports_root)
                _write_text(
                    package_root / "AUDIT_START_HERE.md",
                    _rewrite_audit_entrypoint(
                        (audit_snapshot / "README.md").read_text(encoding="utf-8")
                    ),
                )
                shutil.copy2(
                    audit_snapshot / "NO_LICENSE_NOTICE.md",
                    package_root / "NO_LICENSE_NOTICE.md",
                )

                bundle_path = history_root / "metroflow-all-refs.bundle"
                _run(
                    ("git", "bundle", "create", str(bundle_path), "--stdin"),
                    cwd=repo_root,
                    input_text="\n".join(sorted(initial_ref_map)) + "\n",
                )
                bundle_verify = _run(
                    ("git", "bundle", "verify", str(bundle_path)),
                    cwd=repo_root,
                ).stdout
                _write_text(provenance_root / "git-bundle-verify.txt", bundle_verify)
                bundle_heads = _run(
                    ("git", "bundle", "list-heads", str(bundle_path)),
                    cwd=repo_root,
                ).stdout.strip()
                if _parse_ref_map(bundle_heads) != initial_ref_map:
                    raise RuntimeError("history bundle refs do not match the initial ref snapshot")

                history_format = "%H%x09%aI%x09%an%x09%ae%x09%s"
                _write_text(
                    history_root / "commit-history.tsv",
                    "commit\tauthor_date\tauthor_name\tauthor_email\tsubject\n"
                    + _git(
                        repo_root,
                        "log",
                        f"--format={history_format}",
                        *sorted(set(initial_ref_map.values())),
                    ),
                )
                _write_text(history_root / "refs.txt", bundle_heads)
                _write_text(provenance_root / "git-status.txt", status or "clean")
                _write_text(
                    provenance_root / "git-fsck.txt",
                    _run(("git", "fsck", "--full"), cwd=repo_root).stdout or "ok",
                )
                _write_text(
                    provenance_root / "git-count-objects.txt",
                    _git(repo_root, "count-objects", "-vH"),
                )

                environment = {
                    "captured_at_utc": datetime.now(tz=UTC).isoformat(),
                    "platform": platform.platform(),
                    "python": tool_versions["python"],
                    "python_executable": sys.executable,
                    "git": tool_versions["git"],
                    "rustc": tool_versions["rustc"],
                    "cargo": tool_versions["cargo"],
                    "nvidia_smi": _command_version(
                        (
                            "nvidia-smi",
                            "--query-gpu=name,memory.total,driver_version",
                            "--format=csv,noheader",
                        ),
                        cwd=repo_root,
                    ),
                    "note": "capture does not import optional JAX, torch, or the Rust extension",
                }
                _write_text(
                    provenance_root / "environment.json",
                    json.dumps(environment, indent=2, sort_keys=True),
                )
                _write_text(
                    provenance_root / "python-packages.txt",
                    _command_version(
                        (sys.executable, "-m", "pip", "freeze", "--all"),
                        cwd=repo_root,
                    ),
                )

                _write_text(
                    provenance_root / "tracked-files-sha256.json",
                    json.dumps(tracked_hashes, indent=2, sort_keys=True),
                )
                _write_text(
                    provenance_root / "tracked-files-modes.json",
                    json.dumps(tracked_modes, indent=2, sort_keys=True),
                )

                build_options = {
                    "output_dir": str(output_dir),
                    "audit_date": parsed_date.isoformat(),
                    "allow_dirty": bool(allow_dirty),
                }
                metadata = {
                    "schema_version": "metroflow.external-audit-package.v1",
                    "audit_date": parsed_date.isoformat(),
                    "packaged_commit": commit,
                    "packaged_ref": initial_state["branch"] or "detached",
                    "content_key": content_key,
                    "target_key": target_key,
                    "commit_author_date": _git(
                        repo_root,
                        "show",
                        "-s",
                        "--format=%aI",
                        commit,
                    ),
                    "source_audit_baseline": (
                        "96e54ca907babe6425212ac2e088615687549d72"
                    ),
                    "working_tree_status": "dirty override" if status else "clean",
                    "build_options": build_options,
                    "inventory": _inventory(
                        snapshot_root,
                        repo_root=repo_root,
                        tracked_paths=tracked_paths,
                        ref_tips=tuple(initial_ref_map.values()),
                        symlink_count=len(symlink_entries),
                    ),
                    "contents": {
                        "snapshot": "repository/",
                        "history_bundle": "history/metroflow-all-refs.bundle",
                        "audit_entrypoint": "AUDIT_START_HERE.md",
                        "audit_reports": "reports/",
                        "checksums": "SHA256SUMS",
                    },
                    "limitations": [
                        "no root license grant",
                        "pre-import and donor history is not present in supplied git objects",
                        "historical experiment artifacts are not independently attested",
                        "git bundle bytes and host environment capture are not reproducible bytes",
                    ],
                }
                _write_text(
                    provenance_root / "package_metadata.json",
                    json.dumps(metadata, indent=2, sort_keys=True),
                )
                command = [
                    sys.executable,
                    "tools/build_external_audit_bundle.py",
                    "--output-dir",
                    str(output_dir),
                    "--audit-date",
                    parsed_date.isoformat(),
                ]
                if allow_dirty:
                    command.append("--allow-dirty")
                _write_text(provenance_root / "build-command.txt", shlex.join(command))

                manifest_entries = []
                for path in _package_files(package_root):
                    manifest_entries.append(
                        {
                            "path": path.relative_to(package_root).as_posix(),
                            "bytes": path.stat().st_size,
                            "sha256": _sha256(path),
                        }
                    )
                for repo_rel, target_bytes in sorted(symlink_entries.items()):
                    manifest_entries.append(
                        {
                            "path": f"repository/{repo_rel}",
                            "bytes": len(target_bytes),
                            "sha256": _sha256_bytes(target_bytes),
                        }
                    )
                manifest_entries.sort(key=lambda row: row["path"])
                manifest = {
                    "schema_version": "metroflow.external-audit-manifest.v1",
                    "packaged_commit": commit,
                    "entry_exclusions": ["MANIFEST.json", "SHA256SUMS"],
                    "entries": manifest_entries,
                }
                _write_text(
                    package_root / "MANIFEST.json",
                    json.dumps(manifest, indent=2, sort_keys=True),
                )
                _write_checksums(package_root, symlink_entries=symlink_entries)

                final_state = _repo_state(repo_root)
                if final_state != initial_state:
                    raise RuntimeError("repository HEAD, refs, or working tree changed during packaging")

                _write_normalized_zip(
                    package_root,
                    temporary_zip,
                    commit_epoch,
                    symlink_entries=symlink_entries,
                    tracked_modes=tracked_modes,
                )
                _verify_zip_integrity(
                    temporary_zip,
                    package_name=package_name,
                    expected_commit=commit,
                )
                zip_digest = _sha256(temporary_zip)
                _write_text(temporary_sidecar, f"{zip_digest}  {output_zip.name}")
                digest_path.unlink(missing_ok=True)
                os.replace(temporary_zip, output_zip)
                os.replace(temporary_sidecar, digest_path)
        finally:
            temporary_zip.unlink(missing_ok=True)
            temporary_sidecar.unlink(missing_ok=True)

        if _sha256(output_zip) != zip_digest:
            raise RuntimeError("published ZIP digest changed after verification")

        zip_size = output_zip.stat().st_size
        entries[output_zip.name] = {
            "bytes": zip_size,
            "content_key": content_key,
            "packaged_commit": commit,
            "sha256": zip_digest,
            "target_key": target_key,
        }
        _atomic_write_bytes(output_dir / _CACHE_INDEX_NAME, _canonical_json(cache_index))
        return {
            "zip": str(output_zip),
            "sha256_file": str(digest_path),
            "sha256": zip_digest,
            "packaged_commit": commit,
            "bytes": zip_size,
            "bytes_written": zip_size,
            "reused": False,
            "cache_key": target_key,
            "content_key": content_key,
        }


def _parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--output-dir",
        type=Path,
        default=REPO_ROOT / "dist",
        help="directory for the ZIP and SHA-256 sidecar",
    )
    parser.add_argument("--audit-date", default=DEFAULT_AUDIT_DATE)
    parser.add_argument(
        "--allow-dirty",
        action="store_true",
        help="archive HEAD while explicitly recording that working-tree changes were excluded",
    )
    parser.add_argument(
        "--no-reuse-verified",
        action="store_true",
        help="force rebuild even when an identical verified bundle exists",
    )
    parser.add_argument(
        "--reference-identical",
        action="store_true",
        help="emit a lightweight .ref.json instead of duplicating an identical content-key ZIP",
    )
    parser.add_argument(
        "--admit-threshold-bytes",
        type=int,
        default=DEFAULT_ADMIT_THRESHOLD_BYTES,
        help="run git research admit when estimated peak write meets or exceeds this threshold",
    )
    return parser.parse_args()


def main() -> int:
    args = _parse_args()
    try:
        result = build_bundle(
            args.output_dir,
            audit_date=args.audit_date,
            allow_dirty=args.allow_dirty,
            reuse_verified=not args.no_reuse_verified,
            reference_identical=args.reference_identical,
            admit_threshold_bytes=args.admit_threshold_bytes,
        )
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as exc:
        raise SystemExit(f"external audit bundle build failed: {exc}") from exc
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
