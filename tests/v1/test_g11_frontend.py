"""Terminal scientific receipt; never implies production release."""
import hashlib
import json
from pathlib import Path
import pytest
from metroflow.ui.akm_receipts import AKMDecisionView, read_g11_summary

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g11_terminal_synthesis_20261129/C08_summary.json"


def test_g11_read_only():
    raw=PATH.read_bytes()
    view=read_g11_summary(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert isinstance(view,AKMDecisionView)
    assert view.status=="TERMINAL_RESEARCH_SCOPED_P1_NOT_RELEASE"
    assert view.payload==json.loads(raw)
    assert view.payload["automatic_next"] is False
    assert view.payload["window_count"]==82


def test_g11_rejects_promotion(tmp_path):
    d=json.loads(PATH.read_bytes())
    p=tmp_path/"bad.json"
    for patch in ({"status":"ACCEPTED"},{"original_v03":"ACCEPTED"},{"release_accepted":True},
                  {"automatic_next":True},{"window_count":81},{"new_transport_ticks":1}):
        p.write_text(json.dumps(dict(d,**patch)))
        with pytest.raises(ValueError):
            read_g11_summary(p)
    with pytest.raises(ValueError,match="digest"):
        read_g11_summary(PATH,expected_sha256="0"*64)
