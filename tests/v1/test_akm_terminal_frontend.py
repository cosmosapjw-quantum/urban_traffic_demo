"""Presentation boundary for native terminal research, not a simulation."""
import hashlib
import json
from pathlib import Path

import pytest

from metroflow.ui.akm_receipts import read_akm_terminal_synthesis

ROOT = Path(__file__).resolve().parents[2]
PATH = ROOT / "artifacts/akm_d13_synthesis_20261129/S06_synthesis.json"


def test_terminal_synthesis_preserves_native_payload():
    raw = PATH.read_bytes()
    data = json.loads(raw)
    view = read_akm_terminal_synthesis(PATH, expected_sha256=hashlib.sha256(raw).hexdigest())
    assert view.status == "TERMINAL_RESEARCH_NO_CANDIDATE"
    assert view.payload == data
    assert not hasattr(view, "time_s")


def test_terminal_presentation_rejects_promotion_or_corruption(tmp_path):
    with pytest.raises(ValueError, match="digest"):
        read_akm_terminal_synthesis(PATH, expected_sha256="0" * 64)
    p = tmp_path / "receipt.json"
    data = json.loads(PATH.read_text())
    for change in ({"status": "ACCEPTED"}, {"candidate_selected": "A"},
                   {"original_v03_status": "ACCEPTED"}, {"questions": []},
                   {"schema": "other"}):
        p.write_text(json.dumps(dict(data, **change)))
        with pytest.raises(ValueError):
            read_akm_terminal_synthesis(p)
