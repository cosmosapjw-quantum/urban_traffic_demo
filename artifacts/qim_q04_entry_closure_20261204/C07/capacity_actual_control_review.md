# Independent review: actual Valley n1 continuous-capacity control

Date: 2026-12-04 UTC. Scope: `RAW/C09_impl/full_q04_capacity_actual_controls.rs` and `capacity_actual_integration.patch` against the existing `full_q04_audit::capacity_consumer`, its serialized work ledger, and native identity helpers. No source edits, builds, test execution, physics launch, or Git operation were performed by this reviewer. This report is the only review artifact written.

## Finding

**No concrete integration or acceptance defect found in this scope.** This is a source review plus direct actual-file identity check, not an executed-test PASS. The ignored retained-data test still requires its centrally scheduled native execution before its reported control result is established.

| Inspected artifact | SHA256 |
| --- | --- |
| RAW control source and integrated repository copy, identical | `e326684a7fec00bbcb60401ea07c2fc4576ce1dfd5963ac0adf1c967000ef49d` |
| Integration patch | `6a15de51cd1a4d0cd1c8716e152c8fe8dfe76c37596e2dd296ea316a2d132030` |
| Current integrated `full_q04_audit.rs` | `a08253dbe41a6363fe8915ec00adf4f93c76210a621a9478e297fffc7bf2d262` |

The integration patch adds only a `#[cfg(test)]` child module declaration. The test imports and invokes the actual private native consumer; it does not replace its implementation or alter production acceptance logic.

## Actual source binding

Direct SHA256 reads matched all six constants at `/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_1`:

| File | Actual and pinned SHA256 |
| --- | --- |
| proposal/manifest.json | `f70425bad12c6f9821d18f579cf75c1c1f6c506154e665936b2160356f8bddf1` |
| proposal/mm.json | `045a109d3f1e16d9dcfbc3586c0d5f0b03e106f7b3eed4f3daa11f8fa45c5678` |
| balanced/manifest.json | `1195d0c838de0f19c26c51b1cc97e7f70b66aabb4361379f4dbaa294d80a7e5b` |
| balanced/mm.json | `9db016b97665482c8aa0476ded454a7c76a1833b51b96050af1d75631fc16b40` |
| balanced/update.json | `5bd44c9ed193311079a2d388691c5a25344fd4d8fef38ecff117614bc1dd4c9d` |
| receipt.json | `e8b07f09aaaaa310ff33a2c07b2cc6aef62fb2e43b8abd6e64adab49ac559fc1` |

The retained receipt explicitly identifies `full_q04_epoch_v1`, `long_valley`, update index 1, native epoch 4. Its continuous work demand and capacity are both 40000, the frozen absolute tolerance is 0.000004 persons, and the recorded balanced excess is approximately 3.028688411177427e-12 persons. These are read values, not a new scientific calculation. The control first calls `capacity_consumer` on the complete original inputs before constructing its mutant.

## Mutation reaches real numerical input

The mutation changes exactly two serialized weights in one actual work row of `calendar.destination_choice`. It moves one quarter of a positive donor weight to an already saturated receiver, retains positivity and both nondefault overrides, and requires the continuous person shift to exceed 100 times the existing tolerance. Pair selection uses ordered existing maps and original measured saturation; it does not search acceptance outcomes. This is a change to the native continuous destination-demand input, not only to a receipt or an identity field.

The native `reseal` function updates schedule, static, manifest-to-MM binding, and MM identity. The test serializes and deserializes the mutant and then explicitly passes `identity` and `capacity_only`. The latter verifies that all nonwork fields, physical stocks, and other calendar content remain unchanged after stripping only work choices and derived identities. Original inputs are cloned, never written back.

The same production `work_movement` reconstruction must then confirm unchanged override count, row conservation and total work within the existing tolerance, plus an actual receiver column above stock and positive total excess beyond tolerance. A no-op, irrelevant metadata change, earlier malformed row, or ineffective rounded shift cannot satisfy these requirements and produce a positive control report.

## Exact rejection and claim boundary

The mutant keeps the original numerical capacity policy in the MM sidecar and receipt, while rebuilding the certificate's output identities. This deliberately tests whether the consumer compares that claimed numerical ledger to the changed actual serialized flow. Provenance, identity, complete certificate, sidecar, categorical census, demand, capacity and prior-excess checks precede the expected failure. `expect_err` alone does not count: the returned error must equal **`actual continuous ledger after_excess_persons`** exactly. Any earlier hash/provenance/domain error fails the test instead of satisfying it.

This targets the numerical ledger comparison. It does not claim to reach the later `actual consumed continuous work feasibility/row conservation` predicate, and the report explicitly sets `later_final_feasibility_predicate_claim:false`. It also makes no claim that integer realized trip fates change or that a new physical day was executed. Those limitations correctly match this continuous-capacity control's scope.

The test rechecks all six original hashes after both controls. It creates only a new explicitly named `capacity_actual_control.json` through `create_new`; it persists no mutated scientific input, execution receipt, or rusage record and contains no process launch. The report records compiled consumer/control source hashes and the executing test binary hash. It keeps `scientific_q04_pass:false` and `full_q04_completion:false`.

## Required remaining execution

Run the single explicit ignored test `actual_valley_n1_capacity_valid_and_resealed_overload` with `METROFLOW_Q04_CAPACITY_CONTROL_OUT` set to a fresh report path under the owned C09 output directory. Preserve the test exit, report, source identities and test executable identity. No extra physical simulation or broader audit is warranted by this review.
