# AUDIT B — engine (MetroFlow QIM-KW adaptive routing, A01–A12)

Independent adversarial audit, read-and-run only. Date 2026-12-07.

- Audited checkout: `/home/cosmosapjw/metroflow_q05_replay_20261205`, HEAD `51d03e51`
  (branch `research/adaptive-routing-rkte-execution-20261205`); diff base `2cb38b2e` (ancestor).
- Measured executable: `a11_bin/metroflow-qim-run`, SHA-256 `43e5ec9d…66d2f` (copied to `/tmp/rv_engine/bin`).
  `results/A11/binary_binding.json` binds it to commit `c38a8727` by git blob id; for the 13 engine
  files named in the task the bound blobs equal the blobs at `51d03e51`, except `v1_qim_stream.rs`
  (class-stock observer added later, observer only). I did not rebuild. The checkout's own
  `target/release/metroflow-qim-run` has another hash (`a71e8839…`, built 2026-12-06 13:59) and was not used.
- Inputs: `a11_evidence/inputs/baseline/{manifest.json,mm.json}` (SHA `94447057…`, `94b76941…`),
  the same manifest SHA as the Q05 gate baseline arm (`artifacts/q05_integration_20261205/comparison.json`).
- Scratch: `/tmp/rv_engine/` (runs under `runs/`, launcher `run.sh`, summariser `summ.sh`). Nothing
  in a repository or evidence directory was modified. All runs single process, `nice -n 10`, at most
  4 threads in total.

Line numbers refer to `crates/metroflow-rust/src/` at `51d03e51`.

---------------------------------------------------------------------------------------------------

## 1. Findings, ranked

### CRITICAL

**C1. Every A11 full-day cell is an absorbing physical gridlock; the campaign measures the time of
freezing, not routing performance.**

Evidence from the campaign's own files (`a11_evidence/city/*/day.json`, `stdout`):

| cell | persons completed / 121,198 | on road 24:00 | pending 24:00 | heads blocked physical / reservation | cycles (links) | hours ≥06 with zero transfers |
|---|---:|---:|---:|---:|---|---:|
| H0 B0 (also L_B0) | 36,566 | 18,891 | 26,372 | 527 / 0 | 1 (8) | 2 |
| H0 B1 | 22,644 | 20,012 | 26,233 | 577 / 0 | 1 (4) | 2 |
| H0 B2 (DT5, 2.5, 1.25, L_B2) | 23,010 | 20,291 | 25,978 | 587 / 0 | 1 (6) | 2 |
| H0 B3 | 24,764 | 20,581 | 25,599 | 581 / 0 | 1 (6) | 2 |
| H1 B0 | 36,684 | 19,529 | 25,782 | 535 / 0 | 1 (8) | 2 |
| H1 B1 | 36,800 | 20,144 | 25,273 | 578 / 0 | 1 (6) | 2 |
| H1 B2 (3 DT) | 35,798 | 19,338 | 26,413 | 550 / 0 | 1 (6) | 2 |
| H1 B3 | 32,776 | 19,554 | 26,185 | 569 / 0 | 1 (6) | 2 |

(`state_digests[-1].stuck_census`; the engine's own census, `v1_qim_road.rs:2071–2161`.)

It is a physical gridlock loop, not a reservation deadlock:
- The passage convention keeps no claims at all (`qim_check` rejects any `head_claim`/credit under
  whole-footprint, `v1_qim_road.rs:2163–2260`); `heads_waiting_reservation = 0`, `held_total_m = 0`
  in every digest.
- H0/B2: cycle `[37,40,1553,1550,1554,43]` = g10:20→g10:19→g9:19→g8:19→g8:20→g9:20→g10:20, a loop
  round two blocks next to the throttled arterial, 248 vehicle places. Reconstructed from the stream
  rows of `A11_M_H0_B2_PS7_DT5/stdout`:

  | t | vehicles on the six loop links | cumulative exits of the six links | link 0 queue (cap 116) | link 44 cumulative in |
  |---|---|---|---:|---:|
  | 07:30 | 11, 1, 1, 0, 0, 0 | 755, 62, 61, 2, 27, 27 | 110 | 183 |
  | 08:00 | 54, 43, 40, 28, 40, 41 | 1285, 172, 132, 103, 128, 87 | 109 | 380 |
  | 08:30 | 56, 43, 40, 28, 40, 41 (all full) | unchanged | 0 | 547 |
  | 12:00 | same | unchanged | 0 | 596 |
  | 24:00 | same | unchanged | 0 | 630 |

  The loop fills in 30 minutes and never produces another exit (16 h). From 08:30 the throttled
  link 44 and its feeder link 0 are empty: in the remaining 15.5 h only 83 vehicles use link 44,
  whose reduced capacity would have passed about 6,100. The original bottleneck queue is gone by
  08:30; the city stays frozen for the rest of the day.
- Hours 22 and 23 have exactly 0 admissions, 0 transfers, 0 sinks in every cell.

Cause chain, each step verified by a run of the A11 binary on the baseline inputs (Section 3):

1. *Capacity window.* `static.windows = [[44, 21600, 86400, 0.1]]`. The factor multiplies both the
   receiving and the sending capacity of link 44 (`v1_qim_road.rs:805–806`, `:982`): 1.1 → 0.11 veh/s
   for 18 h. Link 44 (g10:22→g10:23) lies on one direction of an arterial ring of 58 links
   (g10:18…g10:24…g34:24…g34:18…g10:18, all 1.1 veh/s, about 4,645 places).
   Without the window nothing jams (R4 adaptive B2, R5 fixed: all 46,357 outward cars complete by
   12:00, 0 stopped cells).
2. *Routes.* With the window and fixed registry routes the ring fills and closes on itself by 12:00
   (R3: on road 10,303, pending 10,073, one cycle of 58 links through link 44). The Q05 run survived
   only because its departure router sees network-wide costs (`route_departure`,
   `v1_qim_route.rs:720–778`, `r.cost` for every cell): R0, the same binary with the Q05 spec, ends
   12:00 with 6 vehicles on road, 0 pending, 0 stopped cells, after 3,920 departure switches; its
   08:00 state hash `75b9d382…` equals `arm_checks[0].anchor_28800_sha256` of the Q05 gate.
3. *Road law.* The A03 passage change is not the cause: with adaptive passages but switching
   disabled (`route_abs=1e12`, R2) the result equals the fixed-route run to within 0.3 % per hour and
   ends in the same 58-link cycle.
4. *Adaptive information.* The adaptive router prices only the current link and the links within
   two legal turns with released delays (`support`, `v1_qim_adaptive_route.rs:62–76`; `local_delay`
   `:92–98`; search costs `:294–297`); every other link is priced at free flow. The network-wide
   diversion of step 2 therefore cannot happen.
5. *No resolution.* Once a wait-for cycle is full nothing in the model can open it:
   decisions exist only at the offer and at link entry (`v1_qim_engine.rs:1471–1480`,
   `v1_qim_adaptive_route.rs:441–462`), so a queued head never reconsiders its next link;
   `attempt` allows at most 2 switches, 32 evaluations, one evaluation per 300 s, all hard-coded
   (`v1_qim_adaptive_information.rs:343–354`); new suffixes may not re-enter the tail node of a
   travelled link (`v1_qim_adaptive_route.rs:298–305`); a link is one strict FIFO with
   whole-footprint entry and space returned only by departures after L/w
   (`v1_qim_road.rs:984–991`, `:1200–1228`); there is no turn-specific storage, no stuck-time or forced-entry
   rule. A real network (and standard queue simulators, which add an explicit gridlock breaker)
   releases such a loop when the downstream queue clears; here the loop is permanent although the
   downstream queue cleared at 08:30.

Consequence: B2−B0, B2−B1, B2−B3, H1−H0 contrasts, the 30-minute accessibility block counts and the
"slow" cells compare when and where a loop closed. Neither `results/A11/*` nor
`results/A12/terminal_synthesis.md` mentions gridlock; `stuck_census` is in every `day.json`.

**C2. The adaptive en-route policy itself creates the loop; with a milder window fixed routes
recover and the adaptive run freezes.**

- Window factor 0.25 on the same link (copied manifest): fixed routes R10 — queue peaks at 5,824
  on road, 46,356 of 46,357 outward cars complete by 12:00, 0 stopped cells at 12:00. Adaptive B2
  R8 — one-block cycle `[32,99,27,24]` (g10:18→g11:18→g11:17→g10:17→g10:18) by 10:00, at 12:00
  on road 13,492, pending 8,027, 247 road exits in the last hour.
- Factor 0.1: fixed routes freeze at about 12:00 through the 58-link ring; B2 freezes before 08:00
  through a 6-link block loop and delivers 19,471 road exits by 12:00 against 31,175 for fixed routes.
- Mechanism in the code: the candidate is the shortest path under "free time + released delay inside
  the 2-turn support, free time elsewhere" (`:294–311`), and the same optimistic prices evaluate it
  (`predict`, `:101–124`). Any detour that leaves the visible neighbourhood looks free. The
  destination is the last *directed link* (`*path.last()`, `:310`), so a detour arriving from another
  side passes the destination node and circles a block to enter that link.
- Recorded decisions (`results/A11/route_probe.json`, first evaluation/first switch per hour, not a
  population sample), eight non-replicated cells: 96 switches; selected paths average 19.7 links
  against 12.3 planned; 5 of 96 contain a repeated node, each a loop round the destination block (e.g. H0/B2 trip 28544 at
  28,801.6 s: planned 4 links g8:18→…→g10:16 at known cost 1,970.7 s, selected 12 links via
  g7:17, g7:16, …, g10:15, g10:16, g11:16, g11:17, g10:17, g10:16 at "known" cost 237.0 s, never
  arrived). Of these 96 switches 79 are right-censored (the vehicle never
  left the road); for the 17 observed the realised remaining time over the prediction has mean
  1.73 and median 1.00.
- Who is in the loop (R12 = R1 to 28,800 s with the six loop links watched in the trip table; state
  hash equal to R1): 290 cars still on the road at 08:00 have a final route with at least three of
  the six loop links (the loop holds 248); 257 of them (89 %) had switched route.
- From 10:00 the mean activity of live trips is 0.96–0.99 (`adaptive.activity_mean` in the stream),
  so the finite / instant / frozen memory arms differ only in the first two hours; 1,564 of the
  1,792 en-route switches of H0/B2 happen before 08:00.

### MAJOR

**M1. "Step refinement" is partition invariance of an event-driven solver, not a convergence result.**
The `--stream INTERVAL` argument (1800 in every A11 launch) only splits `advance` calls at frame
ticks (`v1_qim_stream.rs:259–277`). The values 5, 2.5, 1.25 are `manifest.static.step_s`; under
`clock=anchors` this is the reporting slab of `advance_events` (`v1_qim_engine.rs:1665–1766`): all
crossings, offers, sinks, refreshes and releases are processed at their own times, a slab end is an
inert cut. Evidence: `trips.csv` SHA-256 equal for DT 5/2.5/1.25 (H0 `7dc19149…`, H1 `b575cd1d…`);
`prefix_replays` 22,192 in all three; `boundary_visits` 126,070 / 143,304 / 177,864, i.e. only the
added slab cuts. The claim is true and says nothing about discretisation error. What shapes the
dynamics and was not refined:
`route_update` 60 s (cost refresh and observation sampling), `info_latency` 60 s, the review rule
300 s / 32 / 2 (hard-coded; `RoutingSpec::valid`, `v1_qim_route.rs:61`, forces `route_gap=300`, `route_max=2` for
adaptive runs), `activity_tau` 120 s, `activity_kappa` 1, `route_rel` 0.15, `route_abs` 60 s, the 2-turn
support (hard-coded), the 1/2 EWMA weight per refresh (`v1_qim_route.rs:630`), wave speed 5 m/s,
footprint 5 m, class response (tau 2 s, accel 2, brake 4 m/s²), source entry speed 0, the boundary
speed decay, integer vehicles and the systematic-sampling release times. `step_s` enters only through
the CFL guard (`v1_qim_road.rs:451–455`, run rejected when `dt·vmax ≥ L` or `dt·w ≥ L`), the mid-slab
sampling of window and signal factors (`:805`, `:982`; edges must lie on the grid or the step is
rejected) and the per-slab receiving budget `receive·dt` (`:809`, binding only at rounding level).

**M2. Performance: three separable costs, none inherent to the model.**
Reference: 14.8 s median per day at `f955f994` (slab clock, `QIM_LUTI_FEEDBACK_20261202.md` §K);
Q05 baseline 533 s; A11 895–1,582 s.
- (a) Event clock, before A01: every boundary visit runs two zero-duration `qim_step` calls, one
  preview step on a refreshed copy and, for 18–33 % of the visits, a replay
  (`v1_qim_engine.rs:1665–1766`); each `qim_step` is O(cells + atoms) with per-call vectors and
  occupancy sums. Measured 1.0–1.9 ms per visit in the legacy-law runs R0 and R3; 329k visits per
  Q05 day.
- (b) `qim_prepare_causal` rebuilds the cell→upstream-node table over all route tags whenever the
  tag count changed (`v1_qim_road.rs:459–477`); the registry has about 305k tags and every interned
  dynamic route changes the count. `perf record` of B2 to 39,600 s (524 s, 11,570 routes created):
  44.5 % of samples in `qim_prepare_causal`, about 20 ms per created route; by extrapolation about
  320 s of the 1,268 s of H0/B2 (15,931 routes) and about 80 s of the Q05 day (4,152 routes). The
  incremental update at `:954–963` never fires for causal sources because the full rebuild has
  already set `up_routes`.
- (c) Each released report recomputes the predicted suffix of every live trip
  (`adaptive_release`, `v1_qim_adaptive_route.rs:197–199` → `update_driver` → `predict`, two passage
  solves per remaining link). With 45,666 stuck contexts this is about 0.5 s per release: hours 22
  and 23 cost 33–34 s each with zero events. By the hourly live-trip counts about 360 s of the
  H0/B2 day (estimate).
- Not the cause: route search (`frozen_suffix` 0.36 % of samples; 54M settled labels per day),
  preview copy (about 3 %, including a full `BTreeMap` clone of `adaptive_free` per visit,
  `v1_qim_snapshot.rs:73`, `:198`).
- Smaller: `route_intern` deep-copies the whole dynamic route table for every new route because
  `adaptive_entry` holds an `Arc` clone across the call (`v1_qim_adaptive_route.rs:236`,
  `v1_qim_route.rs:695`); 0.9 % of samples.

**M3. Tests: several would pass with a wrong adaptive law.**
- A04 unit tests (`v1_qim_adaptive_information.rs` tests) verify latency and support through
  `publish` / `bind_suffix` / `suffix_driver`. No production code calls these (grep over `crates/`:
  only `on_context`, `begin_trip`, `attempt`, `propose`, `accept_switch`, `absorb`, `activity_at`
  are used, from `v1_qim_adaptive_route.rs`). The engine's latency and support live in
  `adaptive_release` and `local_delay`, which these tests do not touch.
- `A10_CTL_SPATIAL_SUPPORT` (`v1_qim_a10_fixture.rs:53`, `:74`) closes a link X→Y that is
  disconnected from the route and carries no vehicle. Its delay is zero under any support radius, so
  "identical trip rows" cannot fail. No test puts a non-zero released delay three turns away.
- `adaptive_route_native_feedback_cut_and_restart` (the only engine-level switch test) has gains of
  hundreds of seconds on a 5-link diamond: it cannot detect a missing latency (the report of 300 s
  is released at 360 s, the decision is at 382.9 s), an oversized support, or a wrong
  activity/threshold law.
- `adaptive_passage_anchor_two_link_carry_and_absorption` asserts the stored marks against values
  returned by the same functions (`qim_boundary_speed`, `qim_free_passage`); the `boundary_speed`
  test restates its formula.
- The A10 fixture is `#[ignore]`, asserts no routing outcome (only `check()` and the F2 gap) and
  the plan holds no expected values; it records outcomes.
- `metroflow-adaptive-city-readout.rs` checks `source_time_s <= t` and
  `information_time_s <= decision_time_s`, not `+ latency`.
- The retained "locked" test binary `a11_bin/metroflow_a10_locked_tests` (511 tests) does not contain
  `adaptive_route_native_feedback_cut_and_restart`, `adaptive_route_turn_policy_and_physical_disconnection`
  or `adaptive_announced_receiving_and_sending_gate`; the checkout's debug test binary (514 tests,
  2026-12-06 14:02) does.
- Missing: gridlock detection or a failing gate on `physical_gridlock_cycles > 0`; support radius;
  engine-path latency; legality and destination of switched routes on a network with turn bans and
  loops; node-simple suffix; restart during active switching (the A11 restart starts at 43,200 s in a
  nearly frozen city); legacy parity beyond 25,560 s (A07 stops at 07:06, 1,158 cars offered).

**M4. Completed-only statistics are still the headline deltas in `results/A11/summary.json`.**
`B2_minus_control.H0[0]`: mean outward −397 s, p95 −2,479 s with +13,556 unfinished persons. The
terminal synthesis adds a full-cohort column, but the machine-readable summary and the refinement
table use completed trips only (`metroflow-adaptive-city-readout.rs:295–309`).

### MINOR

- m1. Person ledger labels. `persons.modes[3] = "unsupported_outward_tree"`
  (`v1_qim_engine.rs:2304`) is the multimodal layer; `product.person_legs.modes[3]` calls the same
  column `multimodal_layer`. 3,674 = transit 3,398 + bike 164 + walk 112 (`multimodal.by_mode`),
  i.e. 1,837 outward persons from 305,418 non-car outward legs by systematic sampling plus their
  1,837 returns. `persons.requested[2]` ("bus") counts only legacy calendar bus groups
  (`:1234`, `integerization.bus_groups = 0`); with a multimodal sidecar it is zero by construction.
  No passenger is lost: H0/B2 has 1,076 boardings, 710 alightings, 366 on board.
- m2. The receipt has no "exited, not yet arrived" bucket: at 08:30 (R6) offered 26,907 =
  completed 16,803 + on road 8,107 + pending 1,855 + 142 in egress. `check()` uses exits and holds.
- m3. `policy_seed` is parsed, stored, part of the canonical spec, identity and checkpoint
  configuration, and never read (`seed_consumed: false`). The `PS7` label and the seed slots are
  no-ops.
- m4. `static.identity` is not recomputed: manifests with `windows` changed and the identity
  untouched were accepted by the engine and by the `mm` binding. Only `manifest_sha256` binds content.
- m5. Receipt field `threads` is the constant 1 (`bin/metroflow-qim-run.rs:98`); with
  `METROFLOW_QIM_PREVIEW_STORAGE=parallel` two rayon workers ran (NLWP 3) and the receipt still says 1.
- m6. The state hash contains work counters and `dt`, so identical dynamics have different state
  hashes across slab sizes; invariance can only be shown on trip or link tables.
- m7. Search metric (`route_costs` = length / link speed, up to 16.6 m/s) and evaluation metric
  (class-capped 10 m/s kinematics) differ; the candidate is not the best path under the metric that
  judges it.
- m8. `enroute=off` with `adaptive` (B0): the only decision is at the offer instant; it is not
  repeated when the car is admitted, possibly hours later (`v1_qim_adaptive_route.rs:277`).
- m9. `src_enter` (trip-table column `entered`) and the probes are outside the checkpoint; a resumed
  run loses them for earlier trips.
- m10. `up_node` (source coupled to its upstream node or independent) is derived from the set of
  registered routes, including dynamic routes whose vehicles have left; the source law of a cell can
  change when a route first passes through it.
- m11. Provenance labels. `launch.json.source_head` is the repository HEAD at launch and differs
  between cells of the same campaign (`b50729b4`, `f0932878`, `99facd92`, `2d23333d`); none equals the commit
  `c38a8727` to which `binary_binding.json` binds the single executable. A01–A10 were committed
  between 22:10:59 and 22:23:25 and the first cells started at 22:23:08.

---------------------------------------------------------------------------------------------------

## 2. Answers by focus item

**1. City-wide collapse.** See C1, C2. Summary of the mechanics asked about:
- *Window:* factor on receiving and sending capacity of link 44 only; factor 0.1 is not a closure,
  so nothing is "announced" to the adaptive predictor (`adaptive_movement_open` reads factor ≤ 0
  only, `v1_qim_adaptive_route.rs:33–41`); the reduction is visible only as measured delay inside
  the support.
- *Admission law:* a ready head crosses when its approach owes no service, its destination has
  receiving budget and the destination's residual storage (storage − occupancy − holes still
  travelling upstream) holds its whole footprint (`v1_qim_road.rs:984–991`, `:1200–1228`); a departure returns
  its footprint to the upstream end after L/w (`:1227`). No claims are held, so reservation
  deadlock cannot occur.
- *Sources (`source=causal`):* road approaches are ranked before sources and a source gets only the
  receiving rate the road leaves unused (`:1050`, `:1185`, `:1337`). In the jam the
  sources are simply blocked by full first links (26k pending). Not a cause: without the window
  maximum pending is 18–31.
- *A03 passage and stop line, initial speed 0:* entry speed = max(0, free exit speed − brake × wait)
  (`v1_qim_adaptive_passage.rs:57–59`, `v1_qim_road.rs:1229–1234`) instead of "0 if waited more than
  2 s, else free speed"; source entry speed is `classes[k][11] = 0` in both laws. Neutral for the
  collapse (R2 against R3).
- *Route choice:* C1 step 4, C2.
- *Loop type:* closed cycle of full links (physical); reservation-blocked heads 0.
- *Missing resolution:* C1 step 5.

**2. Step invariance.** M1. Interval argument: reporting only. `step_s`: reporting slab only, within
the CFL-admissible range.

**3. Causality and legality.** No defect found in the decision path (Section 4, items 4 and 5).
Observations that are not violations: the new suffix is not node-simple (C2); activity updates on
release predict from the upstream end of the occupied link with the entry speed, ignoring progress
along the link (`update_driver`, `:127–149`); the batched query path of A09 is a benchmark binary,
not used by the engine.

**4. Conservation and ledgers.** Closed for vehicles (by class) and persons (by mode); labels m1, m2.
Bus: 810 runs started, 227 completed; 6,160 stop-to-stop road legs offered, 5,577 completed, 583 on
road or pending; passengers are in the multimodal column. Freight: 28 truck legs offered, 8
completed, 2.6 of 998.8 kg delivered (consistent with the jam).

**5. Restart and determinism.** Verified (Section 4, items 1–3).

**6. Performance.** M2.

**7. Tests.** M3. Ran: prebuilt debug test binary, filter `adaptive`: 18 passed, 1 ignored.

---------------------------------------------------------------------------------------------------

## 3. Discriminating runs (A11 binary, `/tmp/rv_engine/runs/<name>/`)

Common prefix `P` = `kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors`,
adaptive tail `A` = `routing=dynamic;enroute=on;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60`.
Command: `metroflow-qim-run --stream MANIFEST END day.json 1800 DIGESTS "P;<tail>;mm=MM.json"` with the
campaign's environment variables (`run.sh`). Horizon 43,200 s unless stated.

| run | window on link 44 | tail | cars completed / offered at 12:00 | on road | pending | physical cycles at 08:00 / 10:00 / 12:00 | wall s |
|---|---|---|---|---:|---:|---|---:|
| R0 | 0.1 | `routing=dynamic;enroute=off` (Q05 spec) | 46,357 / 46,357 | 6 | 0 | 0 / 0 / 0 (0 stopped cells) | 208 |
| R3 | 0.1 | none (fixed routes, old law) | 26,068 / 46,357 | 10,303 | 10,073 | 0 / 0 / 1 (58 links, ring through 44) | 165 |
| R2 | 0.1 | `A;route_abs=1e12` (adaptive law, no switch) | 26,031 / 46,357 | 10,314 | 10,099 | 0 / 0 / 1 (same 58 links) | 224 |
| R1 | 0.1 | `A` (= A11 H0/B2) | 15,926 / 46,357 | 16,502 | 14,117 | 1 / 1 / 1 (6 links) | 463 |
| R4 | none | `A` | 46,357 / 46,357 | 6 | 0 | 0 / 0 / 0 | 214 |
| R5 | none | none | 46,357 / 46,357 | 6 | 0 | 0 / 0 / 0 | 168 |
| R9 | 0.5 | `A` | 46,357 / 46,357 | 6 | 0 | 0 / 0 / 0 | 215 |
| R10 | 0.25 | none | 46,356 / 46,357 | 6 | 0 | 0 / 0 / 0 (peak 5,824 on road) | 196 |
| R8 | 0.25 | `A` | 24,995 / 46,357 | 13,492 | 8,027 | 0 / 1 / 1 (4 links, one block) | 515 |

Hourly road exits 06–12 h: R0 897, 14,722, 19,504, 4,387, 10,804, 2,656; R3 897, 12,258, 10,955,
2,799, 3,741, 525; R1 897, 12,365, 4,842, 399, 755, 213 (identical to the A11 H0/B2 hourly rows).

Other runs:
- R1 final state at 43,200 s: `ea815753…` = A11 `state_digests[0]` and the SHA of the campaign's
  `mid.bin`. R0 state at 28,800 s: `75b9d382…` = Q05 gate baseline anchor.
- R6 `--stream … 30600 … "27000" "P;A;mm" 27000 mid.bin`, then R7
  `--resume MANIFEST mid.bin 30600 "P;A;mm" day.json`: final state `ae048e45…` in both
  (1,675 en-route and 3,377 departure switches by then; cycle closes inside the resumed interval).
- R11: as R6 to 27,000 s with `METROFLOW_QIM_PREVIEW_STORAGE=parallel RAYON_NUM_THREADS=2` (3 OS
  threads observed): state `9191b138…` = R6 at 27,000 s.
- R12: R1 command to 28,800 s with `METROFLOW_QIM_TRIP_CELLS=37,40,1553,1550,1554,43,0,44`: state
  `0a3acdef…` = R1 at 28,800 s; loop membership counts used in C2
  (`scripts/loop_trips.py`).
- P1: `perf record -F 199` of the R1 command to 39,600 s; flat profile in
  `runs/P1_perf_b2/report_sym.txt`: `qim_prepare_causal` 44.5 %, `qim_step` 15.4 %, occupancy `sum`
  7.7 %, malloc/free about 7 %, `expm1` + `Motion::passage` + `free_passage` + `predict` about 6 %,
  `BTreeMap` clone 1.3 %, route-table clone 0.9 %, `frozen_suffix` 0.4 %.
- Per boundary visit (wall / visits per simulated hour): R0 1.1–1.5 ms, R3 1.0–1.9 ms, R2 1.2–2.7 ms,
  R1 2.0 (07 h), 5.5 (08 h), 9 (09 h), 11 (10 h), 13 ms (11 h).

---------------------------------------------------------------------------------------------------

## 4. Verified correct (by run or by direct check of raw evidence)

1. **Determinism across processes.** R1 reproduces the campaign's 43,200-s state of H0/B2
   (`ea815753…`) and its hourly rows, with other digest anchors, another `mm` path and another host
   load.
2. **Restart.** Campaign: resume from 43,200 s gives the continuous final state `d85d6775…`
   (`A11_R_H0_B2_PS7_T43200/day.json` against `A11_M_H0_B2_PS7_DT5/day.json`). Mine, inside the
   active period: R6/R7, 27,000 → 30,600 s, identical. The adaptive wire is JSON inside the binary
   state; `serde_json` is built with `float_roundtrip` (`crates/metroflow-rust/Cargo.toml:17`).
3. **Thread and order independence.** The engine path is single-threaded; the only rayon use is the
   optional preview copy (R11 identical). The only `HashMap` in decision code is the route intern
   index (lookup and insert only, `v1_qim_route.rs:479`); observer maps are sorted before output
   (`v1_qim_mm.rs:2036–2037`, `:2123`); the event heap orders by (time bits, closing flag, insertion
   sequence, kind, id) (`v1_qim_event_pass.rs:6`); `Instant` feeds timing fields only.
4. **Causality.** Decisions read the released delay vector, announced closures, the vehicle's own
   entry speed and its own memory (`v1_qim_adaptive_route.rs:226–438`). A sample is taken in
   `route_refresh(t)` from the left state at t and released when `source + latency <= t`, with an
   error if the release instant is not visited exactly (`:163–202`, `v1_qim_route.rs:581–601`).
   Adaptive memory is updated only from committed road output; a discarded preview cannot reach it
   (`v1_qim_engine.rs:1729–1762`). The traversal cache is an exact-key memo outside the state.
   Runtime: all 231 recorded decisions have information age 60.004–119.33 s (latency 60 s,
   refresh 60 s).
5. **Legality.** All 231 recorded planned and candidate paths consist of allowed turns of the
   corresponding manifest; all 168 recorded switches keep the occupied link as first cell and the
   destination link as last cell; `trips.csv` has at most 2 en-route switches per trip and no tag
   change without a recorded switch. Code: the search starts on the occupied link, the goal is the
   last link, the atom's offset is unchanged and only its tag is replaced (`:306–311`, `:349–368`).
6. **Conservation.** H0/B2 `trips.csv` re-counted independently: rows = offered 62,283 / 28 / 6,160
   (car / freight / bus leg); exited = completed 16,617 / 8 / 5,577; offered-not-exited 46,269 =
   on road 20,291 + pending 25,978; no row violates release ≤ offer ≤ exit ≤ completion or the
   horizon. Persons: car 115,892 = 20,754 completed + 57,078 released unfinished + 38,060 not
   released; internal 1,632 = 1,632; multimodal 3,674 = 624 completed + 362 unreachable + 1,555
   waiting or on board + 1,133 returns not created. The stream observer enforces N = E − X per link
   and frame (`v1_qim_stream.rs:283–291`).
7. **Slab-partition invariance** of H0/B2 and H1/B2 (M1).
8. **A03 passage law is neutral** for the collapse (R2 against R3).
9. **Legacy path unchanged by A01–A12 through 08:00:** R0 at 28,800 s equals the Q05 gate anchor
   (the campaign's own parity evidence, `a11_evidence/parity`, stops at 25,560 s).
10. **Census.** The engine's `physical_gridlock_cycles` is confirmed by the link counters (C1 table).
11. **Adaptive unit tests** pass in the prebuilt debug test binary (18 passed, 1 ignored).

## 5. Not checked

- No rebuild from source; source ↔ binary correspondence rests on `binary_binding.json` blob ids.
- Full test suite not run (only the `adaptive` filter of a prebuilt binary; no cargo invocation in
  the checkout).
- Detour arm H1, slab sizes other than 5 s and horizons beyond 43,200 s were not rerun.
- `v1_qim_mm.rs` (2,385 lines), `v1_qim_live_transfer.rs`, the freight builder, the anchor-clock
  service epochs and `qim_pay_anchors` were read only where they touch the questions above.
- `v1_qim_internal_reference.rs` (A02), `metroflow-adaptive-contrast.rs`,
  `metroflow-adaptive-query-bench.rs`, `metroflow-adaptive-slow.rs`, A09/A10 raw outputs.
- Per-atom positions were not decoded from state files; legality and destination are argued from
  code and from the 231 recorded decisions, not from every switch (29,530 in H0/B2).
- Slab invariance in the uncongested regime and for the saturated receiving budget (rounding level).
- Whether any link has `up_node` unset in this city (m10).

## 6. Fixes and the runs that would discriminate

- Gridlock: (i) fail or flag any run whose final `stuck_census.physical_gridlock_cycles > 0` or with
  an hour of zero transfers while vehicles are on the road; (ii) decide whether the model is meant
  to represent gridlock; if not, add turn-specific storage or a declared breaker, or keep the window
  out of the absorbing regime. Discriminating runs: the factor sweep above (0.1, 0.25, 0.5, none)
  for fixed, legacy-departure and adaptive routing, 24 h each.
- Adaptive policy: price unknown links with a prior that is not "free" when the known neighbourhood
  is congested, or bound the detour (path length or free-time ratio); make the suffix node-simple;
  let the destination be the node; allow a queued head to re-decide. Discriminating run: R8 (0.25,
  adaptive) must reach the R10 outcome.
- Performance: incremental `up_node` update on intern (`v1_qim_road.rs:459–477`); update activity
  drivers lazily or only for trips whose support intersects a changed delay
  (`v1_qim_adaptive_route.rs:197–199`); drop the `Arc` clone held across `route_intern`.
- Tests: a support test with a non-zero released delay at exactly 2 and 3 turns; an engine-path
  latency test asserting no decision change before `source + latency`; a legality/destination
  property test over random turn-restricted graphs; restart inside active switching (R6/R7);
  legacy parity at 28,800 s and 86,400 s.
