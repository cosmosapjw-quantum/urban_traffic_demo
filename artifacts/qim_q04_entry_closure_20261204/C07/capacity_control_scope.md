# C09: one actual continuous-capacity adverse control

Status: proposed test-only source and unapplied integration patch. Rustfmt completed without diagnostics. No compilation, test, scientific runtime, production edit or Git mutation was performed by this reviewer.

## Exact scope and authority

Fixture: /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/campaign_v2/long_valley/epoch_1. The six actual files (proposal manifest/MM, balanced manifest/MM, balance update and epoch receipt) are individually SHA256-pinned in the source. The original native prefix audit has independently validated this real transition; this control additionally calls the existing capacity consumer directly.

The parent source inspected was full_q04_audit.rs SHA256 9da795b13b5b280bec45a5e7999a0176908b72160ca43058768a532f55e70fc1. The production consumer is capacity_consumer, with work_input/work_movement, identity, reseal and capacity_only reused directly. There is no duplicated capacity algorithm and no new acceptance tolerance.

## One valid control and one actual overloaded input

1. Read the six pinned original files using the production strict native reader. Invoke capacity_consumer on the exact retained inputs and certificate; require acceptance.
2. Select the lexicographically first home/donor/receiver tuple among positive nondefault serialized work weights whose receiver is already saturated in the native valid ledger. Replace the donor weight by three quarters and add the removed quarter to the receiver. Require both remain positive nondefault overrides and the change exceeds 100 times the existing capacity tolerance in continuous persons.
3. Change only those two calendar.destination_choice weights. The weights are in the balanced manifest; the MM sidecar carries the corresponding identities and capacity certificate. Use the real reseal function and bind every new output identity in the update certificate. Roundtrip the changed manifest/MM through native JSON bytes in memory.
4. Reuse native identity and capacity_only. Reuse work_movement to require unchanged support count, row conservation and total work under the original tolerance, plus actual receiver overload and total continuous excess above that tolerance.
5. Call the same unchanged capacity_consumer. The exact required rejection is "actual continuous ledger after_excess_persons". Any other error fails the control. This proves the numerical reconstruction was reached; a stale hash/shape/certificate-identity rejection cannot count.
6. Recheck every original file hash. Write one new ordinary capacity_actual_control.json only after both controls succeed. No mutated scientific input, execution receipt, resource record or physical output is persisted.

In the real-valued row formula, q_hj = [D P_h/(P J)] w_hj. Moving delta between two positive weights preserves the row sum and total work. A saturated receiver gains [D P_h/(P J)] delta. The predeclared mutation separation exceeds 100 tau, whereas the original receiver differs from stock by at most tau. The native serialized-ledger guards check the realized floating-point row residual and overload, rather than claiming exact floating-point arithmetic.

This is a real physical-input capacity violation control, not only a certificate-column mismatch. The retained policy continues to claim the original near-zero excess; independently recomputing the changed serialized flow detects the excess. The rejection happens at the earlier numerical excess comparison. It does not claim that execution reached the later final-feasibility branch.

## Proposed tiny integration, after root authorization

Copy full_q04_capacity_actual_controls.rs next to the parent under:
crates/metroflow-rust/src/bin/qim_adaptive_growth/

Apply the supplied capacity_actual_integration.patch to the inspected parent. It only adds:

~~~rust
#[cfg(test)]
#[path = "full_q04_capacity_actual_controls.rs"]
mod actual_capacity_controls;
~~~

The entire module is absent from release builds. No native CLI or scientific gate changes.

Use root's central target/build strategy. The explicit scoped entry is:

~~~bash
METROFLOW_Q04_CAPACITY_CONTROL_OUT=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/C09_impl/capacity_actual_control.json \
cargo test --manifest-path /home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/Cargo.toml \
  --bin metroflow-qim-luti \
  adaptive_growth::full_q04::audit::actual_capacity_controls::actual_valley_n1_capacity_valid_and_resealed_overload \
  -- --exact --ignored --nocapture
~~~

Run once after integration. Missing actual pins, wrong fixture, no usable mutation, wrong rejection stage or changed originals must fail; they are not skips. The output uses create_new and refuses replacement. Capture the test log/exit as ordinary log/exit files, without .execution.json or .rusage filenames. The report binds actual source hashes and the test executable, and declares new_physical_processes=0, scientific_q04_pass=false and full_q04_completion=false.

## Existing numeric controls: no duplicate matrix

Inspected full_entry.rs SHA256 34558d1c0302a5778e9ec2f64c39321bdb2d69885afa8a28018d4a48c6f76a34. numeric_controls already invokes the actual exact-refinement/gain/qualification consumers at the one-second, 2-percent, curve, gain, tie and empty-summary boundaries, including one-ULP outside cases. The original prerequisite performs actual-data refinement through that same function.

Inspected full_verify.rs SHA256 27b242cb60c98aa417afde59b366505de28c8ecdb4e82ab47259d01dbda61fca. exact_effects_resolve_cancellation_and_do_not_include_hold, effect_zero_and_equality_boundaries_fail_the_frozen_strict_signs, malformed_or_duplicate_purpose_rows_do_not_become_service_evidence, and original_refinement_boundary_is_inclusive_and_empty_outward_fails already cover the actual numeric consumers. The central C06 run retained their successful results.

No additional generic refinement/effect test matrix is proposed. Actual effects wiring is exercised by the saved raw consumer when the completed witness data are available, including the planned C05 null-reference RED versus corrected-consumer control. A further retained-data wrapper is justified only if that actual consumer path remains unexercised. Root separately owns wrong-subject receipt mutations; this patch does not duplicate them.
