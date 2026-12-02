#!/usr/bin/env python3
"""Display native survivor/full-denominator comparisons. Usage: adapter_compare.py ACCESS_JSON..."""
import json
import sys

from native_report import native_rows

for row in native_rows("metroflow-qim-transit-plan", "--access-adapter", *sys.argv[1:]):
    print(json.dumps(row, indent=1))
