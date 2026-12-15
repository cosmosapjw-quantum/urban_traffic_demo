import hashlib
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from metroflow_frontend import NativeReceipt, presentation

class ReplayViewTests(unittest.TestCase):
    def fixture(self):
        return {"schema": "metroflow_qim_replay_v1", "source_sha256": "a"*64,
                "model_identity": "</script><script>bad()</script>",
                "time_s": 60.0, "sample_count": 1, "bin_count": 1,
                "bins": [{"samples": 1, "first_s": 60.0, "last_s": 60.0,
                          "atoms_min": 3, "atoms_max": 3, "pending_min": 1, "pending_max": 1}],
                "hourly": [{"hour": 0, "sinks": 7}], "ledger": {"persons":{"requested":9}}}
    def cli(self,p,*args):
        return subprocess.run([sys.executable,"-m","metroflow_frontend",str(p),*args],capture_output=True,text=True)
    def test_replay_html_has_verbatim_payload_and_safe_embedding(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"replay.json"; p.write_text(json.dumps(self.fixture()))
            digest=hashlib.sha256(p.read_bytes()).hexdigest()
            r=self.cli(p,"--html","--sha256",digest)
            self.assertEqual(r.returncode,0,r.stderr)
            self.assertNotIn("</script><script>bad()",r.stdout)
            m=re.search(r'<script id="native-data" type="application/json">(.*?)</script>',r.stdout,re.S)
            self.assertIsNotNone(m)
            self.assertEqual(json.loads(m.group(1)),self.fixture())
            self.assertIn('type="range"',r.stdout)
            self.assertIn("textContent",r.stdout)
            self.assertEqual(self.cli(p,"--html","--sha256","0"*64).returncode,2)
    def test_json_view_and_html_schema_boundary(self):
        p=self.fixture()
        self.assertEqual(presentation(NativeReceipt("x",p))["bins"],p["bins"])
        with tempfile.TemporaryDirectory() as d:
            f=Path(d)/"not-replay.json"; f.write_text('{"schema":"unrelated"}')
            self.assertEqual(self.cli(f,"--html").returncode,2)
            self.assertEqual(self.cli(f,"--html","--raw").returncode,2)
