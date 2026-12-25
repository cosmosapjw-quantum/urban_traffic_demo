#!/usr/bin/env python3
"""Compatibility-gated Cargo wrapper and thin Python frontend for QIM replay.

Standard library only. Zero traffic physics, conservation math, or cache-hit
verdicts run in Python: `replay` and `ledger` delegate all validation, locking,
atomic staging, and summary recomputation to Rust `metroflow qim-exec-replay`
and `metroflow qim-ledger`. Python handles only CLI parsing, optional read-only
HTML rendering via `metroflow_frontend`, and selective Cargo invocation.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
from typing import Any, Sequence


DEFAULT_CACHE_ROOT = Path.home() / ".cache" / "research-build"
DEFAULT_REPLAY_CACHE = Path.home() / ".cache" / "metroflow-replay"
CARGO_BUILD_SUBCOMMANDS = frozenset({"build", "check", "test", "run", "bench", "clippy"})
FORBIDDEN_BROAD_FLAGS = frozenset({"--workspace", "--all", "--bins", "--tests", "--all-targets"})
SELECTIVE_TARGET_FLAGS = frozenset({"--lib", "--bin", "--test", "--example", "--doc"})
PACKAGE_SELECTOR_FLAGS = frozenset({"-p", "--package", "--manifest-path"})
DEFAULT_QIM_SPEC = (
    "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors"
)
LOW_DISK_FIXTURE_MAX_BYTES = 64 * 1024 * 1024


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


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def _git(repo: Path, *args: str) -> str:
    return subprocess.check_output(
        ("git", "-C", str(repo), *args),
        text=True,
        stderr=subprocess.PIPE,
    ).strip()


def _git_bytes(repo: Path, *args: str) -> bytes:
    return subprocess.check_output(
        ("git", "-C", str(repo), *args),
        stderr=subprocess.PIPE,
    )


def _rustc_vv(cwd: Path) -> str:
    for cmd in (("rustc", "+stable", "-vV"), ("rustc", "-vV")):
        try:
            return subprocess.check_output(cmd, cwd=cwd, text=True, stderr=subprocess.PIPE).strip()
        except (OSError, subprocess.CalledProcessError):
            continue
    raise RuntimeError("rustc is unavailable")


def _manifest_hashes(repo_root: Path) -> dict[str, str]:
    candidates: list[Path] = []
    for rel in ("Cargo.toml", ".cargo/config.toml", "rust-toolchain.toml"):
        p = repo_root / rel
        if p.is_file():
            candidates.append(p)
    crates_dir = repo_root / "crates"
    if crates_dir.is_dir():
        for p in sorted(crates_dir.glob("*/Cargo.toml")):
            if p.is_file():
                candidates.append(p)
    return {
        p.relative_to(repo_root).as_posix(): _sha256_file(p)
        for p in sorted(set(candidates))
    }


def compute_compat_key(
    repo: Path,
    *,
    profile: str = "dev",
    features: str = "",
    isolated: bool = False,
    cache_root: Path = DEFAULT_CACHE_ROOT,
) -> dict[str, Any]:
    repo_root = Path(_git(repo, "rev-parse", "--show-toplevel")).resolve()
    git_common_dir = _git(repo_root, "rev-parse", "--path-format=absolute", "--git-common-dir")
    head = _git(repo_root, "rev-parse", "HEAD")
    lock_path = repo_root / "Cargo.lock"
    cargo_lock_sha = _sha256_file(lock_path) if lock_path.is_file() else ""
    manifests = _manifest_hashes(repo_root)
    rustc_vv = _rustc_vv(repo_root)
    flags = {
        "CARGO_BUILD_TARGET": os.environ.get("CARGO_BUILD_TARGET", ""),
        "CARGO_ENCODED_RUSTFLAGS": os.environ.get("CARGO_ENCODED_RUSTFLAGS", ""),
        "RUSTFLAGS": os.environ.get("RUSTFLAGS", ""),
    }
    key_payload = {
        "cargo_lock_sha256": cargo_lock_sha,
        "features": ",".join(sorted(f.strip() for f in features.split(",") if f.strip())),
        "flags": flags,
        "git_common_dir": git_common_dir,
        "manifests": manifests,
        "profile": profile,
        "rustc_vV": rustc_vv,
        "schema": "metroflow.cargo-compat-key.v1",
    }
    compat_id = _sha256_bytes(_canonical_json(key_payload))[:16]
    target_dir = (
        cache_root / f"mf-iso-{compat_id}-{os.getpid()}"
        if isolated
        else cache_root / f"mf-compat-{compat_id}"
    )
    return {
        "compat_id": compat_id,
        "git_common_dir": git_common_dir,
        "git_root": str(repo_root),
        "head": head,
        "isolated": isolated,
        "key_payload": key_payload,
        "target_dir": str(target_dir),
    }


def _find_cargo_subcommand(args: Sequence[str]) -> tuple[int | None, str | None]:
    idx = 0
    while idx < len(args):
        tok = args[idx]
        if tok.startswith("+") or tok in {"--locked", "--offline", "--frozen", "--quiet", "-q"}:
            idx += 1
            continue
        if tok in {"--color", "-Z"}:
            idx += 2
            continue
        if tok.startswith("--"):
            idx += 1
            continue
        return idx, tok
    return None, None


def validate_selective_cargo_args(
    args: Sequence[str],
    *,
    allow_full_workspace: bool = False,
) -> tuple[str | None, str, str]:
    sub_idx, sub = _find_cargo_subcommand(args)
    cargo_args = list(args[sub_idx + 1 :]) if sub_idx is not None else list(args)
    if "--" in cargo_args:
        cargo_args = cargo_args[: cargo_args.index("--")]

    profile = "release" if "--release" in cargo_args else ("test" if sub == "test" else "dev")
    features_parts: list[str] = []
    has_package = False
    has_target = False
    for idx, tok in enumerate(cargo_args):
        if tok == "--profile" and idx + 1 < len(cargo_args):
            profile = cargo_args[idx + 1]
        elif tok.startswith("--profile="):
            profile = tok.split("=", 1)[1]
        elif tok == "--features" and idx + 1 < len(cargo_args):
            features_parts.append(cargo_args[idx + 1])
        elif tok.startswith("--features="):
            features_parts.append(tok.split("=", 1)[1])
        elif tok in PACKAGE_SELECTOR_FLAGS or tok.startswith(("--package=", "--manifest-path=")):
            has_package = True
        elif tok in SELECTIVE_TARGET_FLAGS or tok.startswith(
            ("--bin=", "--test=", "--example=")
        ):
            has_target = True

    if sub in CARGO_BUILD_SUBCOMMANDS and not allow_full_workspace:
        broad = [
            tok for tok in cargo_args if tok in FORBIDDEN_BROAD_FLAGS or tok == "--all-features"
        ]
        if broad:
            raise ValueError(
                f"broad Cargo selector forbidden without --allow-full-workspace: {broad}"
            )
        if not has_package or not has_target:
            raise ValueError(
                "selective Cargo rule requires -p/--package (or --manifest-path) AND "
                "one of --lib/--bin/--test/--example/--doc (or pass --allow-full-workspace)"
            )
    return sub, profile, ",".join(features_parts)


def _run_admit(bytes_needed: int, *, cwd: Path) -> int:
    storage = Path.home() / ".local" / "bin" / "research-storage"
    if not storage.is_file():
        return 0
    proc = subprocess.run(
        (str(storage), "admit", str(bytes_needed)),
        cwd=cwd,
        stdout=sys.stderr,
        check=False,
    )
    return proc.returncode


def cmd_compat_key(args: argparse.Namespace) -> int:
    info = compute_compat_key(
        args.repo,
        profile=args.profile,
        features=args.features,
        isolated=args.isolated,
        cache_root=args.cache_root,
    )
    print(json.dumps(info, indent=2, sort_keys=True))
    return 0


def cmd_cargo(args: argparse.Namespace) -> int:
    cargo_args = list(args.cargo_args)
    if cargo_args and cargo_args[0] == "--":
        cargo_args = cargo_args[1:]
    if not cargo_args:
        print("missing Cargo arguments after --", file=sys.stderr)
        return 2
    try:
        sub, profile, features = validate_selective_cargo_args(
            cargo_args,
            allow_full_workspace=args.allow_full_workspace,
        )
    except ValueError as exc:
        print(f"metroflow_exec cargo rejected: {exc}", file=sys.stderr)
        return 2

    repo_root = Path(_git(args.repo, "rev-parse", "--show-toplevel")).resolve()
    if args.admit_bytes > 0:
        admit_rc = _run_admit(args.admit_bytes, cwd=repo_root)
        if admit_rc != 0:
            if not (
                args.allow_low_disk_fixture
                and args.admit_bytes <= LOW_DISK_FIXTURE_MAX_BYTES
                and admit_rc == 75
            ):
                return admit_rc

    info = compute_compat_key(
        repo_root,
        profile=profile,
        features=features,
        isolated=args.isolated,
        cache_root=args.cache_root,
    )
    final_args = list(cargo_args)
    if final_args and final_args[0].startswith("+"):
        final_args.pop(0)
    if (
        (repo_root / "Cargo.lock").is_file()
        and sub in CARGO_BUILD_SUBCOMMANDS
        and "--locked" not in final_args
        and "--frozen" not in final_args
    ):
        sub_idx, _ = _find_cargo_subcommand(final_args)
        insert_at = (sub_idx + 1) if sub_idx is not None else 0
        final_args.insert(insert_at, "--locked")

    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = info["target_dir"]
    env.setdefault("CARGO_INCREMENTAL", "0")
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    env.setdefault("CARGO_PROFILE_TEST_DEBUG", "0")
    env.setdefault("CARGO_PROFILE_DEV_STRIP", "debuginfo")
    env.setdefault("CARGO_PROFILE_TEST_STRIP", "debuginfo")

    storage = Path.home() / ".local" / "bin" / "research-storage"
    cmd = [str(storage), "cargo", *final_args] if storage.is_file() else ["cargo", "+stable", *final_args]
    return subprocess.run(cmd, cwd=repo_root, env=env, check=False).returncode


def _dirty_source_diff_sha256(repo_root: Path) -> str:
    status = _git_bytes(repo_root, "status", "--porcelain=v1", "--untracked-files=all")
    paths = [
        p
        for p in ("Cargo.toml", "Cargo.lock", "crates", "frontend", "tools")
        if (repo_root / p).exists()
    ]
    diff = _git_bytes(repo_root, "diff", "HEAD", "--", *paths) if paths else b""
    return _sha256_bytes(status + b"\0" + diff)


def _render_html_from_rust_receipts(
    *,
    repo_root: Path,
    spatial_path: str,
    spatial_sha: str,
    temporal_path: str,
    temporal_sha: str,
    html_out: Path,
) -> None:
    frontend_src = repo_root / "frontend" / "src"
    if not frontend_src.is_dir():
        raise RuntimeError(f"frontend/src missing at {frontend_src}")
    script = (
        "import json, sys; "
        "sys.path.insert(0, sys.argv[1]); "
        "from metroflow_frontend import read_receipt; "
        "from metroflow_frontend.spatial import render_spatial_html; "
        "sp = read_receipt(sys.argv[2], sys.argv[3]); "
        "tp = read_receipt(sys.argv[4], sys.argv[5]); "
        "html = render_spatial_html(sp, tp); "
        "open(sys.argv[6], 'w', encoding='utf-8').write(html); "
        "sci = bool({'numpy','scipy','jax','torch'} & set(sys.modules)); "
        "assert not sci, 'unexpected scientific python import'"
    )
    proc = subprocess.run(
        (
            sys.executable,
            "-I",
            "-c",
            script,
            str(frontend_src),
            spatial_path,
            spatial_sha,
            temporal_path,
            temporal_sha,
            str(html_out),
        ),
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"metroflow_frontend HTML render failed: {proc.stderr.strip()}")


def cmd_ledger(args: argparse.Namespace) -> int:
    bin_dir_raw = args.bin_dir or os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    if not bin_dir_raw:
        print("missing --bin-dir (or METROFLOW_NATIVE_BIN_DIR)", file=sys.stderr)
        return 2
    mf_bin = Path(bin_dir_raw).resolve() / "metroflow"
    if not mf_bin.is_file():
        print(f"metroflow binary missing at {mf_bin}", file=sys.stderr)
        return 127
    cmd = [str(mf_bin), "qim-ledger", str(args.day_json.resolve()), "--until", str(args.until)]
    if args.digest_times:
        cmd.extend(["--digest-times", args.digest_times])
    return subprocess.run(cmd, check=False).returncode


def cmd_replay(args: argparse.Namespace) -> int:
    repo_root = Path(_git(args.repo, "rev-parse", "--show-toplevel")).resolve()
    bin_dir_raw = args.bin_dir or os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    if not bin_dir_raw:
        print("missing --bin-dir (or METROFLOW_NATIVE_BIN_DIR)", file=sys.stderr)
        return 2
    bin_dir = Path(bin_dir_raw).resolve()
    mf_bin = bin_dir / "metroflow"
    if not mf_bin.is_file():
        print(f"native binary missing at {mf_bin}", file=sys.stderr)
        return 127

    lock_path = repo_root / "Cargo.lock"
    base_cmd = [
        str(mf_bin),
        "--bin-dir",
        str(bin_dir),
        "qim-exec-replay",
        "--manifest",
        str(args.manifest),
        "--mm",
        str(args.mm),
        "--until",
        str(args.until),
        "--digest-times",
        args.digest_times,
        "--spec",
        args.spec,
        "--threads",
        str(args.threads),
        "--replay-bins",
        str(args.replay_bins),
        "--cache-dir",
        str(args.cache_dir.resolve()),
        "--git-head",
        _git(repo_root, "rev-parse", "HEAD"),
        "--dirty-diff-sha256",
        _dirty_source_diff_sha256(repo_root),
        "--cargo-lock-sha256",
        _sha256_file(lock_path) if lock_path.is_file() else "",
        "--rustc-vv",
        _rustc_vv(repo_root),
        "--python-version",
        platform.python_version(),
        "--runner-sha256",
        _sha256_file(Path(__file__).resolve()),
    ]
    if args.city:
        base_cmd.extend(["--city", str(args.city)])
    if args.seed is not None:
        base_cmd.extend(["--seed", str(args.seed)])
    if args.save_checkpoint_s is not None:
        base_cmd.extend(["--save-checkpoint-s", str(args.save_checkpoint_s)])
    if args.out_dir:
        base_cmd.extend(["--out-dir", str(args.out_dir.resolve())])
    if args.isolated:
        base_cmd.append("--isolated")
    if args.render_html:
        base_cmd.extend(["--render-html", "--pending-html"])
    if args.admit_bytes > 0:
        base_cmd.extend(["--admit-bytes", str(args.admit_bytes)])
    if args.allow_low_disk_fixture:
        base_cmd.append("--allow-low-disk-fixture")
    for env_key, flag in (
        ("METROFLOW_QIM_TRIP_TABLE", "--trip-table-out"),
        ("METROFLOW_QIM_TRIP_CELLS", "--trip-cells"),
        ("METROFLOW_QIM_TRIP_CAUSES", "--trip-causes-out"),
        ("METROFLOW_QIM_MOVE_TRACE", "--move-trace-out"),
        ("METROFLOW_QIM_TRACE_WINDOW", "--trace-window"),
    ):
        val = os.environ.get(env_key)
        if val is not None:
            base_cmd.extend([flag, val])

    proc = subprocess.run(
        base_cmd,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr)
        return proc.returncode

    payload = json.loads(proc.stdout)
    if payload.get("pending_html"):
        sp_meta = payload["artifacts"]["spatial.json"]
        tp_meta = payload["artifacts"]["temporal.json"]
        with tempfile.TemporaryDirectory(prefix="mf-html-") as td:
            html_tmp = Path(td) / "view.html"
            _render_html_from_rust_receipts(
                repo_root=repo_root,
                spatial_path=sp_meta["path"],
                spatial_sha=sp_meta["sha256"],
                temporal_path=tp_meta["path"],
                temporal_sha=tp_meta["sha256"],
                html_out=html_tmp,
            )
            seal_cmd = [c for c in base_cmd if c != "--pending-html"] + ["--html-file", str(html_tmp)]
            proc2 = subprocess.run(
                seal_cmd,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            if proc2.returncode != 0:
                sys.stderr.write(proc2.stderr)
                return proc2.returncode
            sys.stdout.write(proc2.stdout)
            return 0

    sys.stdout.write(proc.stdout)
    return 0


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    p_key = sub.add_parser("compat-key", help="Print Cargo compatibility key and target dir")
    p_key.add_argument("--repo", type=Path, default=Path.cwd())
    p_key.add_argument("--profile", default="dev")
    p_key.add_argument("--features", default="")
    p_key.add_argument("--isolated", action="store_true")
    p_key.add_argument("--cache-root", type=Path, default=DEFAULT_CACHE_ROOT)

    p_cargo = sub.add_parser("cargo", help="Run selective Cargo build/check/test safely")
    p_cargo.add_argument("--repo", type=Path, default=Path.cwd())
    p_cargo.add_argument("--isolated", action="store_true")
    p_cargo.add_argument("--allow-full-workspace", action="store_true")
    p_cargo.add_argument("--admit-bytes", type=int, default=0)
    p_cargo.add_argument("--allow-low-disk-fixture", action="store_true")
    p_cargo.add_argument("--cache-root", type=Path, default=DEFAULT_CACHE_ROOT)
    p_cargo.add_argument("cargo_args", nargs=argparse.REMAINDER)

    p_led = sub.add_parser("ledger", help="Validate day.json ledger in Rust (metroflow qim-ledger)")
    p_led.add_argument("--bin-dir", type=Path)
    p_led.add_argument("--day-json", type=Path, required=True)
    p_led.add_argument("--until", type=float, required=True)
    p_led.add_argument("--digest-times", default="")

    p_rep = sub.add_parser("replay", help="Run locked, Rust-validated QIM replay")
    p_rep.add_argument("--repo", type=Path, default=Path.cwd())
    p_rep.add_argument("--bin-dir", type=Path)
    p_rep.add_argument("--city", type=Path)
    p_rep.add_argument("--manifest", type=Path, required=True)
    p_rep.add_argument("--mm", type=Path, required=True)
    p_rep.add_argument("--until", type=float, required=True)
    p_rep.add_argument("--digest-times", default="")
    p_rep.add_argument("--spec", default=DEFAULT_QIM_SPEC)
    p_rep.add_argument("--seed")
    p_rep.add_argument("--threads", type=int, default=1)
    p_rep.add_argument("--replay-bins", type=int, default=4)
    p_rep.add_argument("--render-html", action="store_true")
    p_rep.add_argument("--save-checkpoint-s", type=float)
    p_rep.add_argument("--cache-dir", type=Path, default=DEFAULT_REPLAY_CACHE)
    p_rep.add_argument("--out-dir", type=Path)
    p_rep.add_argument("--isolated", action="store_true")
    p_rep.add_argument("--admit-bytes", type=int, default=0)
    p_rep.add_argument("--allow-low-disk-fixture", action="store_true")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = _build_parser().parse_args(argv)
    try:
        if args.command == "compat-key":
            return cmd_compat_key(args)
        if args.command == "cargo":
            return cmd_cargo(args)
        if args.command == "ledger":
            return cmd_ledger(args)
        if args.command == "replay":
            return cmd_replay(args)
    except (OSError, RuntimeError, ValueError, json.JSONDecodeError, subprocess.CalledProcessError) as exc:
        print(f"metroflow_exec failed: {exc}", file=sys.stderr)
        return 1
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
