# Prospective v2 exact physical-day reuse review

Date: 2026-12-04. Reviewer: donors_vigil_rkte. Scope: the proposed and now source-inspected witness-only execution optimization. This review does not change any source, contract, gate, old result or frozen bundle.

## Decision and evidence class

**Derived / source-inspected: valid with the guards below.** Execute every new slow response, observation-mask update and checkpoint/provenance transition. Reuse only the deterministic physical day when the freshly computed latent rate is bit-identical, requested growth is zero, and actual native input preparation plus complete input/observer identity establishes that the next physical input is unchanged.

This review does not certify a newly compiled binary or a completed physical experiment. No new build, fixture execution or physical day was run for this review. Root owns integrated tests and the prospective v2 authority freeze. The separately changed full_q04_audit.rs awaits its own independent review and is not certified here.

The frozen v1 negative result remains unchanged. In particular, v1 H1's first12 latent-rate updates differ even though their rounded quota and complete physical manifests remain identical; those updates do not satisfy this stricter reuse guard.

## Exact reuse lemma

Let z_n be the complete retained slow checkpoint, including the latent rate, prior requested growth, Params and anchors, stock state/snapshot, both observation masks, declared slow index/time and own-prior source identity. Let D_n be the validated completed physical day. Separate the transition into:

\[
(z_n,D_n)\longmapsto
(r_{n+1},g_{n+1},A_{n+1},\text{new masks})
\]

for the newly executed response calculation, followed by physical-input preparation

\[
I_{n+1}=\mathcal G(z_n,r_{n+1},g_{n+1}).
\]

Here A is the complete current response/provenance record. The physical day is the deterministic partial map

\[
D=\mathcal P(I),
\]

where I contains the complete prepared manifest/MM bytes, native state and snapshot, law/grid/horizon, executable identities, thread setting and every declared observer input. Failed executions are outside the successful reuse domain.

Assume that:

1. The slow response and masks have been freshly calculated from the current validated own-prior checkpoint and completed observation.
2. The job is a witness, g_next=0, and r_next has the same binary64 bits as r_current.
3. Actual input preparation, including transfer_q04, verifies I_next=I_current under complete input identity.
4. The original successful D_current and copied D_next have exact retained source/output identity and authenticated origin-execution provenance.

Then using D_next=D_current instead of rerunning P produces the same physical result as a fresh deterministic run. The new slow checkpoint still records the new index/time, newly computed response/masks and prior-checkpoint identity.

**Proof.** Equal physical inputs imply P(I_next)=P(I_current) by determinism on the complete domain. The already completed successful result is therefore the correct result for the next requested physical input. The slow calculation is not cached: its new state and history are retained. At the next step the same complete checkpoint fields and same physical observation are available as in the uncached calculation. Induction gives equal future retained slow states and observations for every sequence of steps on which the stated guard is applied; steps outside the guard execute the normal physical path. QED.

This is the discrete sufficiency principle of R05 Lemma7. It does not replace the complete slow state by a scalar cost or an integer quota. R06 Theorem4's warning against reusing an adaptive arm after its history changes must be clarified in the prospective v2 authority: the entire slow transition is never cached; only the independently proven equal-input physical day is memoized. This is an explicit prospective execution refinement, not a retroactive reinterpretation of the frozen v1 outcome.

## Required guards and current code mapping

| Guard | Required meaning | Inspected location |
|---|---|---|
| Scope | Witness only; requested growth exactly0 | full_q04::next_epoch |
| Own-prior response | Recompute costs and full response from validated current prior source | full_q04::load_epoch and next_epoch |
| Exact rate | nr.to_bits()==old.cp.latent_rate.to_bits(); no tolerance or rounded-quota substitute | next_epoch exact_day_reuse |
| Genuine prepared input | Run transfer_q04 into a local proposed manifest and compare proposed==old.source.m | next_epoch exact_day_reuse |
| Native state and snapshot | Keep the complete native state/snapshot, Params and bound source configuration unchanged | physical_key and copied-state path |
| Law and execution | Same law, step5, horizon86400, threads1 and engine identity, with envelope/executable binding retained | physical_key; validated envelope; Source::read_spec |
| Observers | Full access, choice, destination, state digest times[0,28800,86400], trip table and trip cells[1586] | physical_key in driver and full_verify |
| Byte identity | Copy manifest/MM/day/access/trips, validate source hashes and retained trip identity | copy_science; Source checks; full_verify::actual_execution |
| Provenance | Original successful process or acyclic reuse-origin chain, no ambiguous direct-plus-reuse record | execution_ref; full_verify::actual_execution |
| New slow state | Fresh response file/receipt, updated masks/index/time, new prior checkpoint binding | next_epoch after physical branch |
| Independence | actual_process=false and not_an_independent_verification_process=true | reuse record and verification consumer |

The candidate-manifest check is necessary. Copying an existing file and showing that the copy equals its source is not evidence that the actual next transition requested that input. The implementation now performs the actual transfer before deciding to copy.

The current physical key explicitly includes state_digest_times_s=[0,28800,86400] in both the driver and verifier. This removes the previously implicit reliance on the fixed day_spec argv for these observer times. All declared observer settings must remain bound if this key is ever generalized.

The inspected current driver emits:

- reuse_reason="same_rate_and_reconstructed_identical_manifest";
- transfer={"unchanged_rate":nr,"population":P,"physical_day_only_reuse":true};
- capacity={"unchanged_feasible_input":true};
- a complete freshly computed response record, independently of whether the physical branch is copied.

The verifier reconstructs the prospective witness manifest before accepting a reuse record and checks the unchanged rate/source/MM and the new transfer/capacity receipt shapes. Its original-execution resolver checks exact source/state/snapshot/Params/trips binding, origin paths and hashes, and rejects cycles.

## Why retaining old MM metadata is legitimate

The physical MM decoder in v1_qim_mm.rs reads manifest_static_identity, rules, nodes, xy, walk, bike, doors, service and optional closures. It does not decode full_q04_response. Its identity is an observation and restart binding, not an input to physical stepping or sampling. v1_qim_engine uses MM identity in canonical/model labels and live checkpoint binding; the full_q04_response payload is not used by the day dynamics.

In the eligible reuse branch the old MM bytes and identity are intentionally preserved. Their metadata records how that original identical physical input was created. The new response decision is recorded separately in the new response.json, receipt and checkpoint chain.

The audit must not demand current-response metadata inside the copied old MM. It must instead verify both facts: the copied MM is exactly the original bound input, and the new response record was independently recomputed from the current causal prior. Outside the eligible reuse branch the existing actual-day path still writes the new MM response metadata and launches the physical day.

This argument applies to the current fixed-witness consumer. A future code path that reads this metadata into dynamics, changes choices/infrastructure, carries a physical clock between representative days, or uses the slow index as an engine input must invalidate or enlarge the key before reuse.

## H0A1 exact fixed-point corollary

The prospective v2 common anchor is the newly measured H0A0 n0 service cost Cstar. H0A1 starts with the same population, choices, physical input and r0. For any valid finite Cstar,

\[
\Phi(C_\star)=r_0/2+r_0/2=r_0,
\qquad
r_{\rm next}=\tfrac12r_0+\tfrac12r_0=r_0.
\]

The implemented logistic argument is exactly zero when the same read-back cost equals the stored anchor. In the admitted normal positive rate domain, half scaling and recombination preserve the exact binary64 r0. The actual transfer-candidate equality is still checked, so the corollary is not used as a substitute for the guard.

Copied physical observations then keep the H0A1 cost equal to the same anchor, giving the fixed point at each subsequent slow update. This can avoid twelve redundant H0A1 physical-day executions while preserving twelve freshly evaluated lagged updates.

An observed adaptive fixed point remains adaptive: service_update_applied=true and the new service-observation mask entry is true when a real observation exists. A zero numerical rate change does not make it a frozen A0 update. A missing observation instead appends false and must not count toward an effective-observation premise.

Reused deterministic observations are not new statistically independent data. The initial-memory coefficient of the declared recurrence remains a conditional algebraic statement; no whole-city convergence or empirical replication claim follows.

## Negative controls and unchanged scientific obligations

The prospective implementation validation should establish at least:

- Same cost but a different retained latent rate does not qualify.
- A one-ULP rate change does not qualify even if all rounded counts are unchanged.
- An unchanged rate with a changed transfer-prepared manifest does not qualify.
- Changed Params, state/snapshot, MM bytes, law/grid, binary or observer settings do not qualify.
- A valid observed fixed point appends true to the adaptive observation mask.
- Missing observation appends false.
- Copied days never increase the independent actual-process count.
- Original and reused source/trip identity failures and origin cycles are rejected.

The v1 native dead-zone check supplies a concrete adverse case: H1 n1..12 has unchanged manifests but changed latent rates, so it remains outside this cache domain.

All induced-actual request/road-offer interactions, waiting relief/rebound inequalities, predeclared late window, refinement gates, restart gates and three-independent-process checks remain unchanged. A reused representative day may supply a correctly bound saved input/result; it cannot masquerade as a new independent execution. This review does not authorize a gate relaxation or a v1 PASS.

## Exact reviewed source identity

Repository: /home/cosmosapjw/metroflow_q04_entry_closure_20261204

Observed HEAD: fa403e0890fd4909a43f50628f8070d21a51fab5 (C04). At review, full_q04.rs was modified and full_verify.rs was untracked. Those files are therefore attributed to their exact working-file SHA256 values, not falsely to the HEAD tree. The eight source/document hashes were checked before and after the bounded code inspection and were unchanged.

| File relative to repository | SHA256 |
|---|---|
| crates/metroflow-rust/src/bin/qim_adaptive_growth/full_q04.rs | 06186427d658d4c852a29981aa198e999788ded1235850006ce2636dd104c294 |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/full_verify.rs | f3400e4668477f1a271180b1b736d01e4ff0d73fa2e486fe5748a14649245d4e |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs | 3df14cba85af95816dfb48e3d89c4e5e4f00348772af42b103820f22c16a88cc |
| crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs | 7b2015bb039e41bea4079c24c1ac58b1b53c3901467cc4cb93f97c6359c2c896 |
| crates/metroflow-rust/src/v1_qim_engine.rs | c65967b398811271eee23733338db5624e65cf184105f89615c5182a113720c1 |
| crates/metroflow-rust/src/v1_qim_mm.rs | eb1790954bde5cd6c2b0285460f1d89e81d4cdd271f8f38a8b3242177cb5fab1 |
| docs/qim/q04_entry_closure/R05.md | 08e3341cd39f5fd3149395a724806fed7fe07039d736bb07d73c6aa45891c181 |
| docs/qim/q04_entry_closure/R06.md | 4545689a3e56a1ce9f2e3956e89680d377a99e9426e85bd3fd6ef389502ea3a0 |

Full-Q04 completion remains false/unestablished at this review. The separate v2 contract/design must be frozen before its outcomes, including the common bottleneck-window change and this precisely scoped reuse clarification.
