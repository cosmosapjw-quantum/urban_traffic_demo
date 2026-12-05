"""Produce A12 review media from an actual completed matched pair, using MetroFlow's native projector and existing SVG frontend."""
import argparse
import gzip
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def load(path):
    return json.loads(path.read_bytes())

def checked(argv, **options):
    return subprocess.run([str(a) for a in argv], check=True, **options)

def gzip_copy(src, dst):
    with src.open("rb") as inp, dst.open("xb") as out:
        with gzip.GzipFile(filename="", mode="wb", fileobj=out, mtime=0) as compressed:
            shutil.copyfileobj(inp, compressed)

def encode(capture, movie):
    import gi
    gi.require_version("Gst", "1.0")
    from gi.repository import Gst
    Gst.init(None)
    receipt = load(capture/"browser_validation.json")
    if receipt["status"]!="VERIFIED_NATIVE_PRESENTATION": raise ValueError("browser capture incomplete")
    frames = [capture/"frames"/f"frame_{i:06d}.png" for i in range(receipt["frames"])]
    if not frames or not all(p.is_file() for p in frames): raise ValueError("missing browser frame")
    times=[item["time_s"] for item in receipt["checks"]]
    sample=times[0]
    if not sample or any(t!=(i+1)*sample for i,t in enumerate(times)):
        raise ValueError("constant cadence required for constant-rate encoding")
    # The existing capture selects 1200x on screen. Preserve that exact video rate.
    fps=Fraction(1200,1)/Fraction(sample)
    checked(["gst-launch-1.0","-q","-e","multifilesrc",f"location={capture/'frames'/'frame_%06d.png'}",
             "start-index=0",f"stop-index={len(frames)-1}",f"caps=image/png,framerate={fps.numerator}/{fps.denominator}",
             "!","pngdec","!","videoconvert","!","video/x-raw,format=I420","!","x264enc",
             "threads=1","speed-preset=fast","quantizer=19","!","mp4mux","faststart=true",
             "!","filesink",f"location={movie}"])
    pipeline=Gst.parse_launch("filesrc name=src ! qtdemux ! queue ! avdec_h264 ! fakesink name=sink sync=false signal-handoffs=true")
    pipeline.get_by_name("src").set_property("location",str(movie))
    decoded=[]
    def handoff(_sink, buffer, pad):
        caps=pad.get_current_caps().get_structure(0)
        segment=pad.get_sticky_event(Gst.EventType.SEGMENT,0).parse_segment()
        # H.264 B-frames may offset decoded PTS; the muxed presentation starts at segment.start.
        stream_time=segment.to_stream_time(Gst.Format.TIME,buffer.pts)
        decoded.append((stream_time,buffer.duration,caps.get_value("width"),caps.get_value("height")))
    pipeline.get_by_name("sink").connect("handoff",handoff)
    pipeline.set_state(Gst.State.PLAYING)
    try:
        msg=pipeline.get_bus().timed_pop_filtered(120*Gst.SECOND,Gst.MessageType.EOS|Gst.MessageType.ERROR)
        if msg is None or msg.type!=Gst.MessageType.EOS:
            raise ValueError("MP4 did not fully decode: "+str(msg.parse_error() if msg else "timeout"))
    finally:
        pipeline.set_state(Gst.State.NULL)
    target=[(int(i*Gst.SECOND/fps),int(Gst.SECOND/fps),*receipt["viewport"]) for i in range(len(frames))]
    if decoded!=target: raise ValueError("decoded sample count, dimensions or presentation times differ")
    return {"native_samples":len(frames),"frame_rate_ratio":[fps.numerator,fps.denominator],"simulation_seconds_per_video_second":1200,
            "duration_s":float(len(frames)/fps),
            "decoded_frames":len(decoded),"viewport":receipt["viewport"],"interpolation":False,
            "input_frame_hashes":[sha(p) for p in frames],"codec":"H.264","media_runtime":Gst.version_string()}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run_root",type=Path)
    parser.add_argument("controller",type=Path)
    parser.add_argument("new_work",type=Path)
    parser.add_argument("new_delivery",type=Path)
    parser.add_argument("--arm",choices=["B0","B1","B2","B3"],default="B2")
    args=parser.parse_args()
    repo=Path(__file__).resolve().parents[2]
    root=args.run_root.resolve(); ctl=args.controller.resolve(strict=True)
    work=args.new_work.resolve(); deliver=args.new_delivery.resolve()
    arms=[("baseline","H0"),("detour","H1")]
    paths={}
    sources={}
    city=root/"inputs/base_city.json"
    mode={"B0":"En-route off","B1":"Instantaneous response","B2":"Finite memory","B3":"Frozen activity"}[args.arm]
    for topology,h in arms:
        name=f"A11_M_{h}_{args.arm}_PS7_DT5"
        run=root/"city"/name
        verified=load(run/"verified.json"); day=run/"day.json"; stream=run/"stdout"
        if not (verified["id"]==name and verified["pass_scoped"] and sha(day)==verified["day_sha256"]):
            raise ValueError(f"incomplete or unbound city receipt: {name}")
        proc=load(run/"process.json"); manifest=root/"inputs"/topology/"manifest.json"
        mm=manifest.with_name("mm.json")
        if not(proc["exit_code"]==0 and proc["inputs_unchanged"] and proc["binary_unchanged"]):
            raise ValueError(f"invalid process receipt: {name}")
        paths[topology]=(name,run,manifest,mm)
        sources[topology]={k:sha(p) for k,p in {"day":day,"stream":stream,"access":run/"access_0.json","trips":run/"trips.csv","manifest":manifest,"mm":mm}.items()}
    if deliver.exists():raise FileExistsError(deliver)
    work.mkdir(parents=True,exist_ok=False)
    for topology,h in arms:
        name,run,manifest,mm=paths[topology]
        entries=[city,manifest,run/"day.json",run/"stdout"]
        argv=[ctl,"qim-review"]
        for entry in entries:argv.extend([entry,sha(entry)])
        checked([*argv,work/topology,f"{h}: {topology} · {mode}"],stdout=subprocess.DEVNULL)
        projection=load(work/topology/"spatial.json")
        expect=args.arm!="B0"
        if projection["review"]["enroute"] is not expect or projection["review"]["information_refresh_s"]!=60:
            raise ValueError("native projected routing labels differ from actual arm")
    comparison=work/"comparison.json"
    checked([ctl,"qim-review-compare",work/"baseline",work/"detour",
             paths["baseline"][3],paths["detour"][3],comparison],stdout=subprocess.DEVNULL)
    html=work/"metroflow_a12_review.html"
    with html.open("xb") as out:
        checked([sys.executable,"-m","metroflow_frontend",work/"baseline/spatial.json","--html","--compare",
                 work/"detour/spatial.json"],env={**os.environ,"PYTHONPATH":str(repo/"frontend/src")},stdout=out)
    capture=work/"browser"
    checked(["node",repo/"tools/q05_capture.cjs",html,capture,"1600","1000"])
    movie=work/"metroflow_a12_review.mp4"
    media=encode(capture,movie)
    deliver.mkdir(parents=True)
    shutil.copy2(movie,deliver/movie.name)
    shutil.copy2(capture/"congestion.png",deliver/"metroflow_a12_peak_occupancy.png")
    gzip_copy(html,deliver/(html.name+".gz"))
    for topology,_ in arms:
        src=work/topology
        for f in ["summary.json","route_probe.json","timeseries.jsonl"]:
            gzip_copy(src/f,deliver/(topology+"_"+f+".gz"))
    shutil.copy2(comparison,deliver/"matched_comparison.json")
    shutil.copy2(capture/"browser_validation.json",deliver/"browser_validation.json")
    browser=load(capture/"browser_validation.json")
    media.update({"scope":"A11 same-demand native city topology pair","inputs":sources,
        "observed_sample_times_s":[item["time_s"] for item in browser["checks"]],
        "physical_road_step_s":5,"observed_sample_interval_s":1800,
        "screenshot_selection":"peak measured total road occupancy in H0",
        "screenshot_time_s":browser["screenshots"]["congestion"]["time_s"],
        "route_arm":args.arm,"render_source":"frontend/src/metroflow_frontend/spatial.py",
        "controller_sha256":sha(ctl),"browser_exceptions":browser["runtime_exceptions"],
        "artifacts":{p.name:{"bytes":p.stat().st_size,"sha256":sha(p)} for p in sorted(deliver.iterdir())}})
    (deliver/"review_manifest.json").write_text(json.dumps(media,indent=2)+"\n")

if __name__=="__main__":
    main()
