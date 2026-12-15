"""Independent offline parity oracle; not a MetroFlow production backend."""
import hashlib
import json
from pathlib import Path

root = Path(__file__).parent
results = []
for entry in (root / "INPUTS.sha256").read_text().splitlines():
    digest, name = entry.split()
    city = next(x for x in ("river", "coastal", "valley") if f"/long_{x}/" in name)
    raw = Path(name).read_bytes()
    assert hashlib.sha256(raw).hexdigest() == digest
    source = json.loads(raw)
    projected = (root / "replay" / f"{city}.json").read_bytes()
    assert projected == (root / "replay" / f"{city}.parallel.json").read_bytes()
    out = json.loads(projected)
    for key in ("manifest_sha256","executable_sha256","model_identity","original_identity","run_spec","time_s","step_s"):
        assert out[key] == source[key], (city, key)
    assert out["source_sha256"] == digest
    assert out["hourly"] == source["hourly"]
    for key, ledger in out["ledger"].items():
        assert ledger == source[key], (city,key)
    assert {"product","persons","vehicles","cargo_kg"}.issubset(out["ledger"])
    rows=source["series_per_minute"]
    n, k=len(rows), len(out["bins"])
    assert n==1440 and k==72 and source["time_s"]==86400 and len(out["hourly"])==24
    assert out["sample_count"]==n and out["bin_count"]==k
    groups=[[] for _ in range(k)]
    # Independent membership calculation using ceil((i+1)*k/n)-1.
    for i,row in enumerate(rows):
        groups[((i+1)*k+n-1)//n-1].append(row)
    for group,b in zip(groups,out["bins"]):
        assert b==dict(samples=len(group),first_s=group[0][0],last_s=group[-1][0],
                       atoms_min=min(r[1] for r in group),atoms_max=max(r[1] for r in group),
                       pending_min=min(r[2] for r in group),pending_max=max(r[2] for r in group))
    results.append(dict(city=city,source_sha256=digest,replay_sha256=hashlib.sha256(projected).hexdigest(),
                        source_bytes=len(raw),replay_bytes=len(projected),minute_samples=n,bins=k,hourly_rows=len(out["hourly"]),
                        sampled_peak_atoms=max(r[1] for r in rows),sampled_peak_pending=max(r[2] for r in rows),
                        native_hourly_peak_atoms=max(h["max_atoms_on_road"] for h in source["hourly"]),
                        native_hourly_peak_pending=max(h["max_pending"] for h in source["hourly"]),
                        exact_serial_parallel_bytes=True,all_native_ledgers_equal=True,all_envelopes_equal=True))
print(json.dumps(dict(schema="q05-replay-independent-oracle-v1",results=results),indent=2))
