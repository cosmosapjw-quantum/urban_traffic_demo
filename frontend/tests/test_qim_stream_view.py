import io
import json
import unittest
from metroflow_frontend.stream_view import display_stream

def fixture():
    h={"kind":"header","schema":"metroflow_qim_stream_v1","link_count":2,"expected_frames":2,"end_s":10,
       "manifest_sha256":"a"*64,"link_ids_sha256":"b"*64}
    a={"kind":"frame","seq":0,"time_s":5,"total_atoms":1,"total_pending":0,"nonempty_links":1,"max_atoms":1,
       "changed_count":2,"encoding":"dense","rows":[[1,0,1,0],[0,0,0,0]]}
    b={**a,"seq":1,"time_s":10,"encoding":"delta","rows":[],"changed_count":0}
    e={"kind":"end","schema":"metroflow_qim_stream_v1","frames":2,"time_s":10,"state_sha256":"c"*64,"receipt_sha256":"d"*64}
    return [h,a,b,e]
def wire(records):return b"".join((json.dumps(x,separators=(",",":"))+"\n").encode() for x in records)

class StreamViewTests(unittest.TestCase):
    def test_native_stream_displays_verbatim_metrics_and_terminal(self):
        output=io.StringIO()
        display_stream(io.BytesIO(wire(fixture())),output)
        self.assertIn("[2/2] t=10 s | atoms=1 | pending=0",output.getvalue())
        self.assertIn("Native stream ended: state SHA-256="+"c"*64,output.getvalue())
    def test_truncation_sequence_and_trailing_data_fail(self):
        for case in ("truncated","gap","trailing","wrong_end","duplicate","unterminated"):
            with self.subTest(case=case):
                records=fixture()
                if case=="truncated":records.pop()
                if case=="gap":records[2]["seq"]=3
                if case=="trailing":records.append(records[-1])
                if case=="wrong_end":records[-1]["time_s"]=9
                raw=wire(records)
                if case=="duplicate":raw=raw.replace(b'"seq":0',b'"seq":0,"seq":0')
                if case=="unterminated":raw=raw[:-1]
                out=io.StringIO()
                with self.assertRaises(ValueError):display_stream(io.BytesIO(raw),out)
                self.assertNotIn("Native stream ended:",out.getvalue())
    def test_line_cap(self):
        with self.assertRaisesRegex(ValueError,"oversized"):
            display_stream(io.BytesIO(b"x"*(4*1024*1024+1)+b"\n"),io.StringIO())
