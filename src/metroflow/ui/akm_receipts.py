"""Read-only presentation adapter for explicitly research-scoped Rust receipts.

No transport, routing, eligibility, or storage computation lives here. The
native receipt status and provenance are kept, including a blocked run.
"""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
import math
from pathlib import Path
from typing import Any


@dataclass(frozen=True, slots=True)
class AKMReceiptView:
    schema: str
    status: str
    model: str
    time_s: float
    scope: str
    sha256: str
    payload: dict[str, Any]


def _reject_nonfinite(token: str) -> None:
    raise ValueError(f"nonfinite JSON constant: {token}")


def _time(value: Any) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError("invalid observation time")
    if not math.isfinite(value) or value < 0:
        raise ValueError("invalid observation time")
    return float(value)


def read_akm_receipt(path: str | Path, *, expected_sha256: str | None = None) -> AKMReceiptView:
    """Decode committed Rust JSON without reconstructing any physical state."""
    raw = Path(path).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest != expected_sha256:
        raise ValueError("AKM receipt digest mismatch")
    data = json.loads(raw, parse_constant=_reject_nonfinite)
    if not isinstance(data, dict):
        raise ValueError("invalid receipt schema")
    schema = data.get("schema")
    if schema == "metroflow_akm_native_owners_v1":
        status = data["status"]
        if status not in {"EXECUTED_FOR_REVIEW", "BLOCKED"}:
            raise ValueError("unsupported native research status")
        time = _time(data["time_s"])
        if "pilot" in data:
            times = [_time(x["time_s"]) for x in data["pilot"]["samples"]]
            if not times or times[-1] != time or any(a >= b for a, b in zip(times, times[1:])):
                raise ValueError("invalid pilot sample sequence")
        return AKMReceiptView(
            schema, status, data["model_identity"], time,
            data["scope"], digest, data,
        )
    if schema == "akm_d07_causal_lab_v1":
        status = data["status"]
        if status not in {"EXECUTED_FOR_REVIEW", "BLOCKED"}:
            raise ValueError("unsupported D07 research status")
        time = _time(data["time_s"])
        if _time(data["last_sample"]["time_s"]) != time:
            raise ValueError("inconsistent D07 observation time")
        times = [_time(r["time_s"]) for r in data["samples"]]
        if any(a >= b for a, b in zip(times, times[1:])) or any(t > time for t in times):
            raise ValueError("invalid D07 observation time sequence")
        return AKMReceiptView(
            schema, status, data["model_identity"], time,
            data["scope"], digest, data,
        )
    if schema == "akm_d08_luti_v1":
        status = data["status"]
        if status not in {"EXECUTED_FOR_REVIEW", "BLOCKED"}:
            raise ValueError("unsupported D08 research status")
        time = _time(data["time_s"])
        rows = data["epochs"]
        if len(rows) != data["completed_epochs"] or [r["index"] for r in rows] != list(range(len(rows))):
            raise ValueError("invalid D08 epoch sequence")
        if any(_time(r["access"]["stamp_s"]) > time for r in rows):
            raise ValueError("future D08 observation")
        return AKMReceiptView(schema, status, data["model_identity"], time,
                              data["scope"], digest, data)
    if schema == "akm_b_active_city_observed_v1":
        rows = data["result"]["snapshots"]
        times = [_time(r["time_s"]) for r in rows]
        if not times or times != data["observation_times_s"] or any(
            a >= b for a, b in zip(times, times[1:])
        ):
            raise ValueError("invalid native observation schedule")
        payload = dict(data)
        payload["snapshots"] = rows
        return AKMReceiptView(
            schema, "OBSERVED_RESEARCH", "akm-b-active-archive",
            times[-1], data["scope"], digest, payload,
        )
    raise ValueError("unsupported AKM receipt schema")

@dataclass(frozen=True, slots=True)
class AKMDecisionView:
    schema: str
    status: str
    model: str
    scope: str
    sha256: str
    payload: dict[str, Any]


def read_akm_decision(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Display native archived decision, not a simulated observation."""
    raw = Path(path).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest != expected_sha256:
        raise ValueError("AKM decision digest mismatch")
    data = json.loads(raw, parse_constant=_reject_nonfinite)
    if not isinstance(data, dict) or data.get("schema") != "akm_d11_decision_v1":
        raise ValueError("unsupported AKM decision schema")
    if data.get("status") != "NO_CANDIDATE_RESEARCH_DECISION" or "candidate_selected" not in data or data["candidate_selected"] is not None:
        raise ValueError("unsupported AKM decision status")
    for key in ("model_identity", "scope"):
        if not isinstance(data.get(key), str) or not data[key]:
            raise ValueError(f"invalid AKM decision {key}")
    return AKMDecisionView(data["schema"], data["status"], data["model_identity"],
                           data["scope"], digest, data)


def read_akm_terminal_synthesis(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Render the Rust terminal receipt; never infer transport or release status."""
    raw = Path(path).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest != expected_sha256:
        raise ValueError("AKM terminal synthesis digest mismatch")
    data = json.loads(raw, parse_constant=_reject_nonfinite)
    if not isinstance(data, dict) or data.get("schema") != "akm_d13_terminal_synthesis_v1":
        raise ValueError("unsupported AKM terminal synthesis schema")
    if (data.get("status") != "TERMINAL_RESEARCH_NO_CANDIDATE"
            or "candidate_selected" not in data or data["candidate_selected"] is not None
            or data.get("original_v03_status") != "BLOCKED"):
        raise ValueError("unsupported AKM terminal synthesis status")
    questions = data.get("questions")
    if (not isinstance(questions, list)
            or not all(isinstance(q, dict) for q in questions)
            or [q.get("id") for q in questions] != ["Q1", "Q2", "Q3", "Q4", "Q5"]):
        raise ValueError("invalid AKM terminal question sequence")
    for key in ("model_identity", "scope"):
        if not isinstance(data.get(key), str) or not data[key]:
            raise ValueError(f"invalid AKM terminal synthesis {key}")
    return AKMDecisionView(data["schema"], data["status"], data["model_identity"],
                           data["scope"], digest, data)


def read_gcm_lab(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Present native research-only receipt without inferring scientific or release status."""
    raw = Path(path).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest != expected_sha256:
        raise ValueError("GCM receipt digest mismatch")
    data = json.loads(raw, parse_constant=_reject_nonfinite)
    if not isinstance(data, dict) or data.get("schema") != "metroflow_gcm_lab_v0":
        raise ValueError("unsupported GCM schema")
    if data.get("model_identity") != "gcm-gap-clock-lab-v0":
        raise ValueError("invalid GCM identity")
    if data.get("status") not in {"EXECUTED_FOR_RESEARCH", "PARTIAL_RESEARCH"}:
        raise ValueError("unsupported GCM status")
    cases=data.get("cases")
    if not isinstance(cases,list) or len(cases)!=32 or not all(isinstance(c,dict) for c in cases):
        raise ValueError("invalid GCM matrix")
    reached=sum(c.get("status")=="EXECUTED_FOR_RESEARCH" for c in cases)
    if reached!=data.get("reached_cases") or (reached==32)!=(data["status"]=="EXECUTED_FOR_RESEARCH"):
        raise ValueError("inconsistent GCM execution status")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing GCM scope")
    return AKMDecisionView(data["schema"],data["status"],data["model_identity"],data["scope"],digest,data)


def read_g04_pair_lab(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Present the native finite experiment; do not recalculate physics or acceptance."""
    raw = Path(path).read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest != expected_sha256:
        raise ValueError("G04 receipt digest mismatch")
    data = json.loads(raw, parse_constant=_reject_nonfinite)
    if not isinstance(data, dict) or data.get("schema") != "metroflow_akm2_g04_v0":
        raise ValueError("unsupported G04 schema")
    if data.get("model_identity") != "akm2-g04-ordered-pair-v0":
        raise ValueError("G04 model identity mismatch")
    groups = [data.get("trajectories"), data.get("mode_cases")]
    if not all(isinstance(g,list) and len(g)==n and all(isinstance(x,dict) and
               x.get("status") in {"EXECUTED_FOR_RESEARCH","BLOCKED"} for x in g)
               for g,n in zip(groups,[40,12])):
        raise ValueError("invalid G04 experiment matrix")
    reached = sum(x["status"]=="EXECUTED_FOR_RESEARCH" for g in groups for x in g)
    expected = "EXECUTED_FOR_RESEARCH" if reached==52 else "PARTIAL_RESEARCH"
    if data.get("status") != expected or data.get("reached_cases") != reached:
        raise ValueError("inconsistent G04 experiment status")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing G04 scope")
    return AKMDecisionView(data["schema"],data["status"],data["model_identity"],data["scope"],digest,data)


def read_g05_lab(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Read the actual native marked-transport receipt; no physical fallback."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G05 receipt digest mismatch")
    data=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(data,dict) or data.get("schema")!="metroflow_akm2_g05_v0":
        raise ValueError("unsupported G05 schema")
    if data.get("model_identity")!="akm2-g05-marked-credit-v0":
        raise ValueError("G05 identity mismatch")
    cases=data.get("cases")
    if not isinstance(cases,list) or len(cases)!=96 or not all(isinstance(x,dict) and
        x.get("status") in {"EXECUTED_FOR_RESEARCH","BLOCKED"} for x in cases):
        raise ValueError("invalid G05 matrix")
    reached=sum(x["status"]=="EXECUTED_FOR_RESEARCH" for x in cases)
    if data.get("case_pairs_reached")!=reached or data.get("status")!=(
        "EXECUTED_FOR_RESEARCH" if reached==96 else "PARTIAL_RESEARCH"):
        raise ValueError("G05 status mismatch")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing G05 scope")
    return AKMDecisionView(data["schema"],data["status"],data["model_identity"],data["scope"],digest,data)


def read_g06_service(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Display the actual native static certificate, not transport or assignment."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G06 receipt digest mismatch")
    data=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(data,dict) or data.get("schema")!="metroflow_akm2_g06_v0":
        raise ValueError("unsupported G06 schema")
    if (data.get("model_identity")!="akm2-g06-static-service-certificate-v0"
        or data.get("status")!="VERIFIED_SCOPED"
        or data.get("manifest_sha256")!="2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3"
        or data.get("original_transport_ticks")!=0
        or data.get("original_v03")!="BLOCKED_UNCHANGED"):
        raise ValueError("G06 source or scientific status mismatch")
    if (not isinstance(data.get("original"),dict)
        or not isinstance(data.get("alternative"),dict)
        or data["alternative"].get("scenario_identity")!="akm2-g06-paired-service-24-v0"
        or not isinstance(data.get("scope"),str) or not data["scope"]):
        raise ValueError("invalid G06 certificate structure")
    return AKMDecisionView(data["schema"],data["status"],data["model_identity"],data["scope"],digest,data)


def read_g07_lab(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Present G07 native experiment receipts, including a partial execution."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G07 receipt digest mismatch")
    data=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(data,dict) or data.get("schema")!="metroflow_akm2_g07_v0":
        raise ValueError("unsupported G07 schema")
    if (data.get("model_identity")!="akm2-g07-finite-information-luti-v0"
        or data.get("original_transport_ticks")!=0
        or data.get("original_v03")!="BLOCKED_UNCHANGED"):
        raise ValueError("G07 identity or research scope mismatch")
    groups=[data.get("fast"),data.get("slow")]
    if not all(isinstance(g,list) and len(g)==n and all(isinstance(x,dict)
        and x.get("status") in {"EXECUTED_FOR_RESEARCH","PARTIAL_RESEARCH","BLOCKED"} for x in g)
        for g,n in zip(groups,[32,4])):
        raise ValueError("invalid G07 experiment matrix")
    reached=[sum(x["status"]=="EXECUTED_FOR_RESEARCH" for x in g) for g in groups]
    expected="EXECUTED_FOR_RESEARCH" if reached==[32,4] else "PARTIAL_RESEARCH"
    if (data.get("status")!=expected or
        reached!=[data.get("fast_cases_reached"),data.get("slow_cases_reached")]):
        raise ValueError("inconsistent G07 status")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing G07 scope")
    return AKMDecisionView(data["schema"],data["status"],data["model_identity"],data["scope"],digest,data)


def read_g08_selection(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Present the native comparison proposal without product/production promotion."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G08 summary digest mismatch")
    data=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(data,dict) or data.get("schema")!="metroflow_akm2_g08_summary_v0":
        raise ValueError("unsupported G08 summary")
    if ("status" in data or data.get("original_v03")!="BLOCKED_UNCHANGED"
        or data.get("case_count")!=168 or data.get("reference_parity_count")!=72
        or not isinstance(data.get("cases"),list) or len(data["cases"])!=168):
        raise ValueError("G08 summary scope mismatch")
    candidate=data.get("proposed_candidate")
    expected={"P1":"akm2-p1-conditional-marked-clock-eta8-v0","NONE":None}
    if candidate not in expected or data.get("candidate_identity")!=expected[candidate]:
        raise ValueError("G08 proposal identity mismatch")
    checks=data.get("precommitted_discriminator")
    if not isinstance(checks,dict):
        raise ValueError("missing G08 discriminator")
    flags=[checks.get(k) for k in ("positive_clock","active_response","d13_mark_check","effects_exceed_adjacent_difference")]
    if not all(isinstance(x,bool) for x in flags) or (candidate=="P1")!=all(flags):
        raise ValueError("inconsistent native G08 proposal")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing G08 scope")
    status="PROPOSED_RESEARCH_CANDIDATE" if candidate=="P1" else "NO_CANDIDATE"
    return AKMDecisionView(data["schema"],status,"akm2-g08-matched-conditional-marked-clock-v0",data["scope"],digest,data)


def read_g09_lab(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Display actual G09 carrier/passenger receipt without numerical fallback."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G09 receipt digest mismatch")
    data=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(data,dict) or data.get("schema")!="metroflow_akm2_g09_v0":
        raise ValueError("unsupported G09 schema")
    if (data.get("model_identity")!="akm2-p1-conditional-marked-clock-eta8-v0"
        or data.get("scenario_identity")!="akm2-g09-bidirectional-activity-90-v0"
        or data.get("original_service_sha256")!="f1099411bba2b56e0c1672b2c5e6db162d5aeded9a4bbb125fbba7c9464f5175"
        or data.get("selection_sha256")!="fb235eef34cade199862140db4edafb1f53ba3dbf0a5433142299bf78931e201"
        or data.get("original_transport_ticks")!=0 or data.get("original_v03")!="BLOCKED_UNCHANGED"):
        raise ValueError("G09 identity or scope mismatch")
    cases=data.get("cases")
    if not isinstance(cases,list) or len(cases)!=12 or not all(isinstance(x,dict)
        and x.get("status") in {"EXECUTED_FOR_RESEARCH","PARTIAL_RESEARCH","BLOCKED"} for x in cases):
        raise ValueError("invalid G09 matrix")
    reached=sum(x["status"]=="EXECUTED_FOR_RESEARCH" for x in cases)
    if data.get("cases_reached")!=reached or data.get("status")!=(
        "EXECUTED_FOR_RESEARCH" if reached==12 else "PARTIAL_RESEARCH"):
        raise ValueError("inconsistent G09 execution status")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing G09 scope")
    return AKMDecisionView(data["schema"],data["status"],data["model_identity"],data["scope"],digest,data)


def read_g10_summary(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Present native held-out and independent-product results, never release credit."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G10 summary digest mismatch")
    data=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(data,dict) or data.get("schema")!="metroflow_akm2_g10_summary_v0":
        raise ValueError("unsupported G10 summary")
    binding=data.get("binding")
    if (not isinstance(binding,dict)
        or binding.get("model_identity")!="akm2-p1-conditional-marked-clock-eta8-v0"
        or binding.get("scenario_identity")!="akm2-g10-compact-district-v0"
        or binding.get("original_transport_ticks")!=0
        or binding.get("original_v03")!="BLOCKED_UNCHANGED"
        or data.get("original_v03")!="BLOCKED_UNCHANGED"
        or data.get("status")!="EXECUTED_FOR_RESEARCH"
        or data.get("heldout_count")!=14 or data.get("heldout_windows")!=42
        or data.get("scale_prefix_identity") is not True):
        raise ValueError("G10 identity or research scope mismatch")
    scale=data.get("scale")
    stress=data.get("stress")
    if (not isinstance(scale,list) or not all(isinstance(x,dict) for x in scale)
        or [x.get("districts") for x in scale]!=[1,16,128,512,2048]
        or not isinstance(stress,list) or not all(isinstance(x,dict) for x in stress)
        or [x.get("population") for x in stress]!=[48,192,768,3072]):
        raise ValueError("G10 ladder shape mismatch")
    if not isinstance(data.get("scope"),str) or not data["scope"]:
        raise ValueError("missing G10 scope")
    return AKMDecisionView(data["schema"],data["status"],binding["model_identity"],data["scope"],digest,data)


def read_g11_summary(path: str | Path, *, expected_sha256: str | None = None) -> AKMDecisionView:
    """Present the native terminal scientific summary, with no numerical fallback."""
    raw=Path(path).read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    if expected_sha256 is not None and digest!=expected_sha256:
        raise ValueError("G11 summary digest mismatch")
    d=json.loads(raw,parse_constant=_reject_nonfinite)
    if not isinstance(d,dict) or d.get("schema")!="metroflow_akm2_g11_summary_v0":
        raise ValueError("unsupported G11 summary")
    if (d.get("status")!="TERMINAL_RESEARCH_SCOPED_P1_NOT_RELEASE"
        or d.get("model_identity")!="akm2-p1-conditional-marked-clock-eta8-v0"
        or d.get("candidate_selected_for_research")!="P1"
        or d.get("original_v03")!="BLOCKED_UNCHANGED"
        or d.get("release_accepted") is not False or d.get("automatic_next") is not False
        or d.get("new_transport_ticks")!=0
        or d.get("window_count")!=82 or d.get("score_observations")!=164):
        raise ValueError("G11 terminal scope mismatch")
    if not isinstance(d.get("scope"),str) or not d["scope"]:
        raise ValueError("missing G11 scope")
    return AKMDecisionView(d["schema"],d["status"],d["model_identity"],d["scope"],digest,d)
