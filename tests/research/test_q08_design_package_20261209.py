"""Fail-closed unit tests for the Q08 machine-readable readiness-transition design package."""

from __future__ import annotations

import importlib.util
import json
import shutil
from pathlib import Path

import pytest


def _load_mod():
    root = Path(__file__).resolve().parents[2]
    path = root / "tools/research/q08_validate_design_package.py"
    spec = importlib.util.spec_from_file_location("q08_validate_design_package", path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


def _mirror_for_validation(root: Path, dst: Path) -> None:
    shutil.copytree(
        root / "docs/qim/q08_readiness_design_20261209",
        dst / "docs/qim/q08_readiness_design_20261209",
    )
    for rel in (
        "results/q06_convergence_20261208/u06_verified_ablation_and_readiness.json",
        "results/city_morphology_20261207/fabric_v2/density_gap_split_7a203fc2.json",
        "docs/qim/PLAN.json",
        "artifacts/q09_production_release_20261213/PLAN_1_4.json",
        "artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json",
        "crates/metroflow-rust/src/atlas_fabric.rs",
        "crates/metroflow-rust/src/atlas_grow.rs",
    ):
        src = root / rel
        if not src.is_file():
            continue
        target = dst / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, target)


def test_q08_design_package_validates_on_repository():
    root = Path(__file__).resolve().parents[2]
    mod = _load_mod()
    res = mod.verify_package(root)
    assert res["files_verified"] == 7
    assert res["blockers_covered"] == 8
    assert res["ugd_count"] == 4
    assert res["total_bytes"] <= 64_000
    assert res["dag_order"][0] == "D00"
    assert res["dag_order"][-1] == "B01"


def test_q08_validator_fails_closed_on_mutation_duplicate_key_cycle_and_banned_word(tmp_path: Path):
    root = Path(__file__).resolve().parents[2]
    mod = _load_mod()

    # 1. 1-byte mutation fails SHA-256 manifest check
    c1 = tmp_path / "c1"
    _mirror_for_validation(root, c1)
    f = c1 / "docs/qim/q08_readiness_design_20261209/01_blocker_taxonomy_and_governance_gates.json"
    f.write_bytes(f.read_bytes() + b" ")
    with pytest.raises(AssertionError, match="byte size mismatch|SHA-256 mismatch"):
        mod.verify_package(c1)

    # 2. Duplicate JSON key fails strict parser
    dup_file = tmp_path / "dup.json"
    dup_file.write_text('{"a": 1, "a": 2}\n', encoding="utf-8")
    with pytest.raises(ValueError, match="duplicate JSON key"):
        mod.load_strict_json(dup_file)

    # 3. DAG cycle fails acyclicity check
    with pytest.raises(AssertionError, match="cycle"):
        mod.verify_dag_acyclic(
            [
                {"id": "A", "depends_on": ["B"]},
                {"id": "B", "depends_on": ["A"]},
            ]
        )

    # 4. Banned prose word fails even when manifest SHA-256 is updated
    c4 = tmp_path / "c4"
    _mirror_for_validation(root, c4)
    p5 = c4 / "docs/qim/q08_readiness_design_20261209/05_agent_handoff_protocol.json"
    d5 = json.loads(p5.read_text(encoding="utf-8"))
    d5["note"] = "delve into this"
    raw5 = (json.dumps(d5, indent=2) + "\n").encode("utf-8")
    p5.write_bytes(raw5)
    mp = c4 / "docs/qim/q08_readiness_design_20261209/PACKAGE_MANIFEST.json"
    m = json.loads(mp.read_text(encoding="utf-8"))
    for e in m["files"]:
        if e["filename"] == "05_agent_handoff_protocol.json":
            e["bytes"] = len(raw5)
            e["sha256"] = mod.sha256_file(p5)
    m["total_payload_bytes"] = sum(e["bytes"] for e in m["files"])
    mp.write_text(json.dumps(m, indent=2) + "\n", encoding="utf-8")
    with pytest.raises(AssertionError, match="banned word"):
        mod.verify_package(c4)
