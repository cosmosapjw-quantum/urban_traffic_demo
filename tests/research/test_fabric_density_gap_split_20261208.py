"""Unit tests for tools/research/fabric_density_gap_split.py on synthetic town and city fixtures."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "research"))
import fabric_density_gap_split as ds  # noqa: E402


def make_town_fp(key="kr_demo", mask_km2=10.0, n_blocks=500, face_share=0.60, tiles=None, dom_by_band=None):
    # face_area = 6_000_000 m2 -> true_mean = 12_000 m2; q20 mean = 10_000 m2 -> tail_over_q20 = 1.2
    face_q = [10000.0] * 20
    if tiles is None:
        tiles = [
            {"r": 0.2, "mask_share": 0.8, "n_blocks": 250, "face_q": [8000.0] * 10, "landuse": {"residential": 0.8, "commercial": 0.2}},
            {"r": 0.7, "mask_share": 0.8, "n_blocks": 150, "face_q": [12000.0] * 10, "landuse": {"residential": 0.5, "commercial": 0.5}},
            {"r": 0.9, "mask_share": 0.4, "n_blocks": 50, "face_q": [16000.0] * 10, "landuse": {"residential": 1.0}},
        ]
    if dom_by_band is None:
        dom_by_band = [
            {"residential": 0.7, "commercial": 0.2, "open": 0.1},
            {"residential": 0.8, "commercial": 0.2},
            {"residential": 1.0},
        ]
    return {
        "schema": "metroflow_street_fabric_v2",
        "key": key,
        "bands_r_over_R": [0.0, 0.57735, 0.81650, None],
        "mask": {"km2": mask_km2, "R_m": 1784.12},
        "town": {
            "blocks": {
                "n": n_blocks,
                "per_km2": n_blocks / mask_km2,
                "face_q": face_q,
                "face_share_of_mask": face_share,
            },
            "landuse": {"district_dominant_by_band": dom_by_band},
        },
        "tiles": tiles,
    }


class TownSplitTest(unittest.TestCase):
    def test_exact_three_factor_town_decomposition(self):
        d = make_town_fp()
        r = ds.town_row(d)
        self.assertAlmostEqual(r["town_tail_over_q20"], 1.2)
        # tile block-weighted mean: (250*8000 + 150*12000 + 50*16000) / 450 = 4_600_000 / 450 = 10222.222...
        mu_n = (250 * 8000 + 150 * 12000 + 50 * 16000) / 450.0
        self.assertAlmostEqual(r["tile_block_weighted_mean_m2"], mu_n)
        self.assertAlmostEqual(r["q20_over_tile_block_mean"], 10000.0 / mu_n)
        self.assertAlmostEqual(
            r["town_tail_over_q20"] * r["q20_over_tile_block_mean"],
            r["own_block_weighted_face_over_measured"],
        )
        dens_mask = (0.8 / 8000 + 0.8 / 12000 + 0.4 / 16000) / 2.0
        expected_mask = 6_000_000.0 * dens_mask / 500.0
        self.assertAlmostEqual(r["own_mask_weighted_face_over_measured"], expected_mask)
        self.assertAlmostEqual(
            r["town_tail_over_q20"] * r["q20_over_tile_block_mean"] * r["tile_spatial_weighting"],
            r["own_mask_weighted_face_over_measured"],
        )
        self.assertAlmostEqual(r["own_mask_area_over_measured"], expected_mask / 0.60)
        self.assertAlmostEqual(r["tile_block_share"], 450.0 / 500.0)
        self.assertAlmostEqual(r["tile_mask_share"], 2.0 / 10.0)

    def test_band_use_fallbacks_empty_band_and_zero_landuse(self):
        # Band 1 and 2 have no tiles -> fall back to band 0.
        # Band 0 has two tiles, neither with "civic" landuse -> uniform weights for civic.
        tiles = [
            {"r": 0.2, "mask_share": 1.0, "n_blocks": 100, "face_q": [5000.0] * 10, "landuse": {"residential": 1.0}},
            {"r": 0.3, "mask_share": 1.0, "n_blocks": 50, "face_q": [10000.0] * 10, "landuse": {"residential": 0.0}},
        ]
        dom = [
            {"civic": 1.0, "open": 0.5},  # open skipped; civic has 0 weight in all tiles -> uniform 0.5/5000 + 0.5/10000
            {"open": 1.0},                # no built class -> defaults to residential -> tile 0 weight 1.0 -> 1/5000
            {"residential": 1.0},         # tile 0 weight 1.0 -> 1/5000
        ]
        d = make_town_fp(mask_km2=1.0, n_blocks=100, face_share=0.5, tiles=tiles, dom_by_band=dom)
        r = ds.town_row(d)
        dens_b0 = 0.5 / 5000.0 + 0.5 / 10000.0
        dens_b1 = 1.0 / 5000.0
        dens_b2 = 1.0 / 5000.0
        expected = 500_000.0 * ((dens_b0 + dens_b1 + dens_b2) / 3.0) / 100.0
        self.assertAlmostEqual(r["own_band_use_face_over_measured"], expected)


class CitySplitTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.town_fp = make_town_fp(key="kr_demo", mask_km2=10.0, n_blocks=500, face_share=0.60)
        self.tinfo = ds.town_row(self.town_fp)
        self.cdir = self.root / "cities"
        tdir = self.cdir / "kr_demo"
        tdir.mkdir(parents=True)
        # Generated city: mask=8 km2, face_share=0.75 -> F_g = 6_000_000 m2, N_g = 720 -> per_km2 = 90 vs town 50 (ratio 1.8)
        (tdir / "fab_11.json").write_text(json.dumps({
            "identity": "id11",
            "mask": {"km2": 8.0},
            "town": {"blocks": {"n": 720, "per_km2": 90.0, "face_share_of_mask": 0.75}},
        }))
        # City polygons: 730 blocks totaling 6_300_000 m2
        blocks = [{"area_m2": 6_300_000.0 / 730.0} for _ in range(730)]
        (tdir / "city_11.json").write_text(json.dumps({"identity": "id11", "blocks": blocks}))
        self.ab_row = {
            "town": "kr_demo",
            "family": "compact",
            "seed": 11,
            "identity": "id11",
            "blocks_per_km2_ratio": 90.0 / 50.0,
            "made": 800,
            "expected_mixture": 750.0,
            "ring_area": 7_000_000.0,
        }

    def tearDown(self):
        self.tmp.cleanup()

    def test_exact_five_and_six_factor_city_identity(self):
        r = ds.city_split_row(self.ab_row, self.tinfo, str(self.cdir))
        prod5 = (
            r["own_tile_over_town"]
            * r["heldout_mix_over_own_tile"]
            * r["made_over_mixture"]
            * r["measured_over_refined_density"]
            * r["face_share_ratio"]
        )
        self.assertAlmostEqual(prod5, 1.8, places=10)
        prod5_blu = (
            r["own_band_use_over_town"]
            * r["heldout_mix_over_own_band_use"]
            * r["made_over_mixture"]
            * r["measured_over_refined_density"]
            * r["face_share_ratio"]
        )
        self.assertAlmostEqual(prod5_blu, 1.8, places=10)
        self.assertAlmostEqual(
            r["footprint_over_refined_density"] * r["raster_over_footprint_density"],
            r["measured_over_refined_density"],
            places=10,
        )
        self.assertAlmostEqual(r["face_share_ratio"], 0.75 / 0.60)
        self.assertAlmostEqual(r["made_over_mixture"], 800.0 / 750.0)
        self.assertAlmostEqual(r["raster_blocks_over_city_blocks"], 720.0 / 730.0)
        self.assertAlmostEqual(r["raster_face_area_over_city_area"], 6_000_000.0 / 6_300_000.0)

    def test_identity_mismatch_is_refused(self):
        bad_row = dict(self.ab_row, identity="wrong")
        with self.assertRaises(AssertionError):
            ds.city_split_row(bad_row, self.tinfo, str(self.cdir))

    def test_cli_end_to_end_and_geometric_mean_closure(self):
        fab_dir = self.root / "fab2"
        fab_dir.mkdir()
        (fab_dir / "kr_demo.json").write_text(json.dumps(self.town_fp))
        ab_json = self.root / "abl.json"
        ab_json.write_text(json.dumps({
            "provenance": {"builds": {"both": {"cities_dir": str(self.cdir), "binary_sha256": "abc", "cache_key": "k1"}}},
            "per_city": {"both": [self.ab_row]},
        }))
        out_json = self.root / "out.json"
        ds.main(["prog", str(fab_dir), str(ab_json), str(out_json), "--builds", "both"])
        res = json.loads(out_json.read_text())
        s = res["builds"]["both"]["families"]["compact"]
        gm_prod = (
            s["own_tile_over_town_geometric_mean"]
            * s["heldout_mix_over_own_tile_geometric_mean"]
            * s["made_over_mixture_geometric_mean"]
            * s["measured_over_refined_density_geometric_mean"]
            * s["face_share_ratio_geometric_mean"]
        )
        self.assertAlmostEqual(gm_prod, s["blocks_per_km2_ratio_geometric_mean"], places=10)


if __name__ == "__main__":
    unittest.main()
