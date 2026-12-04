#!/usr/bin/env python3
"""Explicit independent read-only Q04 nodewait oracle; no native gate execution.

The only write is the requested create-new JSON receipt. Production preparation,
engine execution, and native gates remain Rust. This anchors-only extension
preserves the original oracle's frozen mathematical and physical predicates
byte for byte. It extends only exact explicit law/source provenance. Before
this extension the parent supplied earlier city FAILs and a native inert-cut
counterexample for clock=events; no clock=anchors campaign outcome exists.
Both original oracles are retained with their SHA256 identities.
"""
import argparse
import copy
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from fractions import Fraction as Q

REPO = Path("/home/cosmosapjw/metroflow_q04_nodewait_20261204")
RAW = Path("/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204")
CHECKPOINT = Path("/home/cosmosapjw/metroflow_q04_gridrank_raw_20261204/checkpoint")
GATE_COMMIT = "ea7aa2da05d2f1ae5001f806cbc8221217a76621"
DOCS_COMMIT = "3fbce1cbfe7c40ff384dca9e63aa9872a95a11ee"
ENGINE = "metroflow-qim-run"
OLD_ENGINE_SHA = "603cfce15997f60c01e3d6c25c6801e397af23e29340dc5495ef769133b197c9"
NAMES = ["pareto_16", "exchange_j25", "exchange_j50",
         "exchange_s25", "exchange_s50", "exchange_joint50"]
LEVELS = [("dt5", 5.0), ("dt2.5", 2.5), ("dt1.25", 1.25)]
CAP = 8 * 1024**3
COUNT_MAX = 2**53
LEGACY = ("kinematic-wave;w=5;admission=whole;replica=1;freight=consolidated;"
          "capacity_kg=2000;max_stops=20;holes=event;source=event;merge=fair;"
          "admit=offer;wait_clock=offer;transfers=live")
BASE_ORACLE_SHA = "e98e1456bee44f13bee27b73f7a1d7c6a374aa74b536c9f774de6a91d9f46a0a"
SLAB_CANDIDATE = LEGACY.replace(";source=event;", ";source=causal;")
SLAB_SHORT = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal"
CANDIDATE = SLAB_CANDIDATE + ";clock=anchors"
SHORT = SLAB_SHORT + ";clock=anchors"
CLOCK_TOKENS = ["+source-causal-v1", "+clock-events-v1", "+clock-anchors-v1"]
EVENT_ORACLE_SHA = "00b21745ae16f3acb0a4176f74316e8931d22a6674951583433de8e70b051b78"
MEAN_KEYS = ["outward_release_to_completion", "return_release_to_completion",
             "road_offer_to_exit"]
EVENT_NAMES = ["offer", "arrive", "internal", "bus_depart", "freight_release",
               "bus_group_arrive", "mm_release", "mm_at_stop", "mm_done",
               "mm_run_start", "mm_bus_stop", "mm_bus_depart",
               "mm_check_doors", "mm_check_idle_doors"]
FATE_KEYS = ["requested", "completed", "unreachable", "unfinished",
             "unsupported", "stranded"]
FILES = {"manifest": "balanced/manifest.json", "mm": "balanced/mm.json",
         "day": "day/day.json", "access": "day/access_0.json",
         "execution": "day/run.execution.json"}
HASH_KEYS = {"manifest": "manifest_sha256", "mm": "mm_sha256",
             "day": "day_sha256", "access": "access_sha256"}

class CheckError(Exception):
    pass

class RawNum(str):
    """A producer JSON number token, used only to reproduce identity bytes."""

def need(condition, message):
    if not condition:
        raise CheckError(message)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def file_sha(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        for b in iter(lambda: f.read(1024 * 1024), b""):
            h.update(b)
    return h.hexdigest()

def pairs(items):
    d = {}
    for k, v in items:
        need(k not in d, "duplicate JSON key: " + k)
        d[k] = v
    return d

def bad_constant(value):
    raise CheckError("nonfinite JSON constant: " + value)

def decode(data, lexical=False):
    kw = dict(object_pairs_hook=pairs, parse_constant=bad_constant)
    if lexical:
        kw.update(parse_float=RawNum, parse_int=RawNum)
    return json.loads(data, **kw)

def read_json(path):
    return decode(Path(path).read_bytes())

def canonical_tokens(v):
    # Native files contain serde_json's canonical numeric tokens. Preserve these
    # token bytes rather than guessing Ryu formatting from Python's float repr.
    # Object keys and strings are encoded independently, with no native call.
    if isinstance(v, RawNum):
        return str(v)
    if isinstance(v, dict):
        return "{" + ",".join(json.dumps(k, ensure_ascii=False) + ":" +
                               canonical_tokens(v[k]) for k in sorted(v)) + "}"
    if isinstance(v, list):
        return "[" + ",".join(canonical_tokens(x) for x in v) + "]"
    return json.dumps(v, ensure_ascii=False, separators=(",", ":"), allow_nan=False)

def seal_value(v, key):
    w = copy.deepcopy(v)
    w[key] = ""
    return digest(canonical_tokens(w).encode("utf-8"))

def finite(x, nonnegative=True):
    need(type(x) in (int, float), "number missing or Boolean supplied")
    need(math.isfinite(x), "nonfinite number")
    need(not nonnegative or x >= 0, "negative number")
    return float(x)

def q(x):
    finite(x, False)
    return Q(x) if type(x) is int else Q.from_float(x)

def count(x):
    finite(x)
    need(x <= COUNT_MAX and int(x) == x, "count outside exact [0,2^53] domain")
    return int(x)

def exact(v):
    return {"value": float(v), "numerator": str(v.numerator),
            "denominator": str(v.denominator)}

def near(a, b):
    a, b = finite(a), finite(b)
    return abs(a-b) <= max(1e-6, 1e-10 * max(abs(a), abs(b)))

def float_sum(xs):
    out = 0.0
    for x in xs:
        out += finite(x)
    return out

def source_blob(commit, path):
    return subprocess.check_output(["git", "-C", str(REPO), "show",
                                    commit + ":" + path])

def scope_sources():
    gate_paths = ["crates/metroflow-rust/src/bin/qim_adaptive_growth/" + f
                  for f in ["nodewait.rs", "gridrank.rs", "verify.rs",
                            "mod.rs", "transfer.rs"]]
    gate_paths += ["crates/metroflow-rust/src/qim_access_audit.rs",
                   "crates/metroflow-rust/src/qim_mm_prepare.rs"]
    docs = ["docs/qim/q04_nodewait/" + x + ".md" for x in ["R01","C03","C05","C06"]]
    rows = [{"path": p, "commit": GATE_COMMIT,
             "sha256": digest(source_blob(GATE_COMMIT, p)),
             "current_file_sha256": file_sha(REPO / p)} for p in gate_paths]
    return {"gate_source_commit": GATE_COMMIT, "gate_sources": rows,
            "documents": [{"path": p, "commit": DOCS_COMMIT,
                           "sha256": digest(source_blob(DOCS_COMMIT, p))}
                          for p in docs],
            "working_head_at_audit": subprocess.check_output(
                ["git", "-C", str(REPO), "rev-parse", "HEAD"], text=True).strip()}

def identity(m, mm, ml, xl):
    need(m["schema"] == "metroflow_native_declaration_v1", "manifest schema")
    need(mm["schema"] in ["qim_multimodal_input_v1",
                          "qim_multimodal_input_v1+bus_detour"], "sidecar schema")
    s, c = m["static"], m["calendar"]
    need(seal_value(ml["calendar"], "schedule_identity") == c["schedule_identity"],
         "calendar SHA256 identity")
    need(seal_value(ml["static"], "identity") == s["identity"], "static SHA256 identity")
    need(seal_value(xl, "identity") == mm["identity"], "sidecar SHA256 identity")
    need(c["schedule_identity"] == s["schedule_identity"], "schedule binding")
    need(s["identity"] == mm["manifest_static_identity"], "static sidecar binding")
    need(c["city_identity"] == s["city_identity"] == mm["city_identity"], "city binding")

def validate_calendar(m):
    c = m["calendar"]
    cfg, labels, homes, targets, profiles = (
        c["config"], c["labels"], c["homes"], c["targets"], c["profiles"])
    need(len(cfg) == 5 and finite(cfg[0]) > 0 and cfg[2] == 0, "calendar config")
    need(len(set(labels)) == len(labels), "calendar duplicate label")
    for h, mass, _ in homes:
        need(type(h) is int and 0 <= h < len(labels) and finite(mass) > 0, "home domain")
    need(abs(float_sum(x[1] for x in homes) - cfg[0]) <= 1e-8, "population census")
    for purpose, a, b, mass, stock, external, dests in targets:
        need(type(purpose) is int and 0 <= purpose < len(labels), "target label")
        need(external is False and finite(mass) > 0 and finite(stock) > 0,
             "target mass/stock/external")
        need(type(a) is int and type(b) is int and
             0 <= a < len(profiles) and 0 <= b < len(profiles), "target profiles")
        for dest, weight in dests:
            need(type(dest) is int and 0 <= dest < len(labels) and finite(weight) > 0,
                 "target destination stock")
        need(abs(float_sum(x[1] for x in dests) - stock) <= 1e-10*stock,
             "target stock census")
    return float_sum(t[3] for t in targets)

def fate_counts(row, sparse=False):
    vals = []
    for i, k in enumerate(FATE_KEYS):
        if k in row and row[k] is not None:
            vals.append(count(row[k]))
        elif sparse and i:
            vals.append(0)  # Native schema explicitly permits sparse zero-request rows.
        else:
            raise CheckError("missing fate: " + k)
    need(vals[0] == sum(vals[1:5]) and vals[5] <= vals[3], "fate conservation")
    return vals

def access_intrinsic(a):
    f = a["full"]
    need(f["schema"] == "qim_access_full_v1", "access schema")
    need(abs(finite(f["end_s"])-86400) <= 1e-6 and finite(f["tau_s"]) > 0,
         "access horizon/tau")
    budgets = f["budgets_s"]
    need(len(budgets) == 2 and 0 <= finite(budgets[0]) <= finite(budgets[1]),
         "access budgets")
    count(f["total_opportunities"])
    totals = [0] * 6
    residents, seen = 0, set()
    for row in f["rows"]:
        block = row["block"]
        need(type(block) is str and block and block not in seen, "access duplicate block")
        seen.add(block)
        no = row["no_observation"]
        need(type(no) is bool, "no_observation type")
        v = fate_counts(row, no)
        need(no == (v[0] == 0), "no_observation/request mismatch")
        if no:
            wb = row.get("within_budget")
            need(wb is None or (len(wb) == 2 and all(count(x) == 0 for x in wb)),
                 "zero-request budget")
            need(all(row.get(k) is None for k in [
                "median_full_s", "conditional_mean_s", "impedance_mean",
                "impedance_se", "completion_probability", "budget_probability"]),
                 "zero-request observation")
        else:
            wb = row["within_budget"]
            need(len(wb) == 2, "within_budget shape")
            b0, b1 = map(count, wb)
            need(b0 <= b1 <= v[1], "budget ordering")
            prob = v[1] / v[0]
            bp = row["budget_probability"]
            need(len(bp) == 2, "budget probability shape")
            for value, ref in [(row["completion_probability"], prob),
                               (bp[0], b0/v[0]), (bp[1], b1/v[0])]:
                need(abs(finite(value)-ref) <= 1e-12, "probability denominator")
            mu, se = finite(row["impedance_mean"], False), finite(row["impedance_se"])
            variance = se*se*v[0]
            lo = mu*mu*(1/prob-1) if prob > 0 else 0
            need(math.isfinite(variance) and
                 (v[1] != 0 or (mu == 0 and se == 0)) and
                 -1e-12 <= mu <= prob+1e-12 and
                 lo-1e-12 <= variance <= mu*(1-mu)+1e-12, "impedance moment bounds")
            rank = (v[0]+1)//2
            median = row["median_full_s"]
            if median is None:
                need(v[1] < rank, "median absent with majority completion")
            else:
                median = finite(median)
                need(v[1] >= rank and
                     all((median <= budgets[i]) == (wb[i] >= rank) for i in range(2)),
                     "median rank/budget")
            cm = row["conditional_mean_s"]
            need((cm is None and v[1] == 0) or
                 (cm is not None and v[1] > 0 and finite(cm) >= 0),
                 "conditional mean availability")
        residents += count(row["residents"])
        totals = [x+y for x,y in zip(totals,v)]
        need(residents <= COUNT_MAX and max(totals) <= COUNT_MAX, "aggregate count range")
    need(totals == fate_counts(f["totals"]), "access city totals")
    return {"rows": len(seen), "residents": residents,
            **dict(zip(FATE_KEYS, totals))}

def read_bundle(path, lexical=False):
    values, hashes, lex = {}, {}, {}
    for name, rel in FILES.items():
        data = (path/rel).read_bytes()
        hashes[name] = digest(data)
        values[name] = decode(data)
        if lexical and name in ("manifest", "mm"):
            lex[name] = decode(data, True)
    return values, hashes, lex

def frozen_input(new, lex, old, oldlex, step):
    identity(new["manifest"], new["mm"], lex["manifest"], lex["mm"])
    expected_m, expected_x = copy.deepcopy(oldlex["manifest"]), copy.deepcopy(oldlex["mm"])
    expected_m["static"]["step_s"] = RawNum(str(step))
    static_id = seal_value(expected_m["static"], "identity")
    expected_m["static"]["identity"] = static_id
    expected_x["manifest_static_identity"] = static_id
    expected_x["identity"] = seal_value(expected_x, "identity")
    need(canonical_tokens(expected_m) == canonical_tokens(lex["manifest"]),
         "manifest changed beyond static.step_s and dependent identity")
    need(canonical_tokens(expected_x) == canonical_tokens(lex["mm"]),
         "sidecar changed beyond static binding and dependent identity")

def binding(v, hashes, step, engine_sha, canonical_spec):
    m, mm, d, a = (v[k] for k in ("manifest","mm","day","access"))
    need(mm["case"] == "valley_weekday_s7", "case")
    need(d["manifest_sha256"] == hashes["manifest"], "day manifest bytes")
    need(d["executable_sha256"] == engine_sha, "day executable hash")
    need(d["multimodal"]["input_identity"] == mm["identity"], "day mm identity")
    need(d["run_spec"] == canonical_spec + ";mm=" + mm["identity"], "canonical run spec")
    need(finite(d["time_s"]) == 86400 and finite(d["step_s"]) == step and
         count(d["steps"]) == int(86400/step) and count(d["threads"]) == 1,
         "full day grid/thread provenance")
    need(d["python_runtime_dependency"] == "none", "engine Python dependency")
    b = a["binding"]
    need(b["city_identity"] == mm["city_identity"] and
         b["manifest_static_identity"] == m["static"]["identity"] and
         b["run_spec"] == d["run_spec"] and b["model_identity"] == d["model_identity"] and
         finite(b["end_s"]) == 86400, "access input/day binding")
    need(type(a["full"]["choice_by_purpose_od"]) is list and
         type(a["full"]["choice_by_purpose_hour"]) is dict and
         a["full"]["choice_by_purpose_od"] == d["qim_choice_by_purpose_od"] and
         a["full"]["choice_by_purpose_hour"] == d["qim_choice_by_purpose_hour"],
         "access day purpose binding")

def late_audit(d):
    a = d["causal_event_audit"]
    need(type(a) is dict and type(a["scope"]) is str and a["scope"], "late audit unavailable")
    events = a["events"]
    need(len(events) == len(EVENT_NAMES), "late audit event shape")
    out = []
    for i, e in enumerate(events):
        need(e["kind"] == i and e["name"] == EVENT_NAMES[i], "late audit event identity")
        n, s, mx = count(e["count"]), finite(e["lag_sum_s"]), finite(e["lag_max_s"])
        need((n == 0 and s == 0 and mx == 0) or
             (n > 0 and s > 0 and mx > 0 and mx <= s*(1+1e-12)), "late audit values")
        out.append({"kind": i, "name": e["name"], "count": n,
                    "lag_sum_s": s, "lag_max_s": mx})
    bus = a["bus_road_exit_lag"]
    need(type(bus) is dict and bus == d["multimodal"]["counters"]["live_transfers"],
         "bus road-exit diagnostic binding")
    for key in ("road_exits","boarding_extensions","boardings_ready_after_open","door_checks"):
        count(bus[key])
    finite(bus["lag_sum"]); finite(bus["lag_max"])
    return {"events": out, "event_count": sum(e["count"] for e in out),
            "event_lag_sum_s": float(sum((q(e["lag_sum_s"]) for e in out), Q(0))),
            "event_lag_max_s": max(e["lag_max_s"] for e in out),
            "bus_road_exit_lag": bus,
            "interpretation": "scheduled-time clamp diagnostics only; no causal proof"}

def supplemental(v):
    # These raw cross-report consistency checks are reported separately. They do
    # not replace or relax any frozen native admission or convergence predicate.
    d = v["day"]
    p, z = d["persons"], d["product"]
    for key in ["requested","released","completed","unreachable","unsupported"]:
        need(len(p[key]) == 4, "person class shape")
        list(map(count,p[key]))
    residual = [count(p["requested"][i])-count(p["completed"][i])-
                count(p["unreachable"][i])-count(p["unsupported"][i]) for i in range(4)]
    need(all(x == 0 for x in residual), "person full-day fate residual")
    need(all(p["completed"][i] <= p["released"][i] <= p["requested"][i]
             for i in range(4)), "person released/completed ordering")
    need(z["person_legs"]["completed"] == p["completed"], "person product completion")
    need(z["vehicle_trips"]["offered"] == d["vehicles"]["offered"] and
         z["vehicle_trips"]["completed"] == d["vehicles"]["completed"], "vehicle product closure")
    for mode in ["walk","bike","transit"]:
        f = d["multimodal"]["by_mode"][mode]
        vals = {k: count(f[k]) for k in ["requested","completed","unreachable","unfinished","stranded"]}
        need(vals["requested"] == vals["completed"]+vals["unreachable"]+vals["unfinished"]
             and vals["stranded"] <= vals["unfinished"], "multimodal fate: " + mode)
    return {"passed": True, "person_fate_residuals": residual}

def check_clock_contract(c):
    need(c.get("candidate_clock") == "anchors", "candidate clock must be anchors")
    need(c.get("candidate_canonical_without_mm") == CANDIDATE,
         "anchor-clock canonical law")
    need(c.get("candidate_launch_spec") in (SHORT,CANDIDATE),
         "anchor-clock exact launch law")
    need(c.get("required_model_identity_token") == "+source-causal-v1" and
         c.get("required_model_identity_tokens") == CLOCK_TOKENS,
         "anchor-clock model identity token contract")

def check_clock_model(model, old_model, old_mm_id, new_mm_id):
    need(type(model) is str and type(old_model) is str, "model identity strings")
    for value in (old_mm_id,new_mm_id):
        need(type(value) is str and re.fullmatch(r"[0-9a-f]{64}",value) is not None,
             "multimodal identity hash syntax")
    old_parts = old_model.split("+")
    need(old_parts.count("live-transfers-v1") == 1 and
         old_parts[-1] == "qim-mm-v3-" + old_mm_id[:12],
         "frozen source model identity layout")
    need(not any(p.startswith(("source-causal-","clock-")) for p in old_parts),
         "clock or causal token in frozen legacy source")
    parts = model.split("+")
    need(all(parts.count(t[1:]) == 1 for t in CLOCK_TOKENS),
         "anchor-clock exact model identity tokens")
    expected = old_parts[:-1]
    index = expected.index("live-transfers-v1")
    expected[index:index] = ["source-causal-v1"]
    expected[index+2:index+2] = ["clock-events-v1", "clock-anchors-v1"]
    expected.append("qim-mm-v3-" + new_mm_id[:12])
    need(parts == expected, "anchor-clock full model identity differs")

def implementation_provenance(commit):
    need(type(commit) is str and re.fullmatch(r"[0-9a-f]{40}",commit) is not None,
         "explicit full implementation commit SHA required")
    resolved = subprocess.check_output(
        ["git","-C",str(REPO),"rev-parse",commit+"^{commit}"],text=True).strip()
    need(resolved == commit, "implementation commit does not resolve exactly")
    paths = ["crates/metroflow-rust/src/" + p for p in [
        "v1_qim_engine.rs","v1_qim_road.rs",
        "bin/qim_adaptive_growth/gridrank.rs","bin/qim_adaptive_growth/nodewait.rs"]]
    rows = [{"path": p, "sha256": digest(source_blob(commit,p))} for p in paths]
    return {"commit": commit, "files": rows,
            "meaning": "verified git source identity asserted by invoker for the binary; not a reproducible-build proof"}

def clock_identity_self_test():
    checks = []
    valid = {"candidate_clock":"anchors", "candidate_canonical_without_mm":CANDIDATE,
             "candidate_launch_spec":SHORT,
             "required_model_identity_token":"+source-causal-v1",
             "required_model_identity_tokens":CLOCK_TOKENS}
    def accepts(label, call, want=True):
        try:
            call()
            accepted = True
        except CheckError:
            accepted = False
        need(accepted == want, "clock oracle self-test failed: "+label)
        checks.append({"check":label, "passed":True, "expected_accept":want})
    accepts("anchor_short",lambda:check_clock_contract(valid))
    canonical = dict(valid,candidate_launch_spec=CANDIDATE)
    accepts("anchor_canonical",lambda:check_clock_contract(canonical))
    for label,value in [
        ("slab_short",SLAB_SHORT), ("slab_canonical",SLAB_CANDIDATE),
        ("events_short",SLAB_SHORT+";clock=events"),
        ("events_canonical",SLAB_CANDIDATE+";clock=events"),
        ("duplicated_clock",SHORT+";clock=events"),
        ("wrong_clock",SLAB_SHORT+";clock=slab"),
        ("unknown_clock",SLAB_SHORT+";clock=events-v2")]:
        changed = dict(valid,candidate_launch_spec=value)
        accepts(label,lambda c=changed:check_clock_contract(c),False)
    for label,key,value in [
        ("slab_contract","candidate_clock","outer_steps"),
        ("events_contract","candidate_clock","events"),
        ("slab_canonical_binding","candidate_canonical_without_mm",SLAB_CANDIDATE),
        ("missing_clock_token_contract","required_model_identity_tokens",["+source-causal-v1"]),
        ("forged_clock_token_contract","required_model_identity_tokens",["+source-causal-v1","+clock-events-v10"])]:
        changed = dict(valid)
        changed[key] = value
        accepts(label,lambda c=changed:check_clock_contract(c),False)
    old_id,new_id = "a"*64,"b"*64
    old_model = ("qim-engine-v2+qim-road-v4+kinematic-wave-holes-finite-response+"
                 "whole-footprint+w5+admit-offer+offer-wait-v1+live-transfers-v1+qim-mm-v3-"+old_id[:12])
    good_model = ("qim-engine-v2+qim-road-v4+kinematic-wave-holes-finite-response+"
                  "whole-footprint+w5+admit-offer+offer-wait-v1+source-causal-v1+"
                  "live-transfers-v1+clock-events-v1+clock-anchors-v1+qim-mm-v3-"+new_id[:12])
    accepts("exact_model",lambda:check_clock_model(good_model,old_model,old_id,new_id))
    for label,model in [
        ("slab_model",good_model.replace("+clock-events-v1","").replace("+clock-anchors-v1","")),
        ("events_model",good_model.replace("+clock-anchors-v1","")),
        ("anchor_substring_forgery",good_model.replace("+clock-anchors-v1","+clock-anchors-v10")),
        ("duplicate_anchor_token",good_model+"+clock-anchors-v1"),
        ("clock_substring_forgery",good_model.replace("+clock-events-v1","+clock-events-v10")),
        ("source_substring_forgery",good_model.replace("+source-causal-v1","+source-causal-v10")),
        ("duplicate_clock_token",good_model+"+clock-events-v1"),
        ("additional_clock_variant",good_model+"+clock-events-v2"),
        ("wrong_source_base",good_model.replace("qim-engine-v2","forged-engine")),
        ("wrong_sidecar_model_binding",good_model.replace("b"*12,"c"*12)),
        ("missing_causal",good_model.replace("+source-causal-v1",""))]:
        accepts(label,lambda m=model:check_clock_model(m,old_model,old_id,new_id),False)
    return {"passed":True,"count":len(checks),"checks":checks}

def audit_row(path, policy, step, v, hashes, lex, old, oldlex, contract):
    m, mm, d, a, ex = (v[k] for k in ("manifest","mm","day","access","execution"))
    frozen_input(v, lex, old, oldlex, step)
    binding(v, hashes, step, contract["new_binaries"][ENGINE], CANDIDATE)
    check_clock_model(d["model_identity"], old["day"]["model_identity"],
                      old["mm"]["identity"], mm["identity"])
    need(d["calendar_totals_fluid"] == old["day"]["calendar_totals_fluid"],
         "calendar fluid masses changed")
    aa = access_intrinsic(a)
    demand = validate_calendar(m)
    need(abs(aa["requested"]-demand) <= 1+1e-9 and aa["residents"] == 106000 and
         near(d["calendar_totals_fluid"][0], 2*demand), "full-day calendar mass")
    n, k, f = aa["requested"], aa["completed"], aa["unreachable"]
    need(n > 0 and k <= n and f == n-k and
         all(aa[x] == 0 for x in ["unsupported","unfinished","stranded"]), "fate admission")
    purposes = {}
    for od in a["full"]["choice_by_purpose_od"]:
        need(type(od) is list and len(od) >= 5, "purpose OD shape")
        purpose = decode(od[2])
        need(purpose in ["work","school","service"], "unknown purpose")
        nr, cr = count(od[3]), count(od[4])
        need(nr > 0 and cr <= nr, "purpose count")
        z = purposes.setdefault(purpose,[0,0])
        z[0] += nr; z[1] += cr
    need(set(purposes) == {"work","school","service"} and
         sum(z[0] for z in purposes.values()) == n and
         sum(z[1] for z in purposes.values()) == k, "purpose closure")
    led, veh = d["road_ledger_by_class"], d["vehicles"]
    need(len(led) == len(veh["offered"]) == len(veh["completed"]) == 3, "vehicle class shape")
    classes = []
    for i, row in enumerate(led):
        need(len(row) == 5, "road ledger width")
        offered, done = count(row[0]), count(row[1])
        need(offered == done == count(veh["offered"][i]) == count(veh["completed"][i]),
             "road class mass closure")
        for x in row[2:]:
            finite(x)
        classes.append({"class": ["car","freight","bus"][i], "offered": offered,
                        "completed": done, "source_wait_vehicle_s": row[2],
                        "node_wait_vehicle_s": row[3], "hold_vehicle_s": row[4]})
    offered = sum(x["offered"] for x in classes)
    source = float_sum(row[2] for row in led)
    node = float_sum(row[3] for row in led)
    hold = float_sum(row[4] for row in led)
    need(offered > 0 and near(offered,d["road_totals"][0]) and
         near(offered,d["road_totals"][1]) and near(source,d["road_totals"][4]) and
         near(hold,d["road_totals"][5]) and count(veh["on_road"]) == 0 and
         count(veh["pending_entry"]) == 0, "road totals closure")
    fr, cargo = d["freight"], d["cargo_kg"]
    need(near(cargo["requested"],cargo["delivered"]) and
         near(cargo["requested"],fr["plan"]["cargo_kg"]) and
         finite(fr["plan"]["max_truck_load_kg"]) <= 2000+1e-7 and
         count(fr["consignments"]) == count(fr["consignments_delivered"]) and
         count(fr["trucks_dispatched"]) == count(fr["trucks_completed"]) and
         count(fr["truck_legs_on_road_or_pending"]) == 0, "freight/cargo closure")
    need(ex["exit"] == 0 and ex["bin"] == ENGINE and
         ex["sha256"] == contract["new_binaries"][ENGINE] and
         finite(ex["wall_s"]) <= 7200 and count(ex["peak_rss_bytes"]) <= CAP and
         count(d["peak_rss_bytes"]) <= CAP, "resource/execution receipt")
    need(ex["args"] == [str(path/"balanced/manifest.json"), "86400",
         str(path/"day/day.json"), "0,28800,86400",
         contract["candidate_launch_spec"]+";mm="+str(path/"balanced/mm.json")],
         "execution argv source/horizon/law")
    usage = (path/"day/run.rusage").read_text().split()
    need(len(usage) == 3 and int(usage[2])*1024 == ex["peak_rss_bytes"],
         "rusage/receipt RSS")
    for rel in ["day/run.stdout","day/run.stderr","day/run.rusage"]:
        hashes[rel] = file_sha(path/rel)
    # Exact sum of the six binary64 ledger values, without intermediate rounding.
    y = sum((q(row[2])+q(row[3]) for row in led), Q(0))
    h = sum((q(row[4]) for row in led), Q(0))
    grouped_y = float_sum(float(row[2])+float(row[3]) for row in led)
    need(near(grouped_y, source+node), "objective partition")
    diag = late_audit(d)
    return {"passed": True, "policy": policy, "step_s": step,
            "requested": n, "completed": k, "failures": f, "offered": offered,
            "purposes": purposes, "classes": classes, "access_summary": aa,
            "wait_vehicle_s": float(y), "wait_exact": exact(y),
            "native_order_wait_vehicle_s": grouped_y,
            "native_order_minus_exact": exact(q(grouped_y)-y),
            "source_wait_vehicle_s": source, "node_wait_vehicle_s": node,
            "transfer_hold_vehicle_s": float(h), "hold_exact": exact(h),
            "execution": ex, "hashes": hashes, "model_identity": d["model_identity"],
            "run_spec": d["run_spec"], "late_event_audit": diag,
            "clock_event_audit": d.get("clock_event_audit")}, y

def mean_pair(a, b, demand):
    need(count(demand) > 0, "full-day vehicle denominator")
    means = {}
    for key in MEAN_KEYS:
        x, y = a["car_travel_time_s"][key], b["car_travel_time_s"][key]
        nx, ny = count(x["count"]), count(y["count"])
        if nx == ny == 0 and key != MEAN_KEYS[0]:
            means[key] = {"passed": True, "status": "NA_NO_COMPLETION_IN_BOTH"}
        elif nx == 0 or ny == 0:
            means[key] = {"passed": False, "status": "UNDEFINED_REQUIRED_MEAN"}
        else:
            xv, yv = finite(x["mean"]), finite(y["mean"])
            difference, tolerance = abs(q(xv)-q(yv)), max(Q(1),q(yv)/50)
            means[key] = {"passed": difference <= tolerance, "means_s": [xv,yv],
                          "difference_s": float(difference), "tolerance_s": float(tolerance),
                          "margin_exact": exact(tolerance-difference)}
    curves = []
    for day in (a,b):
        rows = day["hourly"]
        need(len(rows) == 24, "incomplete hourly curve")
        acc, curve = Q(0), []
        for i,row in enumerate(rows):
            need(count(row["hour"]) == i, "hour order")
            acc += q(finite(row["sinks"]))
            curve.append(acc)
        curves.append(curve)
    delta = max(abs(x-y) for x,y in zip(*curves))
    fraction = delta/Q(demand)
    return {"passed": all(m["passed"] for m in means.values()) and fraction <= Q(1,50),
            "means": means, "curve_fraction": float(fraction),
            "curve_tolerance": 0.02, "denominator_full_day_vehicles": demand,
            "curve_max_difference_vehicles": float(delta),
            "curve_margin_exact": exact(Q(1,50)-fraction)}

def qualified(base, cand, y0, y):
    n0, f0, n, f = base["requested"], base["failures"], cand["requested"], cand["failures"]
    g = y0-y
    lhs, rhs = f*n0, f0*n
    return {"passed": f <= f0 and lhs <= rhs and g >= 3600,
            "failure_count_no_worse": f <= f0,
            "failure_rate_no_worse": lhs <= rhs,
            "failure_rate_cross_products": [lhs,rhs],
            "failure_rate_margin": rhs-lhs,
            "minimum_improvement_passed": g >= 3600,
            "improvement_margin_exact": exact(g-3600)}

def gain_gate(g2, g3):
    difference = abs(g3-g2)
    tolerance = max(Q(3600), max(abs(g2),abs(g3))/20)
    return {"magnitude_consistent": difference <= tolerance,
            "difference_vehicle_s": float(difference),
            "magnitude_tolerance_vehicle_s": float(tolerance),
            "margin_exact": exact(tolerance-difference)}

def summarize(rows, ys):
    qualifications = [[qualified(level[0], level[i], yy[0], yy[i])
                       for i in range(6)] for level,yy in zip(rows,ys)]
    winners, rankings = [], []
    for yy, qq in zip(ys,qualifications):
        rankings.append(sorted(range(6),key=lambda i:(yy[i],i)))
        eligible = [i for i in range(1,6) if qq[i]["passed"]]
        winners.append(min(eligible,key=lambda i:(yy[i],i)) if eligible else 0)
    gains = []
    common, common_gain = 0, Q(0)
    for i, name in enumerate(NAMES):
        gg = [level[0]-level[i] for level in ys]
        both = qualifications[1][i]["passed"] and qualifications[2][i]["passed"]
        if both and min(gg[1:]) > common_gain:
            common, common_gain = i, min(gg[1:])
        gains.append({"policy": name, "gain_vehicle_s": list(map(float,gg)),
                      "gains_exact": list(map(exact,gg)),
                      "qualified_on_two_fine": both,
                      "qualification_by_grid": [z[i] for z in qualifications],
                      **gain_gate(gg[1],gg[2])})
    return {"rankings": rankings, "grid_best_indices": winners,
            "grid_best_policies": [NAMES[i] for i in winners],
            "candidate_gains": gains, "all_5_gain_magnitudes": all(
                z["magnitude_consistent"] for z in gains[1:]),
            "same_qualified_fine_winner": winners[1] == winners[2],
            "fine_selected_index": winners[1] if winners[1] == winners[2] else None,
            "fine_selected_policy": NAMES[winners[1]] if winners[1] == winners[2] else None,
            "empirical_selected_index": common, "empirical_selected_policy": NAMES[common],
            "min_observed_gain_vehicle_s": float(common_gain)}

def check_contract(c, lock):
    check_clock_contract(c)
    fields = {"schema":"q04_nodewait_contract_v1", "policies":NAMES,
              "steps_s":[5.0,2.5,1.25], "horizon_s":86400, "planned_new_full_days":18,
              "maximum_concurrent_children":2, "engine_threads":1,
              "child_wall_cap_s":7200, "child_address_and_rss_cap_bytes":CAP,
              "gain_absolute_tolerance_vehicle_s":3600, "gain_relative_tolerance":0.05,
              "minimum_qualified_improvement_vehicle_s":3600, "curve_fraction_tolerance":0.02,
              "candidate_canonical_without_mm":CANDIDATE,
              "required_model_identity_token":"+source-causal-v1"}
    for k,v in fields.items():
        need(c[k] == v, "contract changed: " + k)
    need(c["candidate_launch_spec"] in (SHORT,CANDIDATE), "candidate launch")
    expected_old = {k:lock["bins"][k] for k in
                    [ENGINE,"metroflow-qim-mode-next","metroflow-qim-work-balance"]}
    need(c["old_binaries"] == expected_old, "old helper hash contract")
    need(set(c["new_binaries"]) == set(expected_old) and all(
        c["new_binaries"][k] == expected_old[k] for k in expected_old if k != ENGINE),
        "candidate helper hash contract")
    need(Path(c["source_checkpoint"]) == CHECKPOINT, "source checkpoint")
    need(c["source_lock"] == lock, "source lock differs from pinned source")
    need(c["old_binaries"][ENGINE] == OLD_ENGINE_SHA and
         c["new_binaries"][ENGINE] != OLD_ENGINE_SHA, "engine identity separation")
    need(c["objective"] == "sum(class ledger[2] + ledger[3]) vehicle-s; hold[4] separate",
         "objective contract")
    need(c["feasibility"] == "F <= F0 and F*N0 <= F0*N by exact integer counts",
         "feasibility contract")
    need(c["mean_tolerance"] == "max(1 second, 0.02*finer mean)", "mean contract")

def preservation(c, lock):
    result = {"files": [], "binaries": [], "passed": True}
    for rel,want in lock["files"].items():
        try:
            actual = file_sha(CHECKPOINT/rel)
            row = {"path":rel,"expected_sha256":want,"sha256":actual,"passed":actual == want}
        except Exception as e:
            row = {"path":rel,"passed":False,"error":str(e)}
        result["files"].append(row)
    for prefix,mapping in [(c["old_bin_dir"],lock["bins"]),
                           (c["new_bin_dir"],c["new_binaries"])]:
        for name,want in mapping.items():
            try:
                actual = file_sha(Path(prefix)/name)
                row = {"path":str(Path(prefix)/name), "expected_sha256":want,
                       "sha256":actual,"passed":actual == want}
            except Exception as e:
                row = {"path":str(Path(prefix)/name),"passed":False,"error":str(e)}
            result["binaries"].append(row)
    result["passed"] = all(x["passed"] for x in result["files"]+result["binaries"])
    return result

def native_comparison(native, result, raw_rows, ys, refinements):
    checks = []
    def same(label, got, expected):
        checks.append({"check":label,"passed":got == expected,
                       **({} if got == expected else {"native":got,"oracle":expected})})
    same("contract_sha256",native.get("contract_sha256"),result["contract_sha256"])
    same("city_grid_pass",native.get("city_grid_pass"),result["city_grid_pass"])
    same("passed",native.get("passed"),result["city_grid_pass"])
    for k,v in result["gates"].items():
        same("gates."+k,native.get("gates",{}).get(k),v)
    same("rows_recorded",native.get("rows_recorded"),18)
    same("completed_new_full_days",native.get("completed_new_full_days"),
         result["completed_new_full_days"])
    same("admitted_new_full_days",native.get("admitted_new_full_days"),
         result["admitted_new_full_days"])
    levels = native.get("levels",[])
    same("level_shape",[len(v) for v in levels],[6,6,6])
    if len(levels) == 3 and all(len(v) == 6 for v in levels):
        for j in range(3):
            for i in range(6):
                nr, row = levels[j][i],raw_rows[j][i]
                tag = LEVELS[j][0]+"."+NAMES[i]
                same(tag+".passed",nr.get("passed"),row["passed"])
                if not row["passed"]:
                    continue
                for key in ("requested","completed","failures","offered","purposes",
                            "source_wait_vehicle_s","node_wait_vehicle_s","execution"):
                    same(tag+"."+key,nr.get(key),row[key])
                same(tag+".wait",nr.get("wait_vehicle_s"),row["native_order_wait_vehicle_s"])
                same(tag+".source",nr.get("source"),result["source_checks"][i]["hashes"])
                for name,key in HASH_KEYS.items():
                    same(tag+"."+key,nr.get(key),row["hashes"][name])
                same(tag+".late_diagnostic",nr.get("late_event_audit"),
                     result["_raw_late"][j][i])
                same(tag+".clock_diagnostic",nr.get("clock_event_audit"),
                     row["clock_event_audit"])
    if result["analysis"] is not None:
        na, oa = native.get("analysis") or {},result["analysis"]
        for key in ("rankings","grid_best_indices","empirical_selected_index",
                    "empirical_selected_policy"):
            same("analysis."+key,na.get(key),oa[key])
        ng = na.get("candidate_gains",[])
        same("candidate_gain_census",len(ng),6)
        if len(ng) == 6:
            for i in range(6):
                for key in ("policy","qualified_on_two_fine","magnitude_consistent"):
                    same("gain."+NAMES[i]+"."+key,ng[i].get(key),oa["candidate_gains"][i][key])
                expected = [level[0]["native_order_wait_vehicle_s"]-
                            level[i]["native_order_wait_vehicle_s"] for level in raw_rows]
                same("gain."+NAMES[i]+".native_float_values",ng[i].get("gain_vehicle_s"),expected)
        for key in ("fine_selected_index","fine_selected_policy"):
            same(key,native.get(key),oa[key])
        nf = native.get("full_day_refinements",[])
        same("refinement_census",len(nf),6)
        if len(nf) == 6:
            for i in range(6):
                same("refinement."+NAMES[i]+".policy",nf[i].get("policy"),NAMES[i])
                pp = nf[i].get("pairs",[])
                same("refinement."+NAMES[i]+".pair_count",len(pp),2)
                if len(pp) == 2:
                    for j in range(2):
                        same("refinement."+NAMES[i]+f".{j}.passed",pp[j].get("passed"),
                             refinements[i]["pairs"][j]["passed"])
                        same("refinement."+NAMES[i]+f".{j}.levels",pp[j].get("levels"),[j,j+1])
                        for key in MEAN_KEYS:
                            same("refinement."+NAMES[i]+f".{j}."+key,
                                 pp[j].get("means",{}).get(key,{}).get("passed"),
                                 refinements[i]["pairs"][j].get("means",{}).get(key,{}).get("passed"))
    return {"passed": all(c["passed"] for c in checks), "count": len(checks),
            "failed_checks": [c for c in checks if not c["passed"]], "checks": checks}

def self_test():
    assert count(2**53) == 2**53
    try:
        count(2**53+1)
        raise AssertionError("large integer admitted")
    except CheckError:
        pass
    assert gain_gate(Q(72000),Q(68400))["magnitude_consistent"]
    assert not gain_gate(Q(72000),Q(68399))["magnitude_consistent"]
    b = {"requested":3,"failures":1}
    c = {"requested":2,"failures":1}
    assert not qualified(b,c,Q(10000),Q(0))["passed"]
    assert qualified(b,b,Q(10000),Q(6400))["passed"]
    assert not qualified(b,b,Q(10000),Q(6401))["passed"]
    assert sum([Q.from_float(1e16),Q(1),-Q.from_float(1e16)]) == 1
    return {"passed": True, "checks": 7}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("campaign",type=Path,nargs="?")
    parser.add_argument("output",type=Path,nargs="?")
    parser.add_argument("--self-test",action="store_true")
    parser.add_argument("--implementation-source-commit")
    args = parser.parse_args()
    if args.self_test:
        print(json.dumps({"arithmetic":self_test(),"clock_identity":clock_identity_self_test()}))
        return 0
    need(args.campaign is not None and args.output is not None, "campaign/output required")
    campaign, output = args.campaign.resolve(),args.output.resolve()
    need(campaign.parent == RAW and output.parent == RAW, "oracle scoped to authorized raw root")
    need(not output.exists(), "existing output must be preserved")
    need((campaign/"campaign.json").is_file(), "campaign not complete; no oracle result written")
    start = time.monotonic()
    need(file_sha(RAW/"city_oracle.py") == BASE_ORACLE_SHA, "original oracle changed")
    need(file_sha(RAW/"city_oracle_clock.py") == EVENT_ORACLE_SHA, "event oracle changed")
    source_identity = implementation_provenance(args.implementation_source_commit)
    sources = scope_sources()
    contract_bytes = (campaign/"contract.json").read_bytes()
    contract = decode(contract_bytes)
    lock_bytes = source_blob(GATE_COMMIT,"artifacts/qim_q04_gridrank_20261204/checkpoint_sources.json")
    lock = decode(lock_bytes)
    check_contract(contract,lock)
    need(contract["source_lock_content_sha256"] == digest(
        canonical_tokens(decode(lock_bytes,True)).encode()), "lock content SHA")
    preserved_before = preservation(contract,lock)
    old_cache, source_reports, source_errors = {},[],[]
    for i,name in enumerate(NAMES):
        try:
            old, hashes, lex = read_bundle(CHECKPOINT/name,True)
            identity(old["manifest"],old["mm"],lex["manifest"],lex["mm"])
            binding(old,hashes,5.0,OLD_ENGINE_SHA,LEGACY)
            expected = {HASH_KEYS[k]:hashes[k] for k in HASH_KEYS}
            expected.update(static_identity=old["manifest"]["static"]["identity"],
                            schedule_identity=old["manifest"]["calendar"]["schedule_identity"],
                            mm_identity=old["mm"]["identity"])
            sr = contract["sources"][i]
            need(sr["policy"] == name and sr["source"] == expected and
                 sr["legacy_run_spec"] == old["day"]["run_spec"] and
                 sr["legacy_model_identity"] == old["day"]["model_identity"], "source contract binding")
            old_cache[name] = (old,lex)
            source_reports.append({"policy":name,"passed":True,"hashes":expected})
        except Exception as e:
            source_errors.append({"policy":name,"error":str(e)})
    rows, ys, days, raw_late, supplements = [],[],[],[],[]
    for label,step in LEVELS:
        lr, ly, ld, ll = [],[],[],[]
        for name in NAMES:
            path = campaign/label/name
            day, late, yy = None,None,None
            try:
                v, hashes, lex = read_bundle(path,True)
                day = v["day"]
                late = day.get("causal_event_audit")
                need(name in old_cache,"old source unavailable")
                old,oldlex = old_cache[name]
                row,yy = audit_row(path,name,step,v,hashes,lex,old,oldlex,contract)
                try:
                    supplement = supplemental(v)
                except Exception as e:
                    supplement = {"passed":False,"error":str(e)}
                supplements.append({"policy":name,"step_s":step,**supplement})
                row["execution_finished"] = True
            except Exception as e:
                row = {"passed":False,"policy":name,"step_s":step,"error":str(e)}
                try:
                    ex = read_json(path/"day/run.execution.json")
                    if day is None: day = read_json(path/"day/day.json")
                    row["execution_finished"] = ex["exit"] == 0 and day["time_s"] == 86400
                except Exception:
                    row["execution_finished"] = None
            lr.append(row); ly.append(yy); ld.append(day); ll.append(late)
        rows.append(lr); ys.append(ly); days.append(ld); raw_late.append(ll)
    refinements = []
    for i,name in enumerate(NAMES):
        pp = []
        for j in range(2):
            try:
                need(days[j][i] is not None and days[j+1][i] is not None and
                     rows[j+1][i]["passed"],"refinement input unavailable/unadmitted")
                pair = mean_pair(days[j][i],days[j+1][i],rows[j+1][i]["offered"])
                pair["levels"] = [j,j+1]
            except Exception as e:
                pair = {"passed":False,"levels":[j,j+1],"error":str(e)}
            pp.append(pair)
        refinements.append({"policy":name,"pairs":pp})
    admitted = len(source_errors) == 0 and all(row["passed"] for lev in rows for row in lev)
    analysis = summarize(rows,ys) if admitted else None
    preserved_after = preservation(contract,lock)
    preservation_ok = preserved_before["passed"] and preserved_after["passed"] and not source_errors
    gates = {"all_18_days_admitted":admitted,
             "all_12_original_mean_curve_pairs":all(
                 p["passed"] for r in refinements for p in r["pairs"]) if admitted else None,
             "all_5_gain_magnitudes":analysis["all_5_gain_magnitudes"] if admitted else None,
             "same_qualified_fine_winner":analysis["same_qualified_fine_winner"] if admitted else None,
             "sources_and_binaries_unchanged":preservation_ok}
    result = {"schema":"q04_nodewait_independent_anchor_oracle_v1",
              "oracle_integrity_pass":None, "city_grid_pass":all(v is True for v in gates.values()),
              "scope":"fixed-input finite-grid predicates only; replay/resume separate; no Q04 promotion",
              "input_campaign":str(campaign), "script_sha256":file_sha(Path(__file__)),
              "contract_sha256":digest(contract_bytes),
              "implementation_source_commit_asserted_by_invoker":args.implementation_source_commit,
              "implementation_source_provenance":source_identity,
              "base_oracle_sha256":BASE_ORACLE_SHA,
              "event_oracle_sha256":EVENT_ORACLE_SHA,
              "clock_identity_self_test":clock_identity_self_test(),
              "source_provenance":sources, "source_checks":source_reports,
              "source_errors":source_errors, "preservation_before":preserved_before,
              "preservation_after":preserved_after, "gates":gates, "analysis":analysis,
              "completed_new_full_days":sum(r.get("execution_finished") is True for z in rows for r in z),
              "admitted_new_full_days":sum(r["passed"] for z in rows for r in z),
              "levels":rows, "full_day_refinements":refinements,
              "supplemental_cross_report_checks":supplements,
              "_raw_late":raw_late, "arithmetic_self_test":self_test(),
              "arithmetic":"Exact Fraction.from_float sums of binary64 ledger values; exact rational 1/20 gain and 1/50 mean/curve thresholds; integer count cross-products. Float order reconstruction is used only for native report parity.",
              "identity_method":"Independent sorted-key/string encoding preserving producer numeric lexemes; SHA256 blank identity; full canonical old/new payload equality after step and dependent seals.",
              "chronology":"Original frozen arithmetic preserved byte-for-byte. Anchors-law extension prepared after parent supplied earlier city FAILs and an actual native inert-cut counterexample in clock=events, before any clock=anchors run. No physical or acceptance threshold changed.",
              "limitations":["No independent engine trajectory simulation",
                             "Invocation source commit is provenance asserted by caller, not a binary reproducible-build proof",
                             "Event-lag diagnostics do not prove a causal mechanism",
                             "Finite grids provide no continuum theorem",
                             "Replay/resume and whole Q04 acceptance are outside this receipt"]}
    # Campaign gates are read only now, after all independent arithmetic.
    native_bytes = (campaign/"campaign.json").read_bytes()
    native = decode(native_bytes)
    result["native_campaign_sha256"] = digest(native_bytes)
    result["native_comparison"] = native_comparison(native,result,rows,ys,refinements)
    del result["_raw_late"]
    result["oracle_integrity_pass"] = (preservation_ok and admitted and
        len(supplements) == 18 and all(x["passed"] for x in supplements) and
        result["native_comparison"]["passed"])
    result["elapsed_s"] = time.monotonic()-start
    with output.open("x",encoding="utf-8") as f:
        json.dump(result,f,ensure_ascii=False,sort_keys=True,indent=2,allow_nan=False)
        f.write("\n")
    summary = {"output":str(output),"output_sha256":file_sha(output),
               "script_sha256":result["script_sha256"],
               "oracle_integrity_pass":result["oracle_integrity_pass"],
               "city_grid_pass":result["city_grid_pass"],"gates":gates,
               "completed_days":result["completed_new_full_days"],
               "admitted_days":result["admitted_new_full_days"],
               "native_comparison":{k:result["native_comparison"][k]
                                    for k in ["passed","count","failed_checks"]},
               "row_errors":[r for lev in rows for r in lev if not r["passed"]],
               "supplemental_failures":[x for x in supplements if not x["passed"]]}
    print(json.dumps(summary,ensure_ascii=False,allow_nan=False))
    return 0 if result["oracle_integrity_pass"] else 2

if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as exc:
        print(json.dumps({"oracle_execution_error":type(exc).__name__,
                          "message":str(exc),"result_written":False}),file=sys.stderr)
        sys.exit(2)
