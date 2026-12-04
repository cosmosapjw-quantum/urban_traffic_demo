# C09 — Independent code/evidence closure

Primary verdict from /root/code_review: **ACCEPT for the reviewed scope.** Both material findings against C06 are closed in the repaired source; no remaining material blocker was found in the reviewed code or final C07/C08 evidence. This records that independent review; it is not a claim of Q04 completion or release readiness.

The reviewer began from fresh context, read immutable revisions, performed one bounded pass, independently reproduced the pre-repair integer-time failures, and then closed only the two changed surfaces and the final evidence packet. No reviewer source edits, builds, pushes, backup mutations or recursive review agents occurred.

## Exact identities

- Initial reviewed source: c7737a13fe6e3a6a6114b72783d4e954ea769286.
- Original baseline: 0d763a37be550c6f95e925e6833cb63d63237301.
- Repaired source: f41dbf39184497cb2d4394a67e5502f4c2f743a9.
- Evidence commit: ec3c2c655824e194a78e95d5765545dea90222a0; tree bb17d8308a7ca47e7dccd39c3896997b087f48cf.
- Repair patch SHA256:22dee8b3d961d8c7781119481477dbb6d5bd5f842412e350cc92852d07d9297b.
- Snapshot SHA256:a4080e9acbe31f2518825ef70417c4a9d8ab18f6f71313461a65129e798502ee.
- Observer SHA256:2731c843e6d479d5c5c9115ccdfba296a83a2005fc79e45c2e7a421eaf0cf89e.
- Final engine SHA256:c304515ccbffd80239670afb349aa81dab3b5ee959eac05eb189136d89b9c004.
- Final observer binary SHA256:6dff850c266744a310bca3ccc241ee292b31d1f8c580e67b24ca4c60d42767e5.
- Harness SHA256:b32c2d767c577c05a1f9361340e161033acb912c7dd7f652daaf82d8cf32bf2a.
- Preserved Python oracle SHA256:ee3bb8394773d557ab91e4d96d397bbb0c62bd5e1012fa53ef6c0130bcca6efa.

Reviewer independently matched both changed-source hashes and patch hash. Scientific code/Cargo.lock do not differ between C07 and C08.

## Findings and closure

### F1 — Integer JSON timestamps could yield a false scientific PASS

Initial severity high; BLOCK_NOW for accepted-input compatibility. Initial Event/Case f64 decoding occurred before input validation, losing Python integer subtraction semantics.

Reviewer independently reproduced:
- integer times9007199254740993,9007199254740994;rate0.5: Python violation1/worst0.5; initial native zero violations/false PASS.
- integer times9007199254740992,9007199254740993;rate1.0: Python zero violations; initial native violation1/worst1.0.

Both accelerated and native reference paths had the defect. The mathematical certification bound was not the cause.

Disposition CLOSED: lexical integer checks before Value parsing, then finite floating-token requirements for every consumed physical scalar, with explicit rejection of ordinary/oversized integer physical tokens and integer spelling-0. Typed footprints and integer IDs/indices remain separate. This narrows the supported domain explicitly; it does not implement arbitrary Python bigint semantics. Old false verdicts are preserved. Four examples in two native modes now return2.

### F2 — Retained workspace could solely own an excluded historical route payload

Initial severity medium, material blocker for the retention-ownership claim. Initial owned_capacity_bytes excluded extra_routes as shared, while retained Arcs and later Arc::make_mut could leave the workspace sole owner of old routes and force avoidable COW.

Disposition CLOSED: detach routes to one fixed empty singleton before retaining the private buffer; exhaustive refresh reacquires current routes before kernel use. Regression tests cover accepted/rejected and serial/parallel cases, committed strong-count restoration, unchanged allocation under later make_mut, release of sole-owned large history and exact refresh. The fixed singleton is explicitly outside the private-backing cap.

## Other reviewed conclusions

The current state/cell refresh is exhaustive; logical sequences are independent of addresses/ring splits. Accepted previews swap into committed state; rejected previews retain original prefix semantics. Outward capacity bands, strict Fenwick query, inserted-prefix enumeration, canonical zero and direct fallback match R05_NUMERICS. Conservative worst-value rescanning is fully charged. CPython typed footprints and deterministic case reduction agree within the declared domain. Canonical Python entry only discovers/execs native code.

The comparator preserves numeric types and f64 bits with float_roundtrip; only named execution metadata is excluded. Native execution pins inputs/executable before and after runs, uses explicit environment/limits and preserves failures. Address-space limits are distinguished from total RSS.

## Evidence independently checked by reviewer

- Repaired snapshot7passed; four-worker accepted/rejected/restart1passed; observer8passed.
- Independent159case/39,758event parity in three native modes;10explicit malformed exits plus8integer-domain CLI error checks.
- Explicit warmed16-copy allocator test: reuse/parallel0allocation/reallocation calls.
- C05 full232,616leaves and access400,338leaves exact.
-22,163,878Bcheckpoint streamed byte equality, SHAbd3dd93f0a10ecf7d569e2cb69d5e24d1ab140601dc06d0bbce0e589ea262d09.
-C05 and repaired resume767leaves each exact.
-Canonical86400s state25,221,246B, SHA542d8e14b585579135aa3cf06f253000c7c4d7cd60edc8dac9edc71fff85c345 in predecessor/C05/repaired resume.
-Three matched pairs and four-worker continuation746leaves each exact.
-All16C08 run receipts have successful exits, matching before/after pins, intended binaries and7200s/8GiB address-space limits.
-Reviewer checked comparison raw-file SHA references and independently recomputed paired ratio median0.9290920857172786.
-Four-worker68.185206146s versus serial reuse median65.196821487s supports retaining serial default.
-Assembly hash and22movups instructions match the narrowly scoped copy-codegen claim.

C05 full-from-zero and repaired checkpoint continuation are correctly distinguished. No whole-day repaired-binary run is falsely attributed. Short observer measurements acknowledge certified serial being slightly slower than direct native on the small inputs.

## Limits on inference, not remaining repair blockers

Preview proof is conditional on deterministic content-based kernel behavior and successful allocation. Finite runs do not prove every trajectory. Observer compatibility covers the explicit numeric schema. Capacity checking still has quadratic worst cases and separate signal/storage costs.64MiBbounds private retained backing after detachment, not active growth/fragmentation/RSS. Three pairs and short observer samples are descriptive. Whole-grid invariance, long LUTI/induced-demand convergence, whole-Q04 and release readiness are not established.

Reviewer conclusion: no further correction or rerun is required by this bounded review before C09 recording and the authorized C10 handoff.

skill_context_used: PhysMath Research Loop1.3.0 SKILL.md, POLICY_INTEGRATION.md, CODING_LOOP.md C09, SUBAGENT_MODE.md.
