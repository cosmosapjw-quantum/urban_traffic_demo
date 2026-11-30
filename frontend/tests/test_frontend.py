import hashlib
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
