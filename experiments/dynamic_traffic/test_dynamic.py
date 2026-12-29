"""Small data-contract tests using symbolically distinct observations, no simulation."""
import gzip
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

if __package__:
    from .dynamic import ROWS, Study, read_epochs
else:
    from dynamic import ROWS, Study, read_epochs


def mock_day(label, demand, full):
    keys = {entry[0]: 0 for entry in ROWS}
    keys.update(demand=demand, peak=1, peak_t=300, requested=1)
    data = {"summary": keys}
    if full:
        data["frames"] = [{"t": t, "source": label} for t in range(300, 86401, 300)]
    return data


def fixture():
    return {
        "status": "cycle", "cycle": 2,
        "periods": [
            {"week": 0, "delta_exits": [10]*288,
             "arms": [mock_day("A0", 8, True), mock_day("B0", 8, True)]},
            {"week": 1, "delta_exits": [11]*288,
             "arms": [mock_day("A1", 8, False), mock_day("B1", 9, True)]},
            {"week": 2, "delta_exits": [12]*288,
             "arms": [mock_day("A2", 9, True), mock_day("B2", 8, False)]},
            {"week": 3, "delta_exits": [13]*288,
             "arms": [mock_day("A3", 8, False), mock_day("B3", 9, False)]}]}


class ReplayContract(unittest.TestCase):
    def make(self, content):
        with TemporaryDirectory() as tmp:
            f = Path(tmp)/"test.json.gz"
            with gzip.open(f, "wt", encoding="utf-8") as output:
                json.dump(content, output)
            records, meta = read_epochs(f)
        obj = object.__new__(Study)
        obj.week = None
        obj.periods = records
        obj.meta = meta
        obj.last = len(records)-1
        obj.source_days = [None, None]
        obj.source_ids = [-2, -2]
        obj.baseframe = lambda: None
        return obj

    def test_nonsequential_lookup(self):
        obj = self.make(fixture())
        for j, a, b, delta in [(3, "A0", "B1", 13), (2, "A2", "B0", 12),
                               (0, "A0", "B0", 10), (1, "A0", "B1", 11)]:
            obj.select(j)
            self.assertEqual(obj.arms[0]["frames"][-1]["source"], a)
            self.assertEqual(obj.arms[1]["frames"][-1]["source"], b)
            self.assertEqual(obj.changes[0]["delta_exits"], delta)

    def test_unseen_day(self):
        x = fixture()
        # B has demand 9 already; A must still provide its own observation.
        del x["periods"][2]["arms"][0]["frames"]
        with self.assertRaisesRegex(ValueError, "earlier measured day"):
            self.make(x)

    def test_previous_delta_not_reusable(self):
        x = fixture()
        del x["periods"][3]["delta_exits"]
        with self.assertRaisesRegex(ValueError, "delta_exits"):
            self.make(x)

    def test_dropped_midnight(self):
        x = fixture()
        x["periods"][1]["arms"][1]["frames"].pop()
        with self.assertRaisesRegex(ValueError, "24:00"):
            self.make(x)

    def test_mislabeled_epoch(self):
        x = fixture()
        x["periods"][2]["week"] = 4
        with self.assertRaisesRegex(ValueError, "weeks"):
            self.make(x)

    def test_swapped_measurements(self):
        x = fixture()
        samples = x["periods"][0]["arms"][0]["frames"]
        samples[12], samples[13] = samples[13], samples[12]
        with self.assertRaisesRegex(ValueError, "five-minute samples"):
            self.make(x)


if __name__ == "__main__":
    unittest.main()
