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

    def review_fixture(self):
        p=self.fixture()
        p["review"]={"label":"Baseline <native>","population":103000,
                     "physical_step_s":5.0,"observation_interval_s":60.0,
                     "information_refresh_s":300.0,"enroute":False,
                     "playback_mode":"sample-and-hold","speed_status":"not_observed",
                     "sample_origin":"native_committed_state","overlay_link_ids":[],
                     "summary":{"completed":100,"pending":2}}
        p["frames"][0]["link_metrics"]=[[0.0,0.0,0.0],[83.3333333333,0.0,0.2]]
        p["frames"][0]["max_density_vehicles_per_km"]=83.3333333333
        p["frames"][0]["state_sha256"]=None
        return p

    def test_review_keeps_native_metrics_and_exposes_sample_playback(self):
        with tempfile.TemporaryDirectory() as d:
            p=self.review_fixture()
            path=Path(d)/"review.json";path.write_text(json.dumps(p))
            out=self.cli(path,"--html")
            self.assertEqual(out.returncode,0,out.stderr)
            embedded=re.search(r'<script id="native-data" type="application/json">(.*?)</script>',out.stdout,re.S)
            self.assertEqual(json.loads(embedded.group(1))["spatial"],p)
            self.assertIn('id="metric"',out.stdout)
            self.assertIn("metroflowPresentation",out.stdout)
            self.assertIn("sample-and-hold",out.stdout)
            self.assertIn("Vehicle density",out.stdout)

    def test_compare_reuses_two_native_projections_and_requires_same_times(self):
        with tempfile.TemporaryDirectory() as d:
            left=self.review_fixture();right=self.review_fixture()
            right["review"]["label"]="Legal detour"
            right["source_sha256"]="d"*64
            right["manifest_sha256"]="e"*64
            a=Path(d)/"a.json";b=Path(d)/"b.json"
            a.write_text(json.dumps(left));b.write_text(json.dumps(right))
            out=self.cli(a,"--html","--compare",str(b))
            self.assertEqual(out.returncode,0,out.stderr)
            self.assertIn('id="left-pane"',out.stdout)
            self.assertIn('id="right-pane"',out.stdout)
            self.assertIn('id="timeline"',out.stdout)
            data=re.search(r'<script id="comparison-data" type="application/json">(.*?)</script>',out.stdout,re.S)
            pair=json.loads(data.group(1))
            self.assertEqual(pair["left"],left)
            self.assertEqual(pair["right"],right)
            self.assertNotIn("</script><script>bad()",out.stdout)
            self.assertEqual(self.cli(a,"--compare",str(b)).returncode,2)
            right["frames"][0]["time_s"]=61.0;b.write_text(json.dumps(right))
            rejected=self.cli(a,"--html","--compare",str(b))
            self.assertEqual(rejected.returncode,2)
            self.assertIn("times differ",rejected.stderr)

    def test_review_rejects_unaligned_native_link_metric_rows(self):
        with tempfile.TemporaryDirectory() as d:
            p=self.review_fixture();p["frames"][0]["link_metrics"].pop()
            path=Path(d)/"bad.json";path.write_text(json.dumps(p))
            out=self.cli(path,"--html")
            self.assertEqual(out.returncode,2)
            self.assertIn("link metrics",out.stderr)

    def test_96_frame_terminal_and_invalid_time_or_hash_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            p=self.fixture()
            p["time_s"]=86400.0
            p["unobserved_digest_times_s"]=[]
            p["frames"]=[
                {"time_s":float(900*(i+1)),"encoding":"dense" if i==0 else "delta",
                 "rows":[[0,0,0,0,0.0],[1,0,1,0,0.0]] if i==0 else [],
                 "total_atoms":1,"total_pending":0,"max_atoms":1,"nonempty_links":1,
                 "state_sha256":f"{i+1:064x}"}
                for i in range(96)
            ]
            path=Path(d)/"ok96.json";path.write_text(json.dumps(p))
            out=self.cli(path,"--html")
            self.assertEqual(out.returncode,0,out.stderr)
            self.assertIn("All listed observation times contain spatial arrays.",out.stdout)
            p_dup=json.loads(json.dumps(p));p_dup["frames"][95]["time_s"]=85500.0
            path.write_text(json.dumps(p_dup))
            self.assertEqual(self.cli(path,"--html").returncode,2)
            p_overlap=json.loads(json.dumps(p));p_overlap["unobserved_digest_times_s"]=[86400.0]
            path.write_text(json.dumps(p_overlap))
            self.assertEqual(self.cli(path,"--html").returncode,2)
            p_sha=json.loads(json.dumps(p));p_sha["frames"][95]["state_sha256"]="bad"
            path.write_text(json.dumps(p_sha))
            self.assertEqual(self.cli(path,"--html").returncode,2)
