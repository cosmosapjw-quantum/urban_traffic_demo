# R6 — independent source and proof review

Reviewer: native child `/root/service_proof_review`. Scope: this E1 fixed-lattice shortening and full K06 archival-audit migration, not the preceding E8 service-cache cycle. Reviewed HEAD `571dc4989f7dc6d6771a0590a1a414f1bb104aca`, baseline `917250eddca6b6fd99abd7625e609525dabaed86`.

Disposition: **PROOFS ACCEPTED WITH EXPLICIT IMPLEMENTATION OBLIGATIONS; no blocking mathematical defect found.** This is a source-based mathematical review. No new scientific computation, build, test, benchmark, production edit, commit or push was performed by the reviewer. Only this authorized review artifact was written.

## E1 findings

1. **Fixed-flag original flow.** The speed-box inward conditions are correct. With v<=4 and W>=0 the -4 acceleration cap is inactive; for h>=0, a<=h/4-v in the normalized SI convention. Consequently Y'=r'-v-2a>=r'-Y/2. The min obstacle is nondecreasing and differentiable almost everywhere. The h<0 branch gives Y'=r'+v>=0. The invariant statement applies to the real original flow while topology/flags remain fixed; numerical commit validation and topology transitions remain separate obligations.
2. **Whole-trial restriction.** The displacement and velocity enclosures bound the original solution independently of the Taylor approximation. Restricting a valid real certificate is valid. Rebuilding each smaller certificate does not require floating certificate success to be monotone in duration. The selected Flow/None and selected full duration must remain fixed throughout event localization.
3. **Step bound.** For a non-event-shortened commit, the selected full endpoint is a distinct point of the finest global Delta lattice. Event-localized commits may be off that lattice and are counted separately. Physical event predicates in midpoint.rs::event correspond to flags set by commit; at most3N commits can first set front/clear/done. A receiving-only event with no intervening disabling boundary is followed immediately by a grant in a successful run: token remains free, the same pending head is still present, receiving uses the same committed positions, and grant examines all eligible lane heads. Thus at mostN such commits charge distinct grants. Case::allows has exactly one finite disabling boundary, reopening12s;8s and35s enable movement. One horizon exception suffices. Therefore H*d*2^B+4N+D_close+1 is a valid upper bound under the stated success/predicate-consistency domain; the registered maximum is2457634. Floating global event monotonicity is not needed for this count.
4. **Wording clarification.** R4's 'every chosen endpoint' means the selected full trial horizon or a non-event-shortened endpoint, not every event-localized commit. R5 already distinguishes them. Preserve that distinction in code and R7 assertions.
5. **Accuracy.** The affine Taylor majorant uses normalized ||A||<=1.5 and ||f0||<=4 correctly. It is a local real-arithmetic tail, not a bound on accumulated rounding/fallback/event errors. The root-time estimate needs a uniform position error and positive speed in a neighborhood containing both roots. Adjacent floating brackets do not prove absence of an earlier crossing. The atomic CDF argument is correct for equal source count and unchanged censor treatment; it does not imply project impossibility.

## K06 findings

6. **Streaming fold.** The induction matches the archived loop: zero q skips without changing nxt, each nonzero cohort uses id=nxt+1 followed by nxt+=3, stationary offsets occur at home boundaries, original direct-slot selection examines every cohort, and selected cohorts retain original order. Exact integer sums commute, but no filter may change sparse-ID advancement. The source count153036 and selected count36 are pinned finite assertions to verify, not substitutes for iterator inspection.
7. **SIMD and parallelism.** AVX2 low32-by-low32 unsigned products are exact in64 bits for the stated operands. Both operands need range checks; wider values and tail lanes use checked scalar arithmetic. SIMD lane processing must preserve destination order before zero filtering/ID updates. Indexed independent-arm collection preserves arm order provided arm code has no shared mutable scientific state; within-arm allocation and fleet order remain serial.
8. **Decimal domain.** floor(C*10^(e+3)) is the correct nonnegative exact-decimal grams map. It equals the archived computation only after binding how `json.loads` then Python `str(kg)` supplies the Decimal input. General raw JSON spelling and binary64-to-string equivalence is not proved. The stated pinned-domain restriction and fresh equality of all234 cargo values are required implementation evidence. Powers, coefficients, sign and overflow need explicit rejection.
9. **Route-cost interval domain.** Outward next_down/next_up addition encloses the exact sum of represented finite binary64 costs. Upper<=ride and lower>ride classify that exact sum. This does not by itself prove equality with every possible compensated floating summation algorithm. The separate promised fresh-Python comparison of every relevant threshold decision and selected path, with ambiguity/margin evidence, remains necessary for the pinned audit. Straddling intervals must not be silently rounded into acceptance.
10. **Registry identity.** Exact registry hashing needs declared field order, array order and matching string/integer/boolean JSON serialization on the pinned domain. Semantic JSON equality alone is insufficient. Actual byte/digest parity must be checked; no production Registry serializer may serve as the independent reference.
11. **Conditional witness scope.** The archived checks reconstruct directed paths, transfers, exact allocation cuts, cargo conservation and fleet chronology. The resulting certificate is conditional on the declared delay input; it cannot establish actual road completion. Keeping actual_completed_trip_q and actual_cargo_delivered_g at0 is correct. Six-arm/group/cargo cardinality and exact expected names/content should be checked before zip-like traversals so corruption cannot truncate coverage.

## Remaining concrete obligations

- R7: execute the bounded integer clock/event-count and independent audit-formula checks; distinguish returned CAS residual/tail results from any wrapper warnings.
- C5/C6: checked registered d/B domain; next global boundary, not rehalving a residual; freeze chosen trial family; strict positive tick advance; runtime step bound; old B0 replay; original physical/rank/bracket validation.
- C7/C8: sampled fallback diagnostics, registered probe then finite matrix; retain original raw CDF/rank gates and evidence for failures. Count/rank agreement alone does not verify a global hybrid trajectory.
- Full K06 migration: inspect all original195-line assertions against new code, compare fresh archived oracle output semantically, compare native scalar/auto/workers bytes, preserve source pins, and run substantive rehashed corruption tests for mass/transfer/path/fleet/digest plus cardinality and decimal/clock boundaries.
- Performance remains empirical. No speedup, E1 completion, E8 repair or release readiness is established by this review.

## Reviewed identities (SHA-256)

|Path|SHA-256|
|---|---|
|artifacts/akm4_e1_fallback_native_20261201/R3.md|a0716692025ab96c213e102e85800647317c4758043288cd3a2fea13f3102cc4|
|artifacts/akm4_e1_fallback_native_20261201/R4.md|2603d631d57a037f9f18e5a9ecdba47a9e1d54b06e12ae1d2be2530372d2b63e|
|artifacts/akm4_e1_fallback_native_20261201/R5.md|d9748313f583030095a829e5f14ebb0a00da8aa1a1414abe87dfd3ed45755a8d|
|crates/metroflow-headless/src/akm4_footprint.rs|7cd5905ba7673e48634a414cac31aa80bc5e482fc6e647cbceeb1a2cff3b0f3f|
|crates/metroflow-headless/src/akm4_footprint/midpoint.rs|7e1651c23fcbdd0003590f158680decb2fe0c0cea98d602701d4ab2ac968eaca|
|crates/metroflow-headless/src/akm4_footprint/midpoint/affine.rs|88d2aaf0f9fdbd9f99a9031eadff7a546784f703e7567aa0e06b9b536005c183|
|artifacts/akm3_k06_timetable_20261129/C09_independent.py|a902aec0a1b43cef36d5bcd064525309e9aead35d7546abe3e38f9dca26d3526|

skill_context_used: previously read and retained PhysMath Research Loop1.3.0 SKILL.md, POLICY_INTEGRATION.md and THEORY_LOOP.md R6; applied actual-source review, typed identity, one bounded review, constructive scope-limited findings, no recursive reviewer tree. Original equations, numerical evidence and implementation verification remain separate.
