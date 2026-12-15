"""Unit tests for the portable Q07 benchmark & ablation harness."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest


def _load_mod():
    root = Path(__file__).resolve().parents[2]
    path = root / "tools/research/q07_benchmark_and_ablation.py"
    spec = importlib.util.spec_from_file_location("q07_benchmark_and_ablation", path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


def test_summarize_statistics_and_no_hardcoded_host_paths():
    mod = _load_mod()
    stats = mod.summarize([10.0, 20.0, 30.0, 40.0, 50.0])
    assert stats["n"] == 5
    assert stats["median"] == 30.0
    assert stats["min"] == 10.0
    assert stats["max"] == 50.0
    assert stats["q25"] == 20.0
    assert stats["q75"] == 40.0
    assert stats["iqr"] == 20.0
    assert mod.summarize([]) == {"n": 0}

    src = (Path(__file__).resolve().parents[2] / "tools/research/q07_benchmark_and_ablation.py").read_text(
        encoding="utf-8"
    )
    assert "/home/" not in src, "benchmark tool must not hardcode host paths"


def test_parse_gnu_time_and_summarize_arm_fails_closed_on_digest_mismatch():
    mod = _load_mod()
    parsed = mod.parse_gnu_time("wall=29.50 user=30.12 sys=0.45 cpu=103% maxrss_kib=170000\n")
    assert parsed["time_wall_s"] == pytest.approx(29.50)
    assert parsed["cpu_pct"] == pytest.approx(103.0)
    assert parsed["maxrss_kib"] == pytest.approx(170000.0)

    good = {
        "wall_s": 30.0,
        "registry_build_s": 1.5,
        "simulation_s": 28.0,
        "peak_rss_bytes": 170_000_000,
        "threads": 1,
        "ablation_flags": None,
        "original_identity": "id",
        "model_identity": "qim",
        "digests": [{"time_s": 86400.0, "sha256": "a" * 64}],
        "cpu_pct": 100.0,
        "user_s": 29.8,
        "sys_s": 0.2,
    }
    bad = dict(good)
    bad["digests"] = [{"time_s": 86400.0, "sha256": "b" * 64}]
    summary = mod.summarize_arm([good, good])
    assert summary["bit_identical_all_digests"] is True
    assert summary["threads_reported"] == [1]

    with pytest.raises(RuntimeError, match="BIT-IDENTITY MISMATCH"):
        mod.summarize_arm([good, bad])
