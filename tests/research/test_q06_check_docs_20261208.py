"""Unit test for the committed portable Q06/Q07 documentation verifier."""

from __future__ import annotations

import importlib.util
from pathlib import Path


def test_q06_check_docs_passes_on_repository():
    root = Path(__file__).resolve().parents[2]
    path = root / "tools/research/q06_check_docs.py"
    spec = importlib.util.spec_from_file_location("q06_check_docs", path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    res = mod.verify_repo(root)
    assert res["checked"] >= 100
    assert res["ratio"] <= 1.0
