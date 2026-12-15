"""Decode every movie sample and compare with the exact browser screenshot."""
import argparse
import hashlib
import json
from pathlib import Path
import gi
gi.require_version("Gst", "1.0")
from gi.repository import Gst
import numpy as np
from PIL import Image


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("movie", type=Path)
    parser.add_argument("capture", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    browser = json.loads((args.capture/"browser_validation.json").read_text())
    assert browser["status"] == "VERIFIED_NATIVE_PRESENTATION"
    width, height = browser["viewport"]
    Gst.init(None)
    pipeline = Gst.parse_launch("filesrc name=src ! qtdemux ! queue ! avdec_h264 ! videoconvert ! video/x-raw,format=RGB ! appsink name=sink sync=false")
    pipeline.get_by_name("src").set_property("location", str(args.movie.resolve()))
    sink = pipeline.get_by_name("sink")
    bus = pipeline.get_bus()
    pipeline.set_state(Gst.State.PLAYING)
    records = []
    try:
        while True:
            sample = sink.emit("try-pull-sample", 10*Gst.SECOND)
            if sample is None:
                msg = bus.timed_pop_filtered(Gst.SECOND, Gst.MessageType.EOS | Gst.MessageType.ERROR)
                assert msg is not None and msg.type == Gst.MessageType.EOS
                break
            b = sample.get_buffer()
            cap = sample.get_caps().get_structure(0)
            w, h = cap.get_value("width"), cap.get_value("height")
            assert (w,h) == (width,height)
            ok, mapped = b.map(Gst.MapFlags.READ)
            assert ok and mapped.size == w*h*3
            i = len(records)
            try:
                arr = np.frombuffer(mapped.data, np.uint8).reshape(h,w,3)
                with Image.open(args.capture/"frames"/f"frame_{i:06d}.png") as src:
                    rgb = np.array(src.convert("RGB"))
                assert rgb.shape == arr.shape
                diff = np.abs(arr.astype(np.int16) - rgb.astype(np.int16))
                rec = {"frame":i,"presentation_time_s":sample.get_segment().to_stream_time(Gst.Format.TIME,b.pts)/1e9,
                       "duration_s":b.duration/1e9,"width":w,"height":h,
                       "mean_abs_rgb_error":round(float(diff.mean()),4),
                       "p95_abs_rgb_error":round(float(np.quantile(diff,.95)),4),
                       "bottom_100px_mean_abs_error":round(float(diff[-100:].mean()),4)}
                if i in (0,15,43,47):
                    Image.fromarray(arr).save(args.output/f"decoded_{i:02}.png")
                records.append(rec)
            finally:
                b.unmap(mapped)
    finally:
        pipeline.set_state(Gst.State.NULL)
    assert len(records)==browser["frames"]
    assert all(x["presentation_time_s"]==1.5*i and x["duration_s"]==1.5 for i,x in enumerate(records))
    # Lossy encoding may shift actual pixel intensities. A generous whole-frame
    # and bottom-region bound detects blank/misaligned/cropped captures.
    assert max(x["mean_abs_rgb_error"] for x in records)<12
    assert max(x["bottom_100px_mean_abs_error"] for x in records)<12
    result={"source_sha256":hashlib.sha256(args.movie.read_bytes()).hexdigest(),
            "decoded_frames":len(records),"dimensions":[width,height],"duration_s":1.5*len(records),
            "max_full_frame_mae":max(x["mean_abs_rgb_error"] for x in records),
            "max_bottom_100px_mae":max(x["bottom_100px_mean_abs_error"] for x in records),
            "frames":records,"status":"VERIFIED_DECODED_PRESENTATION"}
    (args.output/"decode_receipt.json").write_text(json.dumps(result,indent=2)+"\n")
    print({k:v for k,v in result.items() if k!="frames"})


if __name__=="__main__":
    main()
