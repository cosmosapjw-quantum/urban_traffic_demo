"""Explicit archival-oracle instrumentation only; never a runtime backend.
Execute the unchanged pinned C09 body and serialize its existing values.
The sum wrapper records operands/results of the original Python builtin.
No independent model, path, scheduling, or allocation calculation is added.
"""
import builtins
import hashlib
import json
import runpy
import struct
import sys
from pathlib import Path
oracle = Path("artifacts/akm3_k06_timetable_20261129/C09_independent.py")
assert hashlib.sha256(oracle.read_bytes()).hexdigest() == "a902aec0a1b43cef36d5bcd064525309e9aead35d7546abe3e38f9dca26d3526"
capture = Path(sys.argv[1])
assert not capture.exists()
inputs = sys.argv[2:]
assert len(inputs) == 4
observed_sums = []
def bits(x):
    return struct.pack(">d", float(x)).hex()
def traced_sum(iterable, start=0):
    values = list(iterable)
    result = builtins.sum(values, start)
    if values and any(isinstance(x, float) for x in values):
        observed_sums.append({"terms": [bits(x) for x in values],
                              "start": bits(start), "python_sum": bits(result)})
    return result
sys.argv = [str(oracle), *inputs]
values = runpy.run_path(str(oracle), init_globals={"sum": traced_sum})
capture.write_text(json.dumps({
    "oracle_sha256": hashlib.sha256(oracle.read_bytes()).hexdigest(),
    "requests": values["requests"],
    "splits": values["splits"],
    "choices": values["choices"],
    "floating_sums": observed_sums,
    "scope": "unchanged archival body, captured computed values; performance measured separately without instrumentation"
}, indent=2) + "\n")
