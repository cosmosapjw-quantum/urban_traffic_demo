"""Unit tests for tools/research/fabric_elongation_diagnosis.py on synthetic receipts and validation
reports (no city is generated here)."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "research"))
import fabric_elongation_diagnosis as ed  # noqa: E402
import fabric_validate as fv  # noqa: E402


def square(w, h):
    return [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]


FAMILY_CAL = {
    "face_q": [1000.0, 2000.0],
    "tiles_by_band": [
        [{"town": "x", "face_q": [1000.0, 3000.0], "landuse": {"residential": 1.0}}],
        [],
        [],
    ],
}


def make_town_dict(elong_q, area_q, per_km2=100.0, area_bin_val=2.0):
    return {
        "blocks": {
            "per_km2": per_km2,
            "face_q": list(area_q),
            "face_elong_q": list(elong_q),
        },
        "face_elong_by_area": [
            {"face_m2": [300.0 * (2**i), 600.0 * (2**i)], "n": 20, "face_elong_q": [area_bin_val + 0.05 * k for k in range(10)]}
            for i in range(6)
        ],
    }


class ElongationDiagnosisTest(unittest.TestCase):
    def test_end_to_end_metrics_per_seed_and_paired_bootstrap(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            fab_dir = root / "fab"
            fab_dir.mkdir()
            area_q = list(np.geomspace(500.0, 20000.0, 20))
            town_elong = [1.1 + 0.1 * k for k in range(20)]  # k=9: 2.0, k=10: 2.1, med50: 2.05, k=18: 2.9
            base_elong = [1.05 + 0.08 * k for k in range(20)]  # below towns at all 20 levels
            new_elong = [1.1 + 0.095 * k for k in range(20)]  # much closer to town_elong

            # Two towns in gridiron so bootstrap over towns is nontrivial
            town_keys = ["us_boulder", "us_eugene"]
            for tk in town_keys:
                fp = {
                    "schema": "metroflow_street_fabric_v2",
                    "key": tk,
                    "town": make_town_dict(town_elong, area_q, per_km2=100.0, area_bin_val=2.2),
                }
                (fab_dir / f"{tk}.json").write_text(json.dumps(fp))

            for bname, g_elong, g_km2, g_blocks, el_dist_s11, el_dist_s12 in (
                ("base", base_elong, 150.0, 50, 0.20, 0.24),
                ("repair1", new_elong, 152.0, 50, 0.08, 0.10),
            ):
                work = root / f"work_{bname}"
                per_town = {}
                for tk in town_keys:
                    cdir = work / "ck1" / tk
                    cdir.mkdir(parents=True)
                    (cdir / "calibration.json").write_text(json.dumps({"families": {"gridiron": FAMILY_CAL}}))
                    for seed in (11, 12):
                        (cdir / f"fab_{seed}.json").write_text(
                            json.dumps({"town": make_town_dict(g_elong, area_q, per_km2=g_km2, area_bin_val=1.7 if bname == "base" else 2.1)})
                        )
                        (cdir / f"receipt_{seed}.json").write_text(
                            json.dumps({
                                "identity": f"id_{bname}_{tk}_{seed}",
                                "zones": [{"class": "residential", "band": 0, "ring": square(100, 1000), "blocks": g_blocks, "donor_town": "x"}],
                            })
                        )
                    # Note seed order in identities matches generated list order
                    spread = {s: 0.10 for s in ed.STATS_15}
                    gen11 = {s: (el_dist_s11 if s == "block_elongation" else 0.10) for s in ed.STATS_15}
                    gen12 = {s: (el_dist_s12 if s == "block_elongation" else 0.12) for s in ed.STATS_15}
                    per_town[tk] = {
                        "spread": spread,
                        "generated": [gen11, gen12],
                        "fidelity": [gen11, gen12],
                        "run": {"identities": {"11": f"id_{bname}_{tk}_11", "12": f"id_{bname}_{tk}_12"}, "failures": []},
                    }
                summ = {}
                for s in ed.STATS_15:
                    g_med = 0.5 * (el_dist_s11 + el_dist_s12) if s == "block_elongation" else 0.11
                    summ[s] = {
                        "spread_median": 0.10,
                        "generated_median": g_med,
                        "fidelity_median": g_med,
                        "ratio_generated_to_spread": g_med / 0.10,
                        "towns": 2,
                        "towns_generated": 2,
                    }
                rep = {
                    "provenance": {"cache_key": "ck1", "binary_sha256": "a" * 64, "git": {"head": bname}},
                    "families": {
                        "gridiron": {
                            "towns": town_keys,
                            "held_out_without_city": [],
                            "failed_steps": 0,
                            "summary": summ,
                            "per_town": per_town,
                        }
                    },
                }
                (root / f"{bname}.json").write_text(json.dumps(rep))

            out_path = root / "diag.json"
            ed.main([
                "prog",
                str(fab_dir),
                str(out_path),
                f"base={root / 'base.json'}:{root / 'work_base'}",
                f"repair1={root / 'repair1.json'}:{root / 'work_repair1'}",
                "--base",
                "base",
            ])
            out = json.loads(out_path.read_text())
            gf = out["families"]["gridiron"]
            # Town levels & true 50% median
            self.assertAlmostEqual(gf["towns"]["level_47_5"], 2.0)
            self.assertAlmostEqual(gf["towns"]["median_50"], 2.05)
            self.assertAlmostEqual(gf["towns"]["level_92_5"], 2.9)
            self.assertEqual(len(gf["towns"]["face_elong_by_area"]), 6)
            self.assertAlmostEqual(gf["towns"]["face_elong_by_area"][0]["level_45"], 2.2 + 0.20)
            self.assertAlmostEqual(gf["towns"]["face_elong_by_area"][0]["median_50"], 2.2 + 0.225)

            # Build summaries
            b0 = gf["by_build"]["base"]
            b1 = gf["by_build"]["repair1"]
            self.assertEqual(b0["below_towns_count"], 20)
            self.assertAlmostEqual(b0["validation"]["block_elongation"]["ratio_generated_to_spread"], 2.2)
            self.assertAlmostEqual(b0["validation"]["block_elongation"]["per_seed"]["11"], 2.0)
            self.assertAlmostEqual(b0["validation"]["block_elongation"]["per_seed"]["12"], 2.4)
            self.assertAlmostEqual(b1["validation"]["block_elongation"]["ratio_generated_to_spread"], 0.9)
            self.assertAlmostEqual(b1["elong_w1_log_to_heldout_median"], fv.w1(new_elong, town_elong, "log"))
            # Expected mixture: area 100*1000 = 100000, tile mean 2000 -> expected = 50 -> made/mix = 1.0
            self.assertAlmostEqual(b0["made_over_mixture_median"], 1.0)
            self.assertAlmostEqual(b1["made_over_mixture_median"], 1.0)
            self.assertAlmostEqual(b0["blocks_per_km2_ratio_median"], 1.5)
            self.assertAlmostEqual(b1["blocks_per_km2_ratio_median"], 1.52)

            # Paired bootstrap against base
            pb = gf["paired_against_base"]["repair1"]
            self.assertEqual(pb["elong_w1_log_to_heldout"]["pairs"], 4)
            self.assertEqual(pb["elong_w1_log_to_heldout"]["towns"], 2)
            self.assertLess(pb["elong_w1_log_to_heldout"]["median_ratio_change"], 0.2)
            self.assertAlmostEqual(pb["made_over_mixture"]["median_ratio_change"], 1.0)
            self.assertAlmostEqual(pb["blocks_per_km2_ratio"]["median_ratio_change"], 152.0 / 150.0)

            # 60-ratio geometric mean (over the 12 populated stats of gridiron here)
            expected_gm_base = float(np.exp((np.log(2.2) + 11 * np.log(1.1)) / 12.0))
            self.assertAlmostEqual(out["provenance"]["builds"]["base"]["geometric_mean_60"], expected_gm_base)


if __name__ == "__main__":
    unittest.main()
