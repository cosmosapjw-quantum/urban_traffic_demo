#!/usr/bin/env python3
"""Declare the integer realization of the demand calendar in a native manifest.

usage: qim_realize.py MANIFEST OUT

Adds `calendar.realization = "systematic_integer_v1"`. Nothing else changes: the factor
tables, the road declaration and their identities stay as they are. The QIM runner then
makes the systematic integer sampling while it enumerates the calendar and stores only the
legs that carry a vehicle or a person; every other runner refuses such a manifest.
"""
import hashlib
import json
import sys


def main(source, out):
    raw = open(source, "rb").read()
    manifest = json.loads(raw)
    if manifest.get("schema") != "metroflow_native_declaration_v1":
        raise SystemExit("not a native declaration")
    if "realization" in manifest["calendar"]:
        raise SystemExit("the calendar already declares a realization")
    manifest["calendar"]["realization"] = "systematic_integer_v1"
    data = json.dumps(manifest, separators=(",", ":")).encode()
    with open(out, "xb") as f:
        f.write(data)
    print(json.dumps({"source_sha256": hashlib.sha256(raw).hexdigest(), "output_sha256": hashlib.sha256(data).hexdigest(),
                      "static_identity": manifest["static"]["identity"], "realization": "systematic_integer_v1"}))


if __name__ == "__main__":
    main(*sys.argv[1:3])
