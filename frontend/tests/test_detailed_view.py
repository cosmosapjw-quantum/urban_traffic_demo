import copy
import unittest

from metroflow_frontend import NativeReceipt
from metroflow_frontend.detailed import render_detailed_html


class DetailedReviewTests(unittest.TestCase):
    def setUp(self):
        self.city = {"identity": "city"}
        frame = {"time_s": 1800, "state_sha256": "c" * 64, "link_metrics": [[0, 0, 0]]}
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
            "frames": [{"time_s": 1800, "state_sha256": "c" * 64, "rows": [[0]*6]}],
            "state_sha256": "c" * 64,
        }

    def render(self, stock):
        arm = NativeReceipt("projection", self.arm)
        return render_detailed_html(arm, arm, self.city, self.stock, stock)

    def test_binding_valid(self):
        html = self.render(self.stock)
        self.assertIn("Urban traffic observatory", html)
        self.assertIn("native-data", html)
        self.assertNotIn("<iframe", html)

    def test_header_uses_placed_residents_only(self):
        self.city.update({
            "requested_population": 205, "unplaced_residents": 5,
            "blocks": [{"id": "a", "area_m2": 1, "boundary": [], "residents": 200}],
        })
        html = self.render(self.stock)
        self.assertIn("200 residents", html)
        self.assertNotIn("205 residents", html)
        self.city["unplaced_residents"] = 3
        with self.assertRaises(ValueError):
            self.render(self.stock)

    def test_projected_layer_uses_native_coordinate_rounding(self):
        from metroflow_frontend.spatial import _city_layer
        self.city.update({
            "roadmap": {"nodes": [{"id": "n", "xyz": [1.25, 2.25, 0]}]},
            "blocks": [{"id": "a", "area_m2": 1, "boundary": ["n"], "residents": 200}],
        })
        layer = _city_layer(self.arm, self.city, None)
        self.assertEqual(layer["blocks"][0]["ring"], [[1.3, -2.3]])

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


class CityZoneTests(unittest.TestCase):
    """Zones are the blocks joined across local streets; a fabric receipt names their districts."""

    def city(self):
        # 3 x 2 nodes, two blocks side by side split by a local street, a third across a collector
        nodes = {"a": (0, 0), "b": (100, 0), "c": (200, 0), "d": (0, 100), "e": (100, 100), "f": (200, 100),
                 "g": (0, 200), "h": (100, 200)}
        def sec(u, v, h):
            return {"start": u, "end": v, "hierarchy": h}
        sections = [sec("a", "b", "local"), sec("b", "c", "local"), sec("d", "e", "collector"), sec("e", "f", "collector"),
                    sec("a", "d", "local"), sec("b", "e", "local"), sec("c", "f", "local"),
                    sec("d", "g", "local"), sec("e", "h", "local"), sec("g", "h", "local")]
        def block(i, ring, use, residents):
            xs = [nodes[n][0] for n in ring]
            ys = [nodes[n][1] for n in ring]
            return {"id": i, "boundary": ring, "area_m2": 10000.0, "use": use, "residents": residents, "jobs": 1,
                    "xy": [sum(xs) / len(xs), sum(ys) / len(ys)]}
        blocks = [block("0", ["a", "b", "e", "d"], "residential", 10), block("1", ["b", "c", "f", "e"], "mixed", 20),
                  block("2", ["d", "e", "h", "g"], "commercial", 0)]
        return {"identity": "city", "blocks": blocks,
                "roadmap": {"nodes": [{"id": k, "xyz": [x, y, 0]} for k, (x, y) in nodes.items()], "sections": sections}}

    def test_local_streets_join_and_main_roads_separate(self):
        from metroflow_frontend.zones import city_zones
        zones = city_zones(self.city())
        self.assertEqual(sorted(z["blocks"] for z in zones), [["0", "1"], ["2"]])
        joined = next(z for z in zones if z["blocks"] == ["0", "1"])
        self.assertEqual(joined["residents"], 30)
        self.assertNotIn(["b", "e"], joined["outline"])  # the shared local street is inside the zone
        self.assertIn(["d", "e"], joined["outline"])     # the collector bounds it
        self.assertEqual([z["id"] for z in zones], ["Z1", "Z2"])

    def test_receipt_names_districts_and_must_match(self):
        from metroflow_frontend.zones import city_zones
        receipt = {"schema": "metroflow_fabric_city_receipt_v1", "identity": "city",
                   "zones": [{"id": 7, "class": "residential", "band": 0, "donor_town": "kr_x",
                              "ring": [[-1, -1], [201, -1], [201, 99], [-1, 99]]}]}
        zones = city_zones(self.city(), receipt)
        named = {tuple(z["blocks"]): z["district"] for z in zones}
        self.assertEqual(named[("0", "1")]["receipt_zone"], 7)
        self.assertEqual(named[("0", "1")]["band"], "inner")
        self.assertIsNone(named[("2",)])
        for wrong in ({**receipt, "identity": "other"}, {**receipt, "schema": "other"}):
            with self.assertRaises(ValueError):
                city_zones(self.city(), wrong)

    def test_city_layer_needs_a_projection_that_names_the_city(self):
        from metroflow_frontend.spatial import _city_layer
        layer = _city_layer({"city_identity": "city"}, self.city(), None)
        self.assertEqual(len(layer["blocks"]), 3)
        for spatial in ({}, {"city_identity": "other"}):
            with self.assertRaises(ValueError):
                _city_layer(spatial, self.city(), None)

class CityOptionRefusalTests(unittest.TestCase):
    """--city and --zones are refused where no view would use them."""

    def test_stream_and_zones_without_city_are_refused(self):
        import contextlib
        import io
        from metroflow_frontend.__main__ import main
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(main(["-", "--stream", "--city", "city.json"]), 2)
        self.assertIn("--city and --zones", err.getvalue())
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(main(["view.json", "--zones", "receipt.json"]), 2)
        self.assertIn("--zones needs --city", err.getvalue())
