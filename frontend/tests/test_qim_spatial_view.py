import hashlib
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from metroflow_frontend import NativeReceipt, presentation

class SpatialViewTests(unittest.TestCase):
    def fixture(self):
        return {
            "schema":"metroflow_qim_spatial_v1","source_sha256":"a"*64,
            "manifest_sha256":"b"*64,"model_identity":"</script><script>bad()</script>",
            "run_spec":"kinematic-wave;replica=1","time_s":180.0,"view_box":[0,-10,20,20],
            "sections":[{"id":"road","points_xy":"0,0 10,-5","facility":"surface","hierarchy":"local"}],
            "links":[{"id":"road|0","section":0,"direction":0,"tail":"a","head":"b","length_m":12.0},
                     {"id":"road|1","section":0,"direction":1,"tail":"b","head":"a","length_m":12.0}],
            "link_count":2,"frames":[{"time_s":60.0,"encoding":"dense","rows":[[0,0,0,0,0.0],[1,0,1,0,0.0]],
                        "total_atoms":1,"total_pending":0,"max_atoms":1,"nonempty_links":1,"state_sha256":"c"*64}],
            "unobserved_digest_times_s":[180.0]
        }
    def temporal(self,p):
        return {"schema":"metroflow_qim_replay_v1", "source_sha256":p["source_sha256"],
                "manifest_sha256":p["manifest_sha256"],"model_identity":p["model_identity"],"run_spec":p["run_spec"],
                "time_s":p["time_s"],"bins":[{"first_s":60.0,"last_s":120.0,"atoms_min":0,"atoms_max":5,"pending_min":0,"pending_max":0}],
                "hourly":[],"ledger":{}}
    def cli(self,path,*args):
        return subprocess.run([sys.executable,"-m","metroflow_frontend",str(path),*args],capture_output=True,text=True)
    def test_native_spatial_payload_and_matched_temporal_context(self):
        p=self.fixture();t=self.temporal(p)
        with tempfile.TemporaryDirectory() as d:
            s=Path(d)/"s.json";u=Path(d)/"t.json"
            s.write_text(json.dumps(p));u.write_text(json.dumps(t))
            out=self.cli(s,"--html","--time-replay",str(u),"--sha256",hashlib.sha256(s.read_bytes()).hexdigest())
            self.assertEqual(out.returncode,0,out.stderr)
            self.assertNotIn("</script><script>bad()",out.stdout)
            embedded=re.search(r'<script id="native-data" type="application/json">(.*?)</script>',out.stdout,re.S)
            self.assertEqual(json.loads(embedded.group(1)),{"spatial":p,"temporal":t})
            self.assertIn('id="frame"',out.stdout)
            self.assertIn('id="direction"',out.stdout)
            self.assertIn('id="link"',out.stdout)
            self.assertEqual(presentation(NativeReceipt("x",p))["frames"],p["frames"])
            t["source_sha256"]="z"*64;u.write_text(json.dumps(t))
            self.assertEqual(self.cli(s,"--html","--time-replay",str(u)).returncode,2)
            self.assertEqual(self.cli(s,"--time-replay",str(u)).returncode,2)
    def test_spatial_without_time_is_read_only(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"s.json";p.write_text(json.dumps(self.fixture()))
            out=self.cli(p,"--html")
            self.assertEqual(out.returncode,0,out.stderr)
            self.assertIn("No matched time replay",out.stdout)
            self.assertIn("not observed",out.stdout)
