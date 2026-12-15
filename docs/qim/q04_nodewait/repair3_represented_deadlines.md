# Repair3 — represented service deadlines

Status: derived numerical contract; actual native RED then GREEN. Full city gate remains pending.

The first actual event-clock city pilot (immutable bin_v3, fixed pareto_16 input) exited 1 after 7.23 wall seconds, 643080 KiB peak RSS: a committed positive prefix emitted a sink which should have belonged to its right boundary. This is a numerical/implementation failure. It is not physical infeasibility and is not an admitted full day.

Independent scalar analysis and actual native fixtures isolate both rounding directions at T=24000 s, debt d=1 vehicle:
- r=3 vehicles/s: represented S=24000.333333333332 s. Integrating S-T leaves 3.637978807091713e-12 vehicle debt, so a naive zero settlement emits nothing.
- r=6 vehicles/s: represented S=24000.166666666668 s. The local cursor remains below dt although its absolute time equals S, causing a positive-prefix sink at the right endpoint.
Both native tests failed (exit101) before correction. A separate isolated-source fixture reproduced the first failure. These logs are preserved, including an intermediate test-fixture compile error (4-element counter versus the existing 5-element schema), corrected without changing scientific expectations.

For explicit clock=events only, define represented completion and interval endpoint using the same association as emission:
S_hat=fl(t+fl(cursor+fl(d/r))); E_hat=fl(t+fl(cursor+h)).
Service completes when S_hat<=E_hat, using the rate of the interval just integrated. In clock mode this predicate replaces the old small-debt cutoff; the old cutoff must not discharge a debt before a distinct represented deadline. Before candidate/storage/entitlement mutations, a positive interval stops when fl(t+cursor)>=end. No artificial positive time increment is introduced.

An isolated source uses the same represented-deadline rule on each residual-rate segment and excludes its represented right endpoint. Zero settlement does not repay a positive duration of service. The deadline rule is applied during the preceding positive interval with its old rate, so a capacity change at the endpoint cannot retrospectively change completed service.

QimConfig/QimRoadState carry clock_events (default false). Engine checkpoint flag bit7 already binds this law; the internal road field is derived from that validated configuration. Existing source=causal with the default slab clock and legacy source=event retain their earlier service arithmetic. All earlier binaries and city failures remain available.

This is a finite-representation event contract, not an assertion of exact real arithmetic. For normal finite operations the standard per-operation binary64 rounding bound gives a completion-time perturbation controlled by the rounding of d/r, cursor+d/r and t+(cursor+d/r). Its absolute size scales with the absolute clock as well as the local duration. A local service perturbation is correspondingly rate times a time-rounding error, plus multiplication/subtraction rounding. Indivisible passage and contested storage are discontinuous: this local fact does not imply a uniform whole-city trajectory or gain bound. The frozen finite-grid campaign is still required.

Actual verification:
- Original source reservation and ready-order bodies remain unchanged and GREEN.
- All 10 nodewait native tests PASS, including both represented-deadline directions and isolated source.
- All 5 event-clock engine tests PASS: supported domain, dyadic and non-dyadic zero-unload feedback, same-time road outputs before heap closing priority, and checkpoint law/time/work persistence.
- The closing fixture verifies the road-to-heap ordering handoff, not a full multimodal closing-handler simulation.
- Repair2 native campaign contract tests:44 PASS.
- Release build and actual fixed-input pilot follow this source checkpoint. No city PASS is claimed here.

Repair budget: coding repair1 saturated residual, repair2 global chronological feedback, repair3 represented service boundaries. The maximum remains five substantive repair/research rounds.
