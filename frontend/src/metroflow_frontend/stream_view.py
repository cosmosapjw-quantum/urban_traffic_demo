"""Bounded read-only presentation of native QIM JSONL observations."""
import json
import math
from typing import BinaryIO, TextIO
from . import _unique_object, _reject

MAX_LINE = 4 * 1024 * 1024
SCHEMA = "metroflow_qim_stream_v1"

def _integer(value):
    return type(value) is int and value >= 0

def _number(value):
    if type(value) is int:
        return -(2**53-1) <= value <= 2**53-1
    return type(value) is float and math.isfinite(value)

def _digest(value):
    return isinstance(value,str) and len(value)==64 and all(c in "0123456789abcdef" for c in value)

def display_stream(source: BinaryIO, output: TextIO) -> None:
    """Display producer summaries; never reconstruct traffic or infer physics.

    Retain one bounded line and parsed record, not the frame history. Sequence
    and terminal checks are transport checks, not a physical acceptance gate.
    """
    header = None
    ended = False
    count = 0
    last = 0.0
    def emit(text):
        print(text, file=output, flush=True)
    while True:
        raw = source.readline(MAX_LINE + 1)
        if not raw:
            break
        if len(raw)>MAX_LINE or not raw.endswith(b"\n"):
            raise ValueError("oversized or unterminated native stream record")
        record = json.loads(raw, object_pairs_hook=_unique_object, parse_constant=_reject)
        if not isinstance(record,dict) or ended:
            raise ValueError("unexpected record after native stream end")
        kind=record.get("kind")
        if header is None:
            if kind!="header" or record.get("schema")!=SCHEMA:
                raise ValueError("native stream header required")
            expected=record.get("expected_frames")
            end=record.get("end_s")
            links=record.get("link_count")
            if not _integer(expected) or not 1<=expected<=288 or not _number(end) or not 0<end<=86400 or not _integer(links) or not 1<=links<=20000:
                raise ValueError("invalid native stream header bounds")
            if not _digest(record.get("manifest_sha256")) or not _digest(record.get("link_ids_sha256")):
                raise ValueError("invalid native stream source binding")
            # Only retain display metadata, not the header payload.
            header=(expected,end)
            emit(f"MetroFlow native stream: {links} directed links; {expected} recorded frames; horizon {end} s")
            continue
        expected,end=header
        if kind=="frame":
            if not _integer(record.get("seq")) or record["seq"]!=count or count>=expected:
                raise ValueError("native stream frame sequence differs")
            t=record.get("time_s")
            if not _number(t) or not last<t<=end:
                raise ValueError("native stream time order differs")
            for key in ("total_atoms","total_pending","nonempty_links","max_atoms","changed_count"):
                if not _integer(record.get(key)):
                    raise ValueError(f"invalid native display field: {key}")
            encoding=record.get("encoding")
            if encoding not in ("dense","delta") or (count==0 and encoding!="dense") or not isinstance(record.get("rows"),list):
                raise ValueError("invalid native stream encoding")
            count+=1
            last=t
            emit(f"[{count}/{expected}] t={t} s | atoms={record['total_atoms']} | pending={record['total_pending']} | nonempty links={record['nonempty_links']} | max/link={record['max_atoms']} | {encoding}")
        elif kind=="end":
            if record.get("schema")!=SCHEMA or not _integer(record.get("frames")) or record["frames"]!=count or count!=expected or record.get("time_s")!=end or last!=end or not _digest(record.get("state_sha256")) or not _digest(record.get("receipt_sha256")):
                raise ValueError("native stream terminal binding differs")
            ended=True
            # Do not display a completion line before EOF; trailing data is invalid.
            terminal=(record["state_sha256"],record["receipt_sha256"])
        else:
            raise ValueError("unexpected native stream record")
    if not ended:
        raise ValueError("incomplete native stream: no verified terminal record")
    emit(f"Native stream ended: state SHA-256={terminal[0]}; receipt SHA-256={terminal[1]}")
