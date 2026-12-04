# Q04 native execution economy — research and coding record

This is the fixed-law QIM runtime and observer work on `research/q04-native-economy-20261204`, based on `0d763a37be550c6f95e925e6833cb63d63237301`. R01–R10 precede C01–C10. Each stage has its own commit and verified remote push. The complete post-push ledger, final source identity and backup verification are recorded outside the commit in `FINAL_CLOSEOUT.json`; see [C10](C10.md).

The selected scientific implementation and evidence received **ACCEPT_SCOPED** in [C09](C09_INDEPENDENT_REVIEW.md). This work enables Q04. It does not promote the authoritative QIM PLAN/SSOT status or establish long-horizon land-use/transport feedback, induced-demand convergence, whole-grid invariance or release readiness.

## Results and their evidence status

| Result | Status and scope | Evidence |
|---|---|---|
| Reusable preview storage preserves the committed trajectory and observer results | Derived under an exhaustive state relation, deterministic kernel and successful allocation; finite execution equality verified | [R05](R05.md), [C07](C07.md) |
| Parallel disjoint cell refresh preserves copied floating bit patterns | Derived; four-worker accepted/rejected/restart checks and real continuation verified | [R05](R05.md), [C07 repairs](C07_REPAIRS.md), [C08](C08.md) |
| Completed-boundary road-kernel count is `3B + P`, with `0 <= P <= B` | Derived for the stated scheduler; event-charge bound additionally requires finite uniquely consumed events and terminating zero closure | [R05](R05.md) |
| Retained private preview backing is capped at 64 MiB | Derived for the accounting/eviction rule after route detachment; excludes active growth, process RSS, allocator overhead and fixed singleton | [R05](R05.md), [C07 repairs](C07_REPAIRS.md) |
| Constant-rate all-window count is certified with direct ambiguous-pair fallback | Derived binary64 interval bounds; finite exact-rational and independent oracle checks | [Numerical proof](R05_NUMERICS.md), [R07](R07.md), [C06](C06.md) |
| Capacity work is `O(m log m + K_class + K_max)` | Conditional adaptive bound; worst case remains quadratic; signal/storage work is separate | [Numerical proof](R05_NUMERICS.md), [C08](C08.md) |
| Actual city continuation uses less simulation wall time with serial reuse | Three same-binary pairs, median paired ratio 0.9290920857172786; descriptive shared-host measurement | [C08](C08.md), [cost receipt](../../../artifacts/qim_q04_native_economy_20261204/C08_cost.json) |
| Native invariant observer preserves historical numerical results | 159 cases / 39,758 events, three native modes; supported input schema only | [C07 repairs](C07_REPAIRS.md), [parity receipt](../../../artifacts/qim_q04_native_economy_20261204/C07_observer_parity.json) |

The all-window transformation uses the real expression
`E_ab = (b-a+1) - q(t_b-t_a) - k = z_b-z_a+1-k`, with `z_j = j-q t_j`.
The implementation does not infer binary64 equality from this real identity. It uses outward bounds to certify safe/violating pairs and evaluates ambiguous pairs in the original operation order. The worst-excess value is obtained with the explicitly charged direct maximum fallback.

## Implementation and ownership

Rust owns the simulation, preview copying, invariant calculations, run scheduling, resource measurement and exact comparison/aggregation.

- [`v1_qim_snapshot.rs`](../../../crates/metroflow-rust/src/v1_qim_snapshot.rs): exhaustive semantic refresh, reusable nested vector/deque backing, retained-capacity accounting and disjoint Rayon cell copying.
- [`invariants.rs`](../../../crates/metroflow-rust/src/bin/qim_trip_report/invariants.rs): storage/FIFO/capacity/source-causality/route checks, certified capacity counting, typed CPython-compatible footprint accumulation and deterministic case parallelism.
- [`metroflow-qim-economy.rs`](../../../crates/metroflow-rust/src/bin/metroflow-qim-economy.rs): pinned native run plans, time/CPU/RSS receipts, exact JSON comparison, byte comparison and paired-cost aggregation.
- [`qim_v4_invariants.py`](../../../tools/research/qim_v4_invariants.py): the canonical Python frontend discovers and executes the native observer.
- [Frozen independent Python oracle](../../../tools/research/oracles/qim_v4_invariants_python312.py): byte-preserved historical computation for differential validation.

`METROFLOW_QIM_PREVIEW_STORAGE=clone|reuse|parallel` selects execution storage; **serial `reuse` is the default**. `clone` remains an independent execution reference. Four-worker copying was exact but slower than serial reuse on the measured city interval, so it remains opt-in.

Remaining surveyed Python computations are explicitly independent or historical oracles, including the legacy small-trace replay and geometry oracle. This is not a claim that every Python calculation anywhere in the repository has disappeared. Administrative backup helpers perform file/Git work only.

### Numeric input contract

Consumed physical scalars in the invariant observer must be finite JSON floating tokens, such as `1.0` or `1e0`. Integer tokens at those positions, including small integers, are rejected before conversion. IDs and indices remain integers. Footprints retain their separately bounded typed integer/float summation semantics. Oversized integer tokens and the integer spelling `-0` are rejected explicitly.

Exit status is 0 for a valid trace with no violations, 1 for detected scientific violations, and 2 for malformed or unsupported input. Details and all repaired witnesses are in [C07_REPAIRS](C07_REPAIRS.md).

Native interfaces:

```text
metroflow-qim-trip-report invariants CASES.json [OUTPUT.json] [--threads N] [--reference]
metroflow-qim-economy run PLAN.json
metroflow-qim-economy compare engine|observer|strict LEFT RIGHT OUTPUT
metroflow-qim-economy bytes LEFT RIGHT OUTPUT
metroflow-qim-economy cost PAIRS.json OUTPUT
```

The committed [artifact directory](../../../artifacts/qim_q04_native_economy_20261204) contains the actual run plans, selected compressed raw outputs, executable/input pins, comparison receipts and failure witnesses. Run plans refer to the recorded device paths; portable recovery uses the consumed-input closure and its original-to-copied map.

## Actual validation and cost

The physical lane is the frozen 106,000-person pareto16/balanced city, a 5 s outer step and a full 86,400 s day, with fixed kinematic-wave/causal-source/anchor-clock settings. No model tolerance was relaxed to obtain equality.

The C05 binary executed the full day from zero and a fresh resume. The repaired C07 binary executed the exact 28,800 s saved checkpoint through 86,400 s. These revision boundaries are retained in the evidence; the earlier full-day run is not attributed to the repaired binary.

- Full-day C05 report: 232,616 leaves compared, zero scientific differences.
- Full-day access output: 400,338 leaves compared under the strict profile, zero differences.
- Saved checkpoint: 22,163,878 bytes, streamed byte equality.
- Repaired resume: 767 report leaves compared, zero scientific differences.
- Canonical final state: 25,221,246 bytes, SHA-256 `542d8e14b585579135aa3cf06f253000c7c4d7cd60edc8dac9edc71fff85c345`.
- Observer parity: 159 cases / 39,758 events in serial, four-worker and native direct-reference modes. Deliberate violations return exit 1; unsupported-domain witnesses return exit 2.
- Warm fixed-state copy probe: over 16 copies, clone made 76,176 allocation calls requesting 40,602,880 bytes; both reuse variants made zero allocation/reallocation calls. This is not a claim about all allocations during a city run.

| Same-final-binary continuation, 28,800–32,400 s | Simulation wall time |
|---|---:|
| Clone, median of three runs | 70.252169418 s |
| Serial reuse, median of three runs | 65.196821487 s |
| Median paired reuse/clone ratio | 0.9290920857172786 |
| Explicit four-worker copy run | 68.185206146 s |

The observed paired ratio corresponds to approximately 7.1% less simulation wall time. Peak city RSS remained around 658 MB. Three pairs on a shared host do not establish a statistical or universal speedup guarantee.

For the short SQ/KW/PQ observer inputs, four-case-worker process times were 0.017–0.019 s. Certified serial counting was slightly slower than native direct reference on those inputs. Its proven adaptive work reduction is separate from a wall-time speed claim. The preserved release assembly supports compiler-generated vector copying of bit patterns, without reordering floating reductions.

## Review findings actually repaired

1. **Integer-token false verdict:** pre-validation conversion to `f64` could turn a true violation into a false PASS above `2^53`, and could also create a false violation. The final parser checks raw token classes and enforces the supported scalar domain before conversion. Old binaries and both wrong-verdict witnesses remain available.
2. **Retained route ownership:** a private preview buffer could retain a route `Arc` that became sole-owned after committed copy-on-write, invalidating an exclusion in the retained-capacity accounting. Recycling now detaches routes to a fixed empty singleton; exhaustive refresh restores the source routes before execution.

The independent reviewer closed both findings and accepted the bounded implementation/evidence. Existing broad native tests, repaired focused tests and actual city/observer execution are distinguished by revision in [C09](C09_INDEPENDENT_REVIEW.md); there is no claim that every historical test was rerun on the final source.

## Stage record

| Stage | Work | Commit / push evidence |
|---|---|---|
| [R01](R01.md) | Fixed-law causal runtime economy | [1f6265c1](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/1f6265c1bb4b5e5599e4e973346d251d27b73246) — remote equality recorded |
| [R02](R02.md) | Source reuse and exact applicability | [296c7276](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/296c727683db443187770597d03fa35e1f3d11e3) — remote equality recorded |
| [R03](R03.md) | Claims, state relation and domains | [39248c56](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/39248c56479ecee7fe7cee67f2d9fdc0f0091d26) — remote equality recorded |
| [R04](R04.md) | Constructive alternatives and discriminators | [20568be0](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/20568be0b5ada0699b794ca4d1be56868b75cc9c) — remote equality recorded |
| [R05](R05.md) | Exact preview simulation and resource theorems | [0992e61d](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/0992e61dc4d205e6ce0b3c9859e4aaed7e3ab0b7) — remote equality recorded |
| [R06](R06.md) | Independent proof audit | [1d374d11](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/1d374d115dc762e5a285eec0223ac214067c88e1) — remote equality recorded |
| [R07](R07.md) | Symbolic and finite exact-rational checks | [86c6f022](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/86c6f02207a51fabf69d2e661a659f5be3073198) — remote equality recorded |
| [R08](R08.md) | Theory decision | [97e6710e](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/97e6710e8c56c390f3d2c8d34e77d07cc464d806) — remote equality recorded |
| [R09](R09.md) | Computational handoff | [7bdcec04](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/7bdcec047709043dad41aef70dca5ad944128a21) — remote equality recorded |
| [R10](R10.md) | Theory closeout and coding entry | [a1936d34](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/a1936d3439a915b225f188ba166ce5a00784d7c2) — remote equality recorded |
| [C01](C01.md) | Frozen baseline and executable reference | [1a143c3f](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/1a143c3fbcd795f98e9ea7a3d002d37ba18b46c6) — remote equality recorded |
| [C02](C02.md) | Formula/data/code correspondence | [95cc5baa](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/95cc5baae471fcc3eb5d8757c3661585842ec09c) — remote equality recorded |
| [C03](C03.md) | Numerical design | [56df8c8e](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/56df8c8ef595294ea334c9b21bd52786053041ec) — remote equality recorded |
| [C04](C04.md) | Execution/ownership and resource schedule | [b118d022](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/b118d02239c59c3116e9b1dfa3b2cae04fb4a818) — remote equality recorded |
| [C05](C05.md) | Native implementations and executable checks | [4cd6940c](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/4cd6940c2d2bccc7eebd934bae82e70ba5c79bfa) — remote equality recorded |
| [C06](C06.md) | Independent parity, native frontend, and allocation evidence | [c7737a13](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/c7737a13fe6e3a6a6114b72783d4e954ea769286) — remote equality recorded |
| [C07](C07.md) | Actual city, fresh restart, and independently found repairs | [f41dbf39](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/f41dbf39184497cb2d4394a67e5502f4c2f743a9) — remote equality recorded |
| [C08](C08.md) | Measured native cost and reproducibility | [ec3c2c65](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/ec3c2c655824e194a78e95d5765545dea90222a0) — remote equality recorded |
| [C09](C09.md) | Independent closure and final handoff gate | [289c2a81](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/289c2a816f156e1c1429c8f7670bd437e99ca3fc) — remote equality recorded |
| [C10](C10.md) | Verified preservation, source consolidation and final handoff | This commit; exact post-push identity in final closeout |

The push ledger through C09 is committed in the C10 artifacts. The full 20-stage ledger, including C10's own identity, is in the final raw snapshot and final external closeout receipt. This avoids a self-referential commit hash.

## Preservation and remaining scope

[C10](C10.md) records the actual independent source/raw restore and exact cleanup of 47 superseded regular source bundles and 6 aliases. Deleted regular payloads total 2,421,643,551 logical bytes. Historical commit/tree content is preserved; original archive encodings are not claimed byte-identical. The K15 exact-byte dictionary base, its 10 dependent deltas, historical metadata and unique old raw archives remain protected.

The next scientific work remains the authoritative Q04 long-horizon city–traffic–accessibility–development/behavior closure and its discriminating validation. Transfer-hold/grid invariance and global convergence claims remain outside this selected result. This record supplies exact execution preservation, explicit resource bounds and measured native cost to make those later experiments more tractable.
