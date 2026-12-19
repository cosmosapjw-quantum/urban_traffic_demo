# C08 reproduction

Use the Q12 retained binaries and Q11 city directory below RAW, the Q09 root N and
the shared release build directory B. Keep the earlier arm outputs separate from
the CPU-only Q13 build. Run from repository root. OUT is RAW/q13/C08/1 for the
original capture. For new measurements choose an empty directory.

```bash
R=results/q13_route_certification/C08/1
mkdir -p "$OUT"
git research cargo build --offline --release --locked -p metroflow-control --example q13_crossover
git research cargo build --offline --release --locked -p metroflow-rust --bin metroflow-morph-city
for lane in edt cuda; do
    bash "$R/crossover.sh" "$RAW" "$N" "$OUT" "$lane"
    "$B/examples/q13_crossover" "$OUT" "$lane" > "$OUT/$lane-load.json"
done
bash "$R/adopted.sh" "$B/metroflow-morph-city" "$RAW/q11/perf/cities" "$OUT/adopted"
bash "$R/quiet.sh" "$RAW" "$N" "$OUT" "$B/examples/q13_crossover"
```

The initial QIM trial encountered competing CPU work. For the long QIM runs,
sample /proc/stat over 20 seconds, then over the entire job. Use 75% host idle
as the operational definition of low load after observing contention. Retain
busy slots separately and repeat the same arm regardless of speed. A completed
slot is reused only with its checksum file. Preserve any incomplete directory
separately before retrying. A full ABBAAB series includes three pairs per input.
The shorter map trials report their observed load directly.

The CPU candidate groups 64 adjacent columns, reuses row scratch and bounds i64
separators by 5 * 2^40. The original i128 path remains for larger dimensions.
No map cache survives a grid change. The build includes packed integer comparisons
in the EDT code (objdump -Cd, packed.txt). This does not isolate a SIMD speedup.
The CUDA path is measured from the historical executable only.

The initial comparison of the coarse pair flagged the three queue-lock host
timers. The simulator records elapsed durations at v1_queue_lock.rs lines
197, 201 and 257. Keep these in each result and compare all remaining lock
fields, the four physical state digests and the full day except timings, RSS
and executable identity. Preserve raw file hashes. Reproduce the isolated Q12
summation test with bash "$R/sum.sh". To remeasure the selected released CPU
sum in the Q13 build after the crossover, run the following.

```bash
git research cargo build --offline --locked --release -p metroflow-rust --bin metroflow-qim-run
for lane in coarse fine; do
    Q13_FINAL_BIN="$B" Q13_IDLE_CHECK="$B/examples/q13_crossover" \
        bash "$R/crossover.sh" "$RAW" "$N" "$OUT" "$lane"
    "$B/examples/q13_crossover" "$OUT" "$lane" --final > "$OUT/$lane-final.json"
done
```

6P is a separate confirmation, excluded from A/B medians. The published
reproduction hashes identify this capture. Rebuilding with different flags
or sources requires a separate receipt and executable identity.
