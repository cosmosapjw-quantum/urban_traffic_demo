#!/usr/bin/env python3
"""Reproducible same-session benchmark, per-stage ablation, and multi-law/signalized
verification runner for MetroFlow Q07 readiness upgrade.

Zero hardcoded machine paths: supply all external corpus and binary locations via CLI.
Every simulation executes sequentially under `timeout 7200 prlimit --as=8589934592`
with `/usr/bin/time` measurement and fail-closed SHA-256 state-digest verification.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

DIGEST_TIMES_24H = "28800,43200,64800,86400"
DIGEST_TIMES_4H = "7200,14400"
FLAGSHIP_LAW_BASE = (
    "kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;"
    "capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;"
    "admit=offer;routing=dynamic;route_update=60;route_rel=0.15;"
    "route_abs=60;route_max=2;route_gap=300;enroute=on"
)
ADDR_LIMIT_BYTES = 8 * 1024 * 1024 * 1024  # 8 GiB hard limit
WALL_LIMIT_S = 7200


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def summarize(values: list[float]) -> dict[str, Any]:
    if not values:
        return {"n": 0}
    xs = sorted(float(v) for v in values)
    n = len(xs)

    def quantile(p: float) -> float:
        pos = p * (n - 1)
        lo = math.floor(pos)
        hi = min(lo + 1, n - 1)
        return xs[lo] + (pos - lo) * (xs[hi] - xs[lo])

    q25 = quantile(0.25)
    q75 = quantile(0.75)
    return {
        "n": n,
        "median": quantile(0.5),
        "min": xs[0],
        "max": xs[-1],
        "mean": statistics.fmean(xs),
        "stdev": statistics.stdev(xs) if n > 1 else 0.0,
        "q25": q25,
        "q75": q75,
        "iqr": q75 - q25,
        "values": [float(v) for v in values],
    }


def parse_gnu_time(text: str) -> dict[str, float]:
    out: dict[str, float] = {}
    for key, pat in (
        ("time_wall_s", r"wall=([0-9.]+)"),
        ("user_s", r"user=([0-9.]+)"),
        ("sys_s", r"sys=([0-9.]+)"),
        ("cpu_pct", r"cpu=([0-9.]+)%"),
        ("maxrss_kib", r"maxrss_kib=([0-9]+)"),
    ):
        m = re.search(pat, text)
        if m:
            out[key] = float(m.group(1))
    return out


def clean_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    env = dict(os.environ)
    for k in (
        "METROFLOW_THREADS",
        "RAYON_NUM_THREADS",
        "METROFLOW_QIM_ABLATE_C06",
        "METROFLOW_QIM_ABLATE_C07",
        "METROFLOW_QIM_ABLATE_C08",
    ):
        env.pop(k, None)
    if extra:
        env.update(extra)
    return env


def run_bounded_qim(
    binary: Path,
    args: list[str],
    receipt_path: Path,
    time_path: Path,
    env_extra: dict[str, str] | None = None,
    reuse_existing: bool = False,
) -> dict[str, Any]:
    if not (reuse_existing and receipt_path.is_file() and time_path.is_file()):
        if receipt_path.exists():
            receipt_path.unlink()
        if time_path.exists():
            time_path.unlink()

        cmd = [
            "timeout",
            "--kill-after=5s",
            str(WALL_LIMIT_S),
            "prlimit",
            f"--as={ADDR_LIMIT_BYTES}",
            "--",
            "/usr/bin/time",
            "-f",
            "wall=%e user=%U sys=%S cpu=%P maxrss_kib=%M",
            "-o",
            str(time_path),
            str(binary),
            *args,
        ]
        proc = subprocess.run(
            cmd,
            env=clean_env(env_extra),
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode != 0:
            raise RuntimeError(
                f"qim run failed rc={proc.returncode}: cmd={cmd}\nstderr={proc.stderr}"
            )
    receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
    tmeta = parse_gnu_time(time_path.read_text(encoding="utf-8"))
    digests = [
        {"time_s": float(d["time_s"]), "sha256": str(d["sha256"])}
        for d in receipt.get("state_digests", [])
    ]
    timing = receipt.get("timing_s", {})
    return {
        "wall_s": float(receipt["wall_s"]),
        "registry_build_s": float(timing.get("original_registry_build", 0.0)),
        "simulation_s": float(timing.get("simulation", 0.0)),
        "peak_rss_bytes": int(receipt["peak_rss_bytes"]),
        "threads": receipt.get("threads"),
        "ablation_flags": receipt.get("ablation_flags"),
        "original_identity": receipt.get("original_identity"),
        "model_identity": receipt.get("model_identity"),
        "digests": digests,
        "final_sha256": digests[-1]["sha256"] if digests else receipt.get("sha256"),
        **tmeta,
    }


def summarize_arm(runs: list[dict[str, Any]], expected_digests: list[dict[str, Any]] | None = None) -> dict[str, Any]:
    ref_digests = expected_digests if expected_digests is not None else runs[0]["digests"]
    for idx, r in enumerate(runs):
        if r["digests"] != ref_digests:
            raise RuntimeError(
                f"BIT-IDENTITY MISMATCH on run {idx}: got {r['digests']} != expected {ref_digests}"
            )
    return {
        "runs": len(runs),
        "threads_reported": sorted({r["threads"] for r in runs}),
        "ablation_flags": runs[0].get("ablation_flags"),
        "bit_identical_all_digests": True,
        "state_digests": ref_digests,
        "final_sha256": ref_digests[-1]["sha256"],
        "original_identity": runs[0]["original_identity"],
        "model_identity": runs[0]["model_identity"],
        "wall_s": summarize([r["wall_s"] for r in runs]),
        "registry_build_s": summarize([r["registry_build_s"] for r in runs]),
        "simulation_s": summarize([r["simulation_s"] for r in runs]),
        "peak_rss_bytes": summarize([float(r["peak_rss_bytes"]) for r in runs]),
        "cpu_pct": summarize([r["cpu_pct"] for r in runs if "cpu_pct" in r]),
        "user_s": summarize([r["user_s"] for r in runs if "user_s" in r]),
        "sys_s": summarize([r["sys_s"] for r in runs if "sys_s" in r]),
    }


def run_exp_a_flagship_ab(
    city_name: str,
    manifest: Path,
    mm: Path,
    pre_c06_bin: Path,
    q07_bin: Path,
    work_dir: Path,
    repeats: int,
    reuse_existing: bool = False,
) -> dict[str, Any]:
    print(f"[Exp A] {city_name} (N={repeats} per arm, 24h)...", flush=True)
    law = f"{FLAGSHIP_LAW_BASE};mm={mm}"
    city_dir = work_dir / f"exp_a_{city_name}"
    city_dir.mkdir(parents=True, exist_ok=True)
    arm_specs: list[tuple[str, Path, list[str], int | None]] = [
        ("pre_c06", pre_c06_bin, [], None),
        ("q07_threads_1", q07_bin, [], 1),
        ("q07_threads_8", q07_bin, ["--threads=8"], 8),
        ("q07_threads_24", q07_bin, ["--threads=24"], 24),
    ]
    arm_runs: dict[str, list[dict[str, Any]]] = {name: [] for name, _, _, _ in arm_specs}
    # Interleave rounds so background drift affects all arms equally.
    for rep in range(repeats):
        for arm_name, binary, extra, expect_threads in arm_specs:
            rec = city_dir / f"{arm_name}_r{rep}.json"
            tm = city_dir / f"{arm_name}_r{rep}.time"
            res = run_bounded_qim(
                binary,
                [*extra, str(manifest), "86400", str(rec), DIGEST_TIMES_24H, law],
                rec,
                tm,
                reuse_existing=reuse_existing,
            )
            if expect_threads is not None and res["threads"] != expect_threads:
                raise RuntimeError(
                    f"{city_name}/{arm_name}: expected receipt threads={expect_threads}, got {res['threads']}"
                )
            arm_runs[arm_name].append(res)
            print(
                f"  [Exp A] {city_name} r{rep} {arm_name}: wall={res['wall_s']:.3f}s "
                f"reg={res['registry_build_s']:.3f}s sim={res['simulation_s']:.3f}s "
                f"rss={res['peak_rss_bytes']:,} cpu={res.get('cpu_pct', 0.0):.0f}% "
                f"threads={res['threads']} sha={res['final_sha256'][:12]}",
                flush=True,
            )

    ref_digests = arm_runs["pre_c06"][0]["digests"]
    arms = {name: summarize_arm(runs, ref_digests) for name, runs in arm_runs.items()}
    pre_wall = arms["pre_c06"]["wall_s"]["median"]
    pre_reg = arms["pre_c06"]["registry_build_s"]["median"]
    pre_sim = arms["pre_c06"]["simulation_s"]["median"]
    pre_rss = arms["pre_c06"]["peak_rss_bytes"]["median"]
    speedups = {}
    for name in ("q07_threads_1", "q07_threads_8", "q07_threads_24"):
        a = arms[name]
        speedups[name] = {
            "wall_speedup_median": pre_wall / a["wall_s"]["median"],
            "registry_speedup_median": pre_reg / a["registry_build_s"]["median"],
            "simulation_speedup_median": pre_sim / a["simulation_s"]["median"],
            "peak_rss_ratio_vs_pre_c06": a["peak_rss_bytes"]["median"] / pre_rss,
        }
    return {
        "city": city_name,
        "manifest_sha256": sha256_file(manifest),
        "mm_sha256": sha256_file(mm),
        "repeats": repeats,
        "interleaved_rounds": True,
        "reference_state_digests": ref_digests,
        "all_arms_bit_identical": True,
        "arms": arms,
        "speedups_vs_pre_c06": speedups,
        "sample_receipt_q07_t1": str(city_dir / "q07_threads_1_r0.json"),
    }


def run_exp_b_ablation(
    manifest: Path,
    mm: Path,
    pre_c06_bin: Path,
    q07_bin: Path,
    work_dir: Path,
    repeats: int,
    expected_digests: list[dict[str, Any]],
    reuse_existing: bool = False,
) -> dict[str, Any]:
    print(f"[Exp B] Component ablation pre_c06 + C06/C07/C08 (8 arms, N={repeats} interleaved, fabric 24h)...", flush=True)
    law = f"{FLAGSHIP_LAW_BASE};mm={mm}"
    abl_dir = work_dir / "exp_b_ablation"
    abl_dir.mkdir(parents=True, exist_ok=True)
    specs: list[tuple[str, Path, list[str], dict[str, str]]] = [
        ("pre_c06", pre_c06_bin, [], {}),
        ("all_ablated_t1", q07_bin, [], {"METROFLOW_QIM_ABLATE_C06": "1", "METROFLOW_QIM_ABLATE_C07": "1", "METROFLOW_QIM_ABLATE_C08": "1"}),
        ("c06_only_t1", q07_bin, [], {"METROFLOW_QIM_ABLATE_C07": "1", "METROFLOW_QIM_ABLATE_C08": "1"}),
        ("c06_only_t24", q07_bin, ["--threads=24"], {"METROFLOW_QIM_ABLATE_C07": "1", "METROFLOW_QIM_ABLATE_C08": "1"}),
        ("c06_c07_t1", q07_bin, [], {"METROFLOW_QIM_ABLATE_C08": "1"}),
        ("c06_c08_t1", q07_bin, [], {"METROFLOW_QIM_ABLATE_C07": "1"}),
        ("full_q07_t1", q07_bin, [], {}),
        ("full_q07_t24", q07_bin, ["--threads=24"], {}),
    ]
    arm_runs: dict[str, list[dict[str, Any]]] = {name: [] for name, _, _, _ in specs}
    for rep in range(repeats):
        for name, exe, extra, env_extra in specs:
            rec = abl_dir / f"{name}_r{rep}.json"
            tm = abl_dir / f"{name}_r{rep}.time"
            res = run_bounded_qim(
                exe,
                [*extra, str(manifest), "86400", str(rec), DIGEST_TIMES_24H, law],
                rec,
                tm,
                env_extra=env_extra,
                reuse_existing=reuse_existing,
            )
            arm_runs[name].append(res)
            print(
                f"  [Exp B] r{rep} {name}: wall={res['wall_s']:.3f}s "
                f"reg={res['registry_build_s']:.3f}s sim={res['simulation_s']:.3f}s "
                f"rss={res['peak_rss_bytes']:,} flags={res.get('ablation_flags')}",
                flush=True,
            )

    arms = {name: summarize_arm(runs, expected_digests) for name, runs in arm_runs.items()}
    pre = arms["pre_c06"]
    t1_all = arms["all_ablated_t1"]
    t1_c06 = arms["c06_only_t1"]
    t24_c06 = arms["c06_only_t24"]
    t1_c06_c07 = arms["c06_c07_t1"]
    t1_c06_c08 = arms["c06_c08_t1"]
    t1_full = arms["full_q07_t1"]
    t24_full = arms["full_q07_t24"]
    deltas = {
        "unablated_residual_wall_vs_pre_c06_s": pre["wall_s"]["median"] - t1_all["wall_s"]["median"],
        "unablated_residual_sim_vs_pre_c06_s": pre["simulation_s"]["median"] - t1_all["simulation_s"]["median"],
        "c06_single_thread_registry_saved_s": t1_all["registry_build_s"]["median"] - t1_c06["registry_build_s"]["median"],
        "c06_parallel_24t_extra_registry_saved_s": t1_c06["registry_build_s"]["median"] - t24_c06["registry_build_s"]["median"],
        "c06_cross_phase_sim_shift_under_ablate_c08_s": t1_all["simulation_s"]["median"] - t1_c06["simulation_s"]["median"],
        "c07_leave_one_out_simulation_saved_s": t1_c06_c08["simulation_s"]["median"] - t1_full["simulation_s"]["median"],
        "c07_cumulative_under_ablate_c08_simulation_saved_s": t1_c06["simulation_s"]["median"] - t1_c06_c07["simulation_s"]["median"],
        "c08_leave_one_out_simulation_saved_s": t1_c06_c07["simulation_s"]["median"] - t1_full["simulation_s"]["median"],
        "total_single_thread_wall_saved_vs_pre_c06_s": pre["wall_s"]["median"] - t1_full["wall_s"]["median"],
        "total_single_thread_wall_saved_vs_all_ablated_s": t1_all["wall_s"]["median"] - t1_full["wall_s"]["median"],
        "extra_parallel_24t_wall_saved_s": t1_full["wall_s"]["median"] - t24_full["wall_s"]["median"],
    }
    return {
        "city": "fabric_compact_river_s11",
        "repeats": repeats,
        "interleaved_rounds": True,
        "all_arms_bit_identical": True,
        "arms": arms,
        "attributed_median_deltas_s": deltas,
    }


def run_exp_c_signalized_and_multilaw(
    raw_dir: Path,
    pre_c06_bin: Path,
    q07_bin: Path,
    work_dir: Path,
    reuse_existing: bool = False,
) -> dict[str, Any]:
    print("[Exp C] 24h signalized flagship (192 signals) + 4h multi-law parity...", flush=True)
    exp_dir = work_dir / "exp_c_coverage"
    exp_dir.mkdir(parents=True, exist_ok=True)
    fab_dir = raw_dir / "sim/fabric_compact_river_s11"

    # C1: 24h signalized flagship
    sig_man = fab_dir / "signals.manifest.sparse.json"
    sig_mm = fab_dir / "signals.mm.json"
    sig_hist = json.loads((fab_dir / "signals.json").read_text(encoding="utf-8"))
    hist_digests = [
        {"time_s": float(d["time_s"]), "sha256": str(d["sha256"])}
        for d in sig_hist["state_digests"]
    ]
    sig_json = json.loads(sig_man.read_text(encoding="utf-8"))
    non_null_signals = sum(1 for x in sig_json["static"]["signals"] if x is not None)
    sig_law = f"{FLAGSHIP_LAW_BASE};mm={sig_mm}"

    sig_pre = run_bounded_qim(
        pre_c06_bin,
        [str(sig_man), "86400", str(exp_dir / "sig_pre.json"), DIGEST_TIMES_24H, sig_law],
        exp_dir / "sig_pre.json",
        exp_dir / "sig_pre.time",
        reuse_existing=reuse_existing,
    )
    sig_t1 = run_bounded_qim(
        q07_bin,
        [str(sig_man), "86400", str(exp_dir / "sig_t1.json"), DIGEST_TIMES_24H, sig_law],
        exp_dir / "sig_t1.json",
        exp_dir / "sig_t1.time",
        reuse_existing=reuse_existing,
    )
    sig_t8 = run_bounded_qim(
        q07_bin,
        ["--threads=8", str(sig_man), "86400", str(exp_dir / "sig_t8.json"), DIGEST_TIMES_24H, sig_law],
        exp_dir / "sig_t8.json",
        exp_dir / "sig_t8.time",
        reuse_existing=reuse_existing,
    )
    # 43,200 s save/resume on 24h signalized flagship
    ckpt = exp_dir / "sig_43200.qim"
    if not (reuse_existing and (exp_dir / "sig_save.json").is_file() and (exp_dir / "sig_resume.json").is_file()):
        if ckpt.exists():
            ckpt.unlink()
    sig_save = run_bounded_qim(
        q07_bin,
        ["--save", str(sig_man), "43200", sig_law, str(ckpt), str(exp_dir / "sig_save.json")],
        exp_dir / "sig_save.json",
        exp_dir / "sig_save.time",
        reuse_existing=reuse_existing,
    )
    sig_res = run_bounded_qim(
        q07_bin,
        ["--resume", str(sig_man), str(ckpt), "86400", sig_law, str(exp_dir / "sig_resume.json")],
        exp_dir / "sig_resume.json",
        exp_dir / "sig_resume.time",
        reuse_existing=reuse_existing,
    )
    for label, run in (("pre_c06", sig_pre), ("q07_t1", sig_t1), ("q07_t8", sig_t8)):
        if run["digests"] != hist_digests:
            raise RuntimeError(f"Signalized 24h digest mismatch for {label}")
    if sig_res["final_sha256"] != hist_digests[-1]["sha256"]:
        raise RuntimeError("Signalized 43200s save/resume final digest mismatch")
    if ckpt.exists():
        ckpt.unlink()
    print(
        f"  [Exp C1] 24h signalized ({non_null_signals} links): "
        f"pre={sig_pre['wall_s']:.3f}s q07_t1={sig_t1['wall_s']:.3f}s "
        f"q07_t8={sig_t8['wall_s']:.3f}s sha={hist_digests[-1]['sha256'][:12]} BIT-EXACT",
        flush=True,
    )

    # C2: 4h peak multi-law flagship parity
    base_man = fab_dir / "prep_1.25/manifest.sparse.json"
    base_mm = fab_dir / "mm_1.25.json"
    multi_laws = [
        (
            "spatial_queue_dynamic",
            f"spatial-queue;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;"
            f"max_stops=20;source=event;merge=fair;admit=offer;routing=dynamic;route_update=60;"
            f"route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on;mm={base_mm}",
        ),
        (
            "point_queue_dynamic",
            f"point-queue;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;"
            f"max_stops=20;source=event;merge=fair;admit=offer;routing=dynamic;route_update=60;"
            f"route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on;mm={base_mm}",
        ),
        (
            "kinematic_wave_weighted_source_dynamic",
            f"kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;"
            f"max_stops=20;holes=event;source=weighted;merge=fair;admit=offer;routing=dynamic;"
            f"route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=on;mm={base_mm}",
        ),
        (
            "v03_bulk",
            f"v03-bulk;admission=whole;replica=1;freight=consolidated;capacity_kg=2000;"
            f"max_stops=20;source=event;admit=offer;mm={base_mm}",
        ),
    ]
    law_results = {}
    for name, law in multi_laws:
        r_pre = run_bounded_qim(
            pre_c06_bin,
            [str(base_man), "14400", str(exp_dir / f"{name}_pre.json"), DIGEST_TIMES_4H, law],
            exp_dir / f"{name}_pre.json",
            exp_dir / f"{name}_pre.time",
            reuse_existing=reuse_existing,
        )
        r_t1 = run_bounded_qim(
            q07_bin,
            [str(base_man), "14400", str(exp_dir / f"{name}_t1.json"), DIGEST_TIMES_4H, law],
            exp_dir / f"{name}_t1.json",
            exp_dir / f"{name}_t1.time",
            reuse_existing=reuse_existing,
        )
        r_t8 = run_bounded_qim(
            q07_bin,
            ["--threads=8", str(base_man), "14400", str(exp_dir / f"{name}_t8.json"), DIGEST_TIMES_4H, law],
            exp_dir / f"{name}_t8.json",
            exp_dir / f"{name}_t8.time",
            reuse_existing=reuse_existing,
        )
        if r_pre["digests"] != r_t1["digests"] or r_pre["digests"] != r_t8["digests"]:
            raise RuntimeError(f"Multi-law digest mismatch on {name}")
        law_results[name] = {
            "horizon_s": 14400.0,
            "bit_identical_pre_vs_q07_t1_vs_t8": True,
            "state_digests": r_pre["digests"],
            "pre_c06_wall_s": r_pre["wall_s"],
            "q07_threads_1_wall_s": r_t1["wall_s"],
            "q07_threads_8_wall_s": r_t8["wall_s"],
            "pre_c06_peak_rss_bytes": r_pre["peak_rss_bytes"],
            "q07_threads_1_peak_rss_bytes": r_t1["peak_rss_bytes"],
        }
        print(
            f"  [Exp C2] 4h {name}: pre={r_pre['wall_s']:.3f}s t1={r_t1['wall_s']:.3f}s "
            f"t8={r_t8['wall_s']:.3f}s sha={r_pre['final_sha256'][:12]} BIT-EXACT",
            flush=True,
        )

    return {
        "signalized_24h_flagship": {
            "city": "fabric_compact_river_s11",
            "manifest_sha256": sha256_file(sig_man),
            "non_null_signalized_links": non_null_signals,
            "substeps_at_dt_1_25": 69120,
            "bit_identical_all_arms_and_historical": True,
            "save_resume_43200s_bit_identical": True,
            "state_digests": hist_digests,
            "pre_c06": sig_pre,
            "q07_threads_1": sig_t1,
            "q07_threads_8": sig_t8,
            "save_43200s_wall_s": sig_save["wall_s"],
            "resume_86400s_wall_s": sig_res["wall_s"],
        },
        "multi_law_4h_flagship": law_results,
    }


def run_exp_d_fabric_city(
    repo_root: Path,
    city_json: Path,
    morph_bin: Path,
    scipy_python: Path,
    work_dir: Path,
    repeats: int,
) -> dict[str, Any]:
    print(f"[Exp D] fabric-city CLI vs cold Python vs warm in-process SciPy (N={repeats})...", flush=True)
    d_dir = work_dir / "exp_d_fabric_city"
    d_dir.mkdir(parents=True, exist_ok=True)
    script = repo_root / "tools/research/street_fabric_v2.py"

    rust_times: list[float] = []
    py_cold_times: list[float] = []
    for rep in range(repeats):
        r_out = d_dir / f"rust_{rep}.json"
        if r_out.exists():
            r_out.unlink()
        t0 = time.perf_counter()
        subprocess.run(
            [str(morph_bin), "fabric-city", str(city_json), str(r_out)],
            check=True,
            capture_output=True,
        )
        rust_times.append(time.perf_counter() - t0)

        p_out = d_dir / f"py_cold_{rep}.json"
        if p_out.exists():
            p_out.unlink()
        t1 = time.perf_counter()
        subprocess.run(
            [str(scipy_python), str(script), "city", str(city_json), str(p_out)],
            check=True,
            capture_output=True,
        )
        py_cold_times.append(time.perf_counter() - t1)

    # Warm in-process Python+SciPy timings (excluding interpreter + numpy/scipy import)
    warm_code = (
        "import contextlib, io, json, os, sys, time\n"
        "t_imp0 = time.perf_counter()\n"
        f"sys.path.insert(0, {str(script.parent)!r})\n"
        "import street_fabric_v2 as sf\n"
        "import_s = time.perf_counter() - t_imp0\n"
        "times = []\n"
        f"for rep in range({repeats}):\n"
        f"    out = {str(d_dir)!r} + f'/py_warm_{{rep}}.json'\n"
        "    if os.path.exists(out): os.unlink(out)\n"
        "    t0 = time.perf_counter()\n"
        "    with contextlib.redirect_stdout(io.StringIO()):\n"
        f"        sf.main(['street_fabric_v2.py', 'city', {str(city_json)!r}, out])\n"
        "    times.append(time.perf_counter() - t0)\n"
        "print(json.dumps({'import_s': import_s, 'warm_times': times}))\n"
    )
    warm_proc = subprocess.run(
        [str(scipy_python), "-c", warm_code],
        check=True,
        capture_output=True,
        text=True,
    )
    warm_data = json.loads(warm_proc.stdout.strip().splitlines()[-1])
    py_warm_times = [float(x) for x in warm_data["warm_times"]]

    r_doc = json.loads((d_dir / "rust_0.json").read_text(encoding="utf-8"))
    p_doc = json.loads((d_dir / "py_cold_0.json").read_text(encoding="utf-8"))
    if r_doc["town"]["blocks"]["n"] != p_doc["town"]["blocks"]["n"]:
        raise RuntimeError("fabric-city block count mismatch vs Python oracle")
    max_face_diff = max(
        abs(a - b)
        for a, b in zip(r_doc["town"]["blocks"]["face_q"], p_doc["town"]["blocks"]["face_q"])
    )
    max_elong_diff = max(
        abs(a - b)
        for a, b in zip(
            r_doc["town"]["blocks"]["face_elong_q"], p_doc["town"]["blocks"]["face_elong_q"]
        )
    )
    r_sum = summarize(rust_times)
    cold_sum = summarize(py_cold_times)
    warm_sum = summarize(py_warm_times)
    print(
        f"  [Exp D] fabric-city medians: rust_cli={r_sum['median']:.3f}s "
        f"py_cold_cli={cold_sum['median']:.3f}s ({cold_sum['median']/r_sum['median']:.2f}x) "
        f"py_warm_inproc={warm_sum['median']:.3f}s ({warm_sum['median']/r_sum['median']:.2f}x) "
        f"py_import={warm_data['import_s']:.3f}s",
        flush=True,
    )
    return {
        "city_sha256": sha256_file(city_json),
        "repeats": repeats,
        "blocks_n_exact_match": r_doc["town"]["blocks"]["n"],
        "max_abs_diff_face_q": max_face_diff,
        "max_abs_diff_face_elong_q": max_elong_diff,
        "parity_tolerance_note": "tolerance-based (<=1e-6 on quantiles), not bitwise float parity",
        "rust_release_cli_s": r_sum,
        "python_cold_cli_s": cold_sum,
        "python_warm_inprocess_s": warm_sum,
        "python_scipy_import_s": float(warm_data["import_s"]),
        "speedup_vs_python_cold_cli_median": cold_sum["median"] / r_sum["median"],
        "speedup_vs_python_warm_inprocess_median": warm_sum["median"] / r_sum["median"],
    }


def run_exp_e_diagnose_mm(
    metroflow_bin: Path,
    city_json: Path,
    mm_json: Path,
    manifest_json: Path,
    receipt_json: Path,
) -> dict[str, Any]:
    print("[Exp E] metroflow qim-converge diagnose-mm --manifest door-to-leg check...", flush=True)
    proc = subprocess.run(
        [
            str(metroflow_bin),
            "qim-converge",
            "diagnose-mm",
            str(city_json),
            str(mm_json),
            str(receipt_json),
            "--manifest",
            str(manifest_json),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    doc = json.loads(proc.stdout)
    attr = doc["manifest_bus_attribution"]
    if not (
        attr["matches_receipt_requested"]
        and attr["matches_receipt_no_stop_outward"]
        and attr["matches_receipt_unreachable_total"]
    ):
        raise RuntimeError(f"diagnose-mm manifest attribution mismatch: {attr}")
    print(
        f"  [Exp E] doors_unreach={doc['doors_unreachable_active']}/{doc['doors_total']} "
        f"-> outward_no_stop={attr['bus_outward_no_stop_within_access']} "
        f"total_unreach={attr['bus_total_no_stop_unreachable']} / {attr['bus_total_requested']} EXACT MATCH",
        flush=True,
    )
    return doc


def run_smoke_fixture(repo_root: Path, q07_bin: Path, out_json: Path) -> dict[str, Any]:
    fix = repo_root / "crates/metroflow-rust/fixtures/native_declaration.json"
    with tempfile.TemporaryDirectory(prefix="q07_bench_smoke_") as td:
        wd = Path(td)
        law = "kinematic-wave;w=5;admission=whole;holes=event;source=event;merge=fair;admit=offer"
        r1 = run_bounded_qim(q07_bin, [str(fix), "120", str(wd / "r1.json"), "60,120", law], wd / "r1.json", wd / "r1.time")
        r4 = run_bounded_qim(q07_bin, ["--threads=4", str(fix), "120", str(wd / "r4.json"), "60,120", law], wd / "r4.json", wd / "r4.time")
        ra = run_bounded_qim(
            q07_bin,
            [str(fix), "120", str(wd / "ra.json"), "60,120", law],
            wd / "ra.json",
            wd / "ra.time",
            env_extra={"METROFLOW_QIM_ABLATE_C06": "1", "METROFLOW_QIM_ABLATE_C07": "1", "METROFLOW_QIM_ABLATE_C08": "1"},
        )
        rc7 = run_bounded_qim(
            q07_bin,
            [str(fix), "120", str(wd / "rc7.json"), "60,120", law],
            wd / "rc7.json",
            wd / "rc7.time",
            env_extra={"METROFLOW_QIM_ABLATE_C07": "1"},
        )
        assert r1["threads"] == 1 and r4["threads"] == 4
        assert r1["digests"] == r4["digests"] == ra["digests"] == rc7["digests"]
        doc = {
            "schema": "metroflow_q07_benchmark_smoke_v1",
            "fixture_sha256": sha256_file(fix),
            "bit_identical": True,
            "t1": summarize_arm([r1]),
            "t4": summarize_arm([r4], r1["digests"]),
            "all_ablated": summarize_arm([ra], r1["digests"]),
            "c07_ablated": summarize_arm([rc7], r1["digests"]),
        }
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
        return doc


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="MetroFlow Q07 reproducible benchmark & ablation suite")
    ap.add_argument("--repo-root", type=Path, default=Path(__file__).resolve().parents[2])
    ap.add_argument("--raw-dir", type=Path, default=None)
    ap.add_argument("--pre-c06-bin", type=Path, default=None)
    ap.add_argument("--new-bin-dir", type=Path, required=True)
    ap.add_argument("--scipy-python", type=Path, default=None)
    ap.add_argument("--work-dir", type=Path, default=None)
    ap.add_argument("--repeats", type=int, default=5)
    ap.add_argument("--ablation-repeats", type=int, default=5)
    ap.add_argument("--out-json", type=Path, required=True)
    ap.add_argument("--smoke-fixture", action="store_true")
    ap.add_argument("--reuse-existing", action="store_true")
    args = ap.parse_args(argv)

    q07_bin = args.new_bin_dir / "metroflow-qim-run"
    if not q07_bin.is_file():
        raise FileNotFoundError(f"missing {q07_bin}")

    if args.smoke_fixture:
        run_smoke_fixture(args.repo_root, q07_bin, args.out_json)
        return 0

    if args.raw_dir is None or args.pre_c06_bin is None or args.scipy_python is None or args.work_dir is None:
        ap.error("--raw-dir, --pre-c06-bin, --scipy-python, and --work-dir are required unless --smoke-fixture")

    morph_bin = args.new_bin_dir / "metroflow-morph-city"
    metroflow_bin = args.new_bin_dir / "metroflow"
    for p in (args.pre_c06_bin, morph_bin, metroflow_bin, args.scipy_python):
        if not p.is_file():
            raise FileNotFoundError(f"missing executable: {p}")

    args.work_dir.mkdir(parents=True, exist_ok=True)
    rustc_vv = subprocess.check_output(["rustc", "-vV"], text=True).strip()
    git_head = subprocess.check_output(["git", "-C", str(args.repo_root), "rev-parse", "HEAD"], text=True).strip()
    cargo_lock_sha = sha256_file(args.repo_root / "Cargo.lock")

    fab_dir = args.raw_dir / "sim/fabric_compact_river_s11"
    comp_dir = args.raw_dir / "sim/composite_river_s11"

    exp_a_fab = run_exp_a_flagship_ab(
        "fabric_compact_river_s11",
        fab_dir / "prep_1.25/manifest.sparse.json",
        fab_dir / "mm_1.25.json",
        args.pre_c06_bin,
        q07_bin,
        args.work_dir,
        args.repeats,
        reuse_existing=args.reuse_existing,
    )
    exp_a_comp = run_exp_a_flagship_ab(
        "composite_river_s11",
        comp_dir / "prep_1.25/manifest.json",
        comp_dir / "mm_1.25.json",
        args.pre_c06_bin,
        q07_bin,
        args.work_dir,
        args.repeats,
        reuse_existing=args.reuse_existing,
    )
    exp_b = run_exp_b_ablation(
        fab_dir / "prep_1.25/manifest.sparse.json",
        fab_dir / "mm_1.25.json",
        args.pre_c06_bin,
        q07_bin,
        args.work_dir,
        args.ablation_repeats,
        exp_a_fab["reference_state_digests"],
        reuse_existing=args.reuse_existing,
    )
    exp_c = run_exp_c_signalized_and_multilaw(
        args.raw_dir,
        args.pre_c06_bin,
        q07_bin,
        args.work_dir,
        reuse_existing=args.reuse_existing,
    )
    exp_d = run_exp_d_fabric_city(
        args.repo_root,
        fab_dir / "city.json",
        morph_bin,
        args.scipy_python,
        args.work_dir,
        args.repeats,
    )
    exp_e = run_exp_e_diagnose_mm(
        metroflow_bin,
        fab_dir / "city.json",
        fab_dir / "mm_1.25.json",
        fab_dir / "prep_1.25/manifest.sparse.json",
        Path(exp_a_fab["sample_receipt_q07_t1"]),
    )

    # Strip work-dir absolute path from committed output payload.
    exp_a_fab.pop("sample_receipt_q07_t1", None)
    exp_a_comp.pop("sample_receipt_q07_t1", None)

    report = {
        "schema": "metroflow_q07_verified_ablation_and_readiness_v1",
        "git_head": git_head,
        "rustc_vV": rustc_vv,
        "cargo_lock_sha256": cargo_lock_sha,
        "binaries_sha256": {
            "pre_c06_qim_run": sha256_file(args.pre_c06_bin),
            "q07_qim_run": sha256_file(q07_bin),
            "q07_morph_city": sha256_file(morph_bin),
            "q07_metroflow": sha256_file(metroflow_bin),
        },
        "resource_limits": {
            "wall_s": WALL_LIMIT_S,
            "address_space_bytes": ADDR_LIMIT_BYTES,
        },
        "exp_a_same_session_flagships": {
            "fabric_compact_river_s11": exp_a_fab,
            "composite_river_s11": exp_a_comp,
        },
        "exp_b_component_ablation_fabric_24h": exp_b,
        "exp_c_signalized_and_multilaw_parity": exp_c,
        "exp_d_fabric_city_cli_vs_warm_scipy": exp_d,
        "exp_e_diagnose_mm_door_to_leg_attribution": exp_e,
    }
    args.out_json.parent.mkdir(parents=True, exist_ok=True)
    args.out_json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"DONE: wrote {args.out_json}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
