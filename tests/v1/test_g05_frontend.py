"""Read-only native G05 result."""
import hashlib
import json
from pathlib import Path

import pytest

from metroflow.ui.akm_receipts import read_g05_lab, AKMDecisionView

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g05_certified_transport_20261129/C07_lab.json"


def test_g05_native_payload():
    raw=PATH.read_bytes()
    view=read_g05_lab(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert isinstance(view,AKMDecisionView)
    assert view.status=="EXECUTED_FOR_RESEARCH"
    assert view.payload==json.loads(raw)
    assert not hasattr(view,"time_s")


def test_g05_rejects_promotion_and_malformed(tmp_path):
    p=tmp_path/"x.json"
    for data in ({"schema":"metroflow_akm2_g05_v0","status":"ACCEPTED"},
                 {"schema":"metroflow_akm2_g05_v0","model_identity":"wrong"}):
        p.write_text(json.dumps(data))
        with pytest.raises(ValueError):read_g05_lab(p)
    with pytest.raises(ValueError,match="digest"):
        read_g05_lab(PATH,expected_sha256="0"*64)
