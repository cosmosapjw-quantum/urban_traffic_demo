"""Re-render a delivered detailed review with the current presentation, from the hash-bound native
data it embeds (spatial projections with their digests, the city input and the verified class
stock receipts). The presentation checks the bindings again; nothing is recomputed.

usage: rerender_detailed.py DELIVERED_HTML NEW_HTML [--zones FABRIC_RECEIPT]
"""
import argparse
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "frontend/src"))
from metroflow_frontend import NativeReceipt  # noqa: E402
from metroflow_frontend.detailed import render_detailed_html  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("html", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--zones", type=Path)
    args = parser.parse_args()
    if args.out.exists():
        raise FileExistsError(args.out)
    found = re.search(r'<script id="native-data" type="application/json">(.*?)</script>', args.html.read_text(), re.S)
    if not found:
        raise ValueError("no embedded native data")
    data = json.loads(found.group(1))
    left, right = (NativeReceipt(sha, arm) for sha, arm in zip(data["projection_sha256"], data["arms"], strict=True))
    zones = json.loads(args.zones.read_text()) if args.zones else None
    args.out.write_text(render_detailed_html(left, right, data["city"], data["class_stock"][0], data["class_stock"][1], zones))


if __name__ == "__main__":
    main()
