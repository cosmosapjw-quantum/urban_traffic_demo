import copy
import unittest

from metroflow_frontend import NativeReceipt
from metroflow_frontend.detailed import render_detailed_html


class DetailedReviewTests(unittest.TestCase):
    def setUp(self):
        self.city = {"identity": "city"}
        frame = {"time_s": 1800, "state_sha256": "state", "link_metrics": [[0, 0, 0]]}
        self.arm = {
            "schema": "metroflow_qim_spatial_v1",
            "city_identity": "city",
            "replica_scale": 1,
            "manifest_sha256": "manifest",
            "stream_sha256": "stream",
            "sections": [], "links": [{"id": "link"}], "link_count": 1,
            "frames": [frame], "view_box": [0, 0, 1, 1],
            "unobserved_digest_times_s": [], "review": {"enroute": True},
        }
        self.stock = {
            "schema": "metroflow_native_vehicle_class_review_v1",
            "status": "VERIFIED_MATCHED_REPLAY",
            "manifest_sha256": "manifest",
            "city_identity": "city",
            "original_stream_sha256": "stream",
            "fields": ["car_on_road", "freight_on_road", "bus_on_road",
                       "car_pending_entry", "freight_pending_entry", "bus_pending_entry"],
            "density_fields": ["car_vehicles_per_km","freight_vehicles_per_km","bus_vehicles_per_km"],
            "link_ids": ["link"],
            "frames": [{"time_s": 1800, "state_sha256": "state", "rows": [[0]*6]}],
            "state_sha256": "state",
        }

    def render(self, stock):
        arm = NativeReceipt("projection", self.arm)
        return render_detailed_html(arm, arm, self.city, self.stock, stock)

    def test_binding_valid(self):
        html = self.render(self.stock)
        self.assertIn("Urban traffic observatory", html)
        self.assertIn("native-data", html)
        self.assertNotIn("<iframe", html)

    def test_incompatible_native_receipts_fail(self):
        for key, value in [("status", "UNVERIFIED"), ("manifest_sha256", "different"),
                           ("original_stream_sha256", "different"), ("link_ids", ["wrong"]),
                           ("state_sha256", "wrong")]:
            with self.subTest(key=key):
                wrong = copy.deepcopy(self.stock)
                wrong[key] = value
                with self.assertRaises(ValueError):
                    self.render(wrong)
        wrong = copy.deepcopy(self.stock)
        wrong["frames"][0]["time_s"] = 3600
        with self.assertRaises(ValueError):
            self.render(wrong)
