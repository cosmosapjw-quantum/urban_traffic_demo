# MetroFlow QIM follow-up under the amended G0–G8 gate

Date: 2026-12-02. Branch `research/qim-g0g8-followup-20261202`, started from the verified audit head `933c5b67` (local and remote equal). Identity of the new runs: `qim-engine-v1+qim-road-v3+<law>+<admission>`. The original V03 exact lane is frozen and was not run; its checkpoints (25,750 s and 25,760 s) were not opened. Status words follow the audit: established, literature-supported, derived, numerically checked, implementation-verified, conjectural, unresolved, blocked.

## 0. Summary

**What the decision document asked for, and what this branch delivers.**

| Item of the decision | Delivered | Status |
|---|---|---|
| Original lane frozen; 0/9, 0/3 unchanged; no repeat of 25,760→25,770 s | not run; no checkpoint opened | established |
| QIM architecture as development target; SQ as low-cost reference, K12 as wave-resolving competitor, fluid lineage as control | law family behind one interface: spatial queue (SQ), kinematic wave with backward-travelling holes (KW, the integer link transmission model), point queue (PQ), v03 bulk control | implementation-verified |
| T04 with the refined reference, four error sources measured separately | Section E | numerically checked |
| G0 whole-footprint admission, reservation deadlock on reachable states | Section B | derived + numerically checked |
| G5 independent references; SQ limits separated from defects | Section C; one defect found and repaired (server convention) | numerically checked |
| G6 SQ vs K12 vs point queue on physically distinguishing observables | Section F; KW selected, SQ kept as reference, PQ rejected | numerically checked |
| G7 freight consolidation and integerization proof | Section D | derived + implementation-verified |
| G4 Valley bottleneck, authoritative basis, spillback, recovery, bypass | Section G | numerically checked; bypass blocked by fixed routes |
| G1/G2 budgets, AS 8 GiB, restart under active congestion | Section H | implementation-verified |
| Product separation, restoration architecture, E1 relation, reuse survey | Sections I and J | derived |
| Errata: manifest identity v1 vs v2, cross-machine scope | `docs/research/qim_followup_20261202/ERRATA_QIM_AUDIT_20261201.json`, Section H.3 | established |

**Main findings.**

1. *G0.* The v2 rule reserves `credit × footprint` of storage for a partly served vehicle. In a randomized search over 3,000 small cyclic networks (merges, sources with pending credit, occupied cells, cars and trucks) it ends in a reservation deadlock in 349 networks for the spatial queue and 382 for the kinematic wave. With whole-footprint admission no reservation deadlock occurs (0 of the 2,996 networks that draw demand). Every remaining permanent stop is a physical gridlock: a cycle of cells whose residual physical space is smaller than the waiting head's footprint (Proposition B.1). On the three acceptance cities the rule changes nothing in Valley and River and at most 1.5e-4 s of mean trip time in Coastal, because storage binds rarely and briefly on the baseline day.
2. *A defect found by G5.* The v0–v2 stop line was a server: every vehicle, isolated or not, crossed a node one service time `1/μ` after it reached the stop line (0.9–2.2 s per node on the manifests). Under the Vickrey point queue, the link transmission model and LWR an isolated vehicle passes without delay. The passage convention (Section C.1) removes this bias. Mean outward trip time falls by 22.0 s (Valley), 24.9 s (River) and 22.7 s (Coastal), i.e. 3.2–3.5 %, which is larger than the 2 % T04 tolerance. Status: implementation-verified, literature-supported.
3. *G5.* On a corridor bottleneck the kinematic-wave law reproduces LWR (queue tail speed, congested load `k_b L` and recovery front at `w`) within the declared tolerances at Δt = 10, 5 and 2.5 s, for two bottleneck severities and w = 5 and 2.5 m/s. The spatial queue behaves as its representation predicts: it stores the queue at jam density, so its queue tail travels more slowly (the first link fills at 3,500 s instead of 2,933 s at the 50 % cut), and the space freed at the bottleneck reaches every link within one step instead of travelling back at speed `w`. The point queue does not spill back.
4. *G7.* Freight consignments (owner leg, depot, destination, ready time, kilograms) are separated from truck loads. Trucks per city: 20 / 50 / 44, against 464 / 1,112 / 954 under the per-source rule. Every consignment is delivered (mean 2,381–2,569 s after it is ready). For systematic sampling, groups of calendar-contiguous legs are proven to stay within one vehicle, and a grouping made of r contiguous runs within r vehicles; other groupings are measured. Of the 1,744 links that carry at least 100 vehicles a day in the three cities, 1,743 stay within ±(2 + 3√F) of their fluid volume F.
5. *T04.* For each law, the step change Δt = 10 → 5 → 2.5 s changes the mean outward trip time by 7.6 s and 3.7 s in every city. This passes the unchanged T04 criterion max(1 s, 2 %); convergence is first order and the completion-curve error stays at or below 0.07 % of demand. On the baseline days the three laws agree to within 8.5e-4 s in the mean trip time (identical in Valley), because storage binds only briefly on a few links. Integer against fluid demand (replica scaling, extrapolated to m → ∞) moves the means by at most 0.2 %, and the minute peak of vehicles on the road by 4–8 %.
6. *G4.* The bottleneck group of the earlier point-queue study (`s:g27:16>g27:17|0`) is the first link of the routes that use it, so its queue forms at the sources and cannot spill back onto the network under any law. With that group at 10 % all day, the delay and wait targets are met in magnitude: +2.19e6 veh·s, and the longest outward trip rises from 1,676 s to 4,938 s. On the busiest through link cut to 10, 20 or 30 % from 06:00 to 10:00, the queue blocks up to 30 upstream links as far as 1.9 km away and clears after the cut is lifted. At the moderate cuts the KW queue spills back earlier than the SQ queue (first blocked link 100–1,730 s earlier, the link 1.8 km upstream 120–490 s earlier), KW adds 4.7–6.5 % more delay at every cut and step size, and its last blocked link empties 60–160 s later; at the severe 10 % cut both laws block at nearly the same times, as LWR predicts when the discharge rate is small. PQ shows 57–65 % less delay and no spillback. No gridlock forms, and everything clears by 24:00. Bypass response is zero by construction, because routes are fixed (blocked).
7. *Selection (G6).* The kinematic wave is selected as QIM's link law. It explains backward-wave timing that the spatial queue cannot, at the same cost. The spatial queue stays as the low-cost reference law, and the point queue is rejected for congested use. K12 is not selected as a model: it uses fluid weighted cohorts, a tail-completion observable and an index-priority node, and its driver cannot run the link law apart from those choices or on modified geometry. Its link law (an LTM with w = 5 m/s) is now consumed in integer form.
8. *Product.* Vehicle trips complete (cars, trucks, buses). Person-leg support is 60.0–60.1 % (K12: 59.6–59.8 %): bus passengers are almost absent (2 supported bus legs in Valley, 0 in River and Coastal) and non-car legs are unsupported. Fixed routes rule out bypass and induced demand, and there is no LUTI coupling. QIM is therefore not MetroFlow complete.

**Gate status (amended G0–G8).** G0 pass; G1 pass (Section H); G2 pass; G3 diagnostic only (QIM-KW at Δt = 10 s holds on average 27.8 %, at most 43.8 %, fewer vehicles on the network than the fluid-lineage receipts of the original law; the original bulk law itself locks with integer atoms, Section E.4); G4 partial: the existing experiment meets its delay and wait targets but cannot show spillback, a through-link experiment shows spillback and recovery, and bypass is blocked; G5 pass for KW and PQ, while SQ meets its own derived prediction in 5 of 6 configurations (Section C.3); G6 decided (KW); G7 pass; G8 accounting in Section K.

## A. Starting point, contracts and errata

The audit head `933c5b67` was checked locally and on the remote with `git ls-remote` before work began. The follow-up branch was created from it in a separate worktree. Commits: F1 `28c448c5` (errata), F2 `7b2b1797` (G0, law family, G7, specification string, QIMSTAT3), F3 `e7ac5543` (passage convention, G5 references), F4 (diagnostics, this report and the evidence; Section L).

*Original contract and new contract.* The original acceptance lane keeps its caps, tolerances, internal accounting and the bit-identity of the interval-FIFO representation, and its status remains 0/9 days and 0/3 refinements. Its present representation is uneconomical in practice. No universal impossibility theorem has been proven (status of "uneconomical": derived from the audit's measured growth; "impossible": not claimed). The new lane is a separate identity with its own receipts, state encoding and restart. Its acceptance follows the decision document: the refined same-law reference for T04, the T04 tolerances unchanged, the Δt = 10 s original as a diagnostic (G3), and the amended G0–G8. No new-lane result is added to the original frontier.

*Errata to the audit manifest* (the audited file is unchanged; corrections in `ERRATA_QIM_AUDIT_20261201.json`). ERR1: the manifest's primary identity reads `qim-road-v1`. The benchmark, step-size and 32-case reference results it cites come from the C4 build, `qim-road-v2`; the receipts in `bench_c4` carry `qim-engine-v0+qim-road-v2+spatial-queue-finite-response`. ERR2: claim C6 states cross-machine equality in general. Only `qim-road-v0` was compared across machines, in Valley at 43,200 s and 86,400 s. Repeat and restart equality were checked on the workstation for v0 and v2. Section H.3 adds the cross-machine check for this branch.

## B. G0: storage admission and the reservation deadlock

### B.1 Rule

Notation for cell j at the start of a step: storage `S_j` (m; infinite for the point queue), footprint of the atoms on it `O_j`, footprint of holes still travelling to its upstream end `H_j` (kinematic wave only), and footprint claimed by source atoms that have started admission `C_j`. The residual space is `s_j = S_j − O_j − H_j − C_j`. Under the whole-footprint rule a ready head of an approach i destined to j crosses only when all of the following hold: the approach owes no service (Section C.1), its stop line is green, the receiving budget of j for the step is positive, and `s_j ≥ f`, where f is the head's footprint. Its footprint is then removed from `s_j` at once. A pending source atom claims its whole footprint of its first cell before it uses that cell's receiving budget. Competing heads are taken in order of readiness, with the cell index as tie-break. The legacy rule (`admission=v2`) is kept only for evidence. It serves partly admitted heads and sources at the allocated rate and reserves `credit × f`.

### B.2 Proposition (no reservation deadlock under whole-footprint admission)

*Assumptions.* Receiving and sending rates are positive except during finitely long closure windows and red phases, and the horizon is long enough for those to end.

*Claim.* Suppose a head waits at its stop line for ever. Then from some time on its next cell j satisfies `S_j − O_j < f` permanently, j's own head also waits for ever, and following next cells from the waiting heads ends in a cycle of cells, each of which is physically full relative to the footprint of the head that waits to enter it.

*Proof.* A head that does not cross is held by one of five causes. (a) Its approach owes service; that is paid at a positive rate within finite time. (b) A red phase or closure; finite. (c) An exhausted receiving budget; it renews every step. (d) Holes in transit, `H_j`; each arrives after `L_j/w`. (e) Claims `C_j`; a claimed source atom needs only receiving budget, which renews, after which the claim becomes occupancy. If the head waits for ever, causes (a) to (e) have all lapsed from some time on, so `S_j − O_j < f` holds from then on. `O_j` decreases only when j's head crosses, so j's head crosses finitely often. Since j is not empty (`O_j > S_j − f ≥ 0` because every cell stores at least one footprint), its head therefore waits for ever. The map from a waiting cell to its head's next cell is a function on a finite set, and iterating it ends in a cycle. ∎

The legacy rule breaks cause (e) for heads. A partly served head holds `credit × f` of j while it waits, and nothing releases that hold unless the head completes. Two heads at credit 0.75 on an empty cell of 1.5 footprints, or a ring of partly served heads, stop for ever with `S_j − O_j ≥ f`. Under the whole-footprint rule a source with leftover-capacity priority (node service before source admission, as in the original) can starve while upstream traffic saturates the cell. That is a property of the original priority order, not a deadlock. Status: derived; numerically checked below.

### B.3 Constructed cases and randomized reachability

Unit tests in `v1_qim_road.rs` (qim-road-v3), all passing:

| Case | Legacy rule | Whole-footprint rule |
|---|---|---|
| Multi-inflow competition: two cars reach a merge at once; merged cell stores 1.5 cars | reservation deadlock: credits 0.75 each, 7.5 m held, physical free space 7.5 m | drains: one car claims 5 m and passes, the second follows when the first leaves |
| Existing occupants: 30 m cell holds five cars behind a slow exit, two feeders deliver into the last 5 m | drains (acyclic); up to 3 partly served unclaimed heads hold fractions | drains; no fraction ever held |
| Source admission with pending credit: source atoms and an upstream head compete for a 7.5 m first cell, 18 timings | drains in every timing (FIFO source admission holds at most one partial source per cell) | drains |
| Randomized rings (cyclic spillback with merges, sources, occupants, cars and trucks), 3,000 seeds | spatial queue: 2,475 drained, 172 physical gridlock, 349 reservation deadlock; kinematic wave: 2,445 / 169 / 382 | spatial queue: 2,757 drained, 239 physical gridlock, 0 reservation deadlock; kinematic wave: 2,814 / 182 / 0 |

Each permanent stop is classified by the stuck-state census (`qim_stuck_census`). The census compares each waiting head's footprint with the residual physical space of its next cell (claims and reservations excluded), and it finds the cycles of the functional wait-for graph. In the ring search, every legacy reservation deadlock turns under the whole-footprint rule into either a drained day (224 spatial queue, 284 kinematic wave) or a physical gridlock (125, 98). No network that drained under the legacy rule gridlocks under the whole-footprint rule for the spatial queue, and one does for the kinematic wave. The generated rings have two to four cells that store one footprint plus 0–20 m each; feeders store either without limit or one footprint plus 0–12.5 m; the 4 seeds that draw no demand are skipped. The cyclic gridlocks therefore occur on cells that hold one to five vehicles. In the acceptance cities the smallest lane space is 123.6 / 136.1 / 139.6 m in Valley / River / Coastal (audit report), about 25 cars.

*Residual space rather than total storage.* The audit argued from total storage (the smallest lane space against the sum of competing footprints). That argument is sufficient only for acyclic networks, where occupants eventually leave. In cyclic networks the residual space of a cell depends on whether its occupants can leave, so the legacy deadlock is reachable from occupied states even with large storage. The ring search reaches it from such states, so the audit's unreachability statement holds only for acyclic networks and the baseline-day loads.

*Acceptance cities.* Legacy and whole-footprint runs (both with the server convention, F2 build) give identical trajectories in Valley and River. In Coastal the mean outward trip time differs by 1.5e-4 s. The legacy mode reproduces the C4 receipts of the audit to every printed digit, and it reproduces the v2 events of the 32 audit reference cases bit for bit. Status: implementation-verified.

## C. Stop-line convention, law family and G5 references

### C.1 Passage convention (repair of a defect found by G5)

The v0–v2 node completed a head `1/μ` after it started service, `d_n = max(r_n, d_{n−1}) + 1/μ`. That is a D/D/1 server: an isolated vehicle is delayed by one service time at every node. The Vickrey point queue, the link transmission model and LWR give `d_n = max(r_n, d_{n−1} + 1/μ)`: capacity spaces departures but does not delay an isolated vehicle (Vickrey 1969; Yperman 2007). Under the whole-footprint rule QIM now uses the passage convention. A ready head crosses as soon as its approach is free, and the approach then owes one vehicle of service, paid at the original progressive-filling rate. Merge shares, FIFO and the receiving budget are unchanged. The legacy mode keeps the server convention, so that its events stay identical to the audit.

Effect on the acceptance days (Δt = 10 s, all laws identical there): mean outward trip time 680.12 → 658.12 s (Valley), 718.48 → 693.54 s (River), 660.87 → 638.21 s (Coastal); mean road time 401.3 → 379.3 s in Valley. The difference is the sum of service times along a route, about 15–20 nodes at 0.9–2.2 s. Status: implementation-verified; the convention is literature-supported. The D/D/1 unit test checks both recursions to 1e-6 s.

### C.2 Law family

All laws share the atoms, the original node allocation (`rates`), the whole-footprint rule, the ledgers and the canonical state. They differ only in how a cell releases storage:

| Law (specification) | Storage | Release of space | Literature |
|---|---|---|---|
| `spatial-queue` (SQ) | `S_j` | at the next step after a vehicle leaves | Gawron 1998; MATSim queue simulation |
| `kinematic-wave` (KW, default w = 5 m/s) | `S_j` | when the hole left by the departing vehicle reaches the upstream end, after `L_j/w`; a step may use holes that arrive by its end (the LTM receiving function `N_down(t + Δt − L/w)`) | Charypar, Axhausen and Nagel 2007; Agarwal, Lämmel and Nagel 2018; Yperman 2007 |
| `point-queue` (PQ) | infinite | not applicable | Vickrey 1969 |
| `v03-bulk` | `S_j` | original bulk kinematics (control only) | original V03 |

With FIFO exits after the free traversal, KW is the link transmission model on a trapezoidal fundamental diagram (free speed, capacity, w) sampled at integer vehicle numbers. Agarwal, Lämmel and Nagel (2018) describe the holes as an implicit inflow capacity that reproduces Newell's simplified kinematic-wave model. The value w = 5 m/s equals the car jam spacing of the registry (5 m) over the class headway (1 s), following Newell (2002). It is also the value used by K12. The Python reference (`tools/research/qim_reference.py`, stdlib) replays every crossing event of 48 cases (32 braided networks and 16 rings with trucks) bitwise for SQ (12,907 events), KW (12,923) and PQ (14,342), and for the legacy rule (11,853). Status: implementation-verified.

### C.3 G5 independent references (`tools/research/qim_g5_reference.py`)

The references do not use QIM code. Fixtures come from the ignored test `qim_export_g5_cases`.

*Corridor bottleneck against LWR.* Eight one-lane links of 200 m (storage 40 cars, capacity 0.45 veh/s, free speed 10 m/s), inflow 0.3 veh/s, the last link cut to 50 % or 10 % of capacity on [600, 3600) s. LWR predicts a queue-tail speed `u = (q_u − q_b)/(k_b − k_u)` with `k_u = q_u/v` and `k_b = k_j − q_b/w`, a congested load `k_b L` per link, and recovery that reaches link j at `t_off + D_j/w`.

| Configuration (Δt = 10 s) | LWR onset at link 0 (s) | KW | SQ | Load per congested link: LWR / KW / SQ | Recovery at link 0: LWR / KW / SQ (s) |
|---|---|---|---|---|---|
| cut 50 %, w = 5 | 2,933 | 2,950 | 3,500 | 31.0 / 31–32 / 38 | 3,840 / 3,860 / 3,670 |
| cut 50 %, w = 2.5 | 2,093 | 2,110 | 3,500 | 22.0 / 22–23 / 38 | 4,080 / 4,100 / 3,670 |
| cut 10 %, w = 5 | 1,484 | 1,480 | 1,510 | 38.2 / 39 / 40 | 3,840 / 3,820 / 3,670 |

KW passes every declared check (onset within 3Δt plus the time to load two vehicles, load within two vehicles, recovery within 3Δt) at Δt = 10, 5 and 2.5 s for both cuts and both wave speeds. SQ is checked against its own prediction instead, derived from its representation: a congested link holds `k_j L − q_b Δt` vehicles at step ends, which gives the queue-tail speed `(q_u − q_b)/(k_j − q_b Δt/L − k_u)`. SQ meets this prediction within the declared tolerance in 5 of 6 configurations. At Δt = 5 s with the 50 % cut it fills links 1–3 early by 43–60 s against a 41.7 s tolerance, so the derived SQ prediction is approximate there. The tolerance was not changed after the run. PQ never spills back. Every configuration discharges the bottleneck at its cut capacity (measured 0.225 and 0.045 veh/s).

*Other fixtures.* Merge: two saturated approaches with weights 1 and 3 into a cell receiving 1.1 veh/s pass 660 and 1,980 vehicles over 2,400 s, exactly the progressive-filling shares. FIFO diverge: once the blocked branch is full, no vehicle leaves the approach toward the open branch (head-of-line blocking). Free traversal: QIM's closed form agrees with an independent RK4 integration of `dv/dt = clamp((T − v)/τ, −b, a)` within 2.5e-9 relative (tolerance 1e-4) on 12 link lengths and entry speeds. Finite storage: a 37 m cell blocked downstream holds 7 cars under SQ and KW and 20 under PQ. D/D/1: the Lindley recursion holds to 1e-6 s under both conventions (unit test).

*Representation limits against defects.* The server delay of C.1 was a defect: it contradicts the intended Vickrey and LWR physics and was repaired. The SQ spillback speed, the SQ congested load `k_j L`, and the instantaneous SQ recovery are representation limits: they follow from storing a queue at jam density without backward-travelling space, and KW removes them. Status: numerically checked.

## D. G7: freight consignments and integerization

### D.1 Consignment owners separated from truck loads

Each freight source of the calendar becomes a *consignment*: owner leg, depot route (route tag), destination node, ready time (the source's calendar time) and kilograms. Consignments are owned by the ledger, not by trucks. Under the consolidated policy (default; `freight=consolidated;capacity_kg=2000;max_stops=20`) the tours are built as follows. Consignments with cargo are grouped into dispatch waves of equal ready time. Inside a wave they are grouped into stops by destination node, and the stops are ordered by the link sequence of their depot route, so that stops on the same branch of the depot's route tree are adjacent. A tour takes the next stop while it has fewer than 20 stops, the load stays within 2,000 kg, and a stop-to-stop path exists on the original routing graph (rebuilt from the manifest's route arcs, costs, allowed turns and link ids). A new stop-to-stop path is appended to QIM's route table as an extension route. Otherwise the tour closes and a new tour starts from the depot. A stop heavier than the capacity is split into full loads, consignment by consignment. A truck departs at the wave time, which is never before the ready time of any consignment it carries. When it arrives at a stop it delivers that stop's consignment parts to the ledger and starts its next leg there. The timing law of each leg is the source's original law, drawn with a low-discrepancy sequence. The source data carry no due time, so the receipts report the delay from ready time to delivery. The per-source rule of v0–v2 is kept as `freight=legacy` (replica 1 only) and reproduces the audit's truck counts.

| Kinematic wave, Δt = 10 s | Valley | River | Coastal |
|---|---|---|---|
| consignments (owner legs) | 464 (232) | 1,112 (556) | 954 (477) |
| cargo requested / delivered (kg) | 998.825 / 998.825 | 999.850 / 999.850 | 999.600 / 999.600 |
| trucks: consolidated / per-source legacy | 20 / 464 | 50 / 1,112 | 44 / 954 |
| tour legs (= stops); dispatch waves | 394; 2 | 988; 2 | 846; 2 |
| largest truck load (kg) | 122.1 | 88.8 | 60.2 |
| extension routes; unrouted stop-to-stop legs | 187; 0 | 469; 0 | 401; 0 |
| planned truck path (km) | 290.7 | 726.1 | 553.9 |
| delivery delay after ready time: mean / p95 / max (s) | 2,381 / 4,320 / 4,970 | 2,569 / 4,550 / 5,510 | 2,389 / 4,240 / 5,080 |

Each city's cargo is about 1,000 kg, half of one truck load, spread over hundreds of consignments. The stop limit therefore binds rather than the capacity. Ownership, origin and destination (depot, stop node) and the total are preserved exactly, and every consignment is delivered within the day. Capacity is respected by construction. The price of consolidation is delivery delay: a consignment waits for the preceding stops of its tour, and the mean delay from ready time to delivery is 40–43 minutes. Whether that is acceptable depends on a freight service standard that the manifests do not contain. Status: implementation-verified at run level (ledger balance, per-tour capacity, all consignments delivered, legacy reproduction). There is no dedicated unit test of the tour builder.

### D.2 Integerization of passenger demand

The engine integerizes the fluid car-vehicle demand of each calendar leg by systematic sampling in calendar order (outward car legs with a route; return legs reuse the outward vehicles, and persons beyond the driver are integerized the same way): with cumulative fluid sums `F_k = Σ_{i≤k} f_i` (Kahan-compensated) and the offset `u = 1/2`, leg k receives `n_k = ⌊F_k + u⌋ − ⌊F_{k−1} + u⌋` vehicles.

*Proposition D.1.* For every block of consecutive legs a..b, `|Σ_{a..b} n_i − Σ_{a..b} f_i| < 1`. For a grouping that consists of r maximal runs of consecutive legs, the error is below r.

*Proof.* `Σ_{a..b} n_i = ⌊F_b + u⌋ − ⌊F_{a−1} + u⌋` and `Σ_{a..b} f_i = (F_b + u) − (F_{a−1} + u)`. Each floor differs from its argument by an amount in [0, 1), so the difference lies in (−1, 1). Summing r blocks gives the second bound. ∎

The guarantee therefore covers a single leg, every window of consecutive legs, and the day total. Other groupings (origin, destination, origin–destination pair, link volume, release hour) are unions of many runs, and the bound r is weak for them (up to 42,692 runs for a link). They are measured instead. In every grouping of every city the bound `|error| < r` holds (0 violations).

| Grouping (max abs error in vehicles) | Valley | River | Coastal |
|---|---|---|---|
| leg (guaranteed < 1) | 0.9990 | 0.9997 | 0.9995 |
| window of 64 legs (guaranteed < 1) | 0.977 | 0.995 | 0.985 |
| origin–destination pair | 3.8 | 4.2 | 2.9 |
| origin cell | 11.9 | 9.8 | 6.3 |
| destination cell | 25.0 | 28.0 | 26.2 |
| link volume (p95) | 84.3 (25.4) | 86.3 (14.7) | 62.6 (14.5) |
| release hour | 17.0 | 75.3 | 110.3 |
| groups with fluid volume F ≥ 100 within ±(2 + 3√F): links / origins / destinations | 464/464, 100/100, 91/91 | 681/681, 43/43, 97/97 | 598/599, 41/41, 65/65 |
| day total: integer / fluid car vehicles | 28,548 / 28,547.97 | 28,670 / 28,669.97 | 23,907 / 23,906.75 |
| sparse legs (F < 1): count; realized 0 / 1 / ≥2 | 145,812; 128,302 / 17,510 / 0 | 845,271; 819,206 / 26,065 / 0 | 405,380; 384,174 / 21,206 / 0 |

The ±(2 + 3√F) band is a screening criterion (a Poisson-like 3σ band plus rounding), not a theorem; one Coastal link falls outside it. The release-hour error is the largest relative to its guarantee, because calendar order is not time order. If hourly totals become an acceptance observable, sampling in release-time order would bring them under the one-vehicle guarantee at the cost of the per-leg calendar blocks. Status: derived (Proposition D.1) and numerically checked (audit in every receipt, `integerization.audit`).

## E. T04: four error sources measured separately

The criteria are unchanged from the V1 plan: underloaded, the mean differs from the Δt/2 reference by at most max(1 s, 2 %); overloaded, the incomplete ratio and the completion curve differ by at most 2 % of total demand. The Δt = 5 s and 2.5 s manifests differ from the original only in `static.step_s` (and the identity hash). Their derivation is recorded in `manifests/DERIVATION.json` of the evidence.

### E.1 (a) Time-grid error of the same law

| Mean outward trip time (s) | Δt = 10 | 5 | 2.5 | \|10 − 5\| | \|5 − 2.5\| | order | Richardson limit | 10 vs limit | 5 vs limit |
|---|---|---|---|---|---|---|---|---|---|
| Valley | 658.12 | 650.51 | 646.85 | 7.61 | 3.66 | 1.06 | 643.46 | +2.28 % | +1.10 % |
| River | 693.54 | 685.92 | 682.19 | 7.62 | 3.73 | 1.03 | 678.62 | +2.20 % | +1.08 % |
| Coastal | 638.21 | 630.63 | 626.96 | 7.58 | 3.67 | 1.04 | 623.50 | +2.36 % | +1.14 % |

T04 as written passes at both refinements in every city and for every law (7.6 s and 3.7 s against tolerances of 12.5–13.7 s). The completion-curve error stays at or below 0.07 % (Δt 10 vs 5) and 0.03 % (5 vs 2.5) of demand, and nothing is left incomplete. Convergence is first order. Against the Richardson-extrapolated value, however, Δt = 10 s lies 2.2–2.4 % high and Δt = 5 s about 1.1 % high. We read this as follows: Δt = 10 s meets the T04 criterion but not a 2 % budget against the continuum limit; Δt = 5 s meets both. The step dependence comes almost entirely from source admission at step boundaries. In Valley the wait between a car's release and its admission is 10.0 / 5.0 / 2.7 s per car at Δt = 10 / 5 / 2.5 s, while the node queue wait converges (1.86 / 1.77 / 1.73 s per car). Admitting sources at their release time inside the step, as the passage convention does at nodes, is the evident structural repair. It is not implemented here (Section L).

Under overload (through-link bottleneck, Section G) the same comparison gives, for the spatial queue and the kinematic wave, completion-curve errors of 0.40–0.42 % (Δt 10 vs 5) and 0.07 % (5 vs 2.5) of demand and no incomplete trips. The added delay changes by −4.7 to −4.8 % from Δt = 10 to 5 s and by +1.3 to +1.8 % from 5 to 2.5 s. The overloaded criterion passes.

### E.2 (b) Model-form error between link laws

On the three baseline days the laws differ by at most 8.5e-4 s in the mean outward trip time and 27.5 veh·s in total waiting at any Δt (identical in Valley; PQ differs from SQ only in Coastal at Δt = 10 s), because storage binds only briefly on a few links in River and Coastal. The link law matters only under spillback. On the through-link bottleneck, KW adds 6.0 / 6.0 / 6.5 % delay over SQ at Δt = 10 / 5 / 2.5 s, and the outward mean rises by 4.2 / 4.2 / 4.6 %. The completion curves differ by only 0.14–0.25 % of demand. PQ has 65 % less added delay than SQ, and its completion curve differs by 6.5 % of demand. The KW–SQ difference is larger than the remaining time-grid change (1.3–1.8 % from Δt = 5 to 2.5 s), so the model-form difference is resolved by the grid. The completion curve is a weak discriminator; the delay and spillback observables of Section G are strong ones.

### E.3 (c) Input-distribution error: integer against fluid demand

Replica scaling multiplies demand, capacities, storages and bus capacity by m and divides the outputs by m. Car vehicles are integerized at m times the fluid demand, and freight tours are replicated m times with cargo/m. As m grows, the integer input approaches the fluid input with the same law and grid. Results at Δt = 10 s (spatial queue; the kinematic wave differs only in Coastal's peak, 996 instead of 994) for m = 1, 2, 4 are shown below, with the m = 1 deviation from the linear extrapolation in 1/m to m → ∞.

| | Valley m = 1 / 2 / 4 | dev. | River | dev. | Coastal | dev. |
|---|---|---|---|---|---|---|
| mean outward (s) | 658.12 / 656.12 / 656.72 | +0.12 % | 693.54 / 693.86 / 694.17 | −0.13 % | 638.21 / 638.75 / 638.76 | −0.09 % |
| mean return (s) | 657.01 / 655.29 / 655.58 | +0.18 % | 693.21 / 693.57 / 693.64 | −0.07 % | 640.23 / 639.39 / 639.23 | +0.18 % |
| mean road time (s) | 379.26 / 377.71 / 378.39 | +0.05 % | 401.51 / 402.00 / 402.00 | −0.12 % | 350.26 / 350.18 / 349.98 | +0.13 % |
| peak vehicles on road (per replica) | 1,318 / 1,291 / 1,256.75 | +7.8 % | 1,362 / 1,354.5 / 1,331.75 | +4.1 % | 994 / 971.5 / 953.5 | +6.3 % |

Integerization moves mean times by at most 0.2 %. The minute peak of vehicles on the road is higher by 4–8 % with integer input, an extreme-value effect of integer fluctuations that averaging over replicas removes. The extrapolation from two values of m is crude (the m-sequence of the means is not monotone in Valley), so these deviations are estimates.

### E.4 (d) Reproduction difference against the Δt = 10 s original (G3, diagnostic)

The fluid references are ten committed receipts of research identities that keep the original bulk road law in fluid form (25,740–32,820 s; `g3_compare.py` from the audit). The comparison counts vehicles on the network plus vehicles waiting for entry.

| QIM configuration (Valley) | mean / max relative difference |
|---|---|
| SQ, legacy admission and server convention (v2 legacy) | −23.6 % / −37.8 % |
| KW, whole footprint, passage convention, Δt = 10 s | −27.8 % / −43.8 % |
| KW, Δt = 2.5 s | −28.6 % / −46.4 % |
| original bulk law with integer atoms (`v03-bulk`), legacy admission | +156 % / +698 % |
| `v03-bulk`, whole footprint | +160 % / +643 % |

The integer QIM laws hold fewer vehicles than the fluid lineage, and the gap grows slightly as QIM's own errors shrink (passage convention, smaller Δt). So it is not a QIM discretization error. Running the original bulk-coordinate kinematics with integer atoms does not close the gap. That law reaches the absorbing stopped state derived in the audit (Section C.3 there): after about 29,000 s the network fills (6,185 vehicles on the road at 32,040 s), only 15,937 of 57,096 car trips complete, and 13,272 vehicles remain on the road and 14,625 at the sources at 24:00. The fluid receipts do not show this lock up to 32,820 s. The reproduction difference is therefore a model-form difference between the bulk law and the queue laws. Under the decision G3 is diagnostic, and we do not pursue it further. Status: numerically checked.

## F. G6: candidate laws compared and the selection

### F.1 Candidates under one interface

All QIM laws share one identity scheme (`qim-engine-v1+qim-road-v3+<law>+<admission>`), one node model, the whole-footprint rule, the same integer demand and freight plan, the same receipts and the same canonical state. The candidates and their roles under the decision are:

- QIM-SQ: the low-cost reference law.
- QIM-KW: wave-resolving; the integer LTM with w = 5 m/s, the K12 value.
- QIM-PQ: the Vickrey lower bound.
- K12: the AKM3 weighted-rank LTM with fluid owner cohorts, compared through its committed receipts.
- The fluid lineage of the original law: the control, present in QIM as `v03-bulk`.

### F.2 Physically distinguishing observables

The corridor of Section C.3 isolates the wave physics. There KW meets LWR onset, congested load and recovery front within tolerance. SQ fills the first link 567 s later than LWR at the 50 % cut but only 26 s later at the 10 % cut, and it frees space at once. PQ never spills back. The difference between the jam density `k_j` and the LWR congested density `k_b = k_j − q_b/w` grows with the discharge rate `q_b`. The corridor therefore predicts that the two laws separate most at moderate bottlenecks.

The city test confirms this. The through link (Section G.3) was cut to 10, 20 and 30 % of capacity from 06:00 to 10:00. A watched upstream link counts as *blocked* when its vehicles plus the holes still travelling to its upstream end leave less than one truck footprint (12 m) of its storage. An earlier analysis that counted vehicles only detected blocked KW links late. It wrongly reported a 400–670 s later KW onset at the 10 % cut and was corrected with a diagnostics column (Section K). The F4 binary reproduces the earlier runs' state digests (35 of 35).

| Cut, Δt | added delay SQ / KW (10⁶ veh·s) | KW − SQ | upstream links blocked SQ / KW | first blocked link SQ / KW (s) | link at 1.8–1.9 km blocked SQ / KW (s) | last blocked link empty after removal SQ / KW (s) |
|---|---|---|---|---|---|---|
| 10 %, 10 s | 44.53 / 47.18 | +6.0 % | 29 / 29 | 26,070 / 26,050 | 32,420 / 32,550 | 4,410 / 4,480 |
| 10 %, 5 s | 42.40 / 44.94 | +6.0 % | 30 / 30 | 26,060 / 26,050 | 32,475 / 32,505 | 4,220 / 4,320 |
| 10 %, 2.5 s | 42.97 / 45.77 | +6.5 % | 30 / 30 | 26,060 / 26,048 | 32,468 / 32,400 | 4,253 / 4,368 |
| 20 %, 10 s | 17.91 / 18.75 | +4.7 % | 15 / 16 | 26,480 / 26,380 | 29,350 / 29,230 | 1,870 / 2,010 |
| 20 %, 5 s | 15.52 / 16.38 | +5.5 % | 18 / 17 | 26,470 / 26,360 | 29,725 / 29,515 | 1,050 / 1,110 |
| 20 %, 2.5 s | 14.88 / 15.76 | +6.0 % | 20 / 20 | 26,468 / 26,358 | 29,943 / 29,735 | 1,235 / 1,395 |
| 30 %, 10 s | 2.89 / 3.05 | +5.6 % | 8 / 10 | 29,730 / 28,000 | 31,750 / 31,380 | queue gone before removal |
| 30 %, 5 s | 2.86 / 3.04 | +6.4 % | 11 / 12 | 28,305 / 28,005 | 31,995 / 31,505 | queue gone before removal |
| 30 %, 2.5 s | 2.67 / 2.80 | +4.7 % | 13 / 14 | 28,295 / 27,955 | 32,435 (1.6 km) / 32,375 | queue gone before removal |

PQ adds 15.43 and 7.68 × 10⁶ veh·s at 10 % and 20 % (Δt = 10 s), 57–65 % less than SQ, and blocks no link beyond the bottleneck's own approach. Under KW the queue blocks upstream links earlier, by 100–110 s at 20 % and 300–1,730 s at 30 %. It reaches the link 1.8–1.9 km upstream earlier, by 120–210 s at 20 % and 370–490 s at 30 % (at Δt = 2.5 s the SQ queue at 30 % reaches only 1.6 km). The added delay is 4.7–6.5 % larger, and the last blocked link empties 60–160 s later. At the severe 10 % cut the onsets coincide within 20 s and the arrival at 1.9 km within 30–130 s in either order, because `k_b ≈ k_j` when `q_b` is small. These are the effects LWR predicts. At the 20 % cut the onset difference (100–110 s) exceeds the step-to-step change of the onset (≤ 15 s); the extent, recovery and delay differences have the same sign at every step but are comparable to their step-to-step change. The KW–SQ delay difference (4.7–6.5 %) is, however, of the same size as the remaining time-grid change of the delay at the 20 % cut (Section E.1 and G.3). The completion curves of KW and SQ differ by at most 0.25 % of demand. Of the four aggregates of the audit's original G6 criterion (hourly completions, mean outward time, queue delay, peak on-road), three agree within 5 % under every bottleneck and queue delay differs by 4.7–6.5 %; on the baseline days all four agree. A rule that keeps only one law when such aggregates agree within 5 % would have discarded the spillback timing on the baseline-day evidence, so it is not used.

### F.3 Common support and full demand against K12

K12 could not be run on the bottleneck geometry. Its driver pins the original Valley input (input sha 18440444…, 1,586 links, 304,672 runs, `metroflow-akm3-k12.rs` lines 201–216), and its loader has no capacity-window input. A head-to-head run of K12 on modified geometry would require a model-input change in the AKM3 crate (Section L). The comparison below uses the committed K12 receipts and the QIM-KW baseline days. On the common support of supported car person-legs, the observables differ in definition: K12 reports person release-to-egress times of weighted cohorts completed at their tails, and carrier dispatch-to-tail times. QIM reports each vehicle's release-to-completion and road offer-to-exit times.

| Baseline day | K12 (receipts 2026-11-30) | QIM-KW Δt = 10 s / 2.5 s |
|---|---|---|
| supported car person-legs, Valley | 71,369.9 | 71,370 |
| supported share of source person-legs, Valley / River / Coastal | 59.64 / 59.78 / 59.77 % | 60.10 / 60.06 / 60.05 % |
| supported bus person-legs, Valley | 198.4 (alternative bus service, 48 runs) | 2 (original 24 runs) |
| non-car person-legs supported | 0 | 0 |
| cargo delivered, Valley | 998.825 kg | 998.825 kg |
| car time, Valley / River / Coastal (s) | 688.7 / 756.7 / 715.3 (release to egress) | 658.1 / 693.5 / 638.2 and 646.9 / 682.2 / 627.0 (release to completion) |
| car road time, Valley (s) | 287.7 (dispatch to tail) | 379.3 / 371.7 (offer to exit) |
| wall, peak memory, Valley / River / Coastal | 29.6 / 155.0 / 73.6 s; 0.36 / 2.03 / 0.96 GB | 11–17 / 49–76 / 31–44 s; 0.49 / 2.46 / 1.22 GiB (Section H) |

On the baseline days the link law has no effect inside QIM (Section E.2). The 5–12 % differences in car times between K12 and QIM therefore come from other choices: the observable definitions, the cohort tail, the free-speed projection (K12 uses the link speed without the class cap; QIM uses the finite-response free traversal with the class cap), and the step. These are not separated here. On the full demand, both leave the same 40 % of person-legs unsupported. K12's alternative bus service supports about 200 more bus person-legs than QIM, which serves only the original schedule.

### F.4 Economy

KW costs what SQ costs. Its state adds the holes (18.67 against 18.63 MB at 30,000 s in Valley; up to 2,524 holes in congested states), and its wall time is equal within noise (11.5 against 11.3 s for a Valley day in the sandbox; 17.9 against 18.3 s for the 10 % bottleneck day on the workstation). On the same three cities QIM-KW runs 1.7–3.2 times faster than K12 and uses 30–48 % more peak memory. Its own canonical state is only 3–4 % of that peak (Section H).

### F.5 Decision

- **Selected: QIM-KW** (`kinematic-wave`, w = 5 m/s, whole-footprint admission; identity `qim-engine-v1+qim-road-v3+kinematic-wave-holes-finite-response+whole-footprint+w5`). It is the only candidate in the common interface that reproduces LWR onset, congested load and recovery front. It equals SQ where waves do not act, and it costs the same.
- **Reference: QIM-SQ.** It is kept for its simpler state and as the low-cost bound on wave effects (4.7–6.5 % less congested delay, later spillback at moderate bottlenecks).
- **Rejected for congested use: QIM-PQ** (no spillback; 57–65 % less delay). It is kept as the lower bound in diagnostics.
- **Not selected as the runtime model: K12.** Its link law is the same LTM and is now consumed in integer form. It was not selected because of its fluid cohorts, its tail-completion observable, its index-priority node and its input pins. Its alternative bus service is a candidate input for the product (Section I).
- **Control only: the original bulk law.** With integer atoms it reaches the audit's absorbing stopped state (Section E.4).

Wave physics matters under spillback, so step four of the decision's development order is executed. Finite backward-wave propagation is coupled into QIM through the holes. The literature routes were reviewed: K12 and Yperman's LTM give the same link-boundary physics and are used. A Lagrangian LWR scheme (Leclercq and Bécarie 2012) would add within-link trajectories and is not needed for link-level spillback. Status: numerically checked (G5 corridor, city bottlenecks at three severities and three steps).

## G. G4: Valley bottleneck, spillback, recovery and bypass

### G.1 Basis of the targets

The audit's G4 targets (added waiting about 2.0 × 10⁶ veh·s, delay about 2,500 s) were derived by the audit from the earlier point-queue study `docs/research/V03_VALLEY_POINT_QUEUE_20261126.md`. That study reported +2,412,518.59 veh·s of added network waiting and a maximum queue wait of 5,213.73 s at the group, with the group at 10 % all day and 150 s steps. Neither the PRD nor the V1 plan states these numbers, and the V1 T04 text covers only the Δt/2 criteria. We therefore use them as a consistency check against that study, not as product thresholds, and G4 is not passed on them.

### G.2 The existing experiment

| Group `s:g27:16>g27:17|0` (cell 776) at 10 % | all day | 06:00–10:00 |
|---|---|---|
| added waiting (veh·s) | 2,193,830 | 764,123 |
| mean outward trip (s), baseline 658.1 | 685.7 | 684.9 |
| longest outward trip (s), baseline 1,676.0 | 4,937.6 | 4,843.4 |
| vehicles left at 24:00; physical gridlock cycles | 0; 0 | 0; 0 |
| most vehicles on the group's link at once; upstream links blocked | 3; 0 | 14; 0 |

The three laws give identical results here. The group is the first link of every route that uses it. QIM admits a source vehicle into it only when the link has space and receiving budget, so the queue forms at the sources and never on the network, under any law. The added waiting is 9 % below the point-queue study's value at 150 s steps. The experiment therefore checks delay accounting but cannot show spillback.

### G.3 Through-link bottleneck

The busiest non-origin link of the baseline QIM day was chosen: cell 44, `s:g10:22>g10:23|0`, 136.9 m, two lanes, 1.1 veh/s, 8,627 entries a day. Its capacity was cut on 06:00–10:00 (manifest windows; derivation in `manifests/BOTTLENECK_THROUGH_DERIVATION.json`). The ten upstream hops within 1.9 km are watched. Table F.2 gives the spillback observables. The other results are:

- *Delay and completion.* At 10 % the mean outward trip time rises from 658 to 2,224 s (SQ) or 2,318 s (KW) at Δt = 10 s, and the longest trip is 12,408 / 13,593 s. At 20 % the means are 1,289 / 1,319 s, and at 30 % they are 761 / 767 s. A cut to 50 % (0.55 veh/s) adds only 7,424 veh·s and blocks no link, so no queue of consequence forms. Every scenario completes every trip by 24:00, and the stuck-state census finds no gridlock cycle at 21,600, 30,000, 36,000, 43,200 or 86,400 s.
- *Onset and propagation.* At 10 % the first upstream link blocks about 4,450 s after the cut begins (26,050–26,070 s). The queue reaches 1.9 km after about 3 h (32,400–32,550 s), an effective front speed of 0.29–0.30 m/s from the first blocked link to the farthest one. At 20 % and 30 % the front reaches 1.8 km after 2.1–3.0 h. A least-squares speed over all blocked links is not used, because the watched links lie on several branches.
- *Recovery.* After the cut is lifted at 36,000 s, the last blocked link empties (to 20 % of its storage) after 4,220–4,480 s at 10 % and 1,050–2,010 s at 20 %. At 30 % the queue is gone before the cut ends.
- *Time grid under congestion.* At 10 % the added delay changes by −4.7 to −4.8 % from Δt = 10 to 5 s and by +1.3 to +1.8 % from 5 to 2.5 s. At 20 % it changes by −13 % and then −4 %, and at 30 % by −0.3 to −1 % and then −7 to −8 %. Delay near a critical bottleneck is ill-conditioned: a small change in effective discharge changes queue growth strongly. Delay-based scenario studies therefore need Δt ≤ 2.5 s or the source-admission repair of Section L. The completion curves change by at most 0.61 % of demand, and nothing is left incomplete, so the overloaded T04 criterion passes in every case.

### G.4 Bypass

The bypass response is zero by construction. Routes are fixed when the trips are generated, and QIM has no route choice (AKM4 E4, dynamic routing, was not selected). The extension-route mechanism of the freight tours shows that routes can be added to a running QIM, but no route-choice module exists. This part of G4 is blocked.

Status of G4: partial. Delay and waiting are consistent with the earlier study. Spillback onset, extent, front speed and recovery are measured on the through link for three severities and three steps. Bypass is blocked.

## H. G1 resources, G2 restart and determinism

### H.1 G1: resources under the product limits

Every run in this report was executed by `run_qim.sh`: one thread, an empty environment, `LC_ALL=C` and `prlimit --as=8589934592` (address space 8 GiB). The workstation (AMD Ryzen 9 5900X, 12 cores) was shared with the user's other jobs (load average 8–10), so wall times are upper values. The selected law (KW, Δt = 10 s) was run three times per city:

| | Valley | River | Coastal |
|---|---|---|---|
| wall, runs 1 / 2 / 3 (s) | 17.0 / 11.1 / 12.1 | 76.2 / 52.1 / 49.0 | 43.5 / 31.5 / 31.0 |
| of which original registry build (s) | 6.6 / 3.8 / 4.8 | 57.9 / 39.8 / 37.5 | 31.6 / 22.7 / 22.6 |
| of which simulation (s) | 9.1 / 6.3 / 6.1 | 11.5 / 7.5 / 7.3 | 8.2 / 6.0 / 5.7 |
| peak RSS (GiB) | 0.49 | 2.46 | 1.22 |
| canonical state at 24:00 (MB) | 19.6 | 86.7 | 43.5 |
| state digests equal across the three runs | yes (4 of 4) | yes | yes |

The largest measured cases are River at Δt = 2.5 s (58.8 s, 2.46 GiB), River at replica m = 4 (68.4 s, 2.47 GiB) and the Valley 10 % bottleneck day at Δt = 2.5 s (43.0 s, 0.68 GiB). All runs are far inside the 600 s / 4 GiB design margin and the 7,200 s / 8 GiB hard limit.

*Internal accounting of the new representation* (declared, not claimed to pass the original accounting):

- Resident model state is the canonical QIMSTAT3 state: atoms, cells, debts, holes, claims, events, freight ledger and product ledgers. It is 19.6 / 86.7 / 43.5 MB at 24:00 and 33.4 / 100.7 / 55.2 MB at m = 4, which is 3–4 % of the peak RSS.
- The rest of the RSS is the shared loader's registry and route tables plus scratch (per-step node vectors and the event queue). These are not separated.
- Validation (invariant check and final encode) takes 0.02–0.11 s.
- The checkpoint is the canonical state written by `--save` (18.5–19.5 MB in the Valley restart cases).

The registry build takes 34–40 % of the wall time in Valley and 72–77 % in River and Coastal. It is the original loader, unchanged, and the first target if the time budget ever matters.

### H.2 G2: restart under active congestion

In each case one fresh process saves the state, and another fresh process resumes from it and continues to 86,400 s. In all six cases the resumed run's digest at 86,400 s equals the uninterrupted run:

- the 10 % through-link bottleneck, SQ and KW, saved at 30,000 s (queue growing) and at 37,800 s (recovery after the cut is lifted);
- the existing bottleneck, all day, SQ and KW, saved at 30,000 s.

The saved states contain:

- 51–68 approaches owing service;
- 1,658–2,524 holes in transit (KW);
- 68–821 vehicles waiting at sources;
- a source holding a whole-footprint claim and a pending flow credit (4 of 6 states);
- 10 freight tours in progress with 68–75 consignments already delivered;
- 1–2 buses on the road.

No bus passenger was on board at those times (the day has one bus passenger), so a passenger restart is covered by the code path but not by a case. The F2 restarts at 30,000 s on the three baseline days were also equal.

### H.3 Determinism across machines

This check closes ERR2 for this branch. Commit `e7ac5543` was built independently on the workstation (rustc 1.99.0, binary `0324096e…`) and in a cloud sandbox (Intel Xeon 2.30 GHz VM, rustc 1.97.0, binary `5c8e8436…`). It produced the same Valley state digests at 25,200, 30,000, 43,200 and 86,400 s for SQ and for KW (8 of 8; `xm/CROSS_MACHINE_F3.json`). The scope is this commit, Valley, Δt = 10 s and these two laws. River and Coastal were not compared across machines. The diagnostics added afterwards (F4) leave the transition unchanged: the F4 binary reproduces the F3 digests of all seven bottleneck runs (35 of 35).

## I. Product functions

### I.1 Separate ledgers

| KW, Δt = 10 s | Valley | River | Coastal |
|---|---|---|---|
| vehicle trips completed = offered: car / freight legs / bus runs | 57,096 / 394 / 24 | 57,340 / 988 / 24 | 47,814 / 846 / 24 |
| car person-legs supported = completed | 71,370 | 71,676 | 59,768 |
| internal person-legs (no road) | 746 | 392 | 286 |
| bus person-legs supported / completed | 2 / 1 | 0 / 0 | 0 / 0 |
| unsupported requested person-legs | 47,884 | 47,934 | 39,948 |
| supported share of requested person-legs | 60.10 % | 60.06 % | 60.05 % |
| bus runs operated / passengers boarded | 24 / 1 | 24 / 0 | 24 / 0 |
| cargo delivered / requested (kg) | 998.825 / 998.825 | 999.850 / 999.850 | 999.600 / 999.600 |

Offered vehicle trips complete fully. Requested person-legs are 60 % supported, and every supported leg completes, except one of the two Valley bus legs. Buses run their full schedule almost empty. These are three different statements, and the receipts keep them apart (`product.vehicle_trips`, `product.person_legs`, `product.bus`). QIM-KW is a road-transport core, not MetroFlow complete.

### I.2 What the architecture keeps for the missing functions

QIM keeps the elements that the missing functions attach to:

- persistent atoms with owner legs (identity per vehicle and per person group);
- a route table that accepts routes at run time (used by the freight tours);
- per-leg chaining of trips in the event calendar (freight tours, bus runs);
- one canonical state that encodes all of these.

The missing functions and where they would attach:

| Missing function | Where it attaches | Existing research input |
|---|---|---|
| bus passenger service | boarding at stops already exists for the original 24 runs; a richer schedule is an input | AKM3 alternative bus service (48 runs, 198.4 Valley person-legs); AKM4 E2 residual |
| non-car modes and accessibility | needs a pedestrian / transit access graph, absent from the manifests | none in this branch |
| dynamic route choice and bypass | choice at release or at nodes, adding routes through the run-time route table | AKM4 E4 (not selected) |
| induced demand and LUTI | needs the product ledgers (times by origin–destination and mode) as input | AKM D08 Rust LUTI (research) |

Status: derived. Nothing in this table is implemented on this branch.

## J. Reuse of the research lineages and the relation to E1

| Research item | Decision | Reason |
|---|---|---|
| K12 triangular-supply link law (LTM, w = 5 m/s) | consumed, as QIM-KW | same link-boundary wave physics in integer form, checked against LWR |
| K12 weighted owner cohorts, tail completion, index-priority node, fixed input pins | not consumed | fluid identity, a different time observable and node priority; QIM keeps integer atoms, per-vehicle times and progressive filling |
| K12 / AKM3 ledger partition (supported, unassessed, source ledger by mode) | consumed in design | QIM's product ledger separates requested-supported, completed and unsupported person-legs from vehicle trips |
| AKM3 alternative bus service | not consumed; candidate input | bus restoration (Section I.2) |
| marked cumulative transport | not consumed | integer atoms carry identity, so marks are redundant inside QIM; useful for an independent fluid verifier |
| coupled-rank macro integration (AKM4 E8) | not consumed | QIM advances integer events per step; there is no macro step to integrate |
| weighted max–min allocation certificate (E8) | verifier candidate, not wired in | QIM's node model is progressive filling, i.e. a weighted max–min allocation; the certificate could check each step's node allocation offline (the G5 merge fixture checks it on one case) |
| E1 ordered finite-acceleration law | relation stated; E1 stays PARTIAL | QIM's free traversal is the single-vehicle finite-response law (closed form = RK4 within 2.5e-9). Interactions inside a link are replaced by FIFO stop-line queues and backward-travelling holes. E1's open question is the convergence of the interacting ordered law, which QIM neither uses nor settles. |
| Lagrangian LWR (Leclercq and Bécarie 2012) | not implemented | needed only if within-link trajectories become observables |

## K. G8 accounting

| Root cause | Differentiated repairs | Outcome | Failed candidate kept as |
|---|---|---|---|
| reservation deadlock of fractional storage credit (G0) | 1: whole-footprint admission (F2) | no reservation deadlock in 2,996 networks | `admission=v2` |
| server convention at the stop line, found by G5 | 1: passage convention (F3) | KW meets LWR onset, load and recovery | the legacy rule keeps the server convention |
| one truck per cargo source (G7) | 1: consignment tours (F2) | 20 / 50 / 44 trucks; all consignments delivered | `freight=legacy` |
| blocked KW links missed by an occupied-length criterion (analysis) | 1: holes column in the watch rows and the blocked-link criterion (F4) | KW onset at 10 % corrected from 400–670 s later to 10–20 s earlier than SQ | `g4b_summary.json` (flagged) |
| SQ onset ahead of its derived prediction at Δt = 5 s, 50 % cut | 0 | representation approximation of the reference law; tolerance unchanged | — |
| existing G4 group cannot spill back (route-origin link) | 0 (experiment design, not a defect) | through-link experiment added | existing experiment kept |
| absorbing jam of the bulk law with integer atoms | 0 | control law only (audit C.3) | `v03-bulk` |

The KW hole test was rewritten as bounds after the passage change. That was a test assertion, not a model repair. No candidate was renamed, and no failure count was reset. Each root cause used at most one differentiated repair.

## L. Selection, remaining problems, deliverables and reproduction

### L.1 Result

The selected law is QIM-KW, with Δt = 5 s for acceptance runs (Δt = 10 s meets T04 but lies 2.2–2.4 % above the extrapolated limit) and Δt ≤ 2.5 s for delay studies near critical bottlenecks. QIM-SQ is the reference law. QIM-PQ is rejected for congested use. K12 is not selected as the runtime model, and its link law is consumed. The original bulk law is the control. The legacy admission, the server convention and the per-source freight are kept for evidence. None of this is a release, a main merge or an E9 decision.

### L.2 Remaining problems (minimal set, in order of effect on the product)

1. Fixed routes. There is no route choice, so the bypass response of G4 is blocked, and induced demand and LUTI cannot be reached.
2. Person-leg support is 60 %. Bus passengers are nearly absent, non-car modes need an access graph, and there is no accessibility measure.
3. Source admission at step boundaries. It is the first-order Δt error (10.0 / 5.0 / 2.7 s of wait per car) and makes delay near critical bottlenecks step-sensitive (−13 % from 10 to 5 s at the 20 % cut). The repair is event-time source admission within the step, by analogy with the passage convention.
4. The freight service standard is missing (mean delay 40–43 min from ready time), and the tour builder has no unit test.
5. The release-hour integerization error reaches 110 vehicles in an hour. It matters only if hourly totals become acceptance observables; sampling in release-time order would repair it.
6. The K12 head-to-head on modified geometry is blocked by K12's input pins and its missing capacity-window input. It needs a model-input change in the AKM3 crate.
7. The network spillback front is measured by the farthest blocked link. A path-based front observable is still to be defined.
8. Physical gridlock on small cyclic networks is classified (census) but not resolved. The product needs a gridlock policy.
9. No independent reviewer has audited this branch. River and Coastal were not compared across machines.

### L.3 Deliverables

| Requested | Where |
|---|---|
| code | `crates/metroflow-rust/src/v1_qim_road.rs` (qim-road-v3: laws, admission, passage convention, census, tests, fixture exporters), `crates/metroflow-rust/src/v1_qim_engine.rs` (qim-engine-v1: run specification, consignments and tours, integerization audit, QIMSTAT3, product ledgers, state census, watch), `crates/metroflow-rust/src/bin/metroflow-qim-run.rs`, `tools/research/qim_reference.py`, `tools/research/qim_g5_reference.py` |
| mathematical basis | B.2 (no reservation deadlock), C.1 (passage convention), C.3 (LWR predictions and the SQ step-convention prediction), D.2 (systematic-sampling guarantee), E.1 (Richardson limit) |
| experiment results | Sections B–I; summaries in `artifacts/qim_followup_20261202/summaries/` |
| relation between the original and the new contract | Section A |
| selected law and rejected candidates | F.5, L.1, K |
| reproducible backup | L.4 |
| remaining minimal problems | L.2 |

### L.4 Reproduction and backup

The evidence directory `artifacts/qim_followup_20261202/` holds the run, lane, restart and analysis scripts, the manifest derivations (the derived manifests are reproduced from the committed original manifest by these scripts), every summary used in this report, and the machine-readable `EVIDENCE_MANIFEST_FOLLOWUP.json`. The raw receipts (1.6 GB, mostly per-step watch series) are kept in the workstation's raw directory and archived in the backup.

```
cargo test --release --features native-cli -p metroflow-rust --lib qim -- --test-threads=1
QIM_G0_SEEDS=3000 QIM_G0_REPORT=ring.json cargo test --release --features native-cli -p metroflow-rust --lib g0_ring_search -- --test-threads=1 --nocapture
QIM_G5_CASES=g5.json cargo test --release --features native-cli -p metroflow-rust --lib qim_export_g5_cases -- --ignored
python3 -I tools/research/qim_g5_reference.py g5.json g5_report.json
QIM_REFERENCE_CASES=c.json QIM_REFERENCE_ADMISSION=whole QIM_REFERENCE_LAW=kw cargo test --release --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored
python3 -I tools/research/qim_reference.py c.json
cargo build --release --features native-cli -p metroflow-rust --bin metroflow-qim-run
metroflow-qim-run MANIFEST 86400 OUT.json "25200,30000,43200,86400" "kinematic-wave"
metroflow-qim-run --save MANIFEST AT_S "kinematic-wave" STATE.bin SAVE.json
metroflow-qim-run --resume MANIFEST STATE.bin 86400 "kinematic-wave" OUT.json
```

The backup in `/home/cosmosapjw/research_backups/metroflow_qim_followup_20261202/` follows the audit's pattern:

- an incremental git bundle of the branch over `933c5b67`;
- a compressed archive of the raw directory, without the executables and the derived manifests, which are rebuildable;
- a SHA-256 list of every raw file;
- `backup_and_verify.sh`, which restores the bundle into a throw-away clone, compares the tree with the branch, unpacks the archive and checks every file against the list;
- `BACKUP_RECEIPT.txt`, the record of that check.

Nothing is deleted.

### L.5 References

- Agarwal, A., Lämmel, G., Nagel, K. (2018). Incorporating within link dynamics in an agent-based computationally faster and scalable queue model. *Transportmetrica A* 14(5–6), 520–541. doi:10.1080/23249935.2017.1364802.
- Charypar, D., Axhausen, K. W., Nagel, K. (2007). Event-driven queue-based traffic flow microsimulation. *Transportation Research Record* 2003, 35–40. doi:10.3141/2003-05.
- Gawron, C. (1998). An iterative algorithm to determine the dynamic user equilibrium in a traffic simulation model. *International Journal of Modern Physics C* 9(3), 393–407.
- Leclercq, L., Bécarie, C. (2012). A meso LWR model designed for network applications. TRB Annual Meeting.
- Newell, G. F. (2002). A simplified car-following theory: a lower order model. *Transportation Research Part B* 36(3), 195–205.
- Vickrey, W. S. (1969). Congestion theory and transport investment. *American Economic Review* 59(2), 251–260.
- Yperman, I. (2007). *The Link Transmission Model for dynamic network loading*. PhD thesis, KU Leuven.

## Errata after the independent review of 2026-12-02 (appended; the text above is unchanged)

Details, tests and evidence: `docs/research/QIM_KW_ROUTING_20261202.md`, Sections B-D.

1. *Section B.2 (Proposition) and summary item 1.* The proposition is false as written without
   finite demand, two proof steps do not hold under continuing flow, and it used an unvalidated
   precondition (every route cell stores the routed footprint). Replaced by: (i) no reservation
   deadlock in any permanent stop; (ii) with finite demand every vehicle exits unless the run ends
   in a physical gridlock cycle; (iii) no bound on waiting. The precondition is now validated at
   the offer. The randomized result (0 reservation deadlocks in 2,996 networks) stands. The
   summary's citation "Proposition B.1" should read B.2.
2. *Section B.1, "Competing heads are taken in order of readiness, with the cell index as
   tie-break".* The ready offset is clamped at the step start, so every head waiting at a step
   start ties and the cell index decided. Under contested storage this gave cell-index priority,
   not the node model's weights (100:0 at weights 1:3). Repaired in qim-road-v4 (`merge=fair`).
3. *Section C.1, "Merge shares, FIFO and the receiving budget are unchanged".* True for
   receive-limited merges; false for storage-limited merges in qim-road-v3 (item 2).
4. *Kinematic-wave timing (Sections C, F, G).* qim-road-v3 let a vehicle enter storage up to one
   step before the hole that freed it reached the upstream end, so jam fronts moved too fast by up
   to Δt per link. The KW backward-wave timing claims of G5/G6 and the G4 spillback speeds of this
   report were obtained with that defect. qim-road-v4 releases each hole at its arrival time; the
   G4 bottleneck rerun with v4 gives the same spillback geometry at Δt = 10, 5, 2.5 and 1.25 s
   (onset 26,030-26,042.5 s, farthest blocked 1,766 m, recovery 4,590-4,617.5 s after removal).
5. *Section E (T04).* The source admission lag of about 1.5 Δt was the dominant time-grid error.
   With event-time sources (qim-engine-v2) the underloaded errors fall from 7.6/3.7 s to 2.4/1.3 s.
