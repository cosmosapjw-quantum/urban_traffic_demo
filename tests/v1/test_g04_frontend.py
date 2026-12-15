"""G04 native result presentation, not a second dynamics implementation."""
import hashlib
import json
from pathlib import Path

import pytest

from metroflow.ui.akm_receipts import read_g04_pair_lab

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g04_pair_dynamics_20261129/C08_lab.json"


def test_native_g04_roundtrip():
    raw=PATH.read_bytes()
    view=read_g04_pair_lab(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert view.payload==json.loads(raw)
    assert view.status=="EXECUTED_FOR_RESEARCH"
    assert not hasattr(view,"time_s")


def test_g04_rejects_promotion_and_corruption(tmp_path):
    data=json.loads(PATH.read_bytes());p=tmp_path/"receipt.json"
    for patch in ({"status":"ACCEPTED"},{"model_identity":"other"},{"reached_cases":51},{"mode_cases":[]},{"schema":"other"}):
        p.write_text(json.dumps(dict(data,**patch)))
        with pytest.raises(ValueError):
            read_g04_pair_lab(p)
    with pytest.raises(ValueError,match="digest"):
        read_g04_pair_lab(PATH,expected_sha256="0"*64)


def test_partial_preserved(tmp_path):
    data=json.loads(PATH.read_bytes())
    data["trajectories"][0]={"status":"BLOCKED","error":"fixture failure"}
    data.update(status="PARTIAL_RESEARCH",reached_cases=51,summary=None)
    p=tmp_path/"partial.json";p.write_text(json.dumps(data))
    assert read_g04_pair_lab(p).payload==data
