## Resident-weighted policy comparison

The former policy_compare.py entry point now launches metroflow-qim-policy-compare and displays its response. Use METROFLOW_QIM_POLICY_BIN to select a built executable. A direct invocation takes the parent directory, reference campaign and other campaign names. The order is reference first. Set RAYON_NUM_THREADS to bound the number of concurrent campaign reads. A worker walks days in epoch order, retains two adjacent projected origin tables and access buffers, then releases the preceding day. The original Python implementation stays accessible at Git commit 4c3e3b6f for independent verification.

The city score here averages origin scores over residents with measured origin scores, using resident weights. The output includes that denominator. The similarly named pair observer uses *requested* weights. In-migrant scores use pre-growth accessibility. A positive placement without an observed score makes the in-migrant average unavailable. A project mean needs both scores for every selected project. The other-block contrast uses common observed origins. An empty mean is JSON null. The fiscal project count tracks added capacity. Residents moving into already available stock need no new project.

For equal cumulative demand, augment each placement vector with the number of people still pending. Its entries sum to the same integer in both arms. Sum the positive coordinate differences. This equals the sum of absolute negative differences and hence half the integer L1 distance. Matching each surplus unit to a deficit unit constructs an assignment with that many relocations; each reassignment can settle at most one deficit unit. This gives the minimal number of changed assignments for indistinguishable residents, including pending as a possible location. Individual simulated migrant trajectories are unobserved. For unequal cumulative demand the pending-inclusive relocation count is null. The legacy placed-only statistic remains available and can be a half integer if the placed totals differ.

Each input's checked cumulative count is at most 2^53. The L1 numerator is at most their sum, 2^54, so unsigned 64-bit accumulation is exact, including the pending slot. The native output includes the exact integer placed numerator before conversion to its legacy binary64 display. Block signatures and keys are checked before evaluating contiguous count arrays. The measured release binary's x86-64 disassembly uses two pairs of 64-bit lanes per main-loop iteration with XMM psubq and paddq. Lengths below four and trailing elements have a scalar path. No separate acceleration factor is attributed to these instructions. The end-to-end timings include JSON, lineage validation and file I/O on the shared workstation.

C10_policy_cities.json includes every epoch of six new full simulation trajectories. C10_policy_differential.json records fresh process timing and field comparison against six archived campaigns (36 epochs), including an epoch with 470 stranded among 470 unfinished people. The classifications overlap as specified by the producer. The native six-process outputs match byte for byte. The archival differential compares every prior output leaf with the new report and permits extras for coverage and pending.

Reproduce from the repository root:

```sh
cargo build --release --locked --offline --bin metroflow-qim-policy-compare
cargo test --release --locked --offline --bin metroflow-qim-policy-compare
artifacts/qim_luti_growth_pairs_20261202/verify_policy_port.sh "$OLD_LUTI_DIR" target/release/metroflow-qim-policy-compare "$NEW_OUTPUT_DIR"
RAYON_NUM_THREADS=2 target/release/metroflow-qim-policy-compare "$NEW_TRAJECTORIES_DIR" b_valley c3_valley
```
