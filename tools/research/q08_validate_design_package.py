#!/usr/bin/env python3
"""Fail-closed validator for the Q08 machine-readable readiness-transition design package.

Checks strict duplicate-key-free JSON parsing, SHA-256 & byte-size manifest bindings,
total package size bound (<= 64,000 B), zero banned English prose words, baseline metric
consistency against committed repository JSON artifacts (u06, PLAN.json, Q04 SCIENTIFIC_GATE,
density_gap_split_7a203fc2, Rule 8 generator digests), cross-file BLK/UGD referential
integrity, and execution DAG acyclicity.

usage: python3 tools/research/q08_validate_design_package.py [REPO_ROOT]
"""

from __future__ import annotations

import hashlib
import json
import sys
from collections import deque
from pathlib import Path
from typing import Any

PACKAGE_REL = Path("docs/qim/q08_readiness_design_20261209")
MAX_PACKAGE_BYTES = 64_000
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


def _no_duplicate_keys_hook(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for k, v in pairs:
        if k in out:
            raise ValueError(f"duplicate JSON key: {k!r}")
        out[k] = v
    return out


def load_strict_json(path: Path) -> Any:
    raw = path.read_text(encoding="utf-8")
    return json.loads(raw, object_pairs_hook=_no_duplicate_keys_hook)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_dag_acyclic(stages: list[dict[str, Any]]) -> list[str]:
    ids = [str(s["id"]) for s in stages]
    if len(ids) != len(set(ids)):
        raise AssertionError("duplicate stage ID in execution DAG")
    id_set = set(ids)
    indeg: dict[str, int] = {sid: 0 for sid in ids}
    adj: dict[str, list[str]] = {sid: [] for sid in ids}
    for s in stages:
        sid = str(s["id"])
        for dep in s.get("depends_on", []):
            if dep not in id_set:
                raise AssertionError(f"stage {sid} depends on unknown stage {dep!r}")
            adj[dep].append(sid)
            indeg[sid] += 1
    q = deque(sid for sid in ids if indeg[sid] == 0)
    order: list[str] = []
    while q:
        cur = q.popleft()
        order.append(cur)
        for nxt in adj[cur]:
            indeg[nxt] -= 1
            if indeg[nxt] == 0:
                q.append(nxt)
    if len(order) != len(ids):
        raise AssertionError("execution DAG contains a cycle")
    return order


def verify_package(repo_root: Path) -> dict[str, Any]:
    pkg_dir = repo_root / PACKAGE_REL
    manifest_path = pkg_dir / "PACKAGE_MANIFEST.json"
    if not manifest_path.is_file():
        raise FileNotFoundError(f"missing {manifest_path}")

    manifest = load_strict_json(manifest_path)
    assert manifest["schema"] == "metroflow_q08_design_package_manifest_v1"
    entries = manifest["files"]
    assert isinstance(entries, list) and len(entries) == 6
    assert manifest["file_count"] == len(entries)

    checked = 0
    docs: dict[str, dict[str, Any]] = {}
    total_payload = 0
    for entry in entries:
        fname = str(entry["filename"])
        fpath = pkg_dir / fname
        if not fpath.is_file():
            raise FileNotFoundError(f"missing manifest file {fpath}")
        raw_bytes = fpath.read_bytes()
        assert len(raw_bytes) == entry["bytes"], f"byte size mismatch on {fname}"
        actual_sha = hashlib.sha256(raw_bytes).hexdigest()
        assert actual_sha == entry["sha256"], f"SHA-256 mismatch on {fname}"
        doc = load_strict_json(fpath)
        assert doc["schema"] == entry["schema"], f"schema mismatch on {fname}"
        low = raw_bytes.decode("utf-8").lower()
        for w in BANNED_WORDS:
            if w in low:
                raise AssertionError(f"banned word {w!r} found in {fname}")
        docs[fname] = doc
        total_payload += len(raw_bytes)
        checked += 4

    manifest_raw = manifest_path.read_bytes()
    for w in BANNED_WORDS:
        if w in manifest_raw.decode("utf-8").lower():
            raise AssertionError(f"banned word {w!r} found in PACKAGE_MANIFEST.json")
    assert total_payload == manifest["total_payload_bytes"]
    total_all = total_payload + len(manifest_raw)
    assert total_all <= MAX_PACKAGE_BYTES, (
        f"design package exceeds size guardrail: {total_all} > {MAX_PACKAGE_BYTES}"
    )
    checked += 3

    # Cross-check 00_q07_baseline_readiness_report.json against committed U06 JSON
    rep = docs["00_q07_baseline_readiness_report.json"]
    u06 = load_strict_json(
        repo_root / "results/q06_convergence_20261208/u06_verified_ablation_and_readiness.json"
    )
    comp_a = rep["section_2_fixes_and_measured_results"]["budget_memory_and_thread_provenance"][
        "exp_a_same_session_interleaved_ab"
    ]["flagships"]["composite_river_s11"]["arms"]
    u06_comp = u06["exp_a_same_session_flagships"]["composite_river_s11"]["arms"]
    assert comp_a["pre_c06"]["wall_median_s"] == round(u06_comp["pre_c06"]["wall_s"]["median"], 3)
    assert comp_a["threads_1_default"]["wall_median_s"] == round(
        u06_comp["q07_threads_1"]["wall_s"]["median"], 3
    )
    eb_rep = rep["section_2_fixes_and_measured_results"]["exp_b_complete_8_arm_interleaved_ablation"]
    eb_u06 = u06["exp_b_component_ablation_fabric_24h"]["attributed_median_deltas_s"]
    assert eb_rep["component_attribution"]["C06"]["registry_saved_s"] == round(
        eb_u06["c06_single_thread_registry_saved_s"], 3
    )
    assert eb_rep["component_attribution"]["C08"]["simulation_saved_s"] == round(
        eb_u06["c08_leave_one_out_simulation_saved_s"], 3
    )
    assert eb_rep["additive_closure"]["total_single_thread_saved_vs_all_ablated_t1_s"] == round(
        eb_u06["total_single_thread_wall_saved_vs_all_ablated_s"], 3
    )
    ee_rep = rep["section_2_fixes_and_measured_results"][
        "exp_c_to_e_signalized_multilaw_fabric_city_and_diagnose_mm"
    ]["exp_e_diagnose_mm"]
    ee_u06 = u06["exp_e_diagnose_mm_door_to_leg_attribution"]
    assert ee_rep["unreachable_doors"] == ee_u06["doors_unreachable_active"]
    assert ee_rep["total_doors"] == ee_u06["doors_total"]
    assert ee_rep["bus_total_no_stop_within_access"] == (
        ee_u06["manifest_bus_attribution"]["bus_total_no_stop_unreachable"]
    )
    assert ee_rep["bus_trips_requested"] == ee_u06["manifest_bus_attribution"]["bus_total_requested"]
    not_ready_rows = [
        r for r in rep["section_4_updated_readiness_matrix"]["rows"] if r["verdict"] == "NOT_READY"
    ]
    assert len(not_ready_rows) == 2
    checked += 10

    # Cross-check 01_blocker_taxonomy_and_governance_gates.json against PLAN.json, Q04 gate,
    # density_gap_split_7a203fc2.json, and Rule 8 generator files on disk
    tax = docs["01_blocker_taxonomy_and_governance_gates.json"]
    inv = tax["protected_invariants"]
    plan_path = repo_root / inv["plan_json_path"]
    assert sha256_file(plan_path) == inv["plan_json_sha256"]
    plan = load_strict_json(plan_path)
    assert plan["acceptance_status"] == inv["plan_json_acceptance_status"] == "FAILED"
    assert plan["release_accepted"] is inv["plan_json_release_accepted"] is False
    for rel_gen, expected_sha in inv["rule8_generator_sha256"].items():
        assert sha256_file(repo_root / rel_gen) == expected_sha
    q04_sg = load_strict_json(repo_root / inv["q04_scientific_gate_path"])
    assert q04_sg["publication_and_backup_pending"] is inv["q04_publication_and_backup_pending"]
    assert len(q04_sg["consumed_files"]) == inv["q04_consumed_files_count"]

    dg = load_strict_json(
        repo_root / "results/city_morphology_20261207/fabric_v2/density_gap_split_7a203fc2.json"
    )
    blk_t1_01 = next(b for b in tax["blockers"] if b["id"] == "BLK-T1-01")
    for fam, val in blk_t1_01["baseline_metrics"]["both_blocks_per_km2_ratio_median_by_family"].items():
        assert val == round(dg["builds"]["both"]["families"][fam]["blocks_per_km2_ratio_median"], 3)
    for fam, val in blk_t1_01["baseline_metrics"]["own_band_use_over_town_geomean_by_family"].items():
        assert val == round(dg["builds"]["both"]["families"][fam]["own_band_use_over_town_geometric_mean"], 3)
    checked += 17

    # Cross-file referential integrity across 01, 02, 03, 04, 05
    ugd_ids = {u["id"] for u in tax["user_governance_decisions"]}
    blk_ids = {b["id"] for b in tax["blockers"]}
    assert ugd_ids == {"UGD-1", "UGD-2", "UGD-3", "UGD-4"}

    t1 = docs["02_track_t1_scientific_and_morphology_design.json"]
    t2 = docs["03_track_t2_production_and_release_design.json"]
    dag = docs["04_execution_dag_tdd_and_verification_contract.json"]
    handoff = docs["05_agent_handoff_protocol.json"]

    addressed_blks: set[str] = set()
    cluster_ids: set[str] = set()
    for track_doc in (t1, t2):
        for cl in track_doc["clusters"]:
            cid = str(cl["id"])
            assert cid not in cluster_ids, f"duplicate cluster ID {cid}"
            cluster_ids.add(cid)
            for bid in cl["addresses_blockers"]:
                assert bid in blk_ids, f"cluster {cid} references unknown blocker {bid}"
                addressed_blks.add(bid)
            for uid in cl["requires_decisions"]:
                assert uid in ugd_ids, f"cluster {cid} references unknown UGD {uid}"
    assert addressed_blks == blk_ids, f"unaddressed blockers: {blk_ids - addressed_blks}"

    stage_order = verify_dag_acyclic(dag["stages"])
    stage_ids = set(stage_order)
    assert cluster_ids.issubset(stage_ids), f"clusters missing from DAG: {cluster_ids - stage_ids}"
    for st in dag["stages"]:
        for uid in st["blocked_until_user_decisions"]:
            assert uid in ugd_ids, f"stage {st['id']} references unknown UGD {uid}"

    # Verify handoff state pins match taxonomy invariants
    hs = handoff["state_to_verify"]
    assert hs["plan_json_sha256"] == inv["plan_json_sha256"]
    assert hs["rule8_generator_sha256"] == inv["rule8_generator_sha256"]
    assert hs["origin_main_immutable_sha"] == inv["origin_main_sha"]
    checked += 12

    return {
        "checked": checked,
        "files_verified": len(entries) + 1,
        "total_bytes": total_all,
        "max_bytes": MAX_PACKAGE_BYTES,
        "blockers_covered": len(addressed_blks),
        "ugd_count": len(ugd_ids),
        "dag_order": stage_order,
    }


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    root = Path(args[0]).resolve() if args else Path(__file__).resolve().parents[2]
    res = verify_package(root)
    print(
        f"q08_validate_design_package OK: {res['checked']} assertions passed across "
        f"{res['files_verified']} JSON files ({res['total_bytes']} <= {res['max_bytes']} B); "
        f"blockers={res['blockers_covered']}/8, ugds={res['ugd_count']}, "
        f"dag_stages={len(res['dag_order'])} acyclic"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
