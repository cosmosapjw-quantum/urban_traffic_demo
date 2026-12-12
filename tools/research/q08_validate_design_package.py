#!/usr/bin/env python3
"""Compatibility frontend for the native Q08 design validator."""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
NAME = "metroflow-q08-validate-design"


def _binary():
    override = os.environ.get("METROFLOW_Q08_VALIDATE_DESIGN")
    if override:
        return override
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    for profile in ("release", "debug"):
        path = target / profile / NAME
        if path.is_file():
            return path
    binary = shutil.which(NAME)
    if binary is None:
        raise FileNotFoundError(f"Build with cargo build --locked -p metroflow-control --bin {NAME}")
    return binary


def _native(*args, payload=None):
    result = subprocess.run(
        [_binary(), *args],
        input=None if payload is None else json.dumps(payload),
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode:
        message = result.stderr.strip()
        if "duplicate JSON key" in message or "JSON parse" in message:
            raise ValueError(message)
        if "No such file or directory" in message:
            raise FileNotFoundError(message)
        raise AssertionError(message)
    return json.loads(result.stdout)


def load_strict_json(path):
    return _native("--load", path)


def sha256_file(path):
    return _native("--sha256", path)


def verify_dag_acyclic(stages):
    return _native("--dag", payload=stages)


def verify_package(repo_root):
    return _native("--json", repo_root)


def main(argv=None):
    args = sys.argv[1:] if argv is None else argv
    return subprocess.run([_binary(), *(args or [ROOT])], check=False).returncode


if __name__ == "__main__":
    raise SystemExit(main())
