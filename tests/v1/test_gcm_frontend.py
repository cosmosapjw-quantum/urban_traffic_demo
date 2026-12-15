"""Read-only frontend for Rust-owned GCM diagnostic output."""
import hashlib
import json
from pathlib import Path

import pytest

from metroflow.ui.akm_receipts import read_gcm_lab

ROOT = Path(__file__).resolve().parents[2]
PATH = ROOT / "artifacts/akm2_gap_clock_20261129/C09_lab.json"


def test_display_native_gcm():
    data=json.loads(PATH.read_bytes())
    view=read_gcm_lab(PATH,expected_sha256=hashlib.sha256(PATH.read_bytes()).hexdigest())
    assert view.payload==data
    assert view.status=="EXECUTED_FOR_RESEARCH"
    assert not hasattr(view,"time_s")


def test_reject_promotion_or_mismatched_cases(tmp_path):
    data=json.loads(PATH.read_bytes())
    p=tmp_path/"receipt.json"
    for change in ({"status":"ACCEPTED"},{"reached_cases":31},{"model_identity":"another"},
                   {"cases":[]},{"schema":"other"}):
        p.write_text(json.dumps(dict(data,**change)))
        with pytest.raises(ValueError):
            read_gcm_lab(p)
    with pytest.raises(ValueError,match="digest"):
        read_gcm_lab(PATH,expected_sha256="0"*64)
