"""Read-only native held-out and scale research summary."""
import hashlib
import json
from pathlib import Path
import pytest
from metroflow.ui.akm_receipts import AKMDecisionView, read_g10_summary

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g10_heldout_scale_20261129/C08_summary.json"


def test_g10_native_summary():
    raw=PATH.read_bytes()
    view=read_g10_summary(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert isinstance(view,AKMDecisionView)
    assert view.status=="EXECUTED_FOR_RESEARCH"
    assert view.payload==json.loads(raw)
    assert view.payload["scale"][-1]["residents"]==98304
    assert not view.payload["stress"][-1]["window"]["drained"]


def test_g10_refuses_release_promotion_and_bad_digest(tmp_path):
    d=json.loads(PATH.read_bytes())
    p=tmp_path/"bad.json"
    for patch in ({"status":"ACCEPTED"},{"original_v03":"ACCEPTED"},{"heldout_count":13},{"scale_prefix_identity":False}):
        p.write_text(json.dumps(dict(d,**patch)))
        with pytest.raises(ValueError):
            read_g10_summary(p)
    with pytest.raises(ValueError,match="digest"):
        read_g10_summary(PATH,expected_sha256="0"*64)
