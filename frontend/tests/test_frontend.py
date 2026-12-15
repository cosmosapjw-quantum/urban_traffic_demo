import hashlib
import os
import subprocess
import json
from pathlib import Path
import tempfile
import unittest
import sys
from metroflow_frontend import presentation, read_receipt


class FrontendTests(unittest.TestCase):
    def test_retains_negative_state_and_hash(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "receipt.json"
            d = {"schema": "test", "status": "BLOCKED", "original_v03": "BLOCKED_UNCHANGED",
                 "release_accepted": False, "data": [1, 2, 3]}
            raw = json.dumps(d).encode()
            p.write_bytes(raw)
            r = read_receipt(p, hashlib.sha256(raw).hexdigest())
            self.assertEqual(r.payload, d)
            self.assertEqual(presentation(r)["status"], "BLOCKED")
            self.assertIs(presentation(r)["release_accepted"], False)
            with self.assertRaises(ValueError):
                read_receipt(p, "0" * 64)

    def test_rejects_invalid_nonfinite(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "receipt.json"
            p.write_text('{"x":NaN}')
            with self.assertRaises(ValueError):
                read_receipt(p)

    def test_q04_science_and_publication_are_preserved_separately(self):
        from metroflow_frontend import NativeReceipt
        payload = {"schema": "metroflow-full-q04-scientific-gate-v1",
                   "scientific_q04_pass": True,
                   "publication_and_backup_pending": True,
                   "full_q04_completion": False,
                   "native_scientific_consumer": True,
                   "consumed_files": {"large": "inventory"}}
        provenance_fields = ("original_producer_sha256", "producer_lock_sha256",
                             "compiled_completion_module_sha256", "completion_inputs_sha256")
        payload.update({key: token * 64 for key, token in zip(provenance_fields, "abcd")})
        view = presentation(NativeReceipt("a" * 64, payload))
        for key in provenance_fields:
            self.assertEqual(view[key], payload[key])
        for key in ("scientific_q04_pass", "publication_and_backup_pending",
                    "full_q04_completion", "native_scientific_consumer"):
            self.assertIs(view[key], payload[key])
        self.assertNotIn("consumed_files", view)
        del payload["scientific_q04_pass"]
        self.assertNotIn("scientific_q04_pass", presentation(NativeReceipt("a" * 64, payload)))

    def test_rejects_duplicate_receipt_keys_at_any_depth(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "receipt.json"
            for raw in ('{"scientific_q04_pass":false,"scientific_q04_pass":true}',
                        '{"gates":{"complete":false,"complete":true}}'):
                with self.subTest(raw=raw):
                    p.write_text(raw)
                    with self.assertRaisesRegex(ValueError, "duplicate receipt key"):
                        read_receipt(p)

    def test_no_scientific_python_import(self):
        self.assertFalse({"numpy", "jax", "torch", "metroflow", "_metroflow_rust"} & sys.modules.keys())

    def test_actual_k01_readonly_discriminator(self):
        root = Path(__file__).resolve().parents[2]
        path = root / "artifacts/akm3_k01_order_conditional_20261129/C07_summary.json"
        raw = path.read_bytes()
        receipt = read_receipt(path, hashlib.sha256(raw).hexdigest())
        view = presentation(receipt)
        self.assertEqual(view["selected"], "Context")
        self.assertEqual(view["runs"], 112)
        self.assertEqual(view["aggregates"], receipt.payload["aggregates"])
        self.assertFalse(view["release_accepted"])
        self.assertEqual(view["original_v03"], "BLOCKED_UNCHANGED")

    def test_k02_preserves_negative_selection_and_censored_comparison(self):
        root = Path(__file__).resolve().parents[2]
        path = root / "artifacts/akm3_k02_coupled_clock_20261129/C07_summary.json"
        raw = path.read_bytes()
        receipt = read_receipt(path, hashlib.sha256(raw).hexdigest())
        view = presentation(receipt)
        self.assertEqual(view["status"], "BOUNDED_P1_FALLBACK")
        self.assertEqual(view["selected"], "akm2-p1-conditional-marked-clock-eta8-v0")
        self.assertTrue(view["ring_gate"])
        self.assertFalse(view["all_fine_network_drained"])
        self.assertFalse(view["candidate_selected"])
        self.assertIsNone(view["network_comparisons"][1]["conditional_vs_original_marked_w1_s"])
        self.assertEqual(view["network_runs"], 36)
        self.assertFalse(view["release_accepted"])

    def test_k03_preserves_local_success_and_network_failure(self):
        root = Path(__file__).resolve().parents[2]
        path = root / "artifacts/akm3_k03_velocity_transfer_20261129/C07_summary.json"
        receipt = read_receipt(path)
        view = presentation(receipt)
        self.assertEqual(view["status"], "BOUNDED_P1_FALLBACK")
        self.assertEqual(view["selected"], "akm2-p1-conditional-marked-clock-eta8-v0")
        self.assertTrue(view["local_gate"])
        self.assertFalse(view["all_fine_network_drained"])
        self.assertFalse(view["candidate_selected"])
        self.assertEqual(view["network_comparisons"], receipt.payload["network_comparisons"])
        self.assertEqual(view["network_runs"], 18)
        self.assertFalse(view["release_accepted"])

    def test_k04_scoped_supply_not_general_kinetics(self):
        root = Path(__file__).resolve().parents[2]
        receipt = read_receipt(root / "artifacts/akm3_k04_aligned_rank_supply_20261129/C07_summary.json")
        view = presentation(receipt)
        self.assertEqual(view["status"], "SCOPED_SUPPLY_SELECTED")
        self.assertEqual(view["selected"], "akm3-k04-aligned-footprint-rank-v0")
        self.assertEqual(view["general_kinetic_baseline"], "akm2-p1-conditional-marked-clock-eta8-v0")
        self.assertTrue(view["spatial_exact"])
        self.assertTrue(view["fine_drained"])
        self.assertTrue(view["finite_volume_gate"])
        self.assertEqual(view["network_runs"], 60)
        self.assertEqual(view["fv_runs"], 36)
        self.assertEqual(view["spatial_groups"], receipt.payload["spatial_groups"])
        self.assertFalse(view["release_accepted"])

    def test_k07_actual_carrier_arrival_receipt_and_residual(self):
        root = Path(__file__).resolve().parents[2]
        receipt = read_receipt(root / "artifacts/akm3_k07_dynamic_carriers_20261129/C07_summary.json")
        view = presentation(receipt)
        self.assertEqual(view["status"], "DYNAMIC_CARRIER_MANIFEST_SCOPED")
        self.assertTrue(view["carrier_gate"])
        self.assertTrue(view["checkpoint_gate"])
        self.assertEqual(view["network_runs"], 9)
        self.assertEqual(view["network_rows"], receipt.payload["network_rows"])
        self.assertEqual(view["network_rows"][3]["bus"]["completed_chain_q"], 0)
        self.assertGreater(view["network_rows"][8]["original_bus_unassessed_trip_q"], 0)
        self.assertFalse(view["release_accepted"])

    def test_k08_paired_harm_gain_and_growth_receipt(self):
        root = Path(__file__).resolve().parents[2]
        receipt = read_receipt(root / "artifacts/akm3_k08_passage_luti_20261129/C07_summary.json")
        view = presentation(receipt)
        self.assertEqual(view["status"], "PASSAGE_LUTI_SCOPED")
        self.assertTrue(view["recurrent_gain"] and view["stale_harm"] and view["growth_gate"])
        self.assertEqual(view["growth"], receipt.payload["growth"])
        self.assertEqual(view["growth"][0]["final_growth"]["allocations"], [3, 7])
        self.assertFalse(view["release_accepted"])

    def test_k09_connected_scale_residual_and_snapshot_receipt(self):
        root = Path(__file__).resolve().parents[2]
        path = root / "artifacts/akm3_k09_connected_scale_20261129/runs/n100000-dt4-stress1.summary.json"
        receipt = read_receipt(path)
        view = presentation(receipt)
        self.assertEqual(view["resident_count"], 100000)
        self.assertTrue(view["connected_crossing_gate"])
        self.assertEqual(view["snapshots"], receipt.payload["snapshots"])
        self.assertGreater(view["snapshots"][-1]["active_runs"], 0)
        self.assertFalse(view["release_accepted"])

    def test_k10_exact_simd_economy_receipt(self):
        root = Path(__file__).resolve().parents[2]
        receipt = read_receipt(root / "artifacts/akm3_k10_matched_economy_20261129/C06_tracer.json")
        view = presentation(receipt)
        self.assertTrue(view["same_physics"])
        self.assertEqual(view["snapshots"], receipt.payload["snapshots"])
        self.assertGreater(view["economy"]["skipped_steps"], 0)
        self.assertEqual(view["economy"], receipt.payload["economy"])
        self.assertFalse(view["release_accepted"])

    def test_k11_weighted_prefix_preserves_unassessed_demand(self):
        root = Path(__file__).resolve().parents[2]
        path = root / "artifacts/akm3_k11_original_preflight_20261130/runs/evening_resume.json"
        receipt = read_receipt(path)
        view = presentation(receipt)
        self.assertEqual(view["phases"], receipt.payload["phases"])
        self.assertEqual(view["plan"]["links"], 1586)
        self.assertGreater(view["phases"][-1]["source_unassessed_q"]["bus"], 0)
        self.assertEqual(view["phases"][-1]["runs"]["planned"], 28)
        self.assertFalse(view["release_accepted"])
        self.assertEqual(view["original_v03"], "BLOCKED_UNCHANGED")

    def test_k12_full_day_does_not_hide_unsupported_demand(self):
        root = Path(__file__).resolve().parents[2]
        path = root / "artifacts/akm3_k12_valley_full_day_20261130/runs/RECEIPT.json"
        receipt = read_receipt(path)
        view = presentation(receipt)
        self.assertEqual(view["status"], "VERIFIED_SCOPED_FULL_DAY")
        self.assertTrue(view["research_full_day_verified"])
        self.assertEqual(view["terminal_ledger"], receipt.payload["terminal_ledger"])
        self.assertGreater(view["terminal_ledger"]["person_total"]["unsupported_q"], 0)
        self.assertEqual(view["full"]["time_s"], 86400)
        self.assertFalse(view["release_accepted"])
        self.assertEqual(view["original_v03"], "BLOCKED_UNCHANGED")

    def test_k13_heldout_full_day_preserves_unsupported_and_fixed_policy(self):
        root = Path(__file__).resolve().parents[2] / "artifacts/akm3_k13_heldout_cities_20261130/runs"
        for city, links, bus in (("river_weekday_s17", 3158, 1006141920000), ("coastal_weekend_s41", 2696, 0)):
            with self.subTest(city=city):
                receipt = read_receipt(root / city / "RECEIPT.json")
                view = presentation(receipt)
                self.assertTrue(view["research_full_day_verified"])
                self.assertEqual(view["full"]["time_s"], 86400)
                self.assertEqual(view["full"]["plan"]["links"], links)
                self.assertEqual(view["terminal_ledger"], receipt.payload["terminal_ledger"])
                self.assertEqual(view["terminal_ledger"]["person_by_mode"]["bus"]["completed_q"], bus)
                self.assertGreater(view["terminal_ledger"]["person_total"]["unsupported_q"], 0)
                self.assertFalse(view["release_accepted"])
                self.assertEqual(view["original_v03"], "BLOCKED_UNCHANGED")

    def test_k14_original_contract_fails_closed(self):
        root = Path(__file__).resolve().parents[2]
        receipt = read_receipt(root / "artifacts/akm3_k14_product_contract_20261130/C08_review.json")
        view = presentation(receipt)
        self.assertEqual(view["status"], "BLOCKED_TERMINAL")
        self.assertEqual(view["research_full_days_passed"], 3)
        self.assertEqual(view["original_full_days_passed"], 0)
        self.assertEqual(view["original_8h_refinements_passed"], 0)
        self.assertEqual(view["original_frontier"]["failure"]["kind"], "Resource")
        self.assertTrue(view["original_frontier"]["rollback_exact"])
        self.assertEqual(len(view["original_slots"]), 9)
        self.assertTrue(all(r["credit"] == 0 for r in view["original_slots"]))
        self.assertFalse(view["release_accepted"])

    def test_k15_terminal_scope_and_undefined_conditional(self):
        root = Path(__file__).resolve().parents[2]
        receipt = read_receipt(root / "artifacts/akm3_k15_terminal_synthesis_20261130/C07_synthesis.json")
        view = presentation(receipt)
        self.assertTrue(view["epoch_terminal"])
        self.assertTrue(view["no_new_epoch"])
        self.assertIsNone(view["next_node"])
        self.assertEqual(view["research_full_days_passed"], 3)
        self.assertEqual(view["original_full_days_passed"], 0)
        self.assertEqual(view["pooled"]["total"]["completed_q"], 3249167699040000)
        self.assertIsNone(view["pooled"]["mode_totals"]["noncar"]["conditional_completion_fraction"])
        self.assertFalse(view["release_accepted"])
        self.assertFalse(view["migration"]["legacy_full_port"])

    def test_q04_prerequisite_pass_does_not_become_completion(self):
        from metroflow_frontend import NativeReceipt

        payload = {
            "schema": "metroflow-nodewait-native-prerequisite-v1",
            "status": "VERIFIED_SCOPED_NATIVE_PREREQUISITE",
            "complete_prerequisite_pass": True,
            "full_q04_completion": False,
            "selected_policy": "exchange_j50",
            "selected_index": 2,
            "gates": {"source_preserved": True, "all_18_days_admitted": True},
            "selected_source": {"manifest_sha256": "a" * 64},
            "compiled_module_sha256": "b" * 64,
            "levels": [["large scientific payload"]],
            "analysis": {"large": ["exact dyadic matrix"]},
            "consumed_files": [{"path": "large inventory"}],
            "scope": "original nodewait prerequisite only",
        }
        view = presentation(NativeReceipt("c" * 64, payload))
        for field in ("status", "complete_prerequisite_pass", "full_q04_completion",
                      "selected_policy", "selected_index", "gates", "selected_source",
                      "compiled_module_sha256", "scope"):
            self.assertEqual(view[field], payload[field])
        self.assertIs(view["complete_prerequisite_pass"], True)
        self.assertIs(view["full_q04_completion"], False)
        self.assertFalse({"levels", "analysis", "consumed_files"} & view.keys())

    def test_q04_display_preserves_negative_missing_and_component_statuses(self):
        from metroflow_frontend import NativeReceipt

        for schema in ("full_q04_campaign_component_v1",
                       "metroflow-full-q04-physical-verification-v1",
                       "q04_full_frontier_epoch_v1"):
            payload = {"schema": schema, "passed": False, "status": "BLOCKED",
                       "gates": {"coverage": False}, "contract_sha256": "d" * 64,
                       "jobs": [{"many": "epochs"}], "fixtures": [{"large": "input"}]}
            view = presentation(NativeReceipt("e" * 64, payload))
            self.assertIs(view["passed"], False)
            self.assertEqual(view["gates"], {"coverage": False})
            self.assertEqual(view["contract_sha256"], payload["contract_sha256"])
            self.assertNotIn("full_q04_completion", view)
            self.assertFalse({"jobs", "fixtures"} & view.keys())
        # Presentation is not an independent scientific gate. Preserve provided
        # fields even when a malformed receipt contradicts itself.
        payload = {"schema": "full_q04_test_v1", "passed": True,
                   "full_q04_completion": False, "gates": {"required": False}}
        view = presentation(NativeReceipt("f" * 64, payload))
        self.assertIs(view["passed"], True)
        self.assertIs(view["full_q04_completion"], False)
        self.assertIs(view["gates"]["required"], False)

    def _q04_fixture_root(self):
        directory = os.environ.get("METROFLOW_Q04_NATIVE_FIXTURE_ROOT")
        if not directory:
            self.skipTest("set METROFLOW_Q04_NATIVE_FIXTURE_ROOT for actual C04 receipt checks")
        return Path(directory)

    def test_actual_q04_native_entry_display(self):
        path = self._q04_fixture_root() / "entry" / "ENTRY_GATE.json"
        raw = path.read_bytes()
        receipt = read_receipt(path, hashlib.sha256(raw).hexdigest())
        view = presentation(receipt)
        self.assertEqual(view["schema"], "metroflow-nodewait-native-prerequisite-v1")
        self.assertIs(view["complete_prerequisite_pass"], True)
        self.assertIs(view["full_q04_completion"], False)
        self.assertEqual(view["selected_policy"], "exchange_j50")
        self.assertEqual(view["gates"], receipt.payload["gates"])
        self.assertEqual(view["historical_provenance"], receipt.payload["historical_provenance"])
        self.assertNotIn("levels", view)
        self.assertNotIn("consumed_files", view)
        self.assertEqual(json.loads(json.dumps(view)), view)

    def test_actual_q04_native_allocation_display_and_cli_raw(self):
        path = self._q04_fixture_root() / "allocation_fixtures.json"
        raw = path.read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        receipt = read_receipt(path, digest)
        view = presentation(receipt)
        self.assertIs(view["passed"], True)
        self.assertEqual(view["fixture_count"], 7)
        self.assertEqual(view["required_fixtures"], receipt.payload["required_fixtures"])
        self.assertEqual(view["compiled_allocator_source_sha256"],
                         receipt.payload["compiled_allocator_source_sha256"])
        self.assertIs(view["empirical_fit_or_prediction"], False)
        self.assertNotIn("fixtures", view)
        self.assertNotIn("calibration", view)
        for raw_flag in ([], ["--raw"]):
            completed = subprocess.run(
                [sys.executable, "-m", "metroflow_frontend", str(path),
                 "--sha256", digest, *raw_flag],
                capture_output=True, text=True, check=False)
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertEqual(json.loads(completed.stdout),
                             receipt.payload if raw_flag else view)
