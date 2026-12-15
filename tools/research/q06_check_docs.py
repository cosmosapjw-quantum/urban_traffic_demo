#!/usr/bin/env python3
"""Repository-resident portable documentation and guardrail checker for Q06/Q07.

Runs anywhere without the external raw directory or deep git history: verifies
committed JSON numbers against docs (single-rounded from raw floats), inline
errata pointers, zero banned prose words, zero hardcoded host paths in active
tests/tools, assurance-to-code byte ratio <= 1.0, Rule 8 generator invariance
(via pinned SHA-256 digests on disk plus `git diff 7a203fc2` when present),
and PLAN.json protection.

usage: python3 tools/research/q06_check_docs.py [REPO_ROOT]
"""

from __future__ import annotations

import glob
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

BANNED_WORDS = (
    "delve",
    "crucial",
    "multifaceted",
    "nuanced",
    "landscape",
    "underscore",
    "leveraging",
    "facilitates",
)

ERRATA_POINTER_FILES = (
    "R01.md",
    "R02.md",
    "R03.md",
    "R04.md",
    "R05.md",
    "R06.md",
    "R07.md",
    "R08.md",
    "R09.md",
    "R10.md",
    "C03.md",
    "C04.md",
    "C06.md",
    "C07.md",
    "C09.md",
    "U05_READINESS_UPGRADE.md",
)

RULE8_GENERATOR_SHA256 = {
    "crates/metroflow-rust/src/atlas_fabric.rs": (
        "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18"
    ),
    "crates/metroflow-rust/src/atlas_grow.rs": (
        "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453"
    ),
}

HOST_PATH_PATTERNS = ("/home/cosmosapjw",)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_repo(wt: Path) -> dict[str, object]:
    rdir = wt / "results/q06_convergence_20261208"
    ddir = wt / "docs/qim/q06_convergence_20261208"

    c01 = json.loads((rdir / "c01_baseline_census.json").read_text(encoding="utf-8"))
    c09 = json.loads((rdir / "c09_convergent_campaign.json").read_text(encoding="utf-8"))
    u04 = json.loads((rdir / "u04_verified_ablation_and_readiness.json").read_text(encoding="utf-8"))
    u06 = json.loads((rdir / "u06_verified_ablation_and_readiness.json").read_text(encoding="utf-8"))
    ssot = (wt / "docs/qim/RESEARCH_SSOT_KO.md").read_text(encoding="utf-8")
    u05_doc = (ddir / "U05_READINESS_UPGRADE.md").read_text(encoding="utf-8")
    u06_doc = (ddir / "U06_REAUDIT_CLOSEOUT.md").read_text(encoding="utf-8")

    i_r = ssot.index("### 2026-12-08 수렴 이론 루프 `q06_convergence_20261208` `R01–R10` 완료")
    i_c = ssot.index("### 2026-12-08 수렴 코딩 루프 `q06_convergence_20261208` `C01–C10` 완료")
    i_u5 = ssot.index("### 2026-12-08 적대적 감사 후속 보정 및 검증 업그레이드")
    i_u6 = ssot.index("### 2026-12-08 적대적 재감사 보정 및 종결")
    ssot_r = ssot[i_r:i_c]
    ssot_c = ssot[i_c:i_u5]
    ssot_u5 = ssot[i_u5:i_u6]
    ssot_u6 = ssot[i_u6:]

    checked = 0

    def has(needle: str, *texts: str) -> None:
        nonlocal checked
        norm = " ".join(needle.split())
        for t in texts:
            if norm not in " ".join(t.split()):
                raise AssertionError(f"missing {needle!r}")
            checked += 1

    # 1. Inline errata pointers in all historical Q06/U05 docs
    for name in ERRATA_POINTER_FILES:
        txt = (ddir / name).read_text(encoding="utf-8")
        if not any(tag in txt for tag in ("C10.md", "U05_READINESS_UPGRADE.md", "U06_REAUDIT_CLOSEOUT.md")):
            raise AssertionError(f"missing inline errata pointer in {name}")
        checked += 1

    # 2. Zero banned words across Q06/Q07 docs and SSOT sections
    for p in sorted(glob.glob(str(ddir / "*.md"))):
        low = Path(p).read_text(encoding="utf-8").lower()
        for w in BANNED_WORDS:
            if w in low:
                raise AssertionError(f"banned word {w!r} found in {p}")
        checked += 1
    for label, txt in (("ssot_r", ssot_r), ("ssot_c", ssot_c), ("ssot_u5", ssot_u5), ("ssot_u6", ssot_u6)):
        low = txt.lower()
        for w in BANNED_WORDS:
            if w in low:
                raise AssertionError(f"banned word {w!r} found in {label}")
        checked += 1

    # 3. Verify historical U04 single-rounded numbers in U05_READINESS_UPGRADE.md and ssot_u5
    for city in ("fabric_compact_river_s11", "composite_river_s11"):
        c = u04["exp_a_same_session_flagships"][city]
        assert c["all_arms_bit_identical"] is True
        has(c["reference_state_digests"][-1]["sha256"][:8], u05_doc, ssot_u5)
        pre = c["arms"]["pre_c06"]
        has(f"{pre['wall_s']['median']:.3f} s", u05_doc, ssot_u5)
        has(f"{pre['wall_s']['min']:.3f}–{pre['wall_s']['max']:.3f} s", u05_doc, ssot_u5)
        has(f"{pre['registry_build_s']['median']:.3f} s", u05_doc, ssot_u5)
        has(f"{pre['simulation_s']['median']:.3f} s", u05_doc, ssot_u5)
        has(f"{int(pre['peak_rss_bytes']['median']):,}", u05_doc, ssot_u5)

        t1 = c["arms"]["q07_threads_1"]
        sp1 = c["speedups_vs_pre_c06"]["q07_threads_1"]
        has(f"{t1['wall_s']['median']:.3f} s", u05_doc, ssot_u5)
        has(f"{t1['wall_s']['min']:.3f}–{t1['wall_s']['max']:.3f} s", u05_doc, ssot_u5)
        has(f"{sp1['wall_speedup_median']:.2f}×", u05_doc, ssot_u5)
        has(f"{t1['registry_build_s']['median']:.3f} s", u05_doc, ssot_u5)
        has(f"{sp1['registry_speedup_median']:.2f}×", u05_doc, ssot_u5)
        has(f"{t1['simulation_s']['median']:.3f} s", u05_doc, ssot_u5)
        has(f"{sp1['simulation_speedup_median']:.2f}×", u05_doc, ssot_u5)
        has(f"{int(t1['peak_rss_bytes']['median']):,}", u05_doc, ssot_u5)
        assert t1["threads_reported"] == [1]

        for arm in ("q07_threads_8", "q07_threads_24"):
            a = c["arms"][arm]
            sp = c["speedups_vs_pre_c06"][arm]
            has(f"{a['wall_s']['median']:.3f} s", u05_doc, ssot_u5)
            has(f"{sp['wall_speedup_median']:.2f}×", u05_doc, ssot_u5)
            has(f"{int(a['peak_rss_bytes']['median']):,}", u05_doc)

    eb4 = u04["exp_b_component_ablation_fabric_24h"]
    assert eb4["all_arms_bit_identical"] is True
    dl4 = eb4["attributed_median_deltas_s"]
    has(f"{dl4['c06_single_thread_registry_saved_s']:.3f} s", u05_doc, ssot_u5)
    has(f"{dl4['c06_parallel_extra_registry_saved_s']:.3f} s", u05_doc, ssot_u5)
    has(f"{dl4['c07_single_thread_simulation_saved_s']:.3f} s", u05_doc, ssot_u5)
    has(f"{dl4['c08_single_thread_simulation_saved_s']:.3f} s", u05_doc, ssot_u5)
    has(f"{dl4['total_single_thread_wall_saved_s']:.3f} s", u05_doc)

    # 4. Verify authoritative U06 single-rounded numbers in U06_REAUDIT_CLOSEOUT.md & ssot_u6
    for city in ("fabric_compact_river_s11", "composite_river_s11"):
        c = u06["exp_a_same_session_flagships"][city]
        assert c["all_arms_bit_identical"] is True
        has(c["reference_state_digests"][-1]["sha256"][:8], u06_doc, ssot_u6)
        for arm in ("pre_c06", "q07_threads_1", "q07_threads_8", "q07_threads_24"):
            a = c["arms"][arm]
            has(f"{a['wall_s']['median']:.3f} s", u06_doc, ssot_u6)
            has(f"{a['wall_s']['min']:.3f}–{a['wall_s']['max']:.3f} s", u06_doc)
            has(f"{a['registry_build_s']['median']:.3f} s", u06_doc)
            has(f"{a['simulation_s']['median']:.3f} s", u06_doc)
            has(f"{int(a['peak_rss_bytes']['median']):,}", u06_doc)
            has(f"{a['cpu_pct']['median']:.0f}%", u06_doc)
            if arm != "pre_c06":
                sp = c["speedups_vs_pre_c06"][arm]
                has(f"{sp['wall_speedup_median']:.2f}×", u06_doc, ssot_u6)
                has(f"{sp['registry_speedup_median']:.2f}×", u06_doc)
                has(f"{sp['simulation_speedup_median']:.2f}×", u06_doc)
        assert c["arms"]["pre_c06"]["threads_reported"] == [1]
        assert c["arms"]["q07_threads_1"]["threads_reported"] == [1]
        assert c["arms"]["q07_threads_8"]["threads_reported"] == [8]
        assert c["arms"]["q07_threads_24"]["threads_reported"] == [24]
        checked += 4

    # Exp B (8-arm N=5 complete C08 ablation + leave-one-out C07/C08 deltas)
    eb6 = u06["exp_b_component_ablation_fabric_24h"]
    assert eb6["all_arms_bit_identical"] is True
    assert eb6["repeats"] >= 5
    for arm in (
        "pre_c06",
        "all_ablated_t1",
        "c06_only_t1",
        "c06_only_t24",
        "c06_c07_t1",
        "c06_c08_t1",
        "full_q07_t1",
        "full_q07_t24",
    ):
        a = eb6["arms"][arm]
        has(f"{a['wall_s']['median']:.3f} s", u06_doc)
        has(f"{a['wall_s']['min']:.3f}–{a['wall_s']['max']:.3f} s", u06_doc)
        has(f"{a['registry_build_s']['median']:.3f} s", u06_doc)
        has(f"{a['simulation_s']['median']:.3f} s", u06_doc)
        has(f"{int(a['peak_rss_bytes']['median']):,}", u06_doc)
    dl6 = eb6["attributed_median_deltas_s"]
    # Ablation completeness & non-confounding guards: no hidden unablated speedup and < 1s cross-phase shift
    assert dl6["unablated_residual_sim_vs_pre_c06_s"] <= 0.5, (
        f"unablated residual sim speedup too high: {dl6['unablated_residual_sim_vs_pre_c06_s']}"
    )
    assert abs(dl6["c06_cross_phase_sim_shift_under_ablate_c08_s"]) < 1.0, (
        f"cross-phase sim shift too high: {dl6['c06_cross_phase_sim_shift_under_ablate_c08_s']}"
    )
    checked += 2
    for key in (
        "unablated_residual_sim_vs_pre_c06_s",
        "c06_single_thread_registry_saved_s",
        "c06_parallel_24t_extra_registry_saved_s",
        "c06_cross_phase_sim_shift_under_ablate_c08_s",
        "c07_leave_one_out_simulation_saved_s",
        "c07_cumulative_under_ablate_c08_simulation_saved_s",
        "c08_leave_one_out_simulation_saved_s",
        "total_single_thread_wall_saved_vs_pre_c06_s",
        "total_single_thread_wall_saved_vs_all_ablated_s",
        "extra_parallel_24t_wall_saved_s",
    ):
        has(f"{dl6[key]:.3f} s", u06_doc, ssot_u6)

    # Exp C1/C2 signalized & multi-law (both wall times and SHA prefixes checked!)
    c1 = u06["exp_c_signalized_and_multilaw_parity"]["signalized_24h_flagship"]
    assert c1["bit_identical_all_arms_and_historical"] is True
    assert c1["save_resume_43200s_bit_identical"] is True
    has(str(c1["non_null_signalized_links"]), u06_doc, ssot_u6)
    has(f"{c1['pre_c06']['wall_s']:.3f} s", u06_doc, ssot_u6)
    has(f"{c1['q07_threads_1']['wall_s']:.3f} s", u06_doc, ssot_u6)
    has(f"{c1['q07_threads_8']['wall_s']:.3f} s", u06_doc, ssot_u6)
    has(f"{c1['save_43200s_wall_s']:.3f} s", u06_doc, ssot_u6)
    has(f"{c1['resume_86400s_wall_s']:.3f} s", u06_doc, ssot_u6)
    has(c1["state_digests"][-1]["sha256"], u06_doc, ssot_u6)
    for law_name, lr in u06["exp_c_signalized_and_multilaw_parity"]["multi_law_4h_flagship"].items():
        assert lr["bit_identical_pre_vs_q07_t1_vs_t8"] is True, law_name
        has(lr["state_digests"][-1]["sha256"][:12], u06_doc)
        has(f"{lr['pre_c06_wall_s']:.3f} s", u06_doc)
        has(f"{lr['q07_threads_1_wall_s']:.3f} s", u06_doc)
        has(f"{lr['q07_threads_8_wall_s']:.3f} s", u06_doc)

    # Exp D fabric-city cold vs warm SciPy
    ed = u06["exp_d_fabric_city_cli_vs_warm_scipy"]
    has(f"{ed['rust_release_cli_s']['median']:.3f} s", u06_doc, ssot_u6)
    has(f"{ed['rust_release_cli_s']['min']:.3f}–{ed['rust_release_cli_s']['max']:.3f} s", u06_doc, ssot_u6)
    has(f"{ed['python_cold_cli_s']['median']:.3f} s", u06_doc, ssot_u6)
    has(f"{ed['python_warm_inprocess_s']['median']:.3f} s", u06_doc, ssot_u6)
    has(f"{ed['speedup_vs_python_cold_cli_median']:.2f}×", u06_doc, ssot_u6)
    has(f"{ed['speedup_vs_python_warm_inprocess_median']:.2f}×", u06_doc, ssot_u6)
    has(f"{ed['python_scipy_import_s']:.3f} s", u06_doc, ssot_u6)

    # Exp E diagnose-mm exact attribution
    ee = u06["exp_e_diagnose_mm_door_to_leg_attribution"]
    attr = ee["manifest_bus_attribution"]
    assert attr["matches_receipt_requested"] is True
    assert attr["matches_receipt_no_stop_outward"] is True
    assert attr["matches_receipt_unreachable_total"] is True
    has(f"{ee['doors_unreachable_active']} / {ee['doors_total']}", u06_doc, ssot_u6)
    has(f"{100.0 * ee['doors_unreachable_active'] / ee['doors_total']:.1f}%", u06_doc, ssot_u6)
    has(f"{ee['unreachable_door_walk_s']['min_s']:.2f}", u06_doc, ssot_u6)
    has(f"{ee['unreachable_door_walk_s']['p50_s']:,.2f} s", u06_doc, ssot_u6)
    has(f"{ee['unreachable_door_walk_s']['p90_s']:,.2f} s", u06_doc, ssot_u6)
    has(f"{ee['unreachable_door_walk_s']['max_s']:,.2f} s", u06_doc, ssot_u6)
    has(f"{attr['bus_total_no_stop_unreachable']:,}", u06_doc, ssot_u6)
    has(f"{attr['bus_total_requested']:,}", u06_doc, ssot_u6)

    # 5. Zero hardcoded host paths in active Q06/Q07 tests & tools
    portable_targets = [
        *sorted((wt / "crates/metroflow-rust/tests").glob("q06_*.rs")),
        *sorted((wt / "crates/metroflow-control/tests").glob("q06_*.rs")),
        wt / "tools/research/q07_benchmark_and_ablation.py",
        wt / "tests/research/test_q07_benchmark_tool_20261208.py",
    ]
    for path in portable_targets:
        text = path.read_text(encoding="utf-8")
        for pat in HOST_PATH_PATTERNS:
            if pat in text:
                raise AssertionError(f"hardcoded host path {pat!r} found in {path}")
        checked += 1

    # 6. Governance PLAN.json immutability check
    plan = json.loads((wt / "docs/qim/PLAN.json").read_text(encoding="utf-8"))
    assert plan["acceptance_status"] == "FAILED"
    if plan.get("version") in ("1.5.0", "1.5.1"):
        prior_1_4 = wt / "artifacts/q09_production_release_20261213/PLAN_1_4.json"
        assert sha256_file(prior_1_4) == "2281f74952378fdf2e8e0073a0799e1742b69387a6c79836c20f46931c110e0c"
        prior_plan = json.loads(prior_1_4.read_text(encoding="utf-8"))
        assert prior_plan["acceptance_status"] == "FAILED"
        assert prior_plan["release_accepted"] is False
        assert isinstance(plan["release_accepted"], bool)
    else:
        assert plan["release_accepted"] is False
    checked += 2

    # 7. Assurance-size guardrail (Q06+Q07 docs <= Q06+Q07 code + tests)
    docs_bytes = sum(os.path.getsize(p) for p in glob.glob(str(ddir / "*.md")))
    ssot_q06_q07_bytes = len((ssot_r + ssot_c + ssot_u5 + ssot_u6).encode("utf-8"))
    total_docs_bytes = docs_bytes + ssot_q06_q07_bytes
    code_files = [
        wt / "crates/metroflow-rust/tests/q06_theory_checks.rs",
        wt / "crates/metroflow-control/src/qim_converge.rs",
        wt / "crates/metroflow-control/src/qim_zones.rs",
        wt / "crates/metroflow-rust/src/fabric_eval.rs",
        wt / "crates/metroflow-control/tests/q06_converge_cli.rs",
        wt / "crates/metroflow-control/tests/q06_scenarios_parity.rs",
        wt / "crates/metroflow-control/tests/q06_postproc_parity.rs",
        wt / "crates/metroflow-control/tests/q06_zones_audit_parity.rs",
        wt / "crates/metroflow-rust/tests/q06_fabric_eval_parity.rs",
        wt / "crates/metroflow-rust/tests/q06_registry_speed_parity.rs",
        wt / "crates/metroflow-rust/tests/q06_routing_opt_parity.rs",
        wt / "crates/metroflow-rust/tests/q06_road_step_parity.rs",
        wt / "tools/research/q07_benchmark_and_ablation.py",
        wt / "tools/research/q06_check_docs.py",
    ]
    code_bytes = sum(p.stat().st_size for p in code_files if p.is_file())
    assert total_docs_bytes <= code_bytes, (
        f"assurance inflation: docs+ssot={total_docs_bytes} > code={code_bytes}"
    )
    checked += 1

    # 8. Rule 8 generator invariance: ALWAYS verify pinned SHA-256 on disk (works in
    # shallow fetch-depth=1 clones and source archives), and additionally run
    # `git diff 7a203fc2` when full git history is present.
    for rel, expected_sha in RULE8_GENERATOR_SHA256.items():
        actual_sha = sha256_file(wt / rel)
        assert actual_sha == expected_sha, (
            f"Rule 8 violation on {rel}: expected {expected_sha}, got {actual_sha}"
        )
        checked += 1
    has_base = subprocess.run(
        ["git", "-C", str(wt), "cat-file", "-e", "7a203fc2^{commit}"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    git_diff_checked = False
    if has_base.returncode == 0:
        gen_diff = subprocess.check_output(
            ["git", "-C", str(wt), "diff", "7a203fc2", "--", *RULE8_GENERATOR_SHA256.keys()]
        )
        assert gen_diff == b"", "Rule 8 violation: atlas_fabric.rs or atlas_grow.rs modified!"
        git_diff_checked = True
        checked += 1

    # Cross-check C01/C09/U04/U06 reference digests are 100% identical
    for city in ("fabric_compact_river_s11", "composite_river_s11"):
        ref = c01["baselines"][city]["final_state_sha256"]
        assert c09["flagships"][city]["final_state_sha256"] == ref
        assert u04["exp_a_same_session_flagships"][city]["reference_state_digests"][-1]["sha256"] == ref
        assert u06["exp_a_same_session_flagships"][city]["reference_state_digests"][-1]["sha256"] == ref
        checked += 3

    return {
        "checked": checked,
        "docs_bytes": total_docs_bytes,
        "code_bytes": code_bytes,
        "ratio": total_docs_bytes / code_bytes,
        "git_diff_checked": git_diff_checked,
        "plan_version": plan.get("version", "1.4.0"),
        "release_accepted": plan["release_accepted"],
    }


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    wt = Path(args[0]).resolve() if args else Path(__file__).resolve().parents[2]
    res = verify_repo(wt)
    rel_state = "approved" if res["release_accepted"] else "unreleased"
    print(
        f"q06_check_docs OK: {res['checked']} assertions passed; "
        f"docs+ssot={res['docs_bytes']} <= code={res['code_bytes']} "
        f"(ratio={res['ratio']:.3f}); generator_sha256=OK "
        f"(git_diff={res['git_diff_checked']}); PLAN.json(v{res['plan_version']})=FAILED/{rel_state}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
