"""Read-only native G06 certificate."""
import hashlib
import json
from pathlib import Path
import pytest
from metroflow.ui.akm_receipts import AKMDecisionView, read_g06_service

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g06_service_certificate_20261129/C07_service.json"


def test_g06_native_payload():
    raw=PATH.read_bytes()
    view=read_g06_service(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert isinstance(view,AKMDecisionView)
    assert view.status=="VERIFIED_SCOPED"
    assert view.payload==json.loads(raw)
    assert not hasattr(view,"time_s")


def test_g06_rejects_promotion_and_wrong_source(tmp_path):
    d=json.loads(PATH.read_bytes())
    p=tmp_path/"bad.json"
    for patch in ({"status":"ACCEPTED"},{"manifest_sha256":"0"*64},{"original_transport_ticks":1},
                  {"model_identity":"other"},{"original_v03":"ACCEPTED"}):
        p.write_text(json.dumps(dict(d,**patch)))
        with pytest.raises(ValueError):read_g06_service(p)
    with pytest.raises(ValueError,match="digest"):
        read_g06_service(PATH,expected_sha256="0"*64)
