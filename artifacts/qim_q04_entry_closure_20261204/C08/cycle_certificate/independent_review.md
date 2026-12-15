# Scoped independent review of the C08 local two-cell certificate

Date: 2026-12-04 UTC. Scope: the retained n8 result, diagnostic source, corrected mathematical note, and the specific native response/transfer/initialization code needed by its proof. No new diagnostic, build, simulation, source edit, or Git action was performed. Concurrent assigned slow-restart execution was preserved and completed separately.

## Inspected identities and result

| Artifact under RAW/cycle_diagnostic_c08 | SHA256 |
| --- | --- |
| cycle_check.rs | `038b5d4857442aa212ccd0f5d4dd60a946dd6c46a33e693e6bbd702a950f7923` |
| MATHEMATICAL_NOTE.md | `64f3b6fc6ab0654f52e17dcf7aa6c9c13f98477379323a4dc0e2a66847ff0859` |
| result_n8.json | `b3e045b745d6748a5b4bd5101f173e382af942dead6c4c78a991bdd549dadbdd` |
| native diagnostic binary | `8824483ce5520bda7ac398f970d94df25dfca32663fb737e8b5e59c646aea915` |
| build_run1.json | `c6762b6fff692b2834db328369661003debf62edd8dc6940970cd4ebf882e352` |

Direct file hashes match the execution record. It records compile and run exit 0 with argument8 and unchanged build inputs. The actual result has `local_physical_input_cycle_certified:true`; all five endpoint checks are true and all four native transfer/reseal reconstructions reproduce the complete opposite-phase manifest and decoded MM input. The native scalar iteration found an exact two-step fixed-bit pair at step20: phase A bits `3fc337e79ea6f90e`, phase B bits `3fc336feb586f9d0`, with quotas15465 and15462.

## Mathematical implication

The corrected note's argument is valid on its stated local domain. With the frozen native target numbers T_A and T_B, alpha=0.5 makes the native update a correctly rounded midpoint. Positive multiplication followed by round() makes the native quota map monotone. Equal endpoint quotas therefore imply a constant quota on each representable interval; midpoint monotonicity extends the checked endpoint inclusions to every represented rate in A and B. This is stronger than observing a few repeated quota values, and does not assume that Q alone is a Markov state.

The native return map is a monotone self-map of a finite ordered set. After the first comparison with its image, its orbit is monotonically nondecreasing or nonincreasing and bounded, so it becomes exactly fixed after finitely many two-steps. Distinct quotas make A and B disjoint and make the resulting one-step rate period exactly2. A finite numerical search limit is not needed for this theorem; the retained step20 witness additionally verifies one exact pair.

## Source-specific factorization and state domain

`transfer.rs::transfer_impl` was inspected directly. At the fixed canonical witness structure, the rate-dependent physical writes are determined by rounded requested quota, its fixed stock cap, and the resulting stationary cohort count: service target, calendar config[1], and home stationary gaps. Profiles, modes and learned choice rows are copied/remapped canonically from the fixed structure. Unrounded rate/continuous-demand values are used in guards and returned diagnostics, not as independent physical writes. The four observed reconstructions have population103000 before/after, zero service cap loss, zero growth row/coarse bounds, and exact opposite-phase full manifests. Consequently the endpoint reconstructions plus this factorization justify constancy throughout each quota interval; endpoint sampling alone would not.

The initial physical state is not silently omitted. Actual execution arguments use a fresh full86400s day, not resume. `v1_qim_engine.rs` builds from the complete manifest, constructs QimEngine::new, initializes the road at time0 with empty event/counter state, then attaches the MM and routing objects. Native `MmIn` decodes precisely the physical fields included by the diagnostic projection; MM identity is retained as provenance, while full_q04_response is not a decoded dynamical field. The diagnostic additionally compares every MM field except those two metadata fields, full manifest equality, complete Params/reference, actual engine hash, law, observation argv, dt5, horizon86400, single thread and replica1. Native Runner clears inherited environment for these children.

The witness producer branch requests zero growth, copies stock state/snapshot, retains fixed choices, and changes the physical calendar through the audited transfer. Thus growing slow-time/epoch counters and observation history do not introduce an unmodelled physical input. They nevertheless remain part of the full slow checkpoint: this certificate is a physical-input projection and a local latent-rate statement, **not a period2 assertion for every checkpoint field**.

## Roundoff and notation

The corrected note correctly separates real affine maps f_A,f_B,g from native rounded maps Fhat_A,Fhat_B,Ghat. The exact real composition is x/4+T_A/4+T_B/2. Native composition includes e_A/2+e_B, not literal affine equality. On the verified output binade [1/8,1/4), spacing is2^-55; exact half-products and one rounded sum give epsilon=2^-56 per midpoint. The two-step defect bound3epsilon/2 yields the geometric error bound with asymptotic radius2epsilon=2^-55 for either phase. Native target bits, rather than ideal real logistic values, define those comparison centers; the note explicitly preserves this distinction. These bounds are explanatory and are not substituted for native endpoint acceptance.

The old preparation README still writes its rounded-map composition as a literal affine expression. This is a documentary notation issue, corrected by MATHEMATICAL_NOTE, rather than a defect in the executed native predicate. Root confirmed that the corrected note governs the C08 public summary and that the old README remains only a historical proposal record. The note's initial pending-execution sentence is likewise historical; build_run1.json and result_n8.json carry the later executed status. No artifact was edited by this review.

## Scientific boundary and disposition

No concrete mathematical or native-input blocker remains within this conditional local claim. `q04_scientific_verdict` remains `NOT_EVALUATED`, `new_physical_processes` is0, and `no_campaign_memoization_authorization` is true. The result expressly retains actual n10/n11/n12, both saved-input grids, exact signs, fates, independent physical repetitions, restart and resource obligations. The producer's same-rate/full-identity reuse guard remains unchanged. This result does not evaluate fine-grid feedback, prove global attraction or a unique equilibrium, close the long-city trajectories, or complete Q04.
