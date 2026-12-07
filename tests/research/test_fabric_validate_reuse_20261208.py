"""Reuse checks of tools/research/fabric_validate.py. The calibration, the generator and the
measurement are simulated (fabric_validate.run is replaced), so no city is generated here."""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "research"))
import fabric_validate as fv  # noqa: E402


class Fake:
    """Stands in for the three steps; records which ran and writes small files."""

    def __init__(self, identity="ab" * 32):
        self.identity, self.steps = identity, []

    def __call__(self, cmd, log):
        if cmd[0] == sys.executable and cmd[1].endswith("fabric_calibration.py"):
            self.steps.append("calibrate")
            Path(cmd[3]).write_text(json.dumps({"excluded": [cmd[-1]]}))
            return 0
        if cmd[0] == sys.executable:  # street_fabric_v2.py city CITY OUT
            self.steps.append("measure")
            ident = json.loads(Path(cmd[3]).read_text())["identity"]
            Path(cmd[4]).write_text(json.dumps({"identity": ident, "town": {"blocks": 1}}))
            return 0
        self.steps.append("generate")  # BIN generate-with CAL STYLE TERRAIN SIZE SEED POP CITY RECEIPT
        cal, style, terrain, size, seed, pop, city, rec = cmd[2:10]
        Path(city).write_text(json.dumps({"identity": self.identity}))
        Path(rec).write_text(json.dumps({"identity": self.identity, "style": style, "terrain": terrain, "size_m": float(size),
                                         "seed": int(seed), "population": int(pop), "calibration": {"sha256": fv.sha256_file(cal)}}))
        return 0


class ReuseTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.work = self.tmp.name
        self.fake = Fake()
        self.saved, fv.run = fv.run, self.fake
        self.job = ("fab", self.work, "estates", "gb_x", [11], "flat", 100000, "/bin/false")
        self.d = Path(self.work) / "gb_x"

    def tearDown(self):
        fv.run = self.saved
        self.tmp.cleanup()

    def files(self):
        return sorted(p.name for p in self.d.iterdir())

    def test_a_second_run_reuses_every_file(self):
        held, made, _, ids, failures = fv.one(self.job)
        self.assertEqual((held, len(made), failures), ("gb_x", 1, []))
        self.assertEqual(self.fake.steps, ["calibrate", "generate", "measure"])
        self.fake.steps.clear()
        _, made, _, again, failures = fv.one(self.job)
        self.assertEqual((self.fake.steps, failures, again), ([], [], ids))

    def test_files_left_without_their_city_are_kept_aside_and_made_again(self):
        fv.one(self.job)
        (self.d / "city_11.json").unlink()
        self.fake.steps.clear()
        _, made, _, _, failures = fv.one(self.job)
        self.assertEqual((self.fake.steps, failures, len(made)), (["generate", "measure"], [], 1))
        self.assertIn("receipt_11.json.orphan", self.files())
        self.assertIn("fab_11.json.orphan", self.files())

    def test_a_measurement_unreadable_or_of_another_city_is_made_again(self):
        fv.one(self.job)
        for text in ('{"identity": "', json.dumps({"identity": "cd" * 32, "town": {}})):
            (self.d / "fab_11.json").write_text(text)
            self.fake.steps.clear()
            _, made, _, _, failures = fv.one(self.job)
            self.assertEqual((self.fake.steps, failures, len(made)), (["measure"], [], 1))
        self.assertEqual([n for n in self.files() if n.startswith("fab_11.json.orphan")], ["fab_11.json.orphan", "fab_11.json.orphan1"])

    def test_a_receipt_that_does_not_answer_the_request_is_refused_and_kept(self):
        fv.one(self.job)
        rec = json.loads((self.d / "receipt_11.json").read_text())
        for key, value in [("identity", "cd" * 32), ("style", "fabric-gridiron"), ("size_m", 8000.0), ("population", 5)]:
            bad = dict(rec, **{key: value})
            (self.d / "receipt_11.json").write_text(json.dumps(bad))
            self.fake.steps.clear()
            _, made, _, _, failures = fv.one(self.job)
            self.assertEqual((self.fake.steps, made, [f["step"] for f in failures]), ([], [], ["reuse"]))
            self.assertEqual(json.loads((self.d / "receipt_11.json").read_text()), bad)

    def test_a_calibration_for_another_town_is_refused(self):
        self.d.mkdir()
        (self.d / "calibration.json").write_text(json.dumps({"excluded": ["gb_y"]}))
        _, made, _, _, failures = fv.one(self.job)
        self.assertEqual((self.fake.steps, made, [f["step"] for f in failures]), ([], [], ["reuse"]))

    def test_an_error_inside_a_town_is_its_failed_step(self):
        def broken(cmd, log):
            raise OSError("disk full")
        fv.run = broken
        held, made, _, _, failures = fv.one_safe(self.job)
        self.assertEqual((held, made, failures[0]["step"]), ("gb_x", [], "error"))
        self.assertIn("disk full", failures[0]["log_tail"][0])


if __name__ == "__main__":
    unittest.main()
