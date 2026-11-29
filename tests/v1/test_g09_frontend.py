"""Read-only native integration receipt."""
import hashlib
import json
from pathlib import Path
import pytest
from metroflow.ui.akm_receipts import AKMDecisionView, read_g09_lab

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g09_p1_activity_integration_20261129/C07_lab.json"


def test_g09_native_payload():
    raw=PATH.read_bytes()
    view=read_g09_lab(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert isinstance(view,AKMDecisionView)
    assert view.status=="EXECUTED_FOR_RESEARCH"
    assert view.payload==json.loads(raw)
    assert not hasattr(view,"time_s")


def test_g09_rejects_promotion_and_preserves_partial(tmp_path):
    d=json.loads(PATH.read_bytes())
    p=tmp_path/"bad.json"
    for patch in ({"status":"ACCEPTED"},{"cases_reached":11},{"original_transport_ticks":1},
                  {"model_identity":"other"},{"original_v03":"ACCEPTED"}):
        p.write_text(json.dumps(dict(d,**patch)))
        with pytest.raises(ValueError):read_g09_lab(p)
    with pytest.raises(ValueError,match="digest"):
        read_g09_lab(PATH,expected_sha256="0"*64)
    d["cases"][0]={"status":"BLOCKED","error":"fixture"}
    d.update(status="PARTIAL_RESEARCH",cases_reached=11)
    p.write_text(json.dumps(d))
    assert read_g09_lab(p).payload==d
