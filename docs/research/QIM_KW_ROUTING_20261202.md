# QIM-KW causality contract, event-time sources and dynamic route choice (2026-12-02)

Branch `research/qim-kw-routing-20261202`, created from `research/qim-g0g8-followup-20261202` at
`c31cc96cfe7eed5544b1a0d26bddf25ab8c616fa`. Commits: R1 `775c1414` (road v4, engine v2a), R2
`f3455510` (dynamic route choice, freight tour test), R3 (experiments, report; this document).
Model identities: `qim-engine-v2+qim-road-v4+kinematic-wave-holes-finite-response+whole-footprint+w5`
(fixed routes) and the same with `+route-dyn-u60-r0.15-a60-m2-g300` (dynamic route choice). The
modes `holes=step;source=step;merge=index` reproduce the previous identity's transition
(`...+holes-step+source-step+merge-index`). The original V03 exact lane, its checkpoints, its 0/9
and 0/3 acceptance states, failure records and canon are untouched; E1's unresolved interacting
kinetic foundation is not addressed here. This is not a release, a main merge or an E9 approval.

Claim status labels: *implementation-verified* (code and tests agree with the stated contract),
*numerically checked* (city or reference runs), *derived* (argument on the code's rules),
*not established*.

## 0. Summary

### 0.1 Scientific results on QIM-KW

1. *KW hole maturity (review 2.1).* In qim-road-v3 a crossing could use storage whose hole had
   not yet reached the cell's upstream end: holes arriving anywhere in (t, t+Δt] were credited at
   the step start, so an entry could precede the hole's arrival by up to Δt and the jam front moved
   too fast by up to Δt per link. qim-road-v4 releases each hole at its own arrival time, an event
   boundary of the node loop. A crossing is never earlier than the maturity of the storage it uses
   (0 violations against 1,175 in v3's randomized case), and a jammed corridor empties exactly at
   T_g + (n-k) L/w for Δt = 10, 5, 2.5 s and L/w not a multiple of Δt. Implementation-verified.
2. *Passage capacity contract (review 2.2).* For every approach, cumulative crossings = service
   credited + outstanding debt, with the debt in [0, 1] vehicle; over any window an approach
   crosses at most its allocated service + 1 vehicle and a receiving cell admits at most its
   receiving capacity + k_j vehicles (k_j approaches feeding it). The contract held in v3; the
   node allocation did not: storage released to several free approaches went by cell index
   (100:0 at weights 1:3, reversed by relabelling). v4 apportions contested storage by the node
   weights (25:75 at 1:3, label invariant). Implementation-verified.
3. *G0 scope (review 2.3).* The 2,996-network result stands under v4 (0 reservation deadlocks),
   but the written proposition was too strong. The corrected statement (Section B.3): no
   reservation deadlock in any permanent stop; with finite demand every vehicle exits unless the
   run ends in a physical gridlock cycle; no bound on waiting. The storage >= footprint assumption
   is now validated. Physical gridlocks in the random rings rise from 182 to 425 (KW) and from 239
   to 387 (SQ) of 2,996, mainly because merges now follow the node weights instead of cell order.
4. *Event-time source admission.* Offers are admitted inside the step at their own time, on the
   receiving rate and storage that node service leaves. The source wait per car falls from
   10.0/5.0/2.7 s (Δt = 10/5/2.5 s) to 0.18/0.09/0.06 s in Valley, and the T04 time-grid error of
   the underloaded mean trip time from 7.6 s and 3.7 s to 2.4 s and 1.3 s in all three cities
   (tolerance 12.5-13.7 s). Both laws extrapolate to the same Δt -> 0 limit (about 643 s in
   Valley). On the through-link bottleneck the spillback onset, extent and recovery agree within
   12.5 s, 0 m and 27.5 s across Δt = 10, 5, 2.5 and 1.25 s. Numerically checked.
5. *Route choice on QIM-KW.* Reactive route choice with lagged link costs (Section E) removes 99 %
   of the delay added by a 10 % through-link bottleneck in Valley (13,220 to 150 veh-h), mainly by
   moving 2,107 of the 8,807 daily users of the g10 bridge to the g34 bridge 24 blocks east. A
   bypass branching at the bridge head is never chosen: the bottleneck is receive-limited, its queue
   stands on the bridge, a single FIFO lane group, and link-level costs attribute the delay to the
   bridge, which the bypass path shares. A second crossing upstream of the queue's tail is used by
   2,299 trips and lowers the delay by a further 58 %, while 11 % of OD pairs get slower, mostly by
   seconds (Section F). Numerically checked; the link-level attribution is a stated limitation. The
   numbers are from the route-choice build repaired after an independent review (Section L).

### 0.2 MetroFlow product progress

- Dynamic route choice is consumed by the QIM runtime (cars: departure and en-route; freight and
  buses keep their routes), deterministic, restartable from a fresh process, and bit-identical to
  fixed routing when switched off. No dynamic user equilibrium and no induced demand.
- The G4 bottleneck/bypass question is evaluated with real runs (Section F): fixed versus dynamic
  routes, a bypass at the bridge head and a second crossing, the same law and demand, Δt = 5 and
  10 s.
- Exports: per-trip table (original and final route, switches, times) and time-dependent OD
  costs between route origins and destinations, usable for accessibility.
- Freight: consolidation unchanged; the tour builder now has a contract test (capacity, stops,
  ready time, connected legs, split and merge, restart with trucks in flight, completion).
- Multimodal and LUTI: connection points fixed in Section G; walking, cycling and transit are not
  implemented; the 40 % unsupported person-legs stay in the denominator.
- Resources: every run is inside the 600 s / 4 GiB design target (largest 96.5 s and 2.46 GiB);
  dynamic routing adds 1.9-4.1 % of the engine's wall time (Section H).

QIM-KW is therefore a usable link law with a stated causality and capacity contract; MetroFlow is
not complete (no multimodal person movement, no LUTI coupling in the runtime, route choice for
cars only, one city per run).

## A. Scope, base and rules kept

- Base `c31cc96c`; new branch only; the audit branches, main, release, original checkpoints and
  in-use worktrees were not changed. Event caps, T04 tolerances and acceptance criteria unchanged.
- Rust backend, Python front end; one thread per run; product limits AS 8 GiB (`prlimit`), empty
  environment, `LC_ALL=C`; design target 600 s / 4 GiB, hard limit 7,200 s / 8 GiB.
- Two differentiated repairs per root cause at most. This round used one repair for each of the
  three review findings (hole maturity, contested storage, missing storage precondition), one
  for the route-choice observation bias found by the first city run (Section E.4) and one for the
  route-choice findings of the second independent review (Section L).
- No new full-day failure experiments on the original lane and no toy-solver study were started.
- Raw outputs: `/home/cosmosapjw/metroflow_qim_routing_raw_20261202`; committed evidence:
  `artifacts/qim_kw_routing_20261202/` (r1, r2, r3).

## B. Independent review (items 2.1-2.3)

Three independent reviewers worked on a read-only checkout of `c31cc96c`. They traced the Rust
code and ran the repository's stdlib Python reference (`tools/research/qim_reference.py`, which
replays the Rust events bitwise) on new cases; none of them edited code. Their findings were then
reproduced in Rust tests before any repair.

### B.1 KW hole maturity (2.1)

*Finding (confirmed).* v3 removed holes with release time r <= t + Δt at the step start and formed
the residual storage once per step (`v1_qim_road.rs` lines 495-542 at `c31cc96c`). A crossing at
t + cursor could therefore use storage whose hole arrives later in the same step. Minimal case
(reviewer): one-car cell of 7.5 m, L/w = 1.5 s, Δt = 1 s; B leaves at 30.0 s, its hole matures at
31.5 s, A enters at 31.0 s, so for 0.5 s the cell holds 10 m in 7.5 m. The repository's own
hole-time test accepted the worst case (entry 10 s before the hole's arrival at Δt = 10 s), and on a
jammed corridor the front moved by δ = (L/w mod Δt) per link too fast (-10 to -50 s over five
200 m links at Δt = 10 s). The step-end check of the storage inequality could not see it.

*Repair (qim-road-v4, mode `holes=event`).* Holes are released only up to the step start; a hole
arriving inside the step is credited at its own arrival time, which enters the node loop's set of
future events when a ready head is blocked by storage. Source admission uses the cell's storage
profile, including the hole arrivals of the step. Holes created inside a step are released from
the next step on (late by less than Δt, never early).

*Tests.* `kw_crossing_never_uses_immature_holes`: 30 entries, 0 violations (v3: 28 entries early);
random replay: 0 violations (v3: 1,175, worst 24 m). `kw_jammed_corridor_front_moves_at_w`: first
entry into link k at T_g + (n-k) L/w within 1e-6 s for Δt = 10, 5, 2.5 s and L/w = 40, 38, 41 s.
`kinematic_wave_delays_space_release_by_hole_travel_time` tightened from L/w - Δt to L/w (gaps now
exactly 20 s and 40 s). Status: implementation-verified.

### B.2 Passage debt and node allocation (2.2)

*Accounting (confirmed, held in v3).* For an approach i, let N_i be its cumulative crossings, D_i
the debt of its last crossing still unpaid and S_i the service paid at the node allocation rates
(progressive filling with the node weights, receiving rates shared among debtors). Then
N_i = S_i + D_i with D_i in [0, 1] (atoms have mass 1). Consequences:

- per approach and any window [a, b]: N_i[a, b] <= integral of the allocated rate + 1 vehicle
  <= integral of send x capacity factor x green + 1; a saturated approach discharges at its
  allocated rate in the long run; red phases, closures of the approach and closures of the
  receiving cell freeze the debt (no crossing, no payment, no banked capacity);
- per receiving cell j: entries[a, b] <= integral of receive x factor + k_j, k_j the number of
  approaches of j's upstream node with routes into j; source admissions can add one vehicle from
  the carried source debt. Up to k_j vehicles can enter at the same instant (inherited from the
  previous server convention);
- units: the debt is in vehicles (a car and a truck each owe one vehicle of send and receive
  service); storage is in metres (footprints). There is no PCU factor (concern, unchanged).

Test `passage_capacity_contract`: merge of three saturated approaches with weights 1:2:3 into a
receive-limited cell, 720 entries, worst receive excess 0, first 300 entries shared 50/100/150
(exact) for SQ and KW; green 2 s of a 20 s cycle at Δt = 2 s, 99 crossings, worst window excess 0;
a 10 % capacity window with cars and trucks, 300 crossings, worst excess 0. Implementation-verified.

*Finding (confirmed): node allocation under contested storage.* Candidates for one node were taken
in (ready offset, cell index) order, and the ready offset is clamped at the step start, so every
head waiting at a step start tied and the cell index decided which approach got released storage.
With one vehicle of storage released per step, weights 1:1 gave 100:0, weights 1:3 gave 100:0, and
swapping the labels reversed the outcome; this does not shrink as Δt -> 0.

*Repair (mode `merge=fair`).* When the eligible heads of one node need more storage on a receiving
cell than is free, they are ordered by a sequential apportionment of the node weights: every
contest adds w_i / sum(w) to each contender's share, the winner's share drops by 1, ties keep the
(ready, index) order; shares are part of the state (QIMSTAT4). Tests:
`contested_storage_is_shared_by_the_node_model` (20:20 at equal weights) and
`contested_storage_follows_weights_and_is_label_invariant` (25:75 at 1:3 and 75:25 after swapping
the weights, SQ and KW). Implementation-verified.

### B.3 G0: assumptions and scope (2.3)

*Finding.* No liveness defect in the code, but the proposition of the previous report (its
Section B.2) is false as written without finite demand, two proof steps are invalid (holes and
claims lapse one at a time but recur under continuing flow; competition for residual storage was
missing from the list of causes), and it uses an unvalidated storage precondition.

*Corrected statement.* Hypotheses: (A1) a queue law (SQ, KW, PQ; not the V03 bulk control);
(A3) finite non-empty routes; (A4) sinks always accept; (A6) every send and receive rate is
positive except during finitely many finite closure windows and red phases (a signal with green
0 is a permanent red and is not excluded by the constructor); (A7) positive node weights
(validated); (A8) FIFO cells; (A10) node service before source admission; (A11) every cell is an
approach of exactly one node (validated). Further: (A2) finite demand; (A5) every cell on a route
stores at least the footprint routed into it, now validated at the offer (`PHYSICAL_INFEASIBLE`).

- (i) *No reservation deadlock.* In a permanent stop (no crossing or admission after some T*) all
  debts are zero, all holes have arrived and no source claim is held; every remaining head (i -> j)
  has S_j - O_j < f and every remaining source front atom of cell i has S_i - O_i < f. No vehicle
  that fits physically is held for ever by storage held for another vehicle.
- (ii) *Liveness under finite demand (A2).* Every atom exits in finite time unless the run reaches a
  permanent stop of type (i); with (A5) the next-cell chain from any remaining head ends in a cycle
  of non-empty cells, each physically full for the head waiting to enter it (physical gridlock).
- (iii) *No bounded waiting.* A truck competing with a car stream for a 30 m merge cell entered at
  390 s and 790 s (SQ) and 402.9 s and 802.9 s (KW) for 20 and 40 steps of competing demand; every
  vehicle exited. Waits grow with the competing demand (test
  `g0_finite_demand_truck_and_two_truck_gate`).

*Proof of (ii).* (A2) and (A3) give finitely many crossings and admissions, hence a last one at
T*. After T* no debt or hole is created; debts are paid at positive weighted rates whenever the
approach is green and both cells are open; holes arrive within L/w. A held source claim would get
the whole renewed receiving budget (no node debt uses it) and be admitted, so none remains. At
cursor 0 of a later green and open step a remaining head has no debt and a positive budget and no
competitor crosses, so it would cross exactly when S_j - O_j >= f; heads bound for a sink cross
unconditionally. This gives (i) at T*, and the cycle form under (A5).

*Evidence.* The randomized search over 3,000 small cyclic networks under v4 (2,996 draw demand):
0 reservation deadlocks for SQ and KW (v2 rule: 349 and 382). Physical gridlocks rise from 182 to
425 (KW) and from 239 to 387 (SQ). By mode, with the other v4 modes on: index merging gives 283 /
224, step-end sources 397 / 363, step-start holes 398 / 387 (KW / SQ); all three modes off
reproduces the previous round's counts exactly (182 / 239). The rise comes mainly from merging by
the node weights: in the generated rings the node weights are equal, and an entering approach now
gets its share of a merge into the ring, which fills rings more often than an index order that
happened to favour the ring in many generated networks. This is the node model's priority rule
(the roundabout gridlock of entry priority), not a defect; no city run of this round ended with a
gridlock cycle. The gate's literal two-truck case (two 12 m trucks reaching a 20 m cell at once)
deadlocks under the v2 rule and drains under whole-footprint admission. Status: derived, with
implementation-verified tests.

## C. Causality and capacity contract of QIM-KW with the passage convention (deliverable 1)

The contract below holds for `qim-road-v4` with whole-footprint admission and the default modes
`holes=event;source=event;merge=fair`. Each item names the test or check that carries it.

1. *Storage causality.* A vehicle enters cell j at time tau only if
   O_j(tau-) + sum of holes of j with arrival > tau + C_j(tau-) + f <= S_j, with O_j the footprints of
   the vehicles in j, the holes the footprints of departures from j still travelling back at w,
   C_j the source claims and f the entering footprint. (`kw_crossing_never_uses_immature_holes`,
   independent invariant checker `tools/research/qim_v4_invariants.py` on 48 exported cases:
   storage, FIFO, approach capacity, receiving capacity, source causality and route order, 0
   violations for SQ, KW and PQ.)
2. *Wave timing.* Space released by a departure at time x reaches the upstream end at x + L/w; a
   jammed front travels at w exactly; a hole created inside a step is used from the next step on
   (late by less than Δt, never early). (`kw_jammed_corridor_front_moves_at_w`.)
3. *Approach capacity.* Crossings of an approach over any window <= allocated service + 1 vehicle;
   no crossing and no service while red, closed or blocked by a closed receiving cell; the debt
   carries across steps, red phases and checkpoints. (`passage_capacity_contract`.)
4. *Receiving capacity.* Entries into a cell over any window <= receive x factor x window + k_j
   (+1 from a carried source debt); up to k_j entries can share an instant.
5. *Node allocation.* Receiving rates are shared among approach debts by progressive filling with
   the node weights; storage released to several free approaches is apportioned by the same
   weights, independently of cell labels. (`passage_capacity_contract`,
   `contested_storage_follows_weights_and_is_label_invariant`.)
6. *Sources.* An offer is admitted no earlier than its release, on the receiving rate the node
   service leaves and on storage that no crossing of the step needs later; the source approach
   then owes one vehicle of service. Node service keeps priority, so a source can wait without
   bound under continuing through traffic (G0 (iii)).
7. *Liveness.* Section B.3: no reservation deadlock; finite demand drains unless a physical
   gridlock cycle forms; no bounded-waiting claim. Storage >= footprint on every route cell is
   validated at the offer.
8. *Restart.* The QIMSTAT4 state (configuration and modes, cells, debts, merge shares, holes,
   claims, vehicles, freight, events; plus the QIMROUT2 section under dynamic routing) is encoded
   canonically; a fresh-process resume reproduces the continuous run's final digest (Valley KW,
   save at 30,000 s: equal; Section E.3 for dynamic routing).

Not part of the contract: a PCU factor (a truck owes one vehicle of service), lane-level
separation of movements (each cell is one FIFO lane group, Section F.4), and bounded waiting.

## D. Event-time source admission (deliverable 2)

### D.1 Mechanism

The engine hands every event due in (t, t+Δt) to the road with its own time (offers, arrivals,
returns, freight releases, bus departures). The road first runs the node service of the step,
recording per cell the crossings into it, the node service rates into it and the hole arrivals.
Then, for each cell with a source queue, it pays the source approach's debt on the residual
receiving rate (receive minus node service into the cell) and admits the front atom at the
earliest time that is not before its release, at which the debt is paid and the suffix minimum of
the cell's storage profile holds the footprint. The source debt carries to the next step. In v3
every offer waited for the next step start (about Δt/2) and was admitted at the step end (Δt),
an expected source delay of about 1.5 Δt.

### D.2 Refinement on the three cities (QIM-KW, fixed routes)

Underloaded mean outward trip time (release to completion, cars) and its T04 time-grid errors.
The T04 criterion is |m(Δt) - m(Δt/2)| <= max(1 s, 2 % of m(Δt/2)), tolerance 12.5-13.7 s here.

| City | Rule | m(10) | m(5) | m(2.5) | err 10 vs 5 | err 5 vs 2.5 | source wait per car 10/5/2.5 (s) | stop-line wait per car 10/5/2.5 (s) |
|---|---|---|---|---|---|---|---|---|
| Valley | v3 step-end | 658.12 | 650.51 | 646.85 | 7.61 | 3.66 | 10.00 / 5.04 / 2.68 | 1.86 / 1.77 / 1.73 |
| Valley | v4 event | 637.96 | 640.41 | 641.69 | 2.45 | 1.27 | 0.18 / 0.09 / 0.06 | 1.67 / 1.69 / 1.70 |
| River | v3 | 693.54 | 685.92 | 682.19 | 7.62 | 3.73 | 10.00 / 5.02 / 2.62 | 1.34 / 1.25 / 1.18 |
| River | v4 | 673.49 | 675.88 | 677.11 | 2.38 | 1.23 | 0.09 / 0.05 / 0.03 | 1.24 / 1.20 / 1.18 |
| Coastal | v3 | 638.21 | 630.63 | 626.96 | 7.58 | 3.67 | 10.00 / 5.02 / 2.61 | 1.10 / 1.03 / 1.00 |
| Coastal | v4 | 618.18 | 620.60 | 621.85 | 2.42 | 1.24 | 0.06 / 0.03 / 0.02 | 1.04 / 1.00 / 0.99 |

Both rules converge at first order (observed orders 0.94-1.06) to the same limit: Richardson
extrapolation gives 643.4 s (v3) and 643.1 s (v4) in Valley. The v3 error came from the source
lag; the remaining v4 error has the opposite sign and a third of the size. Completion-curve errors
are 0.0001-0.0002 of total demand (criterion 0.02); hourly link entries at noon agree between
Δt = 10 and 2.5 s within an L1 share of 0 (Valley, River) and 0.0004 (Coastal). Every run completes
every vehicle (0 left on the road, no gridlock).

### D.3 Through-link bottleneck refinement

Valley, cell 44 (`s:g10:22>g10:23|0`, first link after the g10 bridge) at 10 % or 20 % capacity
on [21,600, 36,000) s, fixed routes, QIM-KW; blocked = storage held by vehicles and holes in
transit within one truck footprint of the storage; recovery = first time after 36,000 s at which a
blocked cell holds at most 20 % of its storage.

| Case | Δt (s) | mean outward (s) | added wait (veh-h) | spillback onset (s) | farthest blocked (m) | last recovery after removal (s) |
|---|---|---|---|---|---|---|
| 10 %, v4 | 10 / 5 / 2.5 / 1.25 | 2302.9 / 2310.4 / 2326.6 / 2339.1 | 13,145 / 13,185 / 13,303 / n.a. | 26,030 / 26,040 / 26,042.5 / 26,036.25 | 1,766 at every Δt | 4,590 / 4,610 / 4,610 / 4,617.5 |
| 10 %, v3 | 10 / 5 / 2.5 | 2317.7 / 2231.6 / 2257.1 | 13,106 / 12,484 / 12,713 | 26,050 / 26,050 / 26,047.5 | 1,900 at every Δt | 4,480 / 4,320 / 4,367.5 |
| 20 %, v4 | 10 / 5 / 2.5 / 1.25 | 1303.6 / 1311.9 / 1325.6 / 1331.1 | 5,246 / 5,292 / 5,390 / n.a. | 26,360 / 26,350 / 26,352.5 / 26,350 | 1,766 | 2,060 / 2,075 / 2,202.5 / 2,227.5 |
| 20 %, v3 | 10 / 5 / 2.5 | 1318.8 / 1227.9 / 1202.3 | 5,208 / 4,551 / 4,379 | 26,380 / 26,360 / 26,357.5 | 1,766 | 2,010 / 1,110 / 1,395 |

Under v4 the mean trip time moves by 0.3-0.7 % per halving of Δt and the spillback geometry is the
same at every Δt; under v3 it moved by up to 3.7 % between 10 s and 5 s (the early use of
immature holes and the source lag both depend on Δt; they were not separated). The v4 differences do not halve with each
halving of Δt (7.5, 16.2, 12.5 s for 10 %), so no convergence order is claimed for the bottleneck
day; the relative change stays below the T04 tolerance (2 %). Numerically checked.

### D.4 Step recommendation

Keep Δt = 5 s as the default. With v4 the underloaded error is 2.4 s at Δt = 10 s and 1.2 s at
5 s (tolerance about 13 s), so Δt = 10 s is acceptable for exploratory city days; spillback
timing studies should use 2.5 s, which places the onset within 6.25 s and the last recovery
within 25 s of the 1.25 s reference (Δt = 10 s: 10 s and 167.5 s). Run time does not decide the choice: a Valley day takes 10.5, 11.9 and 14.9 s of
process time at Δt = 10, 5 and 2.5 s, a River day 48.6-55.1 s.

## E. Dynamic route choice in the runtime (deliverable 3)

### E.1 What was reused

- *Registry routes.* Car, freight and bus trips carry route tags of the original registry
  (`unique_paths` 38,916 in Valley); `QimRouting::from_manifest` rebuilds the original routing
  graph (route arcs, free route costs, allowed turns) and is reused for the link graph.
- *Runtime extension routes.* The road already accepted an extension of the route registry
  (freight tour legs, `extra_routes`); dynamic routes are interned in the same extension, so the
  road law needed no change.
- *Original engine.* The native engine has an explicitly checked single-vehicle route variant
  ("physical suffix", `v1_engine.rs` around line 3056) and a read-only graph-edit review (line
  3089): both keep the travelled prefix, the owner and the destination and refuse to touch live
  commitments. The QIM route choice keeps the same rules.
- *AKM D07 causal routing* (`docs/research/AKM_D07_CAUSAL_ROUTING_20261128.md`): with suffix cost
  errors at most epsilon, a switch with estimated gain > 2 epsilon has positive true gain; delayed
  relaxation of a two-route share is stable iff lambda g < 1. Used as the rationale for absolute
  and relative gain thresholds, a refresh period and switch limits; no parameter was fitted.
- *AKM4 E4* (`docs/akm4/RESEARCH_SSOT_KO.md`, existing E4): on its first-order reference city a
  dynamic policy was not selected (mean elapsed worse than fixed; different information regimes
  chose identical paths). This is a warning against claiming improvement from route choice in
  general; the Valley results below are specific to a strong exogenous bottleneck.
- *Not reused*: the AKM causal-routing state (`causal_routing.rs`) and E4 consumer are bound to the
  AKM3 dynamic-carrier road; the older reroute helpers in `lib.rs` (`reroute.rs`, ranked route
  candidates) work on the pre-V1 data structures. Both would need an adapter larger than the
  route-choice module itself.

### E.2 Model

*Link costs.* c_l = f_l + d_l. f_l is the manifest's free route cost (length / link speed, the
original router's free time; registry routes stay optimal in free flow).
d_l = max(o_l, r_l / mu_l, w_l, z_l): o_l is an exponential mean (weight 1/2 per refresh) of the
delays observed by vehicles that left l (exit - entry - the class's free traversal time on l),
kept while vehicles wait at the stop line and none left; r_l the vehicles waiting at l's stop
line; mu_l the discharge rate of the movement of l's head, the smaller of l's sending rate (send x
capacity factor in force x replica scale x green share) and the receiving rate of the head's next
cell; w_l the head's current wait at the stop line; z_l the remaining closure time when the head's
next cell is closed. Costs are refreshed every 60 s at step starts.

*Information and causality.* Every input is the current or past road state; announced capacity
windows enter only through the factor in force at the refresh (during a closure the nominal
factor, so no later window is read early), except closures (factor 0), which are schedule
information: a path waits at a link's entry and at its exit while the link is closed, as the road
zeroes both of its rates. Check: a reduced-capacity window on cell 50 starting at 50,000 s leaves
every state digest before it (21,600 to 49,990 s) identical to the run without it. Announced
closure: with both directions of the g10 bridge closed 07:00-12:00 (the V1 bridge-closure control
applied to Valley, Δt = 10 s), fixed routes give a mean outward trip of 12,820 s (max 25,503 s)
and dynamic routes 815.4 s (max 11,651 s; 8,744 trips switched at departure, 16 also en route);
every vehicle completes in both. The 46 car trips longer than 5,000 s all start on links whose
head is a fixed-route bus or truck waiting for the closed bridge (cells 36 and 45) or on cell 731;
their origin link is kept, so they wait in that FIFO lane group.

*Search.* Time-dependent shortest path by arrival time (Dijkstra over links with allowed turns;
ties by arrival time then link index; nodes visited by the trip are banned; the search stops when
no label can beat the current route by the required gain). Between refreshes the costs are frozen;
the arrival time at a link's exit is x -> g(x + w_in(x) + c) with w_in and g = identity + w_out
built from closure waits, a composition of nondecreasing maps, so the FIFO condition holds and
label setting is exact (tests `td_path_closure_wait_is_fifo`,
`td_path_free_flow_congestion_bans_and_discharge_rate`). The refreshed snapshots themselves are not
FIFO in time: a link's cost can fall by more than the refresh period when a queue clears or a
capacity window ends; these drops are counted (8 in run C, largest excess 91 s; 1,161 in the
fixed-route bottleneck run, where nobody reroutes) and never used for prediction, so the
approximation is "instantaneous costs, frozen until the next refresh".

*Choice.* Cars only. At departure (offer time) and on entering a link (the turn is taken at that
link's downstream intersection) the trip may replace the remainder of its route; the first link
(origin), the last link (destination), the travelled prefix, the vehicle and its owner leg are
kept. A trip is reconsidered only if the expected delay on its planned remainder is at least
abs_gain = 60 s, and switches only if the gain is at least max(0.15 x remaining cost, 60 s); at
most 2 en-route switches per trip, at least 300 s apart. In free flow the delay terms stay small
(acceleration after a stop and short signal or merge waits), below the 60 s trigger on every
route of the three baseline days, so no trip is reconsidered and fixed and dynamic routing give
identical days (Valley, River and Coastal baselines: 0 evaluations, identical trip times).

*What it is not.* Not a dynamic user equilibrium (no iteration over days), no predictive
information, no departure-time or destination choice, no induced demand. Freight tours and bus runs
keep their routes. Delays are attributed to links, not to movements (Section F.4).

### E.3 State, determinism and restart

Dynamic routes are appended to the road's route extension and the routing state (costs,
observations, accumulators, refresh time, routes, per-trip switch records, counters) is encoded
in a QIMROUT2 section only when routing is dynamic; export settings are not state. With fixed
routing the encoding and every digest are unchanged (Valley with observation-only exports equals R1
bit for bit). On the bridge-closure day (8,744 switched trips, 4,534 dynamic routes) a dynamic run
with OD exports and one without give identical digests, and a fresh-process save at 30,000 s
(inside the closure) and resume to 86,400 s reproduces the final digest. The engine test
`qim_dynamic_routing_switch_contract_and_restart` repeats the round trip in memory and checks
that only cars switch, that a switched route keeps the trip's first and last link and class and is
a chain of allowed turns, and that `route_max` bounds en-route switches (0 allows none).
Implementation-verified.

### E.4 Failure found and repaired (first city run)

The first build measured observed delays against the free route cost (length / link speed). The
car class's free speed (10 m/s) is below the arterial speeds (14-16 m/s), so every arterial
traversal looked delayed: in free flow 42,818 of 57,096 Valley departures were reconsidered (38
switched) and en-route evaluations settled 215 million labels (wall time 18.9 s against 10.5 s).
Measuring delays against the class's free traversal time removed the bias (0 evaluations in free
flow; wall 10.9 s). The free route cost stays the free part of the link cost, so that the
registry routes remain optimal in free flow. One repair for this root cause. A second root cause
(blocked approaches looked free to the router) was found by the independent review and repaired
once (Section L).

### E.5 Exports

- `METROFLOW_QIM_TRIP_TABLE` (+ `METROFLOW_QIM_TRIP_CELLS`, up to 64 cells): per vehicle trip the
  mode, owner leg, original and final route tag, first and last link, departure and en-route
  switches, release, offer, exit and completion times, free costs of both routes and which watched
  links each route uses.
- `METROFLOW_QIM_OD_TIMES` / `METROFLOW_QIM_OD_OUT`: at the requested times, time-dependent
  shortest-path costs between every route origin link and every route destination link (Valley:
  542 origin and 542 destination links, 293,764 pairs per snapshot), with the free-flow costs.

## F. Bottleneck and bypass experiments (deliverable 4)

### F.1 Design

One law (QIM-KW, w = 5 m/s, v4 modes), one demand (Valley weekday, seed 7: 57,096 car, 394
freight and 24 bus trips), Δt = 5 s (default) and 10 s (sensitivity). Bottleneck: cell 44 at 10 %
of its capacity on [21,600, 36,000) s (06:00-10:00), the previous round's G4 through-link case.

- A: original network, fixed routes; A-dyn: dynamic route choice.
- B: bottleneck, fixed routes; C: bottleneck, dynamic; C0: bottleneck, departure choice only.
- D: bottleneck + bypass at the bridge head, dynamic; D-fixed: same network, fixed routes.
- D2: bottleneck + second crossing, dynamic; D2-fixed: fixed routes; A2: second crossing without
  bottleneck (fixed and dynamic).
- Threshold sensitivity (Δt = 5 s): abs_gain 30 s, rel_gain 0.10 for A, C, D and D2.

*Added geometry.* No Valley bypass manifest existed; the V1 definition (`src/metroflow/v1/
scenarios.py`, `city10k_bypass`; `docs/v1/c02/DAY_SCENARIOS_KO.md`) is a real additional directed
legal section, local class, one lane, keeping every request; in the V1 fixture it is a second
connection between the two sides joined by the connector. Two derivations, both recorded with
input and output hashes (`manifests/BYPASS_DERIVATION.json`, `CROSSING_DERIVATION.json`):

- *Bridge-head bypass* `s:g10:22>g10:24|0` (cell 1586): one-lane local road from the bridge head
  g10:22 to the next arterial junction g10:24, parallel to the bottleneck pair 44 + 50; length
  284.2 m (the arterial distance), speed, rates and weight of the local link leaving g10:22, free
  time 35.7 s against 18.4 s on the arterial; turns in from every approach allowed into cell 44,
  turns out as from cell 50. 74 % of cell 44's users continue north through g10:24.
- *Second crossing* `b:g9:20>g9:22|0` (cell 1586): one-lane local bridge one block west of the
  arterial bridge, northbound, length 290.4 m (the bridge span), free time 35.8 s; turns in from
  every link ending at g9:20, out to every link leaving g9:22. Valley's only other bridge is at
  g34, 24 columns east.

Changed manifest fields: link ids, groups, signals, route arcs, route costs, allowed turns, the
incoming list of the receiving node, identity. Calendar, demand, windows and city identity are
unchanged. The original router routes by free time on the executed map, so 49 trips use the
second crossing even with fixed routes; the bridge-head bypass is on no free-time route.

### F.2 Results at Δt = 5 s

Car outward trip time (release to completion), total delay (source wait + stop-line wait, all
classes), switched car trips, users of the added link, spillback of the bottleneck queue.

| Run | mean (s) | p95 (s) | max (s) | delay (veh-h) | switched trips | added-link users | blocked upstream cells / onset (s) / last recovery after 10:00 (s) |
|---|---|---|---|---|---|---|---|
| A | 640.4 | 1043.9 | 1651.4 | 28.3 | - | - | 0 |
| A-dyn | 640.4 | 1043.9 | 1651.4 | 28.3 | 0 | - | 0 |
| B | 2310.4 | 8866.8 | 13389.1 | 13,219.8 | - | - | 29 / 26,040 / 4,610 |
| C | 685.2 | 1192.9 | 2007.9 | 149.8 | 2,107 (2,027 departure, 80 en route) | - | 0 |
| C0 | 687.1 | 1208.7 | 2015.9 | 158.6 | 2,097 (departure only) | - | 0 |
| D | 685.2 | 1192.9 | 2007.9 | 149.8 | 2,107 | 0 | 0 |
| D-fixed | 2310.4 | 8866.8 | 13389.1 | 13,219.8 | - | 0 | 29 / 26,040 / 4,610 |
| A2 (fixed = dyn) | 640.3 | 1043.9 | 1651.4 | 28.1 | 0 | 49 | 0 |
| D2-fixed | 2287.4 | 8823.4 | 13167.0 | 13,037.6 | - | 49 | 29 / 26,045 / 4,575 |
| D2 | 648.3 | 1059.9 | 2129.7 | 63.4 | 2,394 (1,757 departure, 641 en route) | 2,299 | 0 |
| C, abs 30 s | 684.0 | 1185.9 | 2014.2 | 138.5 | 2,112 | - | 0 |
| D, abs 30 s | 684.0 | 1185.9 | 2014.2 | 138.5 | 2,112 | 0 | 0 |
| D2, abs 30 s | 650.2 | 1067.3 | 2064.4 | 76.5 | 2,462 | 2,298 | 0 |

Binary R4 (`e67de546…`, Section L). At Δt = 10 s every run agrees with its Δt = 5 s counterpart
within 0.5 % in mean trip time (A 638.0, B 2302.9, C 683.1, D = C, D2 646.0 s), with 2,110 / 2,386
switched trips in C / D2 and 2,280 users of the second crossing. Every run completes every vehicle,
delivers all 464 consignments (998.8 kg) and leaves the person-leg ledger unchanged (47,884
unsupported legs in the denominator).

*Delay per vehicle by class* (s; cars / freight / buses): A 1.8 / 0.6 / 0.9; B 833.1 / 14.1 /
693.6; C 9.4 / 0.6 / 20.5; D2 4.0 / 0.6 / 0.9. Buses keep their fixed routes: in C the cars avoid
the bottleneck and the buses still pass it.

### F.3 Observables

- *Route change rate.* 3.7 % of car trips switch in C, 4.2 % in D2; 98.6 % (C) and 98.0 % (D2) of
  the switched trips had routes through the bottleneck. En-route switching lowers the remaining
  delay by 6 % against departure choice alone (C 149.8 against C0 158.6 veh-h).
- *Where the traffic goes (congestion transfer).* In C the g10 bridge carries 2,107 fewer vehicles
  and the g34 bridge 2,107 more (5,728 -> 7,835); the links of the corridor to g34 (cells 1108,
  1114, 1104, 1062, 1018) each gain 2,009-2,107 vehicles. In D2 the second crossing carries 2,299
  vehicles; the local links around it gain 2,184 (g9:22 -> g9:23), 1,773 (g10:20 -> g9:20) and
  1,463 (cell 55) entries, and the g34 bridge gains only 141.
- *Per-OD travel times* (trip tables; ODs = first and last link; affected = original route through
  cell 44). B -> C: 1,791 of 3,114 affected ODs faster, 1 slower (+0.1 s); trip-weighted change
  -1,742 s on affected ODs. C -> D2: 1,624 affected ODs faster and 56 slower (174 trips, mean
  +65 s, p95 +279 s); over all 21,212 ODs, 6,495 faster and 2,418 slower (8,578 trips, mean +4.0 s,
  p95 +7.7 s), trip-weighted -18 s. The largest losses are trips that start on the links at the
  second crossing's landing (origin cell 49, g9:22 -> g10:22, up to +321 s): node service has
  priority over source admission, so the diverted through traffic delays local departures there.
- *Braess-type results.* The bridge-head bypass is never used and changes nothing (D = C to the
  last digit at both thresholds and steps; D-fixed = B). The second crossing lowers the total
  delay by 58 % against C (149.8 -> 63.4 veh-h) but makes 11 % of ODs slower, mostly by seconds; no
  network-level Braess paradox here, local losses yes. A lower switching threshold (abs_gain 30 s,
  rel_gain 0.10) helps slightly without the second crossing (C 149.8 -> 138.5 veh-h) and hurts with
  it (D2 63.4 -> 76.5 veh-h, 2,462 against 2,394 switched trips): with two competing alternatives
  the more responsive rule over-reacts.
- *Queue.* With fixed routes the queue spills 1,766 m upstream within the window and clears
  4,610 s after it ends; with route choice (C, C0, D, D2) no cell upstream of the bottleneck is
  ever blocked.
- *OD costs for accessibility* (08:00 snapshot, cost / free-flow cost over 293,764 OD pairs; mean,
  p95, max; the router's own cost model): A 1.014 / 1.026 / 1.22; B 1.497 / 3.66 / 146; C 1.173 /
  2.28 / 16.1; D2 1.037 / 1.18 / 2.7. The mean number of destination links within 15 min is 542 in
  A, 511.7 in B, 540.5 in C and 543 in D2. At 12:00 the snapshots equal free flow; at 18:00 every
  run shows the same evening pattern (mean 1.015, max 1.26).

### F.4 Why the bridge-head bypass is not used

The bottleneck's capacity factor applies to its receiving and its sending rate, so cell 44 never
fills (fixed routes: at most 110 m of 274 m held, at most 8 vehicles at its stop line); the queue
stands on the bridge (cell 0, up to 550 m and 107 vehicles at its stop line), waiting to enter
cell 44. Each cell is one FIFO lane group, so a bypass-bound vehicle on the bridge waits behind the
vehicles bound for cell 44 ahead of it: its individual saving from the bypass is only the delay
inside cells 44 and 50, which is small. The link costs attribute the queue's delay to the bridge
(since R4 through the discharge rate of the bridge head's movement into cell 44, so the bridge
looks expensive from the first queued vehicle on), the bypass path includes the bridge, and route
choice instead moves trips to crossings that avoid the bridge. A second crossing upstream of the
queue's tail is used. The outcome would differ with lane-level movement separation (a turn pocket
for the bypass) or with movement-based path costs; neither is in QIM, so the result is specific to
the single-lane-group link model and to link-level information. It is recorded as a property of
the model, not forced either way.

## G. Multimodal and LUTI preparation; freight (deliverable 5)

### G.1 Interface for further modes

The route-choice layer is a link graph with time-dependent costs and an arrival-time label search;
nothing in it is specific to cars except the class whose free traversal measures delay. Later
modes connect at four points; none is implemented this round.

1. *Graphs.* Walking and cycling need a declared legal pedestrian and cycle graph. The manifests
   have none: AKM4 E2 classifies 50,765.5 interzonal non-car leg equivalents as model-unsupported
   for that reason. A mode graph would enter as further links with their own free costs and no
   road storage, searched by the same `td_path` with a mode-specific successor list.
2. *Transfers.* A transfer is a link between a mode graph and a stop or parking node with a waiting
   cost; transit waiting needs the run schedule (`bus_runs`: route tag, departure, capacity) as
   time-dependent costs. Bus runs keep fixed routes in the road (F.2: they absorb the bottleneck
   delay that cars avoid).
3. *Person-leg ledger.* `persons` keeps requested, released, completed and unsupported counts by
   mode (car, internal, bus, unsupported outward tree). The 47,884 unsupported legs of Valley (about
   40 % of person-legs) stay in the denominator in every run of this round.
4. *Accessibility.* The OD snapshot export (E.5) and the trip table give time-dependent and
   realized OD costs. `lagged_growth::compile_accessibility(city, rows: &[(String, Observation)],
   epoch)` (D08 Rust LUTI) consumes completed observations keyed by block; the adapter needed is
   the mapping from route origin and destination links to blocks (calendar `homes` and `labels`),
   applied to completed trips only (completion time before the epoch), so that the LUTI lag stays
   causal.

### G.2 Reuse check of existing components (no new research loop)

| Component | What it provides | Can QIM use it now? | Connection point |
|---|---|---|---|
| K12 alternative bus service (AKM3 headless, `service_feasibility.rs`) | 48 runs, about 198 supported bus person-legs in Valley against QIM's 2 | No: its runtime pins the original Valley input (1,586 links) and has no window input | export its runs as `(route tag, departure, capacity)` and its passenger groups as QIM bus groups; route tags need registry or extension paths |
| AKM4 E2 original-source service | residual causal bus service, 60.1 % source-wide residual completion; unsupported non-car legs explained by the missing pedestrian graph | Results only (evidence of the gap) | same as K12 for runs; the pedestrian-graph gap is item G.1.1 |
| D08 Rust LUTI (`akm_d08.rs`, `lagged_growth.rs`) | lagged growth from completed accessibility; synthetic one-origin fixture, not the city calendar | The accessibility compiler, yes; the D08 experiment driver, no | G.1.4 adapter from QIM completed trips or OD snapshots to `(block, Observation)` rows |

### G.3 Freight tour builder

Consolidation is unchanged. Test `qim_freight_tour_builder_contract` builds the Valley day twice:
with the default policy (2,000 kg, 20 stops; 464 consignments, 20 tours, all multi-stop, 70 merged
legs, no split) and with 1 kg / 3 stops (1,144 tours, 204 consignments split, 70 merged legs). It
checks: every truck load within capacity and every tour within the stop limit; no tour departs
before its consignments are ready; every leg ends at the node of its consignments and consecutive
legs connect (head node of one leg's last link = tail node of the next leg's first link); every
consignment's cargo is carried exactly once over all parts; a fresh restart with trucks in
flight continues bit for bit; by the end of the day every truck completed its tour and every
consignment is delivered no earlier than it was ready. No freight service-level target is
imposed. Implementation-verified.

## H. Resources (G1 limits)

One thread, AS limit 8 GiB; process wall time and maximum RSS from `/usr/bin/time -v`, including
the original registry build (about 6.5 s for Valley) and the writing of receipts and exports.

| Run | process wall (s) | max RSS (GiB) |
|---|---|---|
| Valley, fixed, no exports, Δt 10 / 5 / 2.5 | 10.5 / 11.9 / 14.9 | 0.49 |
| Valley bottleneck with per-step watch rows, Δt 10 / 5 / 2.5 / 1.25 | 21.4 / 31.7 / 52.7 / 96.5 | 0.53 / 0.60 / 0.75 / 1.04 |
| Valley experiments A-D2 with trip table, OD snapshots and watch rows, Δt 10 / 5 | 19.8-21.5 / 30.1-32.5 | 0.56 / 0.63 |
| River, fixed / dynamic, Δt 5 (R4 binary) | 49.1 / 51.1 | 2.46 |
| Coastal, fixed / dynamic, Δt 5 (R4 binary) | 29.9 / 30.5 | 1.22 |
| River, fixed, Δt 2.5 | 55.1 | 2.46 |

Every run is inside the design target (600 s, 4 GiB); the largest are 96.5 s (Valley bottleneck
at Δt 1.25 s with watch rows) and 2.46 GiB (River). With the R4 binary, dynamic routing costs
1.9 % (Coastal) and 4.1 % (River) of the engine's wall time on the baseline days, where no trip
is reconsidered but every move is observed, and 2.1 % on the bottleneck day (C against B at
Δt 5 s: 2,873 departure and 5,735 en-route evaluations, 7.0 million settled labels); memory is
unchanged at the reported precision. Unit tests of the QIM modules: 24 passed, 2 ignored
exporters, 48 s in release mode (the two engine tests build the Valley day).

## I. Reproducibility

- Commits: R1 `775c1414`, R2 `f3455510`, R3 `674c9139` (report, experiment evidence with the R2
  binary), R4 (review repairs of the route choice, reruns; Section L). Binaries (sha256): R1
  `8d6f920e…` (`metroflow-qim-run.r1`), R2 `f281fe2b…` (`.r2`; the first, biased build `9f1eeb51…`
  is kept as `.r2a`), R4 `e67de546…` (`.r4`). Section F reports R4 runs (`exp4`; summaries and
  the trip tables of B, C and D2 at Δt 5 s in `artifacts/qim_kw_routing_20261202/r4`); the R3 runs
  (`exp`) stay in the raw directory, their summaries in `r3` and their trip tables in commit
  `674c9139`.
- Derived manifests (dt 1.25, bypass, second crossing, future window, bridge closure) with source
  and output hashes: `artifacts/qim_kw_routing_20261202/r3/manifests/*DERIVATION*.json`; generator
  scripts beside them.
- Runs: `run_qim.sh OUT LABEL MANIFEST SPEC [DIGESTS]` (empty environment, AS 8 GiB); lanes
  `lane_r1.sh`, `lane_r2.sh`, `lane_windows.sh`, `lane_exp.sh`, `lane_exp2.sh`, and for R4
  `lane_r4.sh`, `lane_exp4.sh`, `lane_exp4b.sh`; analyses `qim_analyze_r1.py`,
  `qim_analyze_routing_exp.py`, `qim_od_compare.py`, `summarize_r2.py`.
- Evidence summaries: `artifacts/qim_kw_routing_20261202/{r1,r2,r3,r4}`; raw receipts, trip tables
  and OD snapshots stay in the raw directory and its backup (Section K).

## J. Open items and minimal next repairs

1. *Movement-level information.* Path costs are link costs (F.4); since R4 a link's queue term
   uses the discharge rate of its head's movement, but every movement on the link is charged the
   same delay. Minimal next step: attribute stop-line waits to movements (i -> j) and search over
   turns; physically, lane-level separation (turn pockets, KCMB turn-pocket research) decides
   whether a bypass inside a queue can help at all.
2. *Source starvation under diverted through traffic.* Node service has priority over sources
   (C.6); D2 shows local departures delayed by up to 321 s at the second crossing's landing. A
   minimum source share at a node would be a contract change and is not proposed without a
   decision.
3. *Transit in mixed traffic.* Buses keep fixed routes and absorb bottleneck delay (20.5 s per bus
   in C against 9.4 s per car), and on the closure day fixed-route buses and trucks waiting for
   the closed bridge block their approach links for the cars starting there (E.2). Route choice for bus runs is not a fix for scheduled services; bus priority or lanes would
   be a geometry decision.
4. *Freight and multimodal route choice.* Freight tours keep their routes; walking, cycling and
   transit are not modelled (G.1).
5. *Equilibrium and demand response.* No day-to-day learning, no departure-time choice, no induced
   demand; AKM4 E4's negative selection stands.
6. *G0 tests.* The randomized ring search under v4 should be repeated with node weights drawn
   unequally, to separate the merge-priority effect on physical gridlock from the weights.

## K. Backup

`/home/cosmosapjw/research_backups/metroflow_qim_routing_20261202/` holds an incremental git bundle
of this branch over `c31cc96c` (restored into a throw-away clone and compared with the branch
head), a zstd archive of the whole raw directory (receipts, trip tables, OD snapshots, derived
manifests, binaries, scripts, logs; every member re-hashed against `RAW_ALL_SHA256SUMS` on
restore), and `BACKUP_RECEIPT.txt` with sizes, hashes and the restore results. The script
`backup_and_verify.sh` deletes nothing except its own temporary clone; the earlier backups of the
audit and follow-up rounds are kept.

## L. Independent review of the route choice (R2) and its repair (R4)

A fourth independent reviewer read the R2 diff (`775c1414..f3455510`), ran the unit tests, built
both binaries, re-derived the bridge-closure manifest (same hash) and reproduced the dynamic
closure run exactly. Checked without finding: causality of every decision (costs from the step
start; observations of a step used only from the next refresh), exactness of the label search
(FIFO, bound pruning, bans, stamp reuse, path reconstruction), preservation of origin link,
destination link, prefix, class and owner, bit-identity of fixed routing between the R1 and R2
binaries, and the absence of road state that depends on a queued atom's next cell between steps.
A real restart with switched trips (closure day, save inside the closure) reproduced the final
digest. Findings and dispositions:

| # | Finding | Kind | Disposition (R4) |
|---|---|---|---|
| 1 | A blocked approach looked free: the observed-delay mean halved at every refresh while nobody left, and the queue term used the link's own sending rate, so links whose head waited for the closed bridge settled near 50 s, below the 60 s trigger; 83 cars were sent onto such links and 212 car trips exceeded 5,000 s on the closure day | defect (major) | repaired: head's current wait, discharge rate of the head's movement, remaining closure of the head's next cell, no decay while vehicles wait; closure day: 46 trips over 5,000 s, all starting on the blocked links themselves (origin kept) or on cell 731 |
| 2 | `route_max=0` still allowed one en-route switch (limits applied only to trips with a switch record) | defect (minor) | repaired; engine test asserts 0 en-route switches |
| 3 | OD snapshot progress was encoded, so an export setting changed state digests | defect (minor) | repaired: progress recomputed on decode; closure run with and without exports gives identical digests |
| 4 | The committed restart check had no switched trips | concern | closure restart lane (8,744 switched trips) and engine test `qim_dynamic_routing_switch_contract_and_restart` |
| 5 | Delay is charged to the approach link: the queue term underestimated a receive-limited movement, and every movement on the link pays the bottleneck's delay | concern | movement discharge rate added; conclusions stated as conditional on single-FIFO approaches (F.4, J.1) |
| 6 | The router waited for closures only at link entry, while the road also stops sending; during a closure the queue term read the following window | concern | entry and exit waits (new test); nominal factor during closures |
| 7 | Switches did not check storage >= footprint; refresh loop could spin for tiny periods; decode did not validate classes; unparsable trip-table cells were dropped silently | notes | all repaired (switch rejected and counted; one-step advance; class check; error) |
| 8 | Freight test passed silently without its manifest; two "ready" checks hold by construction | notes | the test now fails without the manifest; the checks stay as guards |

Effect on the reported results (Δt = 5 s; R3 = R2 binary, R4 = repaired binary; fixed-route runs
are bit-identical between the two):

| Quantity | R3 | R4 |
|---|---|---|
| C: mean outward / max (s), delay (veh-h) | 708.0 / 3307.3, 291.5 | 685.2 / 2007.9, 149.8 |
| C: switched trips, blocked upstream cells | 2,136, 2 | 2,107, 0 |
| C: delay per bus (s) | 82.4 | 20.5 |
| D (bridge-head bypass) | = C, bypass unused | = C, bypass unused |
| D2: mean outward / max (s), delay (veh-h) | 663.7 / 2435.8, 170.0 | 648.3 / 2129.7, 63.4 |
| D2: users of the second crossing; ODs slower than C | 2,049; 2,285 | 2,299; 2,418 |
| abs_gain 30 s: C / D2 delay (veh-h) | 272.7 / 108.2 | 138.5 / 76.5 |
| Closure day, dynamic: mean / max (s); trips > 5,000 s | 850.5 / 12,337; 212 | 815.4 / 11,651; 46 |

The qualitative conclusions of Section F did not change: route choice removes almost all of the
bottleneck delay by using the other bridge, the bridge-head bypass is never used, the second
crossing is used and helps overall while some ODs lose, and a more responsive switching rule is
not uniformly better. The magnitudes did change, and the R3 numbers are superseded.


## M. Errata and explicit approximations (2026-12-02, multimodal round)

Appended after the user's review; nothing above is rewritten, and no result changes.

*M.1 Scope of the spillback summary (Section 0, item 4).* The bounds "12.5 s, 0 m and 27.5 s
across Δt = 10, 5, 2.5 and 1.25 s" hold for the 10 % through-link cut only (Table D.3: onsets
26,030-26,042.5 s, last recoveries 4,590-4,617.5 s). Under the 20 % cut the onset agrees within
10 s and the farthest blocked cell is the same (1,766 m), but the last recovery differs by 167.5 s
between Δt = 10 s and 1.25 s (2,060 s against 2,227.5 s) and by 25 s between 2.5 s and 1.25 s.
The table values are unchanged; only the summary's scope was too wide. The step recommendation of
D.4 (2.5 s for spillback timing) already quotes the 20 % figures.

*M.2 Approximations of qim-road-v4, stated without changing the law.* (a) Kinematic-wave holes:
the arrival of a hole created in an earlier step is an event boundary of the node loop; a hole
created inside the current step is released from the next step on, even when its arrival falls
inside the current step (storage is freed late by less than Δt, never early). (b) Event-time
source admission is node-first: in each step the node loop serves the approach crossings first;
a source vehicle then enters at the earliest time not before its release at which its source
approach owes no service and the residual receiving rate and the suffix minimum of the cell's
storage profile (storage that no later crossing of the step needs) hold its footprint. A source
never takes receiving capacity or storage from approach traffic within a step; this is a
priority rule, not a fair merge of sources with approaches (a weighted alternative is a separate
experiment identity). (c) The solver is event-driven inside a step but is not an exact
continuous-event solver: hole creation, source admission and node order are resolved per step by
(a) and (b), and Δt stays a numerical parameter. Section D reports convergence trends, not an
order or exactness claim.

*M.3 Early admission of cars with an access walk (found in the multimodal round, measured, law
unchanged).* A car's offer event comes at its release plus its access walk (event time t_e), but
its atom carries the person release as birth (`birth = release.min(t_e)`, kept for the ledger's
birth moment), and the event-time source admission of (b) uses the birth as the earliest
admission time. A car whose offer falls inside a step can therefore enter its first cell from the
step start, up to one step before its offer. Measured with the first-cell entry times of the
multimodal round (Valley, Δt = 5 s; base, bottleneck, second crossing, closure): cars enter on
average 2.0-2.4 s and at most 5.0 s (= Δt) before their offers; freight and bus legs, whose births
are their offer times, never do.
The road ledger's source wait of such a car accrues from the step start, so it includes the same
early part. This is a bias of at most one step on car road times (about -2.4 s on the mean),
smaller than the Δt sensitivity of Section D; the law and all results stay as they are, and an
exact variant (earliest admission at the offer time, release kept for the ledger) would be a new
engine identity.

*M.4 Offer-time admission (2026-12-02, LUTI round, `QIM_LUTI_FEEDBACK_20261202.md` Section B).* The
exact variant named in M.3 now exists under its own identity: spec `admit=offer`, engine identity
suffix `+admit-offer`, state mode bit 3; resume across the two laws is refused. Measured under the law
of this report (birth): 56,560 of 57,096 cars enter before their offer at Δt = 5 s (mean 2.44 s,
max 5 s), 56,818 at 10 s and 56,036 at 2.5 s; trucks and bus legs never. Under the offer law no
vehicle enters before its offer, the car outward mean rises by 2.4 s at Δt = 5 s (640.41 to 642.85 s)
and its Δt error falls from 2.45 to 0.03 s (10 vs 5 s) and from 1.27 to 0.02 s (5 vs 2.5 s). The
results of this report keep their identity (birth law) and stay as recorded.
