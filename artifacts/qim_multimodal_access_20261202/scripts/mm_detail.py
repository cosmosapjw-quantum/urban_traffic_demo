"""Per-run transit detail: unmet causes, lines (load, lateness), fleet. Usage: mm_detail.py DIR LABEL..."""
import json
import sys

d = sys.argv[1]
for lab in sys.argv[2:]:
    r = json.load(open(f"{d}/{lab}.json"))["multimodal"]
    t = r["by_mode"]["transit"]
    reasons = t.get("unreachable_by_reason") or t.get("unreachable_reasons") or {}
    if not reasons:
        reasons = {k: v for k, v in t.items() if k.startswith("unreachable_") and not isinstance(v, (dict, list))}
    print(f"== {lab}: requested {t['requested']} completed {t['completed']} supported {t['supported']} unreachable {t['unreachable']}"
          f" (decided {t.get('unreachable_decided')}, returns {t.get('returns_of_unreachable_outward')}) waiting {t.get('waiting')} stranded {t.get('stranded')}"
          f" in_transit {t.get('in_transit')} denied {t.get('persons_denied_at_least_once')} peak runs {r.get('peak_active_runs')}")
    for k, v in t.items():
        if isinstance(v, dict) and ("reason" in k or "unfinished" in k):
            print("   ", k, v)
    print("    service", r.get("service"), "runs", r.get("runs") if not isinstance(r.get("runs"), (list, dict)) else len(r.get("runs")))
    for ln in r["lines"]:
        print(f"    {ln['line']:<14} runs {ln['runs']:>4} len {ln['length_m']/1000:5.1f} km boardings {ln['boardings']:>6}"
              f" LF {ln['load_factor_completed']:.2f} maxload {ln['max_load']:>3} late_last mean {ln['late_at_last_stop_s']['mean']:7.1f}"
              f" p90 {ln['late_at_last_stop_s']['p90']:7.1f} pkm {ln['passenger_km']:9.0f}")
