# Independent C9–C10 audit: Q03 causal joint-choice closure

Date: 2026-12-03
Reviewer: /root/coding_audit, fresh-context independent code/science reviewer
Verdict: Looks good — PASS_SCOPED
open_blockers: 0
repair_rounds: 0
Blocking relevance: no current-task BLOCK_NOW finding.

## Audited object and provenance

Repository /home/cosmosapjw/metroflow_q03_closure_20261203, branch research/q03-closure-20261203.
Final reviewed commit: c2a0aca00e1568cf4b85303d49cbdaca28e76a83.
Baseline: 9cb46ea22495218a9bef1867e6d33eedd0ff3480.
Frozen scientific run source: 9dbf5fbb3ef5a8ea59e7737ff61dd4e96fa25696.
Final native admission implementation: 1dd980dc080c49155debef86ccc22f250291019b.

The nine production source files listed in artifacts/qim_q03_closure_20261203/source_inventory.json were read or traced and their actual current SHA256 values were independently compared to the inventory. Every file matched.
Source-inventory SHA256: 2eed2e0b6681567eccfe57b2e67bc1b394e6211369f5755f0559ae129ae8a90b.
Actual campaign SHA256: 90f638d8d82865d121b3512cb3f052085244b36c4ee192a2c0ca8dde037c1bde.
Executed PLAN 1.1 SHA256: f05bdaf6cba62f4449d213692b5fd6a00f9009c93a003f89b10dbf0e576d9193.

Frozen engine SHA256: 603cfce15997f60c01e3d6c25c6801e397af23e29340dc5495ef769133b197c9.
Frozen joint updater SHA256: 3f35710f8e445e870dc3b55584c2d29ff9efcf44a9441a3dcd7d44e3d32141c7.
Executed campaign controller SHA256: f7b42a6a343df382c1f822ebc3255cd5425257cf1fbb4cacb2bc23af22b54195.
Separately rebuilt final metadata/controller SHA256 observed: 7bc14f9c657e1f3bb6abdf5a0dc7fcd2b4f76f810e78b440fae1b41612561731.

Authority read: AGENTS.md, docs/qim/PLAN.json and RESEARCH_SSOT_KO.md at the executed 1.1 contract; R01/R04/R05/R09/R10, C01–C08 and C10; the retained exact Fraction and Wolfram evidence and oracle sources. The review applies PhysMath 1.3.0 C9/C10 and POLICY_INTEGRATION plus Keystone change-review. The final conclusion is based on source and actual files, not the author's status labels.

## Scope and decisive evidence

### Common-day factor semantics and input preservation

metroflow-qim-mode-next.rs:291–379 checks prior manifest/calendar/static seals, city and sidecar identity, complete 86400-second day, access/day law binding, exact observer agreement, modal census and purpose-wise requested/completed/cost sums. All three kernels consume the same prior observation. Destination modifies destination_choice; departure modifies the profile list and target outward-profile index; mode modifies shares. Reading the called time/destination kernels confirms that this order does not feed a newly changed factor into another factor's observation or prior.

qim_joint_choice/mod.rs:30–97 enforces duplicate-free purpose OD observations, finite costs, count/cost consistency, per-purpose cross-observer equality and complete fate closure. Unmeasured available alternatives retain their prior mass; zero completed requests carry the declared failure cost, whereas missing observation is a separate condition. A positive unavailable declared mode is rejected in joint preparation.

qim_joint_choice/certificate.rs:55–101 and 322–338 permit only the declared factor fields and derived identities to change. Mode metadata is preserved and profiles are append-only. The actual source and output manifests and sidecars were independently compared for all nine epochs. Original initial inputs were compared directly against all twelve original work-balance files: exact SHA256 equality in every case.

The consumption path was followed beyond the diff through v1_calendar.rs::choice_index/visit_factorized/FactorizedDeclaration::compile and v1_qim_engine.rs::run_qim_native. The actual native calendar uses the revised destination weights, mode shares and profiles, retaining the outward/paired-return person mass and allowing vehicle totals to change with mode occupancy.

### Finite theorem-to-code correspondence

The R05 statements have the needed finite-support and frozen-observation qualifications. Partial-support tilting preserves normalization and positive prior support; common-prior factor actions commute. Full-simplex Gibbs optimality is explicitly restricted to full observed support and additive fixed costs. The retained 36/1225 counterexample correctly prevents an inference of nonlinear realized-cost descent.

The sparse certificate sums the union of nondefault destinations plus the unchanged complement and integrates the common old/new time partition, including zero-mass gaps. The mode/target metadata checks make the cell pairing well defined. The full positive-support zero-complement branch is handled explicitly. The distinct dense oracle enumerates all positive destination cells and uses independent interval-overlap integration with a 64-bit-significand long-double type. Its 27 retained comparisons are bound to the actual manifests, native output, script and campaign; maximum reported discrepancy is 2.2062836583722211792e-16 against the fixed 5e-12 criterion.

The reused work-capacity projector removes only positive deviations from the stock-proportional baseline and refills available column slack. Its serialized weights are rechecked. q03_campaign.rs::capacity_only, capacity_binding and composition_certificate preserve nonwork factors and verify L1=2T and TV(Z,Q)=T/A with the declared numerical tolerances. An independent audit recomputed the before/after work columns and moved mass from actual serialized weights for every epoch. The largest independently recomputed column excess was 1.4645173962435365e-11 persons and the largest row residual 4.6466301917291726e-12 persons, below the unchanged work-mass tolerances.

These findings establish the stated finite admissibility and measured finite execution. They do not establish calibrated preferences, global optimization, asymptotic equilibrium, individual integer job-capacity feasibility or long-term LUTI stability. C10 records these as unresolved and keeps Q04/Q05 separate.

### Actual causal campaign and supplied-input acceptance

For all three cities and all three epochs, the raw-file audit verifies prior/next manifest, sidecar, day and access hashes against the actual files; all nested factor policies reference the common prior source. The following day consumes the capacity-restored manifest. Fixed people/purpose masses, network/stock fields and supply are preserved. All fate counts close, unsupported/unfinished/stranded outward requests are zero, and realized integer requested counts stay within the existing ±1 envelope.

The final adapted candidate is copied byte-identically to acceptance dt5. The dt10/dt2.5 declarations differ only in step and the resulting static/sidecar identities. All nine final full repeats have equal physical fields, state digests and exact access bytes. The final observed adaptive day and the unobserved acceptance replay also have equal physical fields and state digests.

The audit independently recalculates both refinement pairs from raw means and hourly sinks, retaining max(1 second, 0.02 times finer mean), the 0.02 curve threshold and each final candidate's full-day vehicle denominator. River/Valley use 28800 seconds and Coastal 43200 seconds. It hashes the actual saved checkpoint bytes and checks the new-process resume source, final state and physical fields against the uninterrupted run.

| Case | Adaptive days | Final full repeats | Max mean error / fixed tolerance | Max curve fraction | Fresh-process restart |
|---|---:|---:|---:|---:|---|
| River | 3 | 3 | 0.01559003463293301 | 0.00013070430950780492 | exact matched state/fields |
| Coastal | 3 | 3 | 0.003992875127080027 | 0.00010484927916120576 | exact matched state/fields |
| Valley | 3 | 3 | 0.05060880356254994 | 0.0001287817248826105 | exact matched state/fields |

All 90 measured child processes have successful exits and matching raw rusage/execution records, pinned executable hashes, one thread and the 7200-second/8-GiB RSS/8-GiB address-space controls. Maximum external wall was 104.863437707 seconds; maximum RSS was 3385819136 bytes. These are actual workload measurements on the retained host, not a general speedup claim.

### Native evidence admission and C10

The final qim_plan.rs/q03_gate.rs source was independently reviewed, including its callers and retained acceptance validator. It preserves Coastal's revised horizon and all historical/numerical/resource fields. Exact prior-plan comparison permits only the 1.2 version, Q03 scoped status and the named evidence descriptors; Q04/Q05 and historical failure records are preserved.

The gate binds the nine-step causal chain, final supplied input, existing full/refinement/restart conjunction, all 27 dense comparisons, factor parity, current source inventory and audit descriptors. Source-file and evidence-byte changes are rejected. The new tests exercise wrong prior day/order, partial acceptance, missing/duplicate/foreign dense inputs, changed evidence bytes, unapproved historical/node changes and the actual campaign/factor records.

C10 was read at the final reviewed commit and its source/evidence identities were checked. It accurately distinguishes this completed code/science review from the subsequent whole PLAN 1.2 admission execution. That whole-gate execution is intentionally NOT_RUN at this audit boundary because its descriptor will refer to this final report. It is the immediate authorized integration action, not a new scientific prerequisite or a reason to repeat the unchanged campaign.

## Validation actually performed by this reviewer

- Direct execution of the recorded release updater test binary: 15 passed, 0 failed.
- Direct execution of the earlier control test binary for the scientific campaign code: 23 passed, 0 failed.
- After final gate-source formatting/build: five new q03_gate tests and one Coastal 1.2 horizon regression independently executed: 6 passed, 0 failed. The parent's final 29-test control log and release build log were inspected.
- Actual Valley positive CLI control plus six adversarial input probes: valid input succeeds; missing hour observer, zero-completed positive cost, zero-request OD row, purpose-wise balanced substitution, invalid stranded subset and null mean for positive completions all fail before output directory creation. Probe inputs and the positive-control output remain at /tmp/q03-audit-negative-wk69dmea; observed exits/errors are retained in this review's tool log. These probes did not modify the repository or frozen inputs.
- Complete independent raw-file audit across all three cities, including recomputed work capacity/L1, actual source chain, adapted-input equality, replay, numerical thresholds, checkpoint state and all process resources.
- Independently hashed all original/copied inputs, source inventory entries, frozen executables, actual campaign and its committed copy; inspected the executed oracle source and bound result files.

The full workspace suite was not run. No long simulation campaign was rerun by this reviewer. The selected scientific evidence and changed execution/admission paths are sufficient for this scoped verdict.

## Findings

P0: None.
P1: None.
P2: None requiring a current-scope correction.
P3: None.
Nitpicks: None.
Open current-task blockers: 0.
New tests required to close this scope: none beyond the already executed tests and the immediate whole-gate integration run described below.

The coding review required zero substantive repair rounds. The earlier one-round theory correction is a separately recorded event; it is not reclassified as a coding defect or silently discarded.

## Preserved independent evidence

Raw root: /home/cosmosapjw/metroflow_q03_closure_raw_20261203.

- C09_independent_raw_audit.py, SHA256 4f8fd100ec60bc47bccbd7a48be341a179e7a99ff0c64e40a27455ee13ffd55b.
- C09_independent_raw_audit.json, SHA256 b6bf8ed79b13183095b1548102a04034ea214ca199c3c3043d737227d49342d8.
- C09_independent_gate_tests.log.
- This CODING_AUDIT.md.

Read-only confirmation: no repository source, authority, scientific input, frozen executable or campaign output was modified by this reviewer. Only /tmp diagnostic artifacts and the parent-requested raw audit files were written.

## Handoff and checkpoint

Keystone Review Gate: PASS for the source-bound implementation/science scope above.
Keystone checkpoint: change-review -> parent final evidence integration.
Completed: source review, finite theorem-to-code map, actual three-city scientific/numerical/resource evidence, selected regressions and C10 handoff consistency.
Blocked by: none.
Next check: assemble Q03_GATE.json with this report and the exact source inventory, apply only the declared PLAN 1.2 promotion, and execute the final native whole-plan validator. Record its actual receipt separately.
Action: continue now.
Next / upcoming task: parent executes evidence-bound PLAN 1.2 validation, then the already authorized final preservation/delivery workflow.
Main/release approval is unchanged. No new global-convergence or calibration gate is introduced.

## Final native worker/SIMD provenance readback

A narrow final check verified that the joint updater calls the nested destination kernel, whose actual source selects METROFLOW_QIM_DEST_BLEND=avx with CPU feature detection, invokes blend_avx and dispatches rows through Rayon par_iter. The provisional concern that the variables selected no actual implementation path was withdrawn after this source readback; it is not a confirmed finding or a repair round.

The parent executed six fresh processes over the same three city inputs: scalar with one Rayon worker and AVX with four workers. This reviewer then read the exact script and result receipt, checked their hashes and the frozen updater hash, and independently compared all nine cross-worker file pairs plus all nine canonical-output pairs. Every comparison is byte-identical. These results confirm output parity for the actual exercised destination backend and worker settings; they do not establish a speedup or parallelize every joint factor.

Retained script: joint_worker_parity.sh, SHA256 858b6b4a20e2f564a7f1b94eedb6ed0009f55b1c776c5386dd6872523daf0292.
Retained result: C09_native_worker_parity.json, SHA256 11390f6384fa3228f5d385d603f6d1bfc94704ae2e3204df47b310300a9df4ab.
Verdict remains Looks good — PASS_SCOPED; open_blockers 0; coding repair_rounds 0.
