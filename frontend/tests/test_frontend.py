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
