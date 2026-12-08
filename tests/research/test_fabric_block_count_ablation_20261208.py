"""Checks of tools/research/fabric_block_count_ablation.py on small hand-made receipts (no city is
generated here): the tile-mixture expectation, the checks on the refine trace, the yardsticks, what
paired cities share, the paired change."""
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
        [{"town": "x", "face_q": [100.0, 300.0], "landuse": {"residential": 1.0}},
         {"town": "z", "face_q": [400.0, 400.0], "landuse": {"residential": 1.0, "commercial": 1.0}}],
        [{"town": "y", "face_q": [], "landuse": {"residential": 0.0}}],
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
        made, expected, filled, levels, counted = ab.mixture({"zones": ZONES}, FAMILY)
        # band 0: tiles of means 200 and 400 at equal weight; band 2 has no tiles and takes band 0's;
        # band 1: no tile holds the use, so the tiles weigh alike, and the empty face list is the family's (mean 100)
        self.assertEqual(made, 52)
        self.assertAlmostEqual(expected, 10000 * (0.5 / 200 + 0.5 / 400) + 2000 * (0.5 / 200 + 0.5 / 400) + 1000 / 100)
        self.assertEqual(filled, 1)
        self.assertEqual(levels, [2])
        self.assertEqual(counted, [0, 1, 3])


def district(zone, area, mu_q, mu_draw, blocks, plans, planned, expected, replans, dropped, failed, kept, strips, dealt):
    return {"zone": zone, "area": area, "mu_draw": mu_draw, "mu_q": mu_q, "blocks": blocks, "plans_created": plans, "planned_created": planned,
            "expected_created_draw": expected, "strip_replans": replans, "planned_dropped": dropped, "done": float(blocks), "failed": failed,
            "planned_in_failed": kept, "strip_cuts": strips, "dealt_cuts": dealt}


class TraceTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = Path(self.tmp.name)
        zones = json.loads(json.dumps([ZONES[0], ZONES[2], ZONES[3]]))  # a copy: tests below alter it
        # two refined districts, refined in this order, which share the corner (0, 0); each cell is larger
        # than its receipt ring, the first by 5%, the second by 2.5%.
        # The first: 44 blocks planned by 3 plans, a strip re-plan dropped 2, one failed cut kept 3 as one;
        # the second: 3 blocks planned by one plan.
        trace = [district(0, 10500.0, 200.0, 250.0, 40, 3.0, 44.0, 41.5, 1.0, 2.0, 1.0, 3.0, 1.0, 30.0),
                 district(2, 2050.0, 400.0, 500.0, 3, 1.0, 3.0, 4.2, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0)]
        self.receipt = {"identity": "c1", "zones": zones, "ablation_trace": {"variant": "trace", "zones": trace}}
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
        self.assertEqual(r["made"], 43)
        self.assertAlmostEqual(r["made_over_actual_draw"], 43 / (10500 / 250 + 2050 / 500))
        self.assertAlmostEqual(r["made_over_actual_q"], 43 / (10500 / 200 + 2050 / 400))
        self.assertAlmostEqual(r["mu_draw_over_mu_q"], 1.25)
        self.assertAlmostEqual(r["excess_per_plan"], (47 - 45.7) / 4)
        self.assertAlmostEqual(r["planned_final_over_actual_draw"], 45 / (10500 / 250 + 2050 / 500))
        self.assertAlmostEqual(r["blocks_per_km2_ratio"], 2.0)
        self.assertAlmostEqual(r["level_47_5_ratio"], 0.5)

    def test_the_yardsticks(self):
        r = self.row()
        mixture = 12000 * (0.5 / 200 + 0.5 / 400)  # the ring areas, tiles of the band (band 2 takes band 0's) by use
        self.assertAlmostEqual(r["yardstick_tiles"], (10000 / 200 + 2000 / 400) / mixture)
        self.assertAlmostEqual(r["yardstick_area"], (10500 / 200 + 2050 / 400) / (10000 / 200 + 2000 / 400))
        self.assertAlmostEqual(r["yardstick_levels"], 0.8)
        self.assertAlmostEqual(r["yardstick_ratio"], r["made_over_mixture"] / r["made_over_actual_draw"])
        self.assertAlmostEqual(r["yardstick_tiles"] * r["yardstick_area"] * r["yardstick_levels"], r["yardstick_ratio"])
        self.assertAlmostEqual(r["made_over_ring_draw"], 43 / (10000 / 250 + 2000 / 500))
        self.assertAlmostEqual(r["planned_final_over_ring_draw"], 45 / 44)
        self.assertAlmostEqual(r["area_first_over_ring"], 1.05)
        self.assertAlmostEqual(r["area_later_over_ring_median"], 1.025)
        self.assertAlmostEqual(r["area_over_ring"], 12550 / 12000)
        self.assertEqual((len(r["_touching"]), r["_apart"]), (1, []))  # the second district touches the first
        self.assertAlmostEqual(r["_touching"][0], 1.025)

    def test_a_later_district_apart_from_the_earlier_ones(self):
        self.receipt["zones"][2]["ring"] = [[x + 500.0, y + 500.0] for x, y in self.receipt["zones"][2]["ring"]]
        r = self.row()
        self.assertEqual((r["_touching"], len(r["_apart"])), ([], 1))
        self.assertAlmostEqual(r["_apart"][0], 1.025)

    def test_unconserved_planned_blocks_are_refused(self):
        self.receipt["ablation_trace"]["zones"][0]["planned_dropped"] = 1.0
        with self.assertRaises(AssertionError):
            self.row()

    def test_a_trace_that_disagrees_with_the_receipt_is_refused(self):
        self.receipt["zones"][0]["blocks"] = 39
        with self.assertRaises(AssertionError):
            self.row()

    def test_a_trace_without_every_refined_district_is_refused(self):
        self.receipt["ablation_trace"]["zones"].pop()
        with self.assertRaises(AssertionError):
            self.row()

    def test_a_tile_mean_from_no_tile_of_the_donor_town_is_refused(self):
        self.receipt["ablation_trace"]["zones"][0]["mu_q"] = 400.0  # the mean of a tile of another town
        with self.assertRaises(AssertionError):
            self.row()


class RingsTest(unittest.TestCase):
    def test_districts_touch_along_a_part_of_an_edge_or_at_a_corner(self):
        r = ab.Rings()
        r.add(square(100, 100))
        self.assertTrue(r.near([[30.0, 100.0], [60.0, 100.0], [60.0, 150.0], [30.0, 150.0]]))  # on the top edge, no shared vertex
        self.assertTrue(r.near([[-50.0, 100.0], [150.0, 100.0], [150.0, 200.0], [-50.0, 200.0]]))  # the old corners lie on its edge
        self.assertTrue(r.near([[100.0, 100.0], [150.0, 100.0], [150.0, 150.0], [100.0, 150.0]]))  # a shared corner
        self.assertFalse(r.near([[30.0, 102.0], [60.0, 102.0], [60.0, 150.0], [30.0, 150.0]]))  # 2 m away


class SharingTest(unittest.TestCase):
    def test_layout_and_tiles_of_paired_cities(self):
        a = {"town": "t", "seed": 11, "_layout": "L", "_first_zone": 0, "_tiles": {0: ["x", 1.0, 2.0], 3: ["x", 1.0, 2.0], 5: ["y", 3.0, 4.0]}}
        # zones in another order, one that a lacks: districts are matched by zone, not by position
        b = {"town": "t", "seed": 11, "_layout": "L", "_first_zone": 0, "_tiles": {5: ["y", 3.0, 4.0], 0: ["x", 1.0, 2.0], 7: ["w", 5.0, 6.0], 3: ["z", 1.5, 2.5]}}
        c = {"town": "u", "seed": 11, "_layout": "M"}  # an untraced city is left out
        d1 = {"town": "v", "seed": 12, "_layout": "P", "_first_zone": 0, "_tiles": {0: ["x", 1.0, 2.0], 2: ["x", 1.0, 2.0]}}
        d2 = {"town": "v", "seed": 12, "_layout": "Q", "_first_zone": 0, "_tiles": {0: ["x", 1.0, 2.0], 2: ["x", 1.0, 2.0]}}  # another layout
        s = ab.sharing([a, c, d1], [b, c, d2])
        self.assertEqual(s, {"pairs": 2, "same_layout": 1, "first_district_same_tile": 1, "later_districts": 2, "later_districts_same_tile": 1})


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

    def test_main_adds_ring_draw_and_area_over_ring_paired_without_shifting_earlier_rngs(self):
        # End-to-end check of main() on two traced mock builds with 2 distinct towns per family
        # across all 5 families: verifies made_over_ring_draw and area_over_ring are emitted in
        # paired_against_base and that rng (20261208) and rng_draw (20261209) produce non-degenerate
        # bootstrap_95 intervals identical to standalone paired() calls without rng_ring.
        fam_towns = {
            "compact": ["es_badajoz", "es_caceres"],
            "finegrain": ["jp_anan", "jp_hofu"],
            "estates": ["gb_basildon", "gb_bath"],
            "gridiron": ["us_boulder", "us_cedar_rapids"],
            "mixed": ["de_friedrichshafen", "de_ravensburg"],
        }
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            fab_dir = root / "fab"
            fab_dir.mkdir()
            q = list(np.geomspace(300, 30000, 20))
            for fam, towns in fam_towns.items():
                for town in towns:
                    town_fp = {"schema": "metroflow_street_fabric_v2", "key": town,
                               "town": {"blocks": {"per_km2": 150.0, "face_q": [2 * x for x in q]}}}
                    (fab_dir / f"{town}.json").write_text(json.dumps(town_fp))

            zones = json.loads(json.dumps([ZONES[0], ZONES[2], ZONES[3]]))
            # Per-town settings (town index 0 vs 1) give distinct ratios so town bootstrap_95 is non-degenerate
            specs = {
                "base_b": [(10500.0, 2050.0, 42, 300.0, 1.0), (10800.0, 2100.0, 46, 330.0, 1.1)],
                "nofork_b": [(10000.0, 2000.0, 40, 290.0, 1.05), (10000.0, 2000.0, 41, 300.0, 1.2)],
            }
            for name, per_idx in specs.items():
                work = root / f"work_{name}"
                fams_rep = {}
                for fam, towns in fam_towns.items():
                    per_town = {}
                    for ti, town in enumerate(towns):
                        area0, area2, blocks0, per_km2, qscale = per_idx[ti]
                        cdir = work / "ck1" / town
                        cdir.mkdir(parents=True)
                        (cdir / "calibration.json").write_text(json.dumps({"families": {fam: FAMILY}}))
                        (cdir / "fab_11.json").write_text(json.dumps({"town": {"blocks": {"per_km2": per_km2, "face_q": [qscale * x for x in q]}}}))
                        z_copy = json.loads(json.dumps(zones))
                        z_copy[0]["blocks"] = blocks0
                        tr = [district(0, area0, 200.0, 250.0, blocks0, 1.0, float(blocks0), area0 / 250.0, 0.0, 0.0, 0.0, 0.0, 0.0, float(blocks0 - 1)),
                              district(2, area2, 400.0, 500.0, 3, 1.0, 3.0, area2 / 500.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0)]
                        (cdir / "receipt_11.json").write_text(json.dumps({"identity": f"id_{name}_{town}", "zones": z_copy,
                                                                          "ablation_trace": {"variant": name, "zones": tr}}))
                        per_town[town] = {"run": {"identities": {"11": f"id_{name}_{town}"}, "failures": []}}
                    fams_rep[fam] = {"summary": {}, "held_out_without_city": [], "failed_steps": 0, "per_town": per_town}
                rep = {"provenance": {"cache_key": "ck1", "binary_sha256": "0" * 64}, "families": fams_rep}
                (root / f"{name}.json").write_text(json.dumps(rep))

            out_path = root / "out.json"
            ab.main(["prog", str(fab_dir), str(out_path),
                     f"base_b={root / 'base_b.json'}:{root / 'work_base_b'}",
                     f"nofork_b={root / 'nofork_b.json'}:{root / 'work_nofork_b'}",
                     "--base", "base_b"])
            out = json.loads(out_path.read_text())

            # Recompute standalone RNG streams (20261208 and 20261209) without rng_ring and verify bit-identity
            ref_rng = np.random.default_rng(20261208)
            ref_rng_draw = np.random.default_rng(20261209)
            for fam in ab.fc.FAMILIES:
                br = [r for r in out["per_city"]["base_b"] if r["family"] == fam]
                orr = [r for r in out["per_city"]["nofork_b"] if r["family"] == fam]
                p = out["families"][fam]["paired_against_base"]["nofork_b"]
                for k in ("made_over_mixture", "blocks_per_km2_ratio", "level_47_5_ratio", "level_97_5_ratio"):
                    expected = ab.paired(br, orr, k, ref_rng)
                    self.assertEqual(p[k], expected)
                    self.assertLess(p[k]["bootstrap_95"][0], p[k]["bootstrap_95"][1])
                expected_draw = ab.paired(br, orr, "made_over_actual_draw", ref_rng_draw)
                self.assertEqual(p["made_over_actual_draw"], expected_draw)
                self.assertLess(p["made_over_actual_draw"]["bootstrap_95"][0], p["made_over_actual_draw"]["bootstrap_95"][1])
                self.assertIn("made_over_ring_draw", p)
                self.assertIn("area_over_ring", p)
                self.assertLess(p["made_over_ring_draw"]["bootstrap_95"][0], p["made_over_ring_draw"]["bootstrap_95"][1])
                self.assertLess(p["area_over_ring"]["bootstrap_95"][0], p["area_over_ring"]["bootstrap_95"][1])


if __name__ == "__main__":
    unittest.main()
