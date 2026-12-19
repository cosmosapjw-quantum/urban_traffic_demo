# C06 reproduction

Run from the patch root. Keep the Q09 raw input and the original C04 output directories read-only.
Set RAW to the morphology raw directory, N to its q09_prod.3k0VVuDW child, OLD to the
Q10 work/c06_policy/q10_arms directory and B to the shared release target printed by git research.
Use a new W for a new simulation. The existing work directory is RAW/q13/C06/1.
Do not launch duplicates while a worker owns W.

```bash
set -eu
R=results/q13_route_certification/C06/1
mkdir -p "$W"
git research cargo build --locked --release --offline -p metroflow-rust --bin metroflow-qim-run
git research cargo build --locked --release --offline -p metroflow-control --bin metroflow-q13-rows --bin metroflow-q13-compare --bin metroflow-q13-policy
bash "$R/legacy.sh" "$W"
bash "$R/witness.sh" "$B/metroflow-qim-run" "$OLD/../causal_enroute_witness/diamond9.json" "$W/witness"
bash "$R/simulate.sh" "$B/metroflow-qim-run" "$N" "$W/fresh"
bash "$R/rows.sh" "$B" "$N" "$OLD" "$W"
bash "$R/compare.sh" "$B/metroflow-q13-compare" "$N" "$OLD" "$W"
bash "$R/negative.sh" "$B/metroflow-q13-compare" "$N" "$W"
"$B/metroflow-q13-policy" "$W" results/q10_release_recovery/C06/2/policy.json > "$W/policy.json"
```

For continuation, skip complete simulation steps and reuse only verified row streams.
The stream key covers executable, manifest, fixed sample, arm trips and trajectory.
An interrupted stream without a checksum is incomplete. Preserve it under a failed
attempt name before regenerating. If a binary changes, rerun rows.sh and compare.sh.
A repeated input key permits reuse of the solve, while each named arm is replayed
separately against its own trips. The old binary is a reconstruction from the
v1.5.1 TDSP and theory modules with identical fixed budgets and no timer. The original
policy JSON contains aggregates only. The prior capped means in the comparison use
the new directed summation on the reconstructed prior routes. Unknown completion
upper endpoints are null with unbounded=true. Never interpret null as zero.

Verify the original capture with (cd "$W" && sha256sum -c /absolute/path/to/raw.sha256).
The 28 labels in keys.tsv resolve to 14 unique streams. Initial holds the prior
fixed-arm trial before inverse pruning. All five fresh arms match the four saved
state digests of their respective C04 days. Compare the digest sequences in
state_digests of day.json at 28800, 43200, 64800 and 86400 seconds.
No direct causal effect of enroute switching follows from identical spillback
ON/OFF observations. The uncontrolled pair and the diamond exercise that branch.
