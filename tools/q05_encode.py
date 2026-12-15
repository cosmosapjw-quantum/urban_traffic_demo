#!/usr/bin/env python3
"""Encode captured native SVG states; verify the complete decoded MP4."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess

def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("artifacts",type=Path)
    p.add_argument("ffmpeg",type=Path)
    p.add_argument("--verify-existing",action="store_true",help="Decode and verify an existing MP4 without encoding or overwriting it")
    a=p.parse_args()
    root, ffmpeg=a.artifacts.resolve(),a.ffmpeg.resolve()
    capture=json.loads((root/"browser/browser_validation.json").read_text())
    assert capture["status"]=="VERIFIED_NATIVE_PRESENTATION" and capture["frames"]==288
    frames=sorted((root/"browser/frames").glob("frame_*.png"))
    assert len(frames)==288
    inputs=[]
    for i,frame in enumerate(frames):
        assert frame.name==f"frame_{i:06d}.png"
        with frame.open("rb") as f:
            head=f.read(24)
        assert head[:8]==b"\x89PNG\r\n\x1a\n"
        assert struct.unpack(">II",head[16:24])==(1600,1000)
        inputs.append({"file":str(frame.relative_to(root)),"sha256":sha(frame),"bytes":frame.stat().st_size})
    visual=root/"visual"
    visual.mkdir(exist_ok=True)
    target=visual/"demo.mp4"
    if a.verify_existing:
        assert target.is_file() and target.stat().st_size>0, "existing video required"
    else:
        assert not target.exists(), "video output must be new"
    encode=[str(ffmpeg),"-hide_banner","-nostdin","-n","-framerate","4","-i",
            str(root/"browser/frames/frame_%06d.png"),"-vf","fps=24","-frames:v","1728",
            "-c:v","libx264","-preset","medium","-crf","18","-pix_fmt","yuv420p",
            "-movflags","+faststart",str(target)]
    if not a.verify_existing:
        with (root/"media_encode.log").open("x") as log:
            subprocess.run(encode,stdout=log,stderr=subprocess.STDOUT,check=True)
    progress=root/("media_recheck.progress" if a.verify_existing else "media_decode.progress")
    assert not progress.exists(), "decode progress output must be new"
    decode_log=root/("media_recheck.log" if a.verify_existing else "media_decode.log")
    decode=[str(ffmpeg),"-hide_banner","-nostdin","-xerror","-err_detect","explode",
            "-i",str(target),"-map","0:v:0","-progress",str(progress),"-nostats","-f","null","-"]
    with decode_log.open("x") as log:
        z=subprocess.run(decode,stdout=log,stderr=subprocess.STDOUT)
    assert z.returncode==0, "complete video decode failed"
    metadata=decode_log.read_text()
    resolution=re.search(r"Video:[^\n]*?,\s+(\d+)x(\d+)(?:[,\s])",metadata)
    duration=re.search(r"Duration: (\d+):(\d+):(\d+(?:\.\d+)?)",metadata)
    assert resolution and tuple(map(int,resolution.groups()))==(1600,1000)
    assert duration
    h,m,s=map(float,duration.groups());seconds=3600*h+60*m+s
    assert seconds==72.0
    values=dict(line.split("=",1) for line in progress.read_text().splitlines() if "=" in line)
    assert values["progress"]=="end" and int(values["frame"])==1728
    assert int(values["out_time_us"])==72000000
    version=subprocess.check_output([str(ffmpeg),"-version"],text=True).splitlines()[0]
    report={"schema":"metroflow_q05_media_verification_v1","status":"VERIFIED",
            "duration_s":seconds,"frames":1728,"width":1600,"height":1000,"video_fps":24,
            "native_observations":288,"native_observation_interval_s":300,"repeat_frames_per_sample":6,
            "interpolation":False,"decoder_exit":z.returncode,"decoder_out_time_us":int(values["out_time_us"]),
            "file":"visual/demo.mp4","bytes":target.stat().st_size,"sha256":sha(target),
            "ffmpeg_version":version,"ffmpeg_executable_sha256":sha(ffmpeg),
            "encode_command":encode,"decode_command":decode,"input_frames":inputs,
            "encode_executed_in_this_invocation":not a.verify_existing,
            "original_encode_log":{"path":"media_encode.log","sha256":sha(root/"media_encode.log")},
            "decode_log":str(decode_log.relative_to(root)),
            "browser_evidence_sha256":sha(root/"browser/browser_validation.json")}
    with (root/"media_verification.json").open("x") as f:
        json.dump(report,f,indent=2);f.write("\n")
    print(json.dumps({k:v for k,v in report.items() if k not in ["input_frames","encode_command","decode_command"]},indent=2))
if __name__=="__main__":
    main()
