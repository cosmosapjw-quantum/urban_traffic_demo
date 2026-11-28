"""Native G08 comparison proposal presentation, not automatic admission."""
import hashlib
import json
from pathlib import Path
import pytest
from metroflow.ui.akm_receipts import AKMDecisionView, read_g08_selection

ROOT=Path(__file__).resolve().parents[2]
PATH=ROOT/"artifacts/akm2_g08_marked_clock_selection_20261129/C08_summary.json"


def test_g08_native_proposal():
    raw=PATH.read_bytes()
    view=read_g08_selection(PATH,expected_sha256=hashlib.sha256(raw).hexdigest())
    assert isinstance(view,AKMDecisionView)
    assert view.status=="PROPOSED_RESEARCH_CANDIDATE"
    assert view.payload==json.loads(raw)
    assert view.payload["proposed_candidate"]=="P1"
    assert not hasattr(view,"time_s")


def test_g08_rejects_false_promotion_and_preserves_no_candidate(tmp_path):
    d=json.loads(PATH.read_bytes())
    p=tmp_path/"bad.json"
    for patch in ({"status":"ACCEPTED"},{"case_count":167},{"proposed_candidate":"P3"},
                  {"candidate_identity":"other"},{"original_v03":"ACCEPTED"}):
        p.write_text(json.dumps(dict(d,**patch)))
        with pytest.raises(ValueError):read_g08_selection(p)
    with pytest.raises(ValueError,match="digest"):
        read_g08_selection(PATH,expected_sha256="0"*64)
    d.update(proposed_candidate="NONE",candidate_identity=None)
    d["precommitted_discriminator"]["effects_exceed_adjacent_difference"]=False
    p.write_text(json.dumps(d))
    assert read_g08_selection(p).status=="NO_CANDIDATE"
