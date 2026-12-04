# Repair4 — strict event-time boundaries

Trigger: a fresh independent code reviewer found a future KW hole being released by the old time tolerance. Actual native RED (exit101) uses T=24000 s and H=next binary64 time 128 ULP after T, with 5 m destination storage held by the hole. Zero settlement at T incorrectly lets the ready upstream atom cross, despite H>T. The corrected test requires no output at T or in [T,H), then exactly one crossing at H.

Clock mode now uses the stored represented time for hole removal, maturity, the isolated-source storage profile, and the corresponding load/hole/check diagnostics. Source-offer and crossed-control-edge validation use exact represented temporal ordering. Default slab rules retain their previous temporal tolerances. Existing spatial, mass, progressive-allocation and entitlement tolerances are not removed or loosened. No city acceptance threshold changes.

The first repair3 city pilot was deliberately cancelled after 235.01 wall seconds (642932 KiB peak RSS) because this independently reproduced defect superseded its candidate. It is classified CANCELLED_SUPERSEDED, not a completed day, physical failure, timeout, or resource rejection. Its binary, source identity, partial streams and signal143 result are retained.

The same review identified non-MM legacy bus eligibility accepting a group one representable instant before its ready time or parent-completion-plus-dwell. Two actual BusDepart-handler fixtures reproduce early boarding (1 instead of 0) before correction, exit101. They also require equality boarding and preserve the older slab control. A preliminary fixture compile error was retained and corrected separately; only the later assertion failures count as RED evidence. Clock-only exact eligibility closes this surface; the frozen actual city uses the live MM branch.

Live MM physical EventPass and boarding/denial already use exact event-time comparisons. Timetable route-search and access-snapshot tolerances are distinct semantics, outside this correction. The driver retains explicit errors on a missing causal premise or nonprogressing represented time.

Verification before final bus patch: 11 nodewait road tests PASS,5 existing event-clock tests PASS, release build0. The final seven engine tests and final release build are recorded separately. Clock-only hourly stderr progress reports simulation time and work counters without mutating state or choosing internal time steps; legacy runs stay quiet. These diagnostics make actual work observable during long bounded runs.

Repair4 remains one substantive strict temporal-boundary correction. The coding repair budget used is four of at most five. Native full-day/replay/resume, all18 matrix, independent oracle and final review remain required; this document does not grant city PASS.

Final bus-fix readback: all7 event-clock tests PASS (repair4_final_engine.log, exit0); the original two boarding expectations and old-slab controls are unchanged. The actual RED logs for both bus cases and the hole case are retained independently of this GREEN record.
