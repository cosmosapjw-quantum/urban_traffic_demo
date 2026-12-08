#!/usr/bin/env python3
"""Repository-resident portable documentation and guardrail checker for Q06/Q07.

Runs anywhere without the external raw directory: verifies committed JSON numbers
against docs (single-rounded from raw floats), inline errata pointers, zero banned
prose words, zero hardcoded host paths in active tests/tools, assurance-to-code byte
ratio <= 1.0, Rule 8 generator invariance, and PLAN.json / main protection.

usage: python3 tools/research/q06_check_docs.py [REPO_ROOT]
"""

from __future__ import annotations

import glob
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
    "R02.md",
    "R06.md",
    "R07.md",
    "R08.md",
    "R09.md",
    "R10.md",
    "C03.md",
    "C04.md",
    "C09.md",
)

HOST_PATH_PATTERNS = ("/home/cosmosapjw",)


def verify_repo(wt: Path) -> dict[str, object]:
    rdir = wt / "results/q06_convergence_20261208"
    ddir = wt / "docs/qim/q06_convergence_20261208"

    c01 = json.loads((rdir / "c01_baseline_census.json").read_text(encoding="utf-8"))
    c09 = json.loads((rdir / "c09_convergent_campaign.json").read_text(encoding="utf-8"))
    u04 = json.loads((rdir / "u04_verified_ablation_and_readiness.json").read_text(encoding="utf-8"))
    ssot = (wt / "docs/qim/RESEARCH_SSOT_KO.md").read_text(encoding="utf-8")
    u05_doc = (ddir / "U05_READINESS_UPGRADE.md").read_text(encoding="utf-8")

    i_r = ssot.index("### 2026-12-08 수렴 이론 루프 `q06_convergence_20261208` `R01–R10` 완료")
    i_c = ssot.index("### 2026-12-08 수렴 코딩 루프 `q06_convergence_20261208` `C01–C10` 완료")
    i_u = ssot.index("### 2026-12-08 적대적 감사 후속 보정 및 검증 업그레이드")
    ssot_r = ssot[i_r:i_c]
    ssot_c = ssot[i_c:i_u]
    ssot_u = ssot[i_u:]

    checked = 0

    def has(needle: str, *texts: str) -> None:
        nonlocal checked
        norm = " ".join(needle.split())
        for t in texts:
            if norm not in " ".join(t.split()):
                raise AssertionError(f"missing {needle!r}")
            checked += 1

    # 1. Inline errata pointers in all historical Q06 docs
    for name in ERRATA_POINTER_FILES:
        txt = (ddir / name).read_text(encoding="utf-8")
        if "C10.md" not in txt and "U05_READINESS_UPGRADE.md" not in txt:
            raise AssertionError(f"missing inline errata pointer in {name}")
        checked += 1

    # 2. Zero banned words across Q06/Q07 docs and SSOT sections
    for p in sorted(glob.glob(str(ddir / "*.md"))):
        low = Path(p).read_text(encoding="utf-8").lower()
        for w in BANNED_WORDS:
            if w in low:
                raise AssertionError(f"banned word {w!r} found in {p}")
        checked += 1
    for label, txt in (("ssot_r", ssot_r), ("ssot_c", ssot_c), ("ssot_u", ssot_u)):
        low = txt.lower()
        for w in BANNED_WORDS:
            if w in low:
                raise AssertionError(f"banned word {w!r} found in {label}")
        checked += 1

    # 3. Verify U04 single-rounded numbers in U05_READINESS_UPGRADE.md and ssot_u
    for city in ("fabric_compact_river_s11", "composite_river_s11"):
        c = u04["exp_a_same_session_flagships"][city]
        assert c["all_arms_bit_identical"] is True
        has(c["reference_state_digests"][-1]["sha256"][:8], u05_doc, ssot_u)
        pre = c["arms"]["pre_c06"]
        has(f"{pre['wall_s']['median']:.3f} s", u05_doc, ssot_u)
        has(f"{pre['wall_s']['min']:.3f}–{pre['wall_s']['max']:.3f} s", u05_doc, ssot_u)
        has(f"{pre['registry_build_s']['median']:.3f} s", u05_doc, ssot_u)
        has(f"{pre['simulation_s']['median']:.3f} s", u05_doc, ssot_u)
        has(f"{int(pre['peak_rss_bytes']['median']):,}", u05_doc, ssot_u)

        t1 = c["arms"]["q07_threads_1"]
        sp1 = c["speedups_vs_pre_c06"]["q07_threads_1"]
        has(f"{t1['wall_s']['median']:.3f} s", u05_doc, ssot_u)
        has(f"{t1['wall_s']['min']:.3f}–{t1['wall_s']['max']:.3f} s", u05_doc, ssot_u)
        has(f"{sp1['wall_speedup_median']:.2f}×", u05_doc, ssot_u)
        has(f"{t1['registry_build_s']['median']:.3f} s", u05_doc, ssot_u)
        has(f"{sp1['registry_speedup_median']:.2f}×", u05_doc, ssot_u)
        has(f"{t1['simulation_s']['median']:.3f} s", u05_doc, ssot_u)
        has(f"{sp1['simulation_speedup_median']:.2f}×", u05_doc, ssot_u)
        has(f"{int(t1['peak_rss_bytes']['median']):,}", u05_doc, ssot_u)
        assert t1["threads_reported"] == [1]

        for arm in ("q07_threads_8", "q07_threads_24"):
            a = c["arms"][arm]
            sp = c["speedups_vs_pre_c06"][arm]
            has(f"{a['wall_s']['median']:.3f} s", u05_doc, ssot_u)
            has(f"{sp['wall_speedup_median']:.2f}×", u05_doc, ssot_u)
            has(f"{int(a['peak_rss_bytes']['median']):,}", u05_doc)

    # Exp B ablation deltas
    eb = u04["exp_b_component_ablation_fabric_24h"]
    assert eb["all_arms_bit_identical"] is True
    dl = eb["attributed_median_deltas_s"]
    has(f"{dl['c06_single_thread_registry_saved_s']:.3f} s", u05_doc, ssot_u)
    has(f"{dl['c06_parallel_extra_registry_saved_s']:.3f} s", u05_doc, ssot_u)
    has(f"{dl['c07_single_thread_simulation_saved_s']:.3f} s", u05_doc, ssot_u)
    has(f"{dl['c08_single_thread_simulation_saved_s']:.3f} s", u05_doc, ssot_u)
    has(f"{dl['total_single_thread_wall_saved_s']:.3f} s", u05_doc)

    # Exp C signalized & multi-law
    c1 = u04["exp_c_signalized_and_multilaw_parity"]["signalized_24h_flagship"]
    assert c1["bit_identical_all_arms_and_historical"] is True
    assert c1["save_resume_43200s_bit_identical"] is True
    has(str(c1["non_null_signalized_links"]), u05_doc, ssot_u)
    has(f"{c1['pre_c06']['wall_s']:.3f} s", u05_doc, ssot_u)
    has(f"{c1['q07_threads_1']['wall_s']:.3f} s", u05_doc, ssot_u)
    has(f"{c1['q07_threads_8']['wall_s']:.3f} s", u05_doc, ssot_u)
    has(c1["state_digests"][-1]["sha256"], u05_doc, ssot_u)
    for law_name, lr in u04["exp_c_signalized_and_multilaw_parity"]["multi_law_4h_flagship"].items():
        assert lr["bit_identical_pre_vs_q07_t1_vs_t8"] is True, law_name
        has(lr["state_digests"][-1]["sha256"][:12], u05_doc)

    # Exp D fabric-city cold vs warm SciPy
    ed = u04["exp_d_fabric_city_cli_vs_warm_scipy"]
    has(f"{ed['rust_release_cli_s']['median']:.3f} s", u05_doc, ssot_u)
    has(f"{ed['python_cold_cli_s']['median']:.3f} s", u05_doc, ssot_u)
    has(f"{ed['python_warm_inprocess_s']['median']:.3f} s", u05_doc, ssot_u)
    has(f"{ed['speedup_vs_python_cold_cli_median']:.2f}×", u05_doc, ssot_u)
    has(f"{ed['speedup_vs_python_warm_inprocess_median']:.2f}×", u05_doc, ssot_u)
    has(f"{ed['python_scipy_import_s']:.3f} s", u05_doc, ssot_u)

    # Exp E corrected diagnose-mm door-to-leg exact attribution
    ee = u04["exp_e_diagnose_mm_door_to_leg_attribution"]
    attr = ee["manifest_bus_attribution"]
    assert attr["matches_receipt_requested"] is True
    assert attr["matches_receipt_no_stop_outward"] is True
    assert attr["matches_receipt_unreachable_total"] is True
    has(f"{ee['doors_unreachable_active']} / {ee['doors_total']}", u05_doc, ssot_u)
    has(f"{100.0 * ee['doors_unreachable_active'] / ee['doors_total']:.1f}%", u05_doc, ssot_u)
    has(f"{ee['unreachable_door_walk_s']['min_s']:.2f} s", u05_doc, ssot_u)
    has(f"{ee['unreachable_door_walk_s']['p50_s']:,.2f} s", u05_doc, ssot_u)
    has(f"{ee['unreachable_door_walk_s']['p90_s']:,.2f} s", u05_doc, ssot_u)
    has(f"{ee['unreachable_door_walk_s']['max_s']:,.2f} s", u05_doc, ssot_u)
    has(f"{attr['bus_outward_no_stop_within_access']:,}", u05_doc, ssot_u)
    has(f"{attr['bus_total_no_stop_unreachable']:,}", u05_doc, ssot_u)
    has(f"{attr['bus_total_requested']:,}", u05_doc, ssot_u)

    # 4. Zero hardcoded host paths in active Q06/Q07 tests & tools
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

    # 5. Governance PLAN.json immutability check
    plan = json.loads((wt / "docs/qim/PLAN.json").read_text(encoding="utf-8"))
    assert plan["acceptance_status"] == "FAILED"
    assert plan["release_accepted"] is False
    checked += 2

    # 6. Assurance-size guardrail (Q06+Q07 docs <= Q06+Q07 code + tests)
    docs_bytes = sum(os.path.getsize(p) for p in glob.glob(str(ddir / "*.md")))
    ssot_q06_q07_bytes = len((ssot_r + ssot_c + ssot_u).encode("utf-8"))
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

    # 7. Rule 8 generator invariance (when inside a git checkout with 7a203fc2)
    gen_diff = subprocess.check_output(
        [
            "git",
            "-C",
            str(wt),
            "diff",
            "7a203fc2",
            "--",
            "crates/metroflow-rust/src/atlas_fabric.rs",
            "crates/metroflow-rust/src/atlas_grow.rs",
        ]
    )
    assert gen_diff == b"", "Rule 8 violation: atlas_fabric.rs or atlas_grow.rs modified!"
    checked += 1

    # Cross-check C01/C09 digests match U04 reference digests
    for city in ("fabric_compact_river_s11", "composite_river_s11"):
        assert c01["baselines"][city]["final_state_sha256"] == c09["flagships"][city]["final_state_sha256"]
        assert (
            c09["flagships"][city]["final_state_sha256"]
            == u04["exp_a_same_session_flagships"][city]["reference_state_digests"][-1]["sha256"]
        )
        checked += 2

    return {
        "checked": checked,
        "docs_bytes": total_docs_bytes,
        "code_bytes": code_bytes,
        "ratio": total_docs_bytes / code_bytes,
    }


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    wt = Path(args[0]).resolve() if args else Path(__file__).resolve().parents[2]
    res = verify_repo(wt)
    print(
        f"q06_check_docs OK: {res['checked']} assertions passed; "
        f"docs+ssot={res['docs_bytes']} <= code={res['code_bytes']} "
        f"(ratio={res['ratio']:.3f}); generator_diff=0; PLAN.json=FAILED/unreleased"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
