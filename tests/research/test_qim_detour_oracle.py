import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ORACLE = Path(__file__).resolve().parents[2] / "tools" / "qim_detour_oracle.py"


class DetourOracleTest(unittest.TestCase):
    def test_stop_endpoints_and_interior_turns_affect_exit_status(self):
        arcs = [["ab", "A", "B"], ["ax", "A", "X"], ["xb", "X", "B"], ["pq", "P", "Q"],
                ["xy", "X", "Y"], ["yb", "Y", "B"]]
        static = {"identity": "fixture", "link_ids": [a[0] for a in arcs], "route_arcs": arcs,
                  "allowed_turns": [["ax", "xb"], ["xy", "yb"]], "windows": [[0, 10, 20, 0]]}
        line = {"id": "bus", "stops": [0, 1], "legs": [[0]]}
        mm = {"schema": "qim_multimodal_input_v1+bus_detour", "manifest_static_identity": "fixture",
              "nodes": ["A", "B", "X", "P", "Q", "Y"], "closures": [[0, 10, 20]], "service": {"lines": [line]}}
        with tempfile.TemporaryDirectory() as tmp:
            manifest, prepared = Path(tmp) / "manifest.json", Path(tmp) / "mm.json"
            manifest.write_text(json.dumps({"static": static}))
            for path, status, diag in [([1, 2], 0, ""), ([3], 1, "endpoints"), ([1, 4, 5], 1, "inner turns"),
                                       ([], 2, "empty"), ([-1], 2, "invalid index")]:
                with self.subTest(path=path):
                    line["detours"] = [[0, path]]
                    prepared.write_text(json.dumps(mm))
                    run = subprocess.run([sys.executable, ORACLE, manifest, prepared], text=True, capture_output=True)
                    self.assertEqual(run.returncode, status, run.stderr or run.stdout)
                    if diag:
                        self.assertIn(diag, run.stdout + run.stderr)
                    else:
                        self.assertEqual(json.loads(run.stdout)["violations"], [])


if __name__ == "__main__":
    unittest.main()
