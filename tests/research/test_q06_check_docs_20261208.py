"""Unit tests for the committed portable Q06/Q07 documentation verifier."""

from __future__ import annotations

import importlib.util
import shutil
from pathlib import Path

import pytest


def _load_mod():
    root = Path(__file__).resolve().parents[2]
    path = root / "tools/research/q06_check_docs.py"
    spec = importlib.util.spec_from_file_location("q06_check_docs", path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


def test_q06_check_docs_passes_on_repository():
    root = Path(__file__).resolve().parents[2]
    mod = _load_mod()
    res = mod.verify_repo(root)
    assert res["checked"] >= 250
    assert res["ratio"] <= 1.0
    assert res["git_diff_checked"] is True


def test_q06_check_docs_works_without_git_history_and_detects_generator_mutation(tmp_path: Path):
    """Simulates a shallow CI clone / source archive lacking commit 7a203fc2."""
    root = Path(__file__).resolve().parents[2]
    mod = _load_mod()

    # Mirror required repo subtrees without `.git`
    for rel in (
        "results/q06_convergence_20261208",
        "docs/qim/q06_convergence_20261208",
        "tools/research",
        "tests/research",
    ):
        shutil.copytree(root / rel, tmp_path / rel)
    for rel in (
        "docs/qim/RESEARCH_SSOT_KO.md",
        "docs/qim/PLAN.json",
        "artifacts/q09_production_release_20261213/PLAN_1_4.json",
        "crates/metroflow-rust/src/atlas_fabric.rs",
        "crates/metroflow-rust/src/atlas_grow.rs",
        "crates/metroflow-rust/src/fabric_eval.rs",
        "crates/metroflow-control/src/qim_converge.rs",
        "crates/metroflow-control/src/qim_zones.rs",
    ):
        src = root / rel
        if not src.is_file():
            continue
        dst = tmp_path / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    for glob_dir in ("crates/metroflow-rust/tests", "crates/metroflow-control/tests"):
        dst_dir = tmp_path / glob_dir
        dst_dir.mkdir(parents=True, exist_ok=True)
        for p in (root / glob_dir).glob("q06_*.rs"):
            shutil.copy2(p, dst_dir / p.name)

    res = mod.verify_repo(tmp_path)
    assert res["git_diff_checked"] is False
    assert res["checked"] >= 250
    assert res["ratio"] <= 1.0

    # 1-byte mutation to a Rule 8 protected generator file must fail closed even without git.
    gen_file = tmp_path / "crates/metroflow-rust/src/atlas_fabric.rs"
    gen_file.write_bytes(gen_file.read_bytes() + b"\n")
    with pytest.raises(AssertionError, match="Rule 8 violation"):
        mod.verify_repo(tmp_path)
