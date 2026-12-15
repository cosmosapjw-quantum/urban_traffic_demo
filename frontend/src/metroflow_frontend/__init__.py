"""Standalone standard-library-only MetroFlow frontend.

All scientific quantities and statuses originate in Rust receipts.
"""
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
from typing import Any


def _reject(token: str):
    raise ValueError(f"nonfinite receipt token: {token}")


def _unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate receipt key: {key}")
        result[key] = value
    return result


@dataclass(frozen=True)
class NativeReceipt:
    sha256: str
    payload: dict[str, Any]


def read_receipt(path: str | Path, expected_sha256: str | None = None) -> NativeReceipt:
    raw = Path(path).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest != expected_sha256:
        raise ValueError("receipt digest mismatch")
    data = json.loads(raw, parse_constant=_reject, object_pairs_hook=_unique_object)
    if not isinstance(data, dict):
        raise ValueError("native receipt must be a JSON object")
    return NativeReceipt(digest, data)


# Q04 receipts can contain whole epoch histories, exact dyadic matrices and
# consumed-file inventories. The default view selects bounded top-level native
# evidence; --raw remains the complete receipt. These fields are never combined
# into a new verdict, and an absent completion field stays absent.
_Q04_FIELDS = (
    "schema", "status", "scope", "passed", "pass", "failure", "reason",
    "full_q04_completion", "scientific_q04_pass", "publication_and_backup_pending",
    "native_scientific_consumer", "complete_prerequisite_pass", "prerequisite_pass",
    "complete_frontier_pass", "release_accepted", "gates",
    "case", "selected_policy", "selected_index", "initial_epoch", "final_epoch",
    "epoch", "update_index", "coverage", "fixture_count", "required_fixtures",
    "native_allocation_recomputed", "native_scientific_orchestration",
    "max_concurrent_physical_children", "actual_full_days", "new_actual_epochs",
    "new_physical_runs", "physical_days_launched",
    "contract_sha256", "frozen_full_q04_contract_sha256", "config_sha256",
    "jobs_sha256", "entry_gate_path", "entry_gate_sha256", "allocation_sha256",
    "source", "selected_source", "initial_source", "baseline_source", "final_source",
    "source_sha256", "state_sha256", "input_sha256", "checkpoint_sha256",
    "model_identity", "run_spec", "law", "canonical_law", "step_s", "full_day_s",
    "repeat_step_s", "native_evaluator_sha256", "compiled_module_sha256",
    "original_controller_sha256", "original_producer_sha256", "producer_lock_sha256",
    "compiled_completion_module_sha256", "completion_inputs_sha256",
    "validator_sha256", "physical_binaries",
    "binaries", "binary_sha256", "executable_sha256",
    "compiled_allocator_source_sha256", "compiled_response_source_sha256",
    "compiled_fixture_source_sha256", "historical_provenance",
    "python_scientific_runtime", "python_runtime_dependency",
    "old_oracle_pass_fields_used_as_authority", "historical_raw_mutated",
    "empirical_fit_or_prediction",
)


def _q04_schema(schema: Any) -> bool:
    return isinstance(schema, str) and (
        schema == "metroflow-nodewait-native-prerequisite-v1"
        or schema.startswith(("metroflow-full-q04-", "full_q04_", "q04_full_"))
    )


def presentation(receipt: NativeReceipt) -> dict[str, Any]:
    """Select display fields verbatim; do not infer a scientific verdict."""
    if receipt.payload.get("schema") in ("metroflow_qim_replay_v1", "metroflow_qim_spatial_v1"):
        return {**receipt.payload, "sha256": receipt.sha256}
    if _q04_schema(receipt.payload.get("schema")):
        return {"sha256": receipt.sha256, **{
            key: receipt.payload[key] for key in _Q04_FIELDS if key in receipt.payload
        }}
    keys = ("schema", "status", "scope", "model_identity", "scenario_identity",
            "original_v03", "release_accepted", "physical_horizon_s", "time_s",
            "nodes", "terminal", "ready", "next", "selected", "runs",
            "owner_requests", "owner_arrivals", "aggregates",
            "ring_runs", "network_runs", "ring_gate", "ring_aggregates",
            "all_fine_network_drained", "network_discriminator",
            "candidate_selected", "network_comparisons",
            "local_runs", "local_gate", "split_time_error_s", "split_speed_error_mps", "carry_jump_mps", "reset_max_jump_mps", "reset_max_time_delta_s", "max_relative_distance_residual", "parent_holds", "general_network_baseline", "network_rows", "gate_admissions",
            "general_kinetic_baseline", "spatial_exact", "fine_drained", "finite_volume_gate",
            "fv_runs", "spatial_groups", "temporal_comparisons", "max_fv_mass_error_m", "finite_volume_rows",
            "owner_gate", "restart_gate", "parallel_equal", "red_discriminator", "original_transport_ticks",
            "arms", "schedule_gate", "fleet_gate", "cut_gate", "k05_delays",
            "original_parent_aware_fixed_ceiling_q", "original_full_bus_activity_chain_ceiling_q", "source_cohorts", "original_registry_sha256", "quanta_per_person", "carrier_gate", "checkpoint_gate", "base_ticks_per_second",
            "pairs", "growth", "recurrent_gain", "stale_harm", "narrow_fixed", "growth_gate", "cutoff_s", "growth_limit_s", "slow_epoch_s",
            "config", "topology_sha256", "nodes", "links", "districts", "physical_vehicles", "road_runs", "road_people", "resident_count", "source_freight_rows", "snapshots", "work", "index_work", "physical_sha256", "input_sha256", "indexed", "resumed_from", "checkpoint_bytes", "connected_crossing_gate", "original_manifest_sha256", "original_unassessed_person_legs", "original_unassessed_cargo_g",
            "variant", "options", "threads", "same_physics", "same_snapshots", "checkpoint_sha256", "raw_sha256", "raw_bytes", "preparation_s", "window_s", "output_s", "hash_io_s", "total_s", "economy", "road_work", "allocation_instrumented", "allocation_total_alloc_realloc_requested_bytes", "plan", "phases", "census", "input_sha", "topology_sha", "source_sha", "source_city", "source_schedule", "carrier_groups", "runs", "person_cohorts", "cargo_rows", "links_on_routes", "rank_per_m", "start_s", "time_s", "logical_steps", "executed_steps", "skipped_steps", "snapshot", "prepare_s", "peak_rss_bytes", "peak_as_bytes", "address_space_limit_bytes", "terminal_ledger", "research_full_day_verified", "full_run_attempts", "full_elapsed_including_preparation_io_validation_s", "campaign_total_s", "same_k11_phase_states", "checkpoint_bytes_equal", "cut20_sha256", "full", "replay", "children", "failure", "last_valid_checkpoint", "wall_limit_s", "case", "law_identity", "registry_sha256", "heldout_registry", "cut8_sha256", "plan_archive_sha256", "plan_archive_bytes", "fine", "child", "research_full_days", "original_full_day_credit_from_research", "required_full_days", "required_refinements", "research_full_days_passed", "original_full_days_passed", "original_full_days_required", "original_8h_refinements_passed", "original_8h_refinements_required", "original_full_day_attempts_this_loop", "original_new_transport_ticks", "original_frontier", "native_prefix_pairs", "original_slots", "original_refinement_slots", "crosswalk", "product_review_authorized", "cases", "decision", "epoch_terminal", "research_decision", "new_research_full_days_passed", "lock_sha256", "verified_evidence_files", "verified_evidence_bytes", "predecessor_nodes", "pooled", "original", "scientific_claims", "migration", "remaining_decisions", "no_new_epoch", "automatic_next", "next_node", "implementation", "contract", "kernel", "steps", "state_values", "stage_count", "state_scalar_payload_bytes", "final", "final_state", "history", "routes", "group_completed", "diamond", "routing_response", "service", "workload", "braess_static", "map_integration", "allocations", "median_s", "times_s", "elapsed_s", "state_sha256")
    return {"sha256": receipt.sha256, **{key: receipt.payload[key] for key in keys
                                      if key in receipt.payload}}