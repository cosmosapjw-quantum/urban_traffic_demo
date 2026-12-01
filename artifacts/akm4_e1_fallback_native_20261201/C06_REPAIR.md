# C6 repair — one C9 finding and original-registry provenance correction

## Finding and observed pre-repair behavior

A single bounded C9 review found that the independent K06 receipt auditor checked the numerical receipt but did not validate the complete normative target header, arm/receipt summaries, or all cargo-row fields. This allowed incompatible source/release claims or extra delivery fields to accompany an otherwise valid receipt. The same finding also exposed that `original_registry_sha256` was being accepted from the target and checked only for internal consistency. This is an implementation/provenance validation defect, not evidence of a failed timetable theorem or actual transport completion.

The external Rust regression in `C06_corruption.rs` made three concrete target mutations and invoked the released native CLI with one worker and scalar mode. All three were incorrectly accepted:

| Mutation | Exact change | Observed CLI result |
|---|---|---|
| `release_claim` | Set top-level `release_accepted=true`. | Exit 0; `rejected=false`. |
| `source_claim` | Replace top-level `source_sha256` with 64 zeroes. | Exit 0; `rejected=false`. |
| `phantom_unselected_cargo` | On the first unselected row in arm 0, add `loaded_run="phantom-load"` and `arrival_tick=1`. | Exit 0; `rejected=false`. |

The actual result is preserved in `C06_header_red/RESULT.json` and `C06_HEADER_RED.log`: `erroneously_accepted=3`, with the expected behavior stated as rejection of all three targets. The mutated inputs and each invocation's stdout/stderr are retained in `C06_header_red/`. The tested binary identity is preserved in `C06_HEADER_RED_BINARY.sha256`:

`9b2a425ce6fcab4c48b95e3c03139c05121c1ad05dad42ba3677ba1568988f8b`.

These are observed behavioral failures, not fabricated failures against a stub. The broader coordinated ancestry-hash mutation is covered by the repaired module's regression test; it was not one of these three external pre-repair executions.

## Coherent validation repair

Only `crates/metroflow-headless/src/k06_receipt_audit.rs` was changed for this finding. The repair:

- Requires the complete known matrix schema: exactly 20 top-level keys, the declared source identity, model/schema/status/scope, 32 ticks per second, 16,000,000,000 quanta per person, zero original transport ticks, unchanged blocked V03, and `release_accepted=false`.
- Checks source counts against the pinned historical evidence and the complete source fold. The schedule/fleet/cut flags must agree with the scoped successful audit.
- Requires exact arm, receipt, and freight-summary field sets of 4, 11, and 8 keys respectively. It checks `exact_scan_equal`, both `index_work` counts, `original_unchanged`, physical bus count, freight source/selected counts, and freight scope.
- Requires exactly seven fields on selected cargo rows and four on unselected rows. Extra loaded-run, return-run, arrival, or delivery-claim fields on an unselected row are rejected.
- Reconstructs the original registry identity from pinned source data. Neither the target's top-level ancestry hash nor a coordinated change to all six registries can establish that identity.
- Preserves the complete C09 finite computation, all 153,036 source visits, selected 36 cohorts, six-arm ordering, original compatibility output, and directed cost-interval decisions. There is no whole-target byte pin.

The added tests cover 16 distinct header-value mutations, missing/extra header fields, summary mutations, phantom cargo fields, and simultaneous mutation of the top-level ancestry hash and all six registry ancestry hashes followed by valid registry rehashing.

## First repair failure preserved

The first repair source had SHA256:

`8b7aae80c1d2a9851456bf6ddf6ad6b246fb27ed1116babffe4da76c01987310`.

That source hash was recorded from the actual file output. No snapshot of that initial failed source was retained; the hash must not be represented as a recoverable source snapshot. Its full failing test log is preserved as `C06_HEADLESS_REPAIR_INITIAL.log.gz`.

The actual full-headless result was **230 passed, 6 failed**, with 23.54 seconds reported for the tests. The direct failure was the original-registry identity test:

- Incorrectly reconstructed digest: `a01370c0108e763f6a7b0adebaf63cb97438ded4207813a587b59435aa142e15`.
- Unchanged expected digest: `037abbd31863880f986674d86fcc3c0ee0433e3e118152d158d5bc7ac4910720`.

The remaining five failures were downstream: the erroneous header-digest check intercepted valid input before normal parity and the intended corruption-specific assertions. They do not constitute five additional mathematical failures. The expected digest and the rejection gate were not loosened.

## Exact provenance diagnosis and correction

The original K06 hash construction in `akm3/timetable.rs` hashes a JSON value containing `manifest_sha256`, independently generated original `runs`, and fresh `source.original_path_checks()`. In `service_feasibility.rs`, those path checks compute each nominal cost by an ordered binary64 addition of the manifest's arc costs. The first repair incorrectly substituted the nominal-cost totals already printed in the older G06 JSON.

The relevant preserved history is:

| Source change | Commit | Recorded commit time |
|---|---|---|
| G06 C07 historical certificate | `4f5d487258a9ded8707358e5c1c7eb948ed4411b` | 2026-11-29 08:00:37 +09:00 |
| Enable serde_json `float_roundtrip` | `c17f8b27cbd8d08a712b6d5772bd44983100e48b` | 2026-11-29 18:35:26 +09:00 |
| K06 C07 original matrix | `c124349abc8fcd2708c5d9abaa382f5642e8cac5` | 2026-11-29 21:40:42 +09:00 |

The G06 certificate predates the parser change, while K06 computes the path totals afterward. The historical printed totals therefore cannot be substituted for K06's fresh nominal sums when reproducing its byte-level hash. This separates unchanged path semantics from differing binary64 provenance.

The corrected independent reconstruction now:

1. Reads the 24 original corridor runs from the already hash-validated manifest and sorts them by OD and departure, matching the declared original serialization contract.
2. Cross-checks each run ID, OD, and declared arc path against pinned G06 `original_route_checks`. G06 is used for route identity here, not as the nominal-cost hash authority.
3. Reads the manifest arc costs with the current `float_roundtrip` parser and accumulates them in each declared path's original order using binary64 `+=`.
4. Independently builds and serializes the `{manifest_sha256, runs, paths}` value and hashes it.

No production timetable or source-constructor function is imported. This ordered floating sum is specifically a historical provenance reconstruction. All acceptance/rejection decisions against the 900/1800-second route thresholds retain the conservative outward intervals; no tolerance slack was added. The original expected digest remains:

`037abbd31863880f986674d86fcc3c0ee0433e3e118152d158d5bc7ac4910720`.

## Corrected source and verification state

The corrected source snapshot is `C06_K06_REPAIR_FIXED.rs.gz`. Its decompressed contents were independently hashed and equal:

`7e3d117caa4307ef5465b787f991fd91b50f78feba855619388fbd3c33d87136`.

`C06_K06_REPAIR_FOCUSED.log` records the actual focused result: **8 passed, 0 failed, 228 filtered out**, 7.43 seconds. Parent execution returned exit 0. This includes the unchanged expected original-registry digest, full frozen-output/worker-mode parity, all earlier corruption tests, and the new header/summary/phantom-delivery tests. This result establishes the focused repair, not completion of the full C6 rerun.

The parent-controlled final chain in `C06_run_repair.sh` subsequently completed with exit 0. The completed evidence was read after execution:

| Final evidence | Actual result |
|---|---|
| `C06_HEADLESS.log` | **236 passed, 0 failed**, 21.73 seconds. |
| `C06_REPAIR_BUILD.log` | Release binaries rebuilt within the successful fail-fast chain. |
| `C06_header_green/RESULT.json` and `C06_HEADER_GREEN.log` | All three original mutations now rejected with CLI exit 1; `erroneously_accepted=0`. |
| `C06_VERIFY.json` | `VERIFIED_SCOPED`; all six native worker/mode variants remain byte-equal, the full Python output remains semantically identical, and frontend/native output bytes agree. |
| `C06_VERIFY.json` independent details | 234 decimal requests, 1,404 cargo-request equalities, 64 oracle-chosen paths, 944 captured Python float-sum threshold decisions, and the original 153,036 source cohorts with 36 retained cohorts checked. |
| `C06_REPLAY_PINS.txt` | Final replay outputs, release binaries, and repaired source identities recorded by the successful chain. |

The verification also reports the previous finite K06 audit unchanged. These successful results supersede the failed repair attempt for implementation acceptance; the initial failure log and the three red behavioral examples remain preserved. No extra research node, policy relaxation, release acceptance, or actual traffic-completion claim follows from this repair.
