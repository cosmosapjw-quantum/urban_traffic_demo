# Repair5 — persistent service epochs across inert cuts

Status at this source checkpoint: derived conditional contract and native pre-change counterexample; integration verification is recorded below when executed. This is the fifth and last substantive coding repair/research round. R01 acceptance thresholds are unchanged.

## Actual counterexample and failure class

The native Rust road fixture `nodewait_inert_cut_must_not_flip_downstream_start_speed` failed its physical-readiness assertion (exit101) before this repair. It uses an admissible prescribed initial service obligation D0=1 vehicle on a two-cell point queue, fixed geometry and unchanged control. It does not claim that its entire prescribed prehistory was generated from a blank city.

In seconds and vehicles/second, set T=24008.433656517882, r=0.9452214196324349, and inert reporting cut U=24008.75. A single interval represents completion as S=24009.49160969079093775; subtracting the service before U and re-anchoring the residual represents S'=24009.49160969078729977. They differ by one binary64 ULP (2^-38 s). Choose the current head's ready time as S'-2, with enter=ready-10 for 100 m at 10 m/s. The unchanged downstream rule sees wait>2 s in the first execution and wait=2 s in the partitioned execution. Its next-cell target times differ by 2.894317148377013 s.

This is an implementation-verified physical noncommutation caused by numerical re-anchoring and a discontinuous kinematic branch. It is not merely unequal accumulation bytes. It does not prove that this mechanism explains every city gain failure.

The source was restored byte-for-byte after the pre-change test-only probe. Raw fixture SHA256:
`491be6757f6634cd843c9f5bcb223f645bb03fa393a24f4cc4f5d86e9241a19e`.
The assertion log, scalar Rust corroboration, source-before and restored-source receipts remain preserved in the raw archive.

## Definition and conditional theorem

An active service epoch is the tuple E=(tau,D,r,S), where tau is its represented start time in seconds, D>0 is service obligation in vehicles, and r>=0 is the represented service rate in vehicles/second. For r>0, S is formed once from the specified binary64 operation sequence for tau+D/r and stored. For r=0, the epoch is paused; the finite placeholder S=tau is not a completion deadline. None means no outstanding obligation. An epoch persists while the obligation and the exact rate bits remain the same. A new obligation or a genuine rate change establishes a new epoch. Diagnostics may expose a current residual, but active status and service completion cannot be inferred from a rounded cached residual alone.

**Theorem (fixed-epoch cut invariance).** Suppose two executions start with identical active epoch bits E and use the same represented probe times and unchanged positive rate bits until completion. If an inserted cut neither alters E nor reconstructs S, then the predicate S<=t and the first eligible physical completion instant S are identical in the two executions. If the deterministic downstream transition also receives identical other inputs and state, its decision made from that instant is identical.

**Proof.** At the initial cut the stored tuple is identical. Every inserted cut preserves it by hypothesis. Induction over any finite number of cuts therefore leaves identical S bits. The same represented comparison S<=t returns the same Boolean in both executions. A physical transition reads that stored S, so it receives the same time bits. A deterministic downstream rule on identical state and identical time consequently returns the same result. In particular, an arbitrary number of inert cuts cannot move the demonstrated wait comparison across 2 s. This proof concerns the stored completion event, not bitwise equality of separately accumulated occupation sums.

At an actual rate change, both histories must reach the same physical transition and compute the new obligation with the same operation order from the same epoch. Under that additional hypothesis, the new epoch bits agree and the induction continues. A pause preserves a positive outstanding obligation and cannot complete by reading its placeholder S; resumption is a genuine rate change. Checkpoint encode/decode must preserve the epoch bits, making a save/restart an inert boundary for this argument.

**Conditional extension to a full trace.** The same induction extends over a locally finite physical event history only if all other transition inputs and ordering decisions are also invariant under inert cuts, the feedback interface is complete and causal, ties are deterministic, and zero-time closure terminates. These premises are not established for every city branch merely by adding epochs. In particular, horizon-dependent receiving budgets, changing allocation rates, other rounded inequalities and kinematic discontinuities need their own argument or empirical gate. No unconditional binary64 whole-city partition theorem or continuum convergence theorem is asserted.

## Computational contract and cost

The new law is explicitly selected as `clock=anchors`, implies the chronological event driver, and requires exact identity tokens `+source-causal-v1`, `+clock-events-v1`, and `+clock-anchors-v1`. The canonical option follows `transfers=live` and precedes the multimodal binding. The existing causal slab and `clock=events` variants remain available with their earlier identities and arithmetic.

Each cell has separate road and source epochs. Both the regular receiving-node loop and isolated-source path must obey the contract. Road cloning for chronological previews copies the epochs; a discarded preview cannot re-anchor the committed road.

Checkpoint mode bit8 binds the new variant. Its additional tail is magic `QIMANC01`, representation version1, cell count, then for each cell a u64 active mask followed by four f64 values for each present road/source epoch. The decoder validates the representation and passes the restored state through the road invariants; it must not infer new anchors from cached debt. The earlier event/slab variants emit no anchor tail and reject law-mixed states.

For N cells and A active road/source epochs, this tail occupies exactly 24+8N+32A bytes, with A<=2N and hence at most 24+72N bytes. In-memory storage is O(N). An epoch lookup, unchanged-rate comparison or actual rate-change update is O(1); these do not remove the existing driver scan/clone and heap costs from R09 and the event-clock contract. Runtime and RSS still require actual measurement under the unchanged 7200 s / 8 GiB per-child bounds and at most two engine children.

## Preserved evidence and required validation

The v5 event-clock full-day, restart and replay were completed and independently checked before this repair. Its separate matrix was deliberately cancelled after ten admitted rows because the actual physical counterexample superseded the numerical candidate. The partial matrix is CANCELLED_SUPERSEDED; it does not establish a city PASS or FAIL. All v5 outputs, binaries and negatives remain preserved.

New validation must include the same physical witness with anchors enabled and the old-events witness retained as a control, unchanged earlier native regression cases, rate-change/pause and isolated-source behavior, checkpoint raw-bit persistence with active obligations, old-law wire separation, fresh bounded full day, fresh actual 28800 s save and 86400 s resume, same-grid replay, all eighteen fixed-input candidate days, and independent evaluation of every R01 city predicate. A local GREEN does not close the city blocker.

## Executed integration evidence

Actual native integration:16 road +3 anchor-engine +7 existing-event-engine +47 native campaign tests PASS (73 total, zero failed/ignored); release engine/luti build exit0. The original physical witness now gives bit-identical enter/target under anchors; old-events negative control still differs by2.894317148377013s. The first integration attempt had a Rust conditional-expression syntax error, preserved separately as a compile failure rather than scientific RED. Independent source/proof review and direct reading of16+3+7 test logs found no remaining scoped local blocker. Fresh actual city/restart/replay evidence is still required. See the tracked repair5 verification receipt and raw logs.
