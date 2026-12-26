from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys

import pytest

import tools.build_external_audit_bundle as audit_builder
import tools.build_map_evidence_bundle as map_builder
import tools.metroflow_exec as mf_exec


def _git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ("git", *args),
        cwd=repo,
        check=True,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    ).stdout.strip()


def _canonical_json(value: object) -> str:
    return (
        json.dumps(
            value,
            allow_nan=False,
            ensure_ascii=False,
            separators=(",", ":"),
            sort_keys=True,
        )
        + "\n"
    )


def _make_cargo_repo(path: Path, *, lock_text: str, toml_text: str) -> Path:
    path.mkdir(parents=True, exist_ok=True)
    _git(path, "init", "-b", "main")
    _git(path, "config", "user.name", "Dedup Fixture")
    _git(path, "config", "user.email", "dedup@example.invalid")
    (path / "Cargo.toml").write_text(toml_text, encoding="utf-8")
    (path / "Cargo.lock").write_text(lock_text, encoding="utf-8")
    _git(path, "add", ".")
    _git(path, "commit", "-m", "fixture cargo repo")
    return path


def _make_audit_repo(path: Path) -> Path:
    path.mkdir(parents=True, exist_ok=True)
    _git(path, "init", "-b", "main")
    _git(path, "config", "user.name", "Audit Dedup")
    _git(path, "config", "user.email", "audit-dedup@example.invalid")
    audit = path / "docs" / "audit" / "packet"
    audit.mkdir(parents=True)
    (audit / "README.md").write_text(
        "# Audit\n\n- [No license](NO_LICENSE_NOTICE.md)\n",
        encoding="utf-8",
    )
    (audit / "NO_LICENSE_NOTICE.md").write_text("# None\n", encoding="utf-8")
    (path / "payload.txt").write_text("v1\n", encoding="utf-8")
    _git(path, "add", ".")
    _git(path, "commit", "-m", "initial")
    return path


def _make_map_repo(path: Path) -> tuple[Path, str, str]:
    path.mkdir(parents=True, exist_ok=True)
    _git(path, "init", "-b", "main")
    _git(path, "config", "user.name", "Map Dedup")
    _git(path, "config", "user.email", "map-dedup@example.invalid")
    (path / "environment-lock.json").write_text(
        _canonical_json(
            {
                "numpy": "2.4.1",
                "python": "3.12.12",
                "schema_version": "metroflow.normalized-environment.v1",
            }
        ),
        encoding="utf-8",
    )
    (path / "evidence.json").write_text(
        _canonical_json({"rows": [1], "schema_version": "fixture.v1"}),
        encoding="utf-8",
    )
    _git(path, "add", ".")
    _git(path, "commit", "-m", "base")
    base = _git(path, "rev-parse", "HEAD")

    (path / "evidence.json").write_text(
        _canonical_json({"rows": [1, 2], "schema_version": "fixture.v1"}),
        encoding="utf-8",
    )
    _git(path, "add", "evidence.json")
    _git(path, "commit", "-m", "producer")
    producer = _git(path, "rev-parse", "HEAD")
    return path, base, producer


def test_selective_cargo_rejects_broad_builds_and_accepts_targeted() -> None:
    for bad in (
        ["check"],
        ["build", "--workspace"],
        ["test", "--workspace", "--all-targets"],
        ["build", "-p", "metroflow-control"],
        ["build", "-p", "metroflow-control", "--bins"],
    ):
        rc = mf_exec.main(["cargo", "--", *bad])
        assert rc == 2, f"expected rc=2 for {bad}, got {rc}"

    sub, profile, features = mf_exec.validate_selective_cargo_args(
        ["build", "--release", "-p", "metroflow-control", "--bin", "metroflow", "--features", "f1"]
    )
    assert (sub, profile, features) == ("build", "release", "f1")

    sub2, profile2, _ = mf_exec.validate_selective_cargo_args(
        ["test", "-p", "metroflow-control", "--test", "q14_gate"]
    )
    assert (sub2, profile2) == ("test", "test")


def test_compat_key_shares_only_matching_trust_lock_manifest_and_flags(tmp_path: Path) -> None:
    repo_a = _make_cargo_repo(
        tmp_path / "repo-a",
        lock_text="version = 4\n",
        toml_text='[package]\nname = "a"\nversion = "0.1.0"\n',
    )
    repo_b = _make_cargo_repo(
        tmp_path / "repo-b",
        lock_text="version = 4\n",
        toml_text='[package]\nname = "a"\nversion = "0.1.0"\n',
    )
    k_a1 = mf_exec.compute_compat_key(repo_a, profile="release", cache_root=tmp_path / "cache")
    k_a2 = mf_exec.compute_compat_key(repo_a, profile="release", cache_root=tmp_path / "cache")
    k_b = mf_exec.compute_compat_key(repo_b, profile="release", cache_root=tmp_path / "cache")
    k_iso = mf_exec.compute_compat_key(
        repo_a, profile="release", isolated=True, cache_root=tmp_path / "cache"
    )
    assert k_a1["compat_id"] == k_a2["compat_id"]
    assert k_a1["target_dir"] == k_a2["target_dir"]
    # Different git_common_dir (trust boundary) must not share.
    assert k_a1["compat_id"] != k_b["compat_id"]
    assert k_a1["target_dir"] != k_b["target_dir"]
    # Isolated mode must never collide with shared target dir.
    assert k_iso["target_dir"] != k_a1["target_dir"]

    # Changing Cargo.lock or Cargo.toml must produce a different key even in the same repo.
    (repo_a / "Cargo.lock").write_text("version = 4\n# changed\n", encoding="utf-8")
    k_lock = mf_exec.compute_compat_key(repo_a, profile="release", cache_root=tmp_path / "cache")
    assert k_lock["compat_id"] != k_a1["compat_id"]

    (repo_a / "Cargo.toml").write_text(
        '[package]\nname = "a"\nversion = "0.2.0"\n',
        encoding="utf-8",
    )
    k_toml = mf_exec.compute_compat_key(repo_a, profile="release", cache_root=tmp_path / "cache")
    assert k_toml["compat_id"] != k_lock["compat_id"]


def test_external_audit_bundle_reuse_reference_change_and_failure_recovery(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    repo = _make_audit_repo(tmp_path / "repo")
    out = tmp_path / "out"

    # First run builds cleanly.
    r1 = audit_builder.build_bundle(
        out,
        audit_date="2026-12-21",
        allow_dirty=False,
        repo_root=repo,
        audit_relative=Path("docs/audit/packet"),
    )
    assert r1["reused"] is False
    assert r1["bytes_written"] == r1["bytes"] > 0

    # Second run with identical inputs reuses verified ZIP and writes 0 bytes.
    r2 = audit_builder.build_bundle(
        out,
        audit_date="2026-12-21",
        allow_dirty=False,
        repo_root=repo,
        audit_relative=Path("docs/audit/packet"),
    )
    assert r2["reused"] is True
    assert r2["bytes_written"] == 0
    assert r2["sha256"] == r1["sha256"]
    assert r2["cache_key"] == r1["cache_key"]

    # Same content with a different date emits a lightweight .ref.json instead of a duplicate ZIP.
    r_ref = audit_builder.build_bundle(
        out,
        audit_date="2026-12-22",
        allow_dirty=False,
        repo_root=repo,
        audit_relative=Path("docs/audit/packet"),
        reference_identical=True,
    )
    assert r_ref["reused"] is True
    assert r_ref["referenced"] is True
    assert r_ref["zip"] == r1["zip"]
    assert Path(r_ref["reference_file"]).is_file()
    assert len(list(out.glob("*.zip"))) == 1

    # Changing one input (dirty diff under allow_dirty=True) yields a distinct cache key.
    (repo / "payload.txt").write_text("v2 dirty\n", encoding="utf-8")
    r_dirty = audit_builder.build_bundle(
        out,
        audit_date="2026-12-21",
        allow_dirty=True,
        repo_root=repo,
        audit_relative=Path("docs/audit/packet"),
    )
    assert r_dirty["reused"] is False
    assert r_dirty["content_key"] != r1["content_key"]
    assert r_dirty["cache_key"] != r1["cache_key"]

    # Interrupted/failed build never writes a success cache entry and clean retry recovers.
    (repo / "payload.txt").write_text("v3 committed\n", encoding="utf-8")
    _git(repo, "add", "payload.txt")
    _git(repo, "commit", "-m", "v3")
    real_verify = audit_builder._verify_zip_integrity

    def boom(*args: object, **kwargs: object) -> None:
        raise RuntimeError("injected interruption before promote")

    monkeypatch.setattr(audit_builder, "_verify_zip_integrity", boom)
    with pytest.raises(RuntimeError, match="injected interruption"):
        audit_builder.build_bundle(
            out,
            audit_date="2026-12-23",
            allow_dirty=False,
            repo_root=repo,
            audit_relative=Path("docs/audit/packet"),
        )
    assert not list(out.glob("*20261223*.zip"))
    assert not list(out.glob(".*.tmp-*"))

    monkeypatch.setattr(audit_builder, "_verify_zip_integrity", real_verify)
    r_ok = audit_builder.build_bundle(
        out,
        audit_date="2026-12-23",
        allow_dirty=False,
        repo_root=repo,
        audit_relative=Path("docs/audit/packet"),
    )
    assert r_ok["reused"] is False
    assert Path(r_ok["zip"]).is_file()


def test_map_evidence_bundle_reuse_reference_and_tamper_fail_closed(tmp_path: Path) -> None:
    repo, base, producer = _make_map_repo(tmp_path / "repo")
    out = tmp_path / "out"
    common = dict(
        repo_root=repo,
        audited_base_commit=base,
        producer_source_commit=producer,
        payload_paths=("evidence.json",),
        environment_lock_path="environment-lock.json",
    )

    m1 = map_builder.build_map_evidence_bundle(
        out, bundle_name="map-dedup-v1", reuse_verified=True, **common
    )
    assert m1["reused"] is False
    assert m1["in_process_serialization_count"] == 2

    m2 = map_builder.build_map_evidence_bundle(
        out, bundle_name="map-dedup-v1", reuse_verified=True, **common
    )
    assert m2["reused"] is True
    assert m2["bytes_written"] == 0
    assert m2["in_process_serialization_count"] == 0
    assert m2["sha256"] == m1["sha256"]

    m_ref = map_builder.build_map_evidence_bundle(
        out,
        bundle_name="map-dedup-alias",
        reuse_verified=True,
        reference_identical=True,
        **common,
    )
    assert m_ref["reused"] is True
    assert m_ref["referenced"] is True
    assert m_ref["zip"] == m1["zip"]
    assert len(list(out.glob("*.zip"))) == 1

    # Tampered existing file must fail closed rather than be silently reused or overwritten.
    Path(m1["zip"]).write_bytes(b"corrupt")
    with pytest.raises(FileExistsError, match="does not match verified"):
        map_builder.build_map_evidence_bundle(
            out, bundle_name="map-dedup-v1", reuse_verified=True, **common
        )
    assert sys.version_info >= (3, 12)


def test_external_audit_bundle_zip_link_modes_rejections_and_shared_lock(
    tmp_path: Path,
) -> None:
    import concurrent.futures
    import os
    import shutil
    import stat
    import zipfile

    repo = _make_audit_repo(tmp_path / "symrepo")
    # Add executable file (100755) and valid relative symlink (120000)
    exe = repo / "bin_tool.sh"
    exe.write_text("#!/bin/sh\necho ok\n", encoding="utf-8")
    os.chmod(exe, 0o755)
    (repo / "link_to_payload.txt").symlink_to("payload.txt")
    nested = repo / "sub"
    nested.mkdir()
    (nested / "SHA256SUMS").write_text("0" * 64 + "  nested.txt\n", encoding="utf-8")
    _git(repo, "add", "bin_tool.sh", "link_to_payload.txt", "sub/SHA256SUMS")
    _git(repo, "commit", "-m", "add exec, symlink, and nested SHA256SUMS")

    out = tmp_path / "out"
    res = audit_builder.build_bundle(
        out,
        audit_date="2026-12-26",
        allow_dirty=False,
        repo_root=repo,
        audit_relative=Path("docs/audit/packet"),
    )
    zip_path = Path(res["zip"])

    # Verify ZIP metadata directly: 120000 ZIP_STORED, 100755 exec, 0 world-writable
    with zipfile.ZipFile(zip_path) as zf:
        pkg = zip_path.stem
        sym_info = zf.getinfo(f"{pkg}/repository/link_to_payload.txt")
        assert stat.S_ISLNK((sym_info.external_attr >> 16) & 0xFFFF)
        assert sym_info.compress_type == zipfile.ZIP_STORED
        assert zf.read(sym_info) == b"payload.txt"
        exe_info = zf.getinfo(f"{pkg}/repository/bin_tool.sh")
        assert ((exe_info.external_attr >> 16) & 0o777) == 0o755
        for info in zf.infolist():
            mode = (info.external_attr >> 16) & 0xFFFF
            if not info.is_dir() and not stat.S_ISLNK(mode):
                assert (mode & 0o002) == 0, f"world-writable: {info.filename}"

    # Verify real Linux unzip restore preserves symlink & executable bit
    unzip_bin = shutil.which("unzip")
    if unzip_bin:
        dest = tmp_path / "restored"
        dest.mkdir()
        subprocess.run((unzip_bin, "-q", str(zip_path), "-d", str(dest)), check=True)
        restored_pkg = dest / zip_path.stem / "repository"
        assert (restored_pkg / "link_to_payload.txt").is_symlink()
        assert os.readlink(restored_pkg / "link_to_payload.txt") == "payload.txt"
        assert stat.S_IMODE((restored_pkg / "bin_tool.sh").lstat().st_mode) == 0o755
        assert stat.S_IMODE((restored_pkg / "payload.txt").lstat().st_mode) == 0o644
        assert (restored_pkg / "sub" / "SHA256SUMS").read_text(encoding="utf-8") == (
            "0" * 64 + "  nested.txt\n"
        )

    # Escaping relative symlink must fail closed
    esc_repo = _make_audit_repo(tmp_path / "escrepo")
    (esc_repo / "escape.txt").symlink_to("../outside.txt")
    _git(esc_repo, "add", "escape.txt")
    _git(esc_repo, "commit", "-m", "escape symlink")
    with pytest.raises(RuntimeError, match="escapes repository"):
        audit_builder.build_bundle(
            tmp_path / "out_esc",
            audit_date="2026-12-26",
            allow_dirty=False,
            repo_root=esc_repo,
            audit_relative=Path("docs/audit/packet"),
        )

    # Absolute symlink must fail closed
    abs_repo = _make_audit_repo(tmp_path / "absrepo")
    (abs_repo / "abs.txt").symlink_to("/etc/hosts")
    _git(abs_repo, "add", "abs.txt")
    _git(abs_repo, "commit", "-m", "abs symlink")
    with pytest.raises(RuntimeError, match="escapes repository"):
        audit_builder.build_bundle(
            tmp_path / "out_abs",
            audit_date="2026-12-26",
            allow_dirty=False,
            repo_root=abs_repo,
            audit_relative=Path("docs/audit/packet"),
        )

    # Gitlink (160000) must fail closed
    gl_repo = _make_audit_repo(tmp_path / "glrepo")
    sub_oid = _git(repo, "rev-parse", "HEAD")
    (gl_repo / "submod").mkdir()
    _git(gl_repo, "update-index", "--add", "--cacheinfo", "160000", sub_oid, "submod")
    _git(gl_repo, "commit", "-m", "gitlink")
    with pytest.raises(RuntimeError, match="gitlink"):
        audit_builder.build_bundle(
            tmp_path / "out_gl",
            audit_date="2026-12-26",
            allow_dirty=False,
            repo_root=gl_repo,
            audit_relative=Path("docs/audit/packet"),
        )

    # Concurrent shared-index updates via shared flock must keep both entries intact
    conc_out = tmp_path / "conc_out"
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        f1 = pool.submit(
            audit_builder.build_bundle,
            conc_out,
            audit_date="2026-12-26",
            allow_dirty=False,
            repo_root=repo,
            audit_relative=Path("docs/audit/packet"),
        )
        f2 = pool.submit(
            audit_builder.build_bundle,
            conc_out,
            audit_date="2026-12-27",
            allow_dirty=False,
            repo_root=repo,
            audit_relative=Path("docs/audit/packet"),
        )
        r1 = f1.result()
        r2 = f2.result()
    idx = json.loads((conc_out / ".external_audit_cache_index.json").read_text(encoding="utf-8"))
    assert Path(r1["zip"]).name in idx["entries"]
    assert Path(r2["zip"]).name in idx["entries"]
    assert (conc_out / ".external_audit_cache_index.json.lock").is_file()
