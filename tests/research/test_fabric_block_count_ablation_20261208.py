"""Checks of tools/research/fabric_block_count_ablation.py on small hand-made receipts (no city is
generated here): the tile-mixture expectation, the checks on the refine trace, the split of the
two yardsticks, the paired change."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "research"))
import fabric_block_count_ablation as ab  # noqa: E402


def square(w, h):
    return [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]


FAMILY = {
    "face_q": [50.0, 150.0],
    "tiles_by_band": [
        [{"face_q": [100.0, 300.0], "landuse": {"residential": 1.0}},
         {"face_q": [400.0, 400.0], "landuse": {"residential": 1.0, "commercial": 1.0}}],
        [{"face_q": [], "landuse": {"residential": 0.0}}],
        [],
    ],
}
ZONES = [
    {"class": "residential", "band": 0, "ring": square(100, 100), "blocks": 40, "donor_town": "x"},
    {"class": "residential", "band": 1, "ring": square(20, 50), "blocks": 9, "donor_town": "y"},
    {"class": "open", "band": 0, "ring": square(300, 300), "blocks": 1, "donor_town": None},
    {"class": "residential", "band": 2, "ring": square(40, 50), "blocks": 3, "donor_town": "z"},
    {"class": "residential", "band": 0, "ring": square(10, 10), "blocks": 1, "donor_town": None},
]


class MixtureTest(unittest.TestCase):
    def test_tiles_weighted_by_use_with_the_generator_fallbacks(self):
        made, expected, filled, levels = ab.mixture({"zones": ZONES}, FAMILY)
        # band 0: tiles of means 200 and 400 at equal weight; band 2 has no tiles and takes band 0's;
        # band 1: no tile holds the use, so the tiles weigh alike, and the empty face list is the family's (mean 100)
        self.assertEqual(made, 52)
        self.assertAlmostEqual(expected, 10000 * (0.5 / 200 + 0.5 / 400) + 2000 * (0.5 / 200 + 0.5 / 400) + 1000 / 100)
        self.assertEqual(filled, 1)
        self.assertEqual(levels, [2])


class TraceTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = Path(self.tmp.name)
        zones = json.loads(json.dumps([ZONES[0], ZONES[2]]))  # a copy: tests below alter it
        # one refined district whose mesh cell (10,500 m2) is 5% larger than its receipt ring (10,000 m2):
        # 44 blocks planned by 3 plans, a strip re-plan dropped 2, one failed cut kept 3 as one
        trace = {"zone": 0, "area": 10500.0, "mu_draw": 250.0, "mu_q": 200.0, "blocks": 40, "plans_created": 3.0, "planned_created": 44.0,
                 "expected_created_draw": 41.5, "strip_replans": 1.0, "planned_dropped": 2.0, "done": 40.0, "failed": 1.0,
                 "planned_in_failed": 3.0, "strip_cuts": 1.0, "dealt_cuts": 30.0}
        self.receipt = {"identity": "c1", "zones": zones, "ablation_trace": {"variant": "trace", "zones": [trace]}}
        (self.d / "calibration.json").write_text(json.dumps({"families": {"compact": FAMILY}}))
        q = list(np.geomspace(300, 30000, 20))
        (self.d / "fab_11.json").write_text(json.dumps({"town": {"blocks": {"per_km2": 300.0, "face_q": q}}}))
        self.town = {"blocks": {"per_km2": 150.0, "face_q": [2 * x for x in q]}}

    def tearDown(self):
        self.tmp.cleanup()

    def row(self):
        (self.d / "receipt_11.json").write_text(json.dumps(self.receipt))
        return ab.city_row(str(self.d), 11, self.town, "compact")

    def test_ratios_from_the_trace(self):
        r = self.row()
        self.assertEqual(r["made"], 40)
        self.assertAlmostEqual(r["made_over_actual_draw"], 40 / (10500 / 250))
        self.assertAlmostEqual(r["made_over_actual_q"], 40 / (10500 / 200))
        self.assertAlmostEqual(r["mu_draw_over_mu_q"], 1.25)
        self.assertAlmostEqual(r["excess_per_plan"], (44 - 41.5) / 3)
        self.assertAlmostEqual(r["planned_final_over_actual_draw"], 42 / 42)
        self.assertAlmostEqual(r["blocks_per_km2_ratio"], 2.0)
        self.assertAlmostEqual(r["level_47_5_ratio"], 0.5)

    def test_the_two_yardsticks_split_into_tiles_areas_and_levels(self):
        r = self.row()
        mixture = 10000 * (0.5 / 200 + 0.5 / 400)  # the ring area, tiles of the band by use
        self.assertAlmostEqual(r["yardstick_tiles"], (10000 / 200) / mixture)
        self.assertAlmostEqual(r["yardstick_area"], 1.05)
        self.assertAlmostEqual(r["yardstick_levels"], 200 / 250)
        self.assertAlmostEqual(r["yardstick_ratio"], r["made_over_mixture"] / r["made_over_actual_draw"])
        self.assertAlmostEqual(r["yardstick_tiles"] * r["yardstick_area"] * r["yardstick_levels"], r["yardstick_ratio"])

    def test_unconserved_planned_blocks_are_refused(self):
        self.receipt["ablation_trace"]["zones"][0]["planned_dropped"] = 1.0
        with self.assertRaises(AssertionError):
            self.row()

    def test_a_trace_that_disagrees_with_the_receipt_is_refused(self):
        self.receipt["zones"][0]["blocks"] = 39
        with self.assertRaises(AssertionError):
            self.row()


class PairedTest(unittest.TestCase):
    def test_identical_builds_change_nothing(self):
        rows = [{"town": f"t{i}", "seed": s, "m": 1.0 + 0.1 * i} for i in range(5) for s in (11, 12)]
        p = ab.paired(rows, rows, "m", np.random.default_rng(0))
        self.assertEqual((p["pairs"], p["towns"], p["pairs_lower"], p["pairs_higher"]), (10, 5, 0, 0))
        self.assertEqual(p["median_ratio_change"], 1.0)
        self.assertEqual(p["bootstrap_95"], [1.0, 1.0])

    def test_pairs_follow_town_and_seed_not_position(self):
        base = [{"town": "a", "seed": 11, "m": 1.0}, {"town": "a", "seed": 12, "m": 2.0}]
        other = [{"town": "a", "seed": 12, "m": 1.0}, {"town": "a", "seed": 11, "m": 1.0}]
        p = ab.paired(base, other, "m", np.random.default_rng(0))
        self.assertAlmostEqual(p["median_ratio_change"], np.exp(np.median([0.0, np.log(0.5)])))
        self.assertEqual((p["pairs_lower"], p["pairs_higher"]), (1, 0))

    def test_a_ratio_without_a_logarithm_is_refused(self):
        base = [{"town": "a", "seed": 11, "m": 1.0}]
        for bad in (0.0, -1.0, float("nan")):
            with self.assertRaises(AssertionError):
                ab.paired(base, [{"town": "a", "seed": 11, "m": bad}], "m", np.random.default_rng(0))


if __name__ == "__main__":
    unittest.main()
