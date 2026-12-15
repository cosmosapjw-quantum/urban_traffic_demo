# QIM-KW multimodal: causal urban development and demand feedback (2026-12-02)

Research branch `research/qim-luti-feedback-20261202`, based on `10ed737d` (multimodal round, report
`QIM_MULTIMODAL_ACCESS_20261202.md`, Section Q final). Not a release; no main merge. The original V03
exact lane, the 0/9 and 0/3 states, the original checkpoints and the AKM4 E1/E9 decisions are
untouched. Acceptance states of G0-G8 and T04 are not updated by anything here; T04 tolerances are
used unchanged as a check. Rust is the runtime owner of every new calculation (transport, accessibility,
growth, transit planning); Python only orchestrates runs and tabulates their JSON outputs.

The section letters below are referenced by the commit messages. Numbers come from runs recorded in
`artifacts/qim_luti_feedback_20261202/` (evidence copies) and the raw directory named there.

## A. Identities, binaries and limits

| Item | Identity | Where |
|---|---|---|
| Offer-time admission | spec `admit=offer`, engine identity suffix `+admit-offer`, state mode bit 3 | `v1_qim_road.rs`, `v1_qim_engine.rs` (commit L1 `26338a6d`) |
| Full-denominator access record | schema `qim_access_full_v1`, access JSON key `full` with `binding` | `v1_qim_mm.rs::mm_full_access` (C1) |
| Multi-epoch LUTI operator | `qim-luti-v1`, rules A, B, C, C2 (C, C2 withdrawn), C3; adapters `legacy`, `full` | `qim_luti.rs`, `metroflow-qim-luti` (C1, C6, m2) |
| Transit service metrics and plans | `qim-transit-plan-v1`; service `arterial-upgrade:C1,C2`; LUTI service `prior:<rule>` | `transit_plan.rs`, `qim_mm_prepare.rs` (C2) |
| Bus detours | mm prepare option `bus_detour` (input identity differs; behaviour unchanged without detours) | `qim_mm_prepare.rs`, `v1_qim_mm.rs` (C3) |
| Road patch through epochs | LUTI config `road_patch` | `qim_luti.rs` (C4) |
| Weighted source admission | spec `source=weighted`, suffix `+source-weighted`, state mode bit 4 | `v1_qim_road.rs`, `v1_road.rs::rates_w` (C5; `rates` itself unchanged since m2) |
| Review repairs | detour inputs: schema `qim_multimodal_input_v1+bus_detour`; LUTI state fields `mm_identity`, `run_spec` | commit m2 `f348a78e` (Section L) |

Defaults are unchanged: a spec without the new keys reproduces the multimodal round bit for bit (the
L1 legacy runs reproduce the earlier car means to the printed digits; Section B). Every QIM day ran
through `run_qim.sh`: empty environment, `LC_ALL=C`, `RAYON_NUM_THREADS=1`, `prlimit --as=8 GiB`
(applied), `/usr/bin/time -v`; LUTI steps ran under the same address-space limit. The host carried
the owner's unrelated jobs during this round (load average 17-51 on 12 cores), so wall times are upper
bounds; peak RSS is unaffected.

## B. Physical time and ledger time at sources (offer-time admission)

*State contract.* For every vehicle trip: person release (calendar) <= access-walk completion = vehicle
offer <= road entry (first-cell admission) <= road exit <= door-to-door completion (exit plus egress
walk). Car offer = release + access walk; truck offer = dispatch or the end of the previous tour leg;
bus-leg offer = departure from the stop after the dwell. The birth of the road atom stays the person
release (ledger birth moment unchanged); under `admit=offer` the offer instant rides in the pending
atom's `target` and is the earliest admission time; release-to-offer time is booked as inherited time
(road totals slot 6), the source wait runs from the offer (exception, by the engine's convention for
offers made before the start of the admitting step, as under the birth law: a bus leg whose stop
departure was handled at the next event pass books the time from its departure to the step start as
inherited; Section L); `qim_offer` refuses an offer after the step end, before its release or not
finite. The birth law (default) keeps eligibility at the birth, as in routing
report M.3.

*Identity and checkpoint migration.* New identity suffix `+admit-offer`, state mode bit 3, and a
trailing audit section only in `admit=offer` states, so birth-law states are byte-identical to the
previous encoding. A state of the other law is refused at resume ("no migration, replay from t = 0"):
a birth-law state may hold cars that already entered before their offers, which no migration can
undo. Recorded: `l1/RS_cross.stderr`.

*Tests.* Unit test `admit_offer_never_enters_before_the_offer` (road level, KW): release inside the
step with a 3 s walk and release in the previous step (entry exactly at the offer; the birth law
enters at max(release, step start)); a congested source queue of six offers in time order (FIFO,
spacing 1/1.1 s, wait = sum(entry - offer), inherited = sum(offer - release), birth moment kept); a
kinematic-wave hole arriving inside a step with offers before, at the same instant as, and after the
hole (entries at the hole, at the hole, at the offer; birth law: all at the hole); offers after the
step end or before release refused. Real runs (Valley, Δt = 5 s unless noted; engine audit and the
independent trip-table count agree on every run):

| Run | Law | Cars entering before offer | Max lead | Mean lead | Freight / bus legs early |
|---|---|---|---|---|---|
| car-only Δt 10 / 5 / 2.5 | birth | 56,818 / 56,560 / 56,036 of 57,096 | 10.0 / 5.0 / 2.5 s | 4.84 / 2.44 / 1.24 s | 0 / 0 |
| car-only Δt 10 / 5 / 2.5 | offer | 0 | 0 | 0 | 0 / 0 |
| multimodal arterial-high, Δt 10 / 5 / 2.5 | offer | 0 | 0 | 0 | 0 / 0 (16,200 bus legs) |
| bottleneck thru10, multimodal | birth / offer | 53,733 / 0 | 5.0 / 0 s | 2.43 / 0 s | 0 / 0 |
| closure 07-12 h, dynamic routes, multimodal | birth / offer | 56,137 / 0 | 5.0 / 0 s | 2.44 / 0 s | 0 / 0 |

Fresh-process restart (closure, dynamic routes, multimodal, `admit=offer`): save at 27,000 s, resume
in a new process to 86,400 s; final digest `360d57bce002...` equals the continuous run, and the audit
counters survive the state (`restart_check.json`).

*T04 time grid (unchanged tolerances: mean error <= max(1 s, 2 %), completion curve <= 2 % of
demand).* All pass under both laws. The birth law carries a Δt-proportional bias; the offer law removes it:

| Car outward mean (s) | Δt 10 vs 5 | Δt 5 vs 2.5 |
|---|---|---|
| birth, car-only | 637.96 vs 640.41 (2.45 s) | 640.41 vs 641.69 (1.27 s) |
| offer, car-only | 642.87 vs 642.85 (0.03 s) | 642.85 vs 642.87 (0.02 s) |
| birth, multimodal | 638.29 vs 640.71 (2.42 s) | 640.71 vs 642.09 (1.38 s) |
| offer, multimodal | 643.22 vs 643.16 (0.06 s) | 643.16 vs 643.20 (0.04 s) |

Completion-curve errors stay below 0.02 % of demand. The offer law raises the car outward mean by
2.4 s at Δt = 5 s (cars no longer start up to one step early), the bias M.3 had estimated.

*Short transfer walks and same-step departures (review, no code change).* The approximation listed in
the multimodal report (a transfer walk shorter than one step may miss a bus leaving in that step)
describes v1. Since v2 (review repair 5) a stop arrival inside the current step is handled at once at
its exact time, and every stop event is processed in raw-time order inside the event pass; a person
whose transfer ends before a bus arrives at the stop is queued before that bus is served. What remains
are three conventions, not step artefacts: (1) boarding closes at the bus's arrival at the stop (a
person arriving during the dwell waits for the next run); (2) the departure is decided at the arrival
event; (3) a bus that leaves the road inside step k is handled at the next event pass at its raw exit
time, so its next leg is admitted from the start of step k+1 at the earliest (late by less than one
step, never early). Removing (1)-(3) needs departures as in-pass events processed in time order (a
live event queue inside the pass, also for the car and freight events), a scheduler change; recorded
as an open item (Section M), not done here.

## C. Transit service: River record, metrics and prior-day line selection

*River erratum to the multimodal report (Section Q).* Q states River targeted and arterial-high as
equal in completion; only the rounded person completion (87.5 %) is equal. Multimodal-round runs
(birth law): transit completed 24,150 (high) vs 24,127 (targeted, 23 persons stranded at 24:00); mean
wait 646.1 vs 1,880.6 s; door-to-door 2,275.4 vs 3,592.4 s; denied boardings 18,591 vs 41,977; bus-km
6,432 vs 4,872. Coastal: 21,452 vs 20,377 (742 stranded), wait 1,627.5 vs 4,734.9 s. Valley: 27,952
both, wait 649.5 vs 722.5 s. Arterial-high stays the reference service; Valley targeted service is a
low-cost candidate for Valley, not a policy for all three cities. An appended erratum is in the
multimodal report.

*Metrics (now in every multimodal report, per line and totalled).* Transit persons completed by
24:00; first-ride wait mean and p95 and door-to-door mean and p95 of completed persons; denied
boardings (events, one person can be denied many times); persons left waiting after the last run of
their line (`stranded_after_last_run`); planned bus-km (timetable) and actual bus-km (legs completed);
peak active runs (fleet); passenger-km; load factor (passenger-km over place-km of completed runs);
first-ride attribution of waits and denials to lines (exact for one-ride trips; multi-ride denied
persons counted separately; a replanned person's waits and denials go to the first line of the new
plan, 0 replans in the arterial runs). Actual bus-km, place-km and passenger-km count a detoured leg
at the length it was driven (repaired after review, Section L; before, at its scheduled length).

*Prior-day rules (`qim-transit-plan-v1`).* The plan for a day is computed from the report of an
earlier completed day only: per arterial chain, load factor, denied boardings and summed first-ride
wait (first-ride attribution), boardings and planned bus-km. Rules: `load` (highest load factor),
`denied`, `delay` (largest wait sum), `marginal` (estimated person-seconds saved per added bus-km:
boardings x h/4 + denied x h/2, h the base headway; an uncalibrated planning heuristic, not an
observation). Without a budget a rule picks one chain; `<rule>@<bus-km>` fills the budget greedily
by its own criterion. An upgrade runs the chain on the high-frequency periods (headways halved); its
cost is the bus-km this adds by design (Valley chain 1: 1,658.7 over a base of 1,634.3), not the
bus-km observed on the day (repaired after review, Section L). In the standalone runs below
the earlier day is the arterial-base day of the same calendar (representative-day assumption); in
LUTI campaigns with service `prior:<rule>` it is day n of the campaign, selecting day n+1's service.
No same-day boarding, denial or wait is read: the plan exists before the day starts. All 24 plans
below (4 rules, 2 budgets, 3 cities) were recomputed with the repaired planner from the same
base-day reports: identical choices (`l2check/`).

Equal budget = half of the arterial-high increment (Valley 1,661.6, River 1,619.8, Coastal 1,232.6
bus-km); all runs Δt = 5 s, offer law:

| City | Service (chains) | Added bus-km | Completed | Stranded | Wait mean / p95 (s) | D2D mean / p95 (s) | Denied | Peak runs | Load factor |
|---|---|---|---|---|---|---|---|---|---|
| Valley | arterial-base | 0 | 23,993 | 3,334 | 6,151 / 26,739 | 7,852 / 28,468 | 224,640 | 18 | 0.48 |
| Valley | arterial-high | 3,324 | 27,952 | 0 | 650 / 2,397 | 2,210 / 4,164 | 23,559 | 32 | 0.25 |
| Valley | every rule, both budgets (1) | 1,659 | 27,952 | 0 | 724 / 2,576 | 2,319 / 4,412 | 26,460 | 27 | 0.34 |
| River | arterial-base | 0 | 23,003 | 1,065 | 4,448 / 19,115 | 6,247 / 21,168 | 117,822 | 21 | 0.44 |
| River | arterial-high | 3,240 | 24,150 | 0 | 647 / 2,371 | 2,276 / 4,357 | 18,549 | 34 | 0.21 |
| River | load, denied, delay, one chain (2) | 1,680 | 24,127 | 23 | 1,881 / 9,808 | 3,593 / 11,796 | 42,008 | 27 | 0.29 |
| River | every rule @1,619.8; marginal (1,3,4) | 1,560 | 24,140 | 10 | 2,054 / 9,270 | 3,787 / 11,278 | 52,413 | 28 | 0.30 |
| Coastal | arterial-base | 0 | 19,911 | 1,136 | 5,410 / 21,380 | 7,171 / 23,167 | 124,873 | 18 | 0.37 |
| Coastal | arterial-high | 2,465 | 21,452 | 0 | 1,628 / 7,809 | 3,264 / 9,702 | 50,367 | 30 | 0.20 |
| Coastal | every rule, one chain (3) | 265 | 20,518 | 537 | 4,585 / 17,570 | 6,348 / 19,507 | 103,716 | 20 | 0.35 |
| Coastal | load, marginal @1,232.6 (1,3,5) | 915 | 21,252 | 94 | 3,244 / 15,152 | 4,982 / 17,031 | 70,447 | 24 | 0.29 |
| Coastal | denied, delay @1,232.6 (2,3) | 1,222 | 21,452 | 0 | 3,138 / 15,077 | 4,847 / 16,977 | 105,529 | 24 | 0.27 |

Planned bus-km equals actual bus-km in every run of this table (no closure, every run completed).
Readings. (1) Valley has one binding chain: every rule finds it, and it reaches the high completion
with half the added bus-km (75 % of the high total), at +11 % mean wait. (2) In River no plan within
half the increment comes near the high service: mean wait rises three-fold and 10-23 persons are left.
(3) In Coastal the rule matters: at equal budget the denied and delay rules (chains 2, 3) leave nobody
while load factor and the marginal heuristic (chains 1, 3, 5) leave 94; both have about twice the high
service's waits. The single highest-load-factor chain of the multimodal round is the weakest choice
in Coastal (537 left). (4) Denied boardings are not monotone in completion (Coastal: 105,529 denials
with nobody left vs 70,447 with 94 left), so they are not used alone to rank plans.

## D. Weighted source admission (`source=weighted`, separate identity)

*Contract.* Under node-first sources (the default) a cell's source is served after the node pass,
from what the approaches left. Under `source=weighted` the source of a cell that has approaches
becomes one more contender of that node's event loop (key n + i), next to the approach movements:
(1) receiving: the approaches and the source together never exceed the cell's receiving capacity in
the step; (2) whole footprint: a vehicle is admitted only into whole free storage; (3) hole maturity:
only kinematic-wave holes that existed at the start of the step can be used, a hole opened in the
current step is not; (4) readiness: the source is a contender only from its pending head's offer
(birth under the birth law); (5) passage debt: an admitted vehicle's passage is paid through the same
weighted rates as the approaches (`rates_w`, numerically identical to the old `rates` for the old
callers); (6) weights: the source's weight is the cell's group weight; contested storage is
apportioned by weight with a per-cell share carried between steps (`src_share`, in the state);
(7) FIFO and ownership: the source queue keeps its order and owners, every wait is booked once;
(8) nothing is reserved: no vehicle holds storage it does not occupy, so a reservation deadlock cannot
form, while a physical gridlock (a closed loop of full cells) can, and is reported as such. Sources
without approaches keep the post-loop admission. New identity `+source-weighted`, state mode bit 4,
per-cell share appended; resume across the two laws is refused.

*Unit and ring tests.* Jammed merge cell fed by a congested approach: of the first 40 vehicles that
leave, 5 come from the source under node-first and 22 under weighted. Rings with ring-cell sources,
199 seeds per law: no reservation deadlock under either; physical gridlock in 22 seeds under
node-first and in 41 (kinematic wave) and 32 (spatial queue) under weighted, the rest drained. Fairer
source service produced more gridlock here: it adds vehicles to a closed loop that node-first would
have kept outside.

*Real runs (Valley, multimodal arterial-high, offer law, Δt = 5 s).* Source wait = offer to first-cell
admission.

| Case | Car source wait mean / p95 / max (s) | Cars > 600 s | Bus-leg wait > 600 s | Car outward mean (s) | Transit D2D mean (s) |
|---|---|---|---|---|---|
| base, node-first | 0.05 / 0.0 / 10.0 | 0 | 0 | 643.2 | 2,209.8 |
| base, weighted | 0.04 / 0.0 / 6.0 | 0 | 0 | 643.2 | 2,210.3 |
| bottleneck thru10, node-first | 210.8 / 4.0 / 12,427 | 2,496 | 27 | 2,348.5 | 3,653.8 |
| bottleneck thru10, weighted | 180.0 / 415.9 / 8,638 | 2,704 | 19 | 2,501.1 | 3,604.1 |
| closure, fixed routes, node-first | 2,307.7 / 15,229 / 23,361 | 10,701 | 276 | 12,822.6 | 10,418.9 |
| closure, fixed routes, weighted | 2,319.6 / 15,169 / 21,516 | 10,744 | 156 | 13,393.3 | 10,295.9 |
| closure, dynamic routes, node-first | 19.0 / 0.2 / 15,012 | 103 | 82 | 866.4 | 6,208.0 |
| closure, dynamic routes, weighted | 18.9 / 0.0 / 15,007 | 103 | 82 | 867.3 | 6,203.4 |

Bus pull-out (mean source wait of bus legs, node-first -> weighted): base 1.37 -> 1.36 s, bottleneck
7.8 -> 5.8 s, closure fixed 83.1 -> 68.2 s, closure dynamic 50.6 -> 50.5 s. Freight: 0.46 -> 0.46,
3.2 -> 4.8, 12.3 -> 6.0, 17.9 -> 17.9 s. Regional car delay (car origin cells, of 462, whose mean
source wait exceeds 60 s): 0 -> 0, 45 -> 56, 149 -> 148, 1 -> 1. Liveness: every run reached
86,400 s with the engine's state checks passing at every step.

Weighted admission moves delay from the longest-waiting source vehicles to everyone else: maxima and
bus-leg waits fall, the p95 of car source waits rises from 4 to 416 s at the bottleneck, and the mean
car trip grows by 153 s (bottleneck) and 571 s (closure, fixed routes). With dynamic routing the
difference is negligible. The law is kept as an experimental identity; node-first stays the default.
No second repair was needed: the contract held in every test and run; the result is a negative policy
finding, not a defect.

## E. Bus detours around announced closures

*Design.* mm prepare option `bus_detour`: for every line leg whose road cells include an announced
closed cell, the detour is the shortest legal road path between the same two stop cells on the
network without the closed cells; it must start at the leg's stop node, end at the next stop node and
turn legally inside the leg (checked by `check_leg` at prepare time and again when the input is
loaded). At an interior stop the detour must also turn legally from the previous scheduled leg
and into the next scheduled leg wherever that neighbour exists. A bus departing a stop at time t
takes the detour when t lies in [a - L, b) for a closed
cell of the leg with closure [a, b) and scheduled leg time L, i.e. from the announced closure, not from
observed congestion. The timetable, every stop and every passenger stay as they are: no stop is
skipped, nobody is put off. A leg without a legal detour is written to `interrupted_legs` of the
prepared input (an exact service interruption: the bus keeps its route and waits at the closure).
Car rerouting is not copied to buses: a bus detour is fixed per leg between its own stops. Inputs
without the option are byte-identical to before.

*Valley, arterial-high, bridge cells 0 and 1 closed 07:00-12:00, offer law (m2 binaries, after the
review repairs of Section L).* Two legs have detours (each 60 cells, 12,030 m, against a scheduled leg
of 427 m), none is interrupted; an independent check (`detour_oracle.py`) confirms that both start
with a legal turn from the previous leg, end with a legal turn into the next leg, turn legally inside
and avoid the closed cells. Reference without closure: wait 650 s, D2D 2,210 s, denied 23,559, peak
32 runs, 6,598 bus-km.

| Car routing | Bus detour | Completed | Wait mean / p95 (s) | D2D mean (s) | Denied | Peak runs | Legs on detour | Bus-km driven (planned 6,598) | Passenger-km |
|---|---|---|---|---|---|---|---|---|---|
| dynamic | no | 27,952 | 3,752 / 17,537 | 6,208 | 56,186 | 115 | 0 | 6,598 | 98,960 |
| dynamic | yes | 27,952 | 743 / 2,455 | 2,455 | 30,081 | 41 | 92 | 7,665 | 139,730 |
| fixed | no | 27,952 | 6,785 / 24,778 | 10,419 | 107,061 | 240 | 0 | 6,598 | 98,680 |
| fixed | yes | 27,952 | 6,815 / 25,107 | 10,473 | 107,926 | 239 | 3 | 6,632 | 98,347 |

With dynamic car routing the detour brings the transit service back near its no-closure level at
the price of 1,068 extra bus-km (+16 %); the riders of the 92 detoured legs travel 12 km instead of
0.4 km, which is why passenger-km rise by 41 %. With fixed car routes the network jams (car outward
mean 12,823 s) and buses are held in the car queues before they reach the stops where the detour is
chosen, so only 3 legs use it. Original24 service (24 runs) completes 210 transit trips with or
without detours (9.3 extra bus-km). The four runs without detours reproduce their earlier state
digests bit for bit under the m2 binaries. The first version of the detours (before the review)
turned back at both stop junctions, a manoeuvre the manifest forbids; its results (wait 725 s, D2D
2,427 s) are withdrawn.

## F. Accessibility contract (expected and realized kept apart)

*Expected.* The existing expected accessibility (snapshot composite at 08:00 from the network state
and timetable, `snapshots` of the access output) is unchanged and is never mixed with realized values.

*Realized, full denominator (`qim_access_full_v1`, key `full`).* Unit: one requested outward person
leg of the day's calendar, by origin block door. Every requested leg has exactly one fate by the end
of the day: completed (door-to-door), unreachable (no legal path or itinerary in its assigned mode),
unfinished (on the road, waiting or stranded at 24:00; `stranded` reported separately) or unsupported
(the model has no network for the leg). Sources: car vehicle trips times occupants, internal trips,
multimodal person trips, and the census of model-unsupported legs. Per block: requested, the four
fates, completion probability, budget probabilities and counts within 1,800 s and 2,700 s
(cumulative opportunities at fixed budgets), impedance mean of exp(-c/1,200 s) with 0 for every
person not completed and its standard error, full-denominator median (the ceil(r/2)-th smallest cost
with failures ranked last; null when fewer than half completed), conditional (survivor) mean for
comparison only, and the share of the city's jobs in the destinations requested from the block. A
block without requests is `no_observation`, not inaccessible. OD rows (requested, completed, within
each budget, cost sums) and requests by release hour and mode are included. No infinite or imputed
cost enters any average. The record carries a binding (manifest static identity, city identity,
model identity, run spec, end time); the LUTI step refuses a record of another demand or a day that
did not end at 86,400 s. Valley arterial-high day 0: 60,000 requested, 54,418 completed, 5,582
unreachable, 0 unfinished, 0 unsupported. An independent Python check of all 212 records of the
campaigns (`access_identity_check.py`: fates sum to requested in every block, stranded <= unfinished,
within-budget counts <= completed, `no_observation` exactly when nothing was requested, block sums =
city totals, city requested = min(0.5 P, J) + min(0.2 P, J) of the calendar) found no violation.

*D08 adapters.* `legacy`: survivor mean of completed outward trips per block into the existing
`compile_accessibility` (eligibility at <= 1,800 s); growth score = expected composite at 08:00.
`full`: full-denominator median into `compile_accessibility` (no value when null, so the block is not
eligible); score = realized impedance mean x total jobs, with its standard error. Comparison on
Valley original24, day 0 (218 residential blocks): legacy eligible 211, full 218; the 7 blocks
eligible only under `full` (43, 44, 52, 58, 186, 220, 222) have survivor means above 1,800 s from a
few very long completed transit trips while their medians are below it. Across blocks the survivor
mean and the completion probability have Spearman +0.457: blocks that lose more trips look faster,
because the lost trips leave the mean (day totals: 60,000 requested, 40,652 completed, 18,456
unreachable, mostly transit legs without an itinerary under the 24-run service, 892 stranded). Block 48 has the lowest
completion probability (0.606) and one of the shortest survivor means (532 s); its full median is
718 s. Expected composite vs realized impedance: Spearman 0.924, top-10 overlap 6 of 10. Unit test
`survivor_mean_prefers_the_failing_block_full_denominator_does_not` is the minimal counterexample.

*Prior-day causal expected transit cost (reviewed, not implemented).* An expected transit cost built
from day n's realized waits and denials for day n+1 would be causal, but it is a third quantity (an
expectation informed by realized service) that needs its own identity, a decay or averaging rule and
a validation against the next day; none of that is needed for the minimal multi-epoch loop, which
uses the realized record of the completed day directly. Not done here.

## G. How the calendar turns population and targets into demand

Read from `v1_prepare_city.rs` (unchanged). Weekday rates per resident: work 0.5, service 0.2 (school
0.25 of service). Work trips allocated = min(0.5 P, J) with J the city's jobs (the fixed work target);
service trips = min(0.2 P, J). Workers beyond J stay home (`unassigned_workers`). Homes are weighted by
residents, destinations by jobs, with no impedance term; time profiles are fixed per purpose; the
outward legs are integerized by global hierarchical systematic sampling, and returns follow. Modes
are assigned exogenously: car 0.6 (1.25 persons per car), bus 0.25, non-car 0.15 (walk below the
crow-fly walk limit, else bicycle). Valley: J = 40,000 and P = 100,000, so 50,000 workers are
requested and 40,000 allocated before any growth (10,000 unassigned).

Consequences for growth, measured in the campaigns: each in-migrant adds 0.2 service legs and 0.5
unassigned workers; the 40,000 work legs are spread over more homes, so an existing resident's work
legs fall by the factor P/(P + ΔP). Outward legs: 60,000 at 100,000 residents, 61,001 at 105,000
(0.581 per resident), 65,000 at 125,000 under the 5,000-per-epoch stress (0.520 per resident).
This is a redistribution of a fixed work demand plus population-proportional service demand. It is
not induced demand: no trip rate, destination, departure time or mode responds to accessibility or
congestion. The exogenous mode assignment is kept as the control; endogenous mode choice and demand
elasticities are deferred: their coefficients cannot be calibrated against observations here and
they are not needed for the minimal multi-epoch loop. The growth increment of 1,000 residents per
epoch is an exogenous population scenario, not endogenous population growth.

## H. The multi-epoch operator (`qim-luti-v1`)

*Time scales.* Fast: one QIM day, 0-86,400 s at Δt = 5 s, offer law, standing for each of the 7 days
of a slow epoch (representative weekday). Slow: the growth decision at the end of the epoch
(604,800 s). The day must end at 86,400 s before its record can be used.

*Loop.* X_n (city snapshot: blocks, residents, housing capacity, jobs) -> calendar D_n (Rust
`v1_prepare_city`) -> manifest_n and multimodal input mm_n (service of the epoch; lineage chain from
the native snapshot through every epoch's snapshot) -> QIM day n in its own process -> access record
A_n (full record and expected snapshots, bound to manifest_n and X_n) -> `metroflow-qim-luti step`:
adapter (legacy or full), growth rule, X_{n+1} materialized (requested population = sum of residents,
unplaced 0), manifest_{n+1}, mm_{n+1}, and the next service (fixed, or `prior:<rule>` from day n's
report). Every day and every step runs in a fresh process from files; no workspace of an earlier epoch
is kept in memory; every output file is created new (an existing file is never overwritten).

*Causality.* The step for epoch n reads only A_n and day n's report, after day n ended; the binding
check refuses any other record. Residents added at step n first appear in D_{n+1}; nothing of epoch
n+1 can change day n's record. Replay: step 3 -> 4 and day 3 of campaign `pC2_ah` were recomputed in
fresh directories: state_4, snapshot_4, manifest_4 and mm_4 identical byte for byte, access_3
identical, all state digests of day 3 identical (final `f7043bf9b618`); only wall-time and peak-memory
fields differ. The same replay of the m2 campaign `pC3_ah` (step 3 -> 4, day 3) is identical as well (final
digest `449f60d208cf`). Since m2 the state also carries the epoch's multimodal input identity and the
campaign's engine run spec: in fresh copies, a step fed another epoch's access record, an access
record with another multimodal input or engine spec, or a prior-day report of another day is
refused, and the correct inputs pass (`provenance/`).

*Resident identity.* Persistent residents (the original city's) never move, leave or are recreated.
An in-migrant household of the exogenous scenario either is placed in a block (and stays there as a
resident from then on) or waits outside the city as pending; a pending in-migrant generates no trips
and appears in no record. Births, deaths and relocation of residents are not modelled. Checked at
every step: placed + pending = sum of increments; residents <= capacity in every block; at most 10
projects per epoch; no placement in an ineligible block; the snapshot X_n equals the ledger. Held by
construction: original residents and jobs are never written, capacity = base + added.

*Road patch.* A config may declare a static road patch (base manifest, patched manifest); the keys of
the static section that differ are applied to every epoch's manifest, so a bottleneck, a bypass or a
second crossing persists through the campaign.

## I. Growth rules and their stability

*Candidates* (eligible: adapter cost <= 1,800 s; residential; with a door). A site adds max(capacity/20, 1)
units on one 25 m frontage; at most 10 projects per epoch.

- **A (existing M04).** `Growth::advance` called once per epoch on a state rebuilt from the current
  stocks (residents, capacity = base + added), construction budget 10 sites per epoch; `built` flags
  and construction metres are not carried between epochs (M04's own multi-epoch state would make the
  250 m a lifetime budget and each block buildable once). Sites in hard rank order of the score are
  built, then filled to capacity in that order. Finding (confirmed by review): when the construction
  budget is exhausted, the `continue` that skips building also skips filling, so an eligible block
  without a project in the epoch receives nobody even if it has vacancies; in-migrants beyond the 10
  projects wait. Pending in-migrants in the states of epochs 0-5: full_A 0, 0, 60, 457, 1,018, 1,360;
  legacy_A 0, 24, 768, 1,501, 2,219, 2,924, with the same 10 blocks every epoch (Herfindahl 0.108),
  while a quarter of the housing is vacant (100,000 residents, 135,236 units at epoch 0). Comparisons
  of A with the other rules on pending or concentration therefore measure how much each rule can
  house, not how it responds to accessibility. Recorded as a property of the existing rule; A is not
  changed.
- **B (smooth, capacity weighted).** Hansen-type water filling: x_i = min(cap_i, λ w_i), w_i = score_i x
  (vacancy_i + site_i), cap_i = vacancy_i (+ site_i where a project is allowed); projects where the
  allocation exceeds the vacancy, at most 10 by largest shortfall (others capped at their vacancy and
  the allocation recomputed); largest-remainder rounding. No parameter beyond the existing site size.
  An independent Python implementation (review) reproduces the recorded placements exactly.
- **C (tie band, withdrawn).** Top-K (K = 10) with blocks within z·sqrt(se_i² + se_K²) of the K-th
  score (z = 1) tied, ties ordered by last epoch's projects and then by block id. Review finding: the
  band (620-1,570 score units) is wider than the spread of the top 10 (400-860), so 33-113 blocks
  tie for 10 slots and the block labels decide: every C project block in pC_ah and full_C_o24 has an
  id starting with "1", against 47 % of the residents living in such blocks.
- **C2 (first repair of C, withdrawn).** Band centred on the K-th order statistic with the common
  half width z x median SE, so the band edges move continuously with the scores. The same
  label-ordered tie-break, so the same defect (11 of 14 and 16 of 18 project blocks with ids "1*").
- **C3 (second and last repair).** S = every candidate not distinguishable from or better than the
  K-th score (score >= s_K - z x median SE); the in-migrants are water-filled over S in proportion to
  developable capacity (vacancy + one site), with no ordering inside S; projects where a share exceeds
  the vacancy (at most 10, largest shortfall); what S cannot house goes to the other candidates'
  vacancies by vacancy. Only exact equalities of real shares fall back on stock order (one unit of
  rounding). Unit test `c3_is_label_invariant_c2_is_not`: the same 14 blocks under two labellings with
  reversed sort orders get the same placements under C3 (to within one resident) and placements
  differing by more than 100 residents under C2. In the campaigns S holds 33-42 blocks (h about 620-700
  score units, 0-2 blocks above the band).

*The 15/29 near-tie* (multimodal report, Section Q: blocks 15 and 29 at ranks 209/210 swap between
builds and 96 residents move) is a fill-order flip of A inside the same selected set: A fills in rank
order and the last block takes the remainder. B and C3 do not fill in rank order; unit test
`near_tie_moves_rule_a_not_rule_c` (A moves residents; C, C2 and C3 none; B at most 4).

*Perturbation test* (`metroflow-qim-luti perturb`, m2 binary): every block score is multiplied by
1 + eps·u, u in [-1, 1] from a fixed hash, 40 samples; each rule's decision is recomputed on the same
state with eligibility unchanged; residents moved = half the L1 distance of the placements including
pending. Median relative SE of the full-adapter scores is 3.5-4.7 %, so eps = 1e-4, 1e-3 and 1e-2
are about 0.003, 0.03 and 0.25 SE. States of full_A_o24 and pC_ah, epochs 0-4 (10 cells, 400 samples
per eps); C3 also on its own trajectory (pC3_ah, 5 cells, 200 samples per eps):

| Rule | eps 1e-4: cells / samples changed, mean / max residents moved | eps 1e-3 | eps 1e-2 |
|---|---|---|---|
| A | 1 / 7, 4.1 / 232 | 8 / 58, 15.0 / 232 | 10 / 357, 161.0 / 462 |
| B | 3 / 24, 0.1 / 1 | 10 / 187, 0.5 / 2 | 10 / 398, 3.5 / 8 |
| C (withdrawn) | 1 / 14, 3.6 / 104 | 5 / 55, 26.8 / 456 | 8 / 238, 148.9 / 659 |
| C2 (withdrawn) | 0 / 0, 0 / 0 | 6 / 86, 30.3 / 329 | 10 / 262, 115.1 / 512 |
| C3 | 3 / 29, 2.3 / 48 | 9 / 216, 20.0 / 122 | 10 / 399, 151.4 / 477 |
| C3, own trajectory | 2 / 19, 2.2 / 38 | 5 / 104, 26.5 / 177 | 5 / 199, 157.4 / 450 |

*Indivisibility versus numerical rank instability.* A project is indivisible: a block gets a site or
not, and a change of the selected set moves a whole site's occupants; that discontinuity belongs to
the model and is not a defect. A decision that turns on score differences far below the scores'
resolution is: A moves up to 232 residents at 0.003 SE (the near-tie at epoch 3 of full_A_o24), and
its fill order turns on a few jobs of accessibility. The apparent calm of C2 at 0.003 SE came from
its label-ordered tie-break inside a band wider than the top 10, not from robustness. C3 has no label
dependence; at 0.003 SE its changes are small (at most 48 residents) but not rare, because the lower
edge of S is a threshold inside a dense set of about 210 candidate scores; at 0.25 SE A, C3 and the
withdrawn rules all move 115-160 residents per epoch on average. A further repair of the band would
only move that threshold and was not attempted (two-repair rule). B is the only rule whose output is
Lipschitz in the scores (at most 8 residents at 0.25 SE).

*Twins* (the same campaign under the birth and the offer admission laws; the offer law raises the car
outward mean by 2.4 s, a correlated score change of about 2e-3): residents placed differently at
epochs 0-5. full_A: 0, 0, 0, 0, 177, 578.5; C2: 0, 0, 0, 0, 17, 108; C3: 0, 0, 39, 488, 558, 656
(101 blocks); B, C and legacy A: 0 at every epoch. The small twin distance of C2 is the label
lock-in, not stability; C3's distance spreads over 101 blocks (about 6 residents each).

*Consequence for the use of the trajectories.* Under A and C3 a single campaign is one sample of a
distribution; placement differences between policies of a few hundred residents over five epochs
are within the rules' own sensitivity. Policy effects on where growth goes are reported under B and
C3 side by side (Section J); the withdrawn C and C2 results are kept in the raw data only.

## J. Valley campaigns: five growth epochs, policies compared on the same city

Every campaign: Valley weekday, X_0 = the frozen city (100,000 residents, 40,000 jobs, 135,236
housing units), +1,000 in-migrants per epoch (stress: +5,000), full adapter, offer law, Δt = 5 s,
6 days and 5 growth steps, each recorded (`day_n`, `access_n`, `state_n`, `snapshot_n`,
`manifest_n`, `mm_n`, `summary_n`). 35 campaigns with the C1-C6 binaries (rules A, B, C, C2; both
adapters; admission-law twins; policies; stress) and 8 with the m2 binaries (rule C3: policies, twin,
stress). Policies, on the same initial city, demand and growth budget:

- *baseline*: original24 service (manifest fleet, 24 runs, 124 bus-km);
- *arterial-high*: reference service (6,598 bus-km);
- *targeted*: `prior:load` (day 0 arterial-base, 3,274 bus-km; from epoch 1 the plan made on the
  previous day, chain 1 in every epoch, 4,933 bus-km);
- *bridge pedestrian link*: arterial-high plus the `bridge_urban` counterfactual (sidewalks on the
  bridges; changes the non-car network only);
- *bypass improvement*: arterial-high, dynamic car routing, bridge-head bottleneck `thru10`, with and
  without the bridge-head bypass, and with a second one-lane crossing upstream (road patches carried
  through every epoch).

Transport outcomes, epoch 0 -> epoch 5 (rule C3; rules B and C2 give the same values to within 0.005
in p1800 and 12 s in the car mean). City impedance = resident-weighted realized impedance mean.

| Policy | p(D2D <= 1,800 s) | Completion | City impedance | Car outward mean (s) | Transit completed | Unreachable legs | Bus-km |
|---|---|---|---|---|---|---|---|
| baseline (original24) | 0.669 -> 0.669 | 0.678 -> 0.678 | 0.389 -> 0.391 | 642.8 -> 637.2 | 210 -> 194 | 18,456 -> 18,722 | 124 |
| arterial-high | 0.756 -> 0.755 | 0.907 -> 0.905 | 0.436 -> 0.437 | 643.2 -> 638.1 | 27,952 -> 28,156 | 5,582 -> 5,824 | 6,598 |
| targeted prior:load | 0.694 -> 0.750 | 0.899 -> 0.904 | 0.406 -> 0.434 | 643.1 -> 638.5 | 23,993 -> 28,078 | 5,582 -> 5,825 | 3,274, then 4,933 |
| bridge pedestrian link | 0.805 -> 0.804 | 0.980 -> 0.980 | 0.455 -> 0.457 | 643.2 -> 636.9 | 27,952 -> 28,130 | 1,197 -> 1,209 | 6,598 |
| bottleneck thru10 (dynamic) | 0.753 -> 0.752 | 0.907 -> 0.906 | 0.424 -> 0.426 | 689.0 -> 681.4 | 27,952 -> 28,236 | 5,582 -> 5,726 | 6,598 |
| + bridge-head bypass (C, C2) | identical to thru10 in every epoch | | | | | | 6,598 |
| + second crossing | 0.755 -> 0.756 | 0.907 -> 0.906 | 0.433 -> 0.435 | 655.4 -> 646.9 | 27,952 -> 28,196 | 5,582 -> 5,708 | 6,598 |
| arterial-high, +5,000 per epoch | 0.756 -> 0.751 | 0.907 -> 0.904 | 0.436 -> 0.432 | 643.2 -> 644.1 | 27,952 -> 29,874 | 5,582 -> 6,226 | 6,598 |

Where growth went, epoch 5, against arterial-high under the same rule (in-migrants placed in a
different block, of 5,000; project blocks shared). The same rule's own sensitivity for scale: the
admission-law twin places 656 (C3) and 0 (B) differently; a 0.25-SE score perturbation moves 157
(C3) and 3 (B) residents per epoch on average.

| Policy | Rule C3 | Rule B |
|---|---|---|
| baseline | 2,080 (41.6 %); 4 of 7 | 81 (1.6 %); 4 of 4 |
| targeted | 1,082 (21.6 %); 16 of 16 | 38 (0.8 %); 4 of 4 |
| bridge pedestrian link | 746 (14.9 %); 16 of 17 | 25 (0.5 %); 4 of 4 |
| bottleneck thru10 | 1,515 (30.3 %); 11 of 20 | 67 (1.3 %); 4 of 4 |
| second crossing | 1,156 (23.1 %); 10 of 12 | 23 (0.5 %); 4 of 4 |

(The corresponding C2 numbers, 17-34 %, are withdrawn: C2's selections were decided by block labels.)

*Phenomena, observed or not.*

1. *Growth goes where realized access is high.* Under C3 the in-migrants' mean block impedance is
   0.483-0.490 in every epoch against a city mean of 0.436 (arterial-high). Under B it is slightly
   below the city mean (0.431 at epoch 0): B's weights include vacant capacity, which is larger in
   blocks of lower access. A property of the rule, not a finding about cities.
2. *Growth erodes access through congestion.* Not observed at the city level at +1 % per epoch:
   impedance within ±0.003; the car mean falls by 4.6-8.5 s under C3, consistent with part of the fixed
   work trips moving to the high-access blocks where in-migrants are placed. Weak at +5 % per epoch:
   impedance -0.004 (-0.8 %), car mean +0.9 s after +25 % population, because the demand grows only
   by service trips (Section G). Block level, under C3: blocks that received in-migrants without a
   project lose 10.0e-3 ± 0.4e-3 of impedance relative to non-receiving blocks after a regression on
   their previous level, while the project blocks, which receive the most residents per block, lose
   only 0.6e-3 ± 0.6e-3. A loss that does not grow with the residents received points to regression
   to the mean of blocks selected for high measured scores, not to congestion; congestion feedback
   is not established.
3. *Transport policy steers development.* Under C3 the policies place 15-42 % of the in-migrants
   elsewhere, 1.1-3.2 times the twin difference, so only the baseline (41.6 %) and the bottleneck
   (30.3 %) stand clearly above the rule's own sensitivity. Under B the same policies move 0.5-1.6 %.
   How strongly transport steers where the city grows is set by the growth rule's response to
   accessibility, which is not calibrated: not established as a policy effect.
4. *Policy ranking over epochs.* City impedance is ordered bridge link > arterial-high > second
   crossing ≈ targeted > bottleneck > baseline at every epoch from 1 on, under C3 and B: no reversal
   within five epochs. Differences of p(1,800 s) below about 0.004 between arterial-high, the
   bottleneck and the second crossing change sign between epochs and are not ranked.
5. *Targeted service.* The previous-day load rule picks chain 1 in every epoch (upgrade cost
   1,658.7 bus-km by design); from epoch 1 it gives transit completion within 1 % and city impedance
   within 0.004 of arterial-high at 75 % of its bus-km.
6. *Bypass.* The bridge-head bypass is never chosen by the dynamic routing (identical C and C2
   campaign results, as in the routing report, F.4). The second crossing recovers 72 % of the
   bottleneck's impedance loss and 73 % of its car-time loss at epoch 0.
7. *Bridge pedestrian link.* The largest gain of all policies (+0.019 city impedance, unreachable
   legs 5,582 -> 1,197) with no bus-km; it is a counterfactual network, not a calibrated project.
8. *Induced demand, mode shift.* Absent by construction (Section G).

## K. Cost

Every day and every growth step ran as its own process under `prlimit --as=8 GiB` and
`/usr/bin/time -v`; no process holds an earlier epoch's workspace. 43 campaigns (35 before and 8
after the review repairs) and one one-epoch smoke run: 260 transport days, 216 growth steps:

| Unit | Wall median / max (s) | CPU median / max (s) | Peak RSS |
|---|---|---|---|
| transport day (24 h, Δt = 5 s, multimodal) | 14.8 / 36.9 | 14.7 / 18.6 | <= 0.60 GiB |
| growth step (adapter, rule, X_{n+1}, calendar, mm prepare) | 2.3 / 8.0 | - | <= 0.60 GiB |
| campaign (init, 6 days, 5 steps) | 105 / 212 | - | <= 0.60 GiB |

All runs together: 5,429 s of wall time. Maximum wall times were taken while the host carried other
users' jobs (load average up to 51 on 12 cores); CPU times are the better measure. The 600 s /
4 GiB design target holds for every single process with a margin of about 16 in time and 6 in
memory; the 7,200 s / 8 GiB hard limit was never approached. The +5,000-per-epoch stress (125,000
residents at epoch 5) costs the same per day (13-15 s).

## L. Independent reviews and repairs (m2)

Two reviewers without access to the implementation's reasoning reviewed `10ed737d..3b2a6adf`: R1
the kernel (offer causality, weighted sources, detours), R2 the accessibility contract, the LUTI
operator, the growth rules, the transit planner, conservation and replay. Both ran their own tests,
replays and data checks; neither edited anything.

*Verified by the reviewers.* R1: every production offer site carries the offer instant; both
admission paths read readiness from it under the offer law; the birth law is unchanged bit for bit
(state digests of a birth-law car day equal those of the multimodal-round binary at 28,800, 43,200
and 86,400 s); offer-law digests are identical across the L1, L3 and L4 binaries; inherited + wait =
Σ(entry - birth) to 1.1e-7 s on 8 runs; state bits, cross-law refusal and restart; for weighted
sources: readiness, debt paid only through the weighted rates, whole footprints with matured holes,
contested storage, FIFO, no double admission or payment, waits booked once (9.3e-8 s). R2: every
requested outward person-leg counted once with one fate, returns excluded, median/impedance/SE as
defined, OD rows consistent; adapters as specified and a record of another epoch refused;
conservation and lineage over all 30 campaign directories then present (0 issues); an independent
Python rule B reproduces the recorded placements exactly; three step replays byte-identical apart
from wall time.

| Finding (reviewer, severity) | Disposition |
|---|---|
| C and C2 are decided by block labels: with z = 1 the band (620-1,570 score units) is wider than the spread of the top 10 (400-860), 33-113 blocks tie for 10 slots and the tie goes by continuity, then by id string; every C project block has an id starting with "1" (R2, critical) | Confirmed. Results of C and C2 on where growth goes are withdrawn (Sections I, J). Second and last repair of the tie band: rule C3 shares the band in proportion to capacity, with no ordering; unit test `c3_is_label_invariant_c2_is_not` (two labellings of the same 14 blocks: C3 equal to within one resident, C2 differs by more than 100). C3 campaigns run (Section J). |
| Transit-plan budget and added bus-km read from the observed day, so doubled once the chain runs upgraded (R2, major) | Repaired: cost from the design periods and line lengths. All 24 L2 plans unchanged. LUTI `prior:load` campaigns of B, C, C2: same choice (chain 1) in every epoch; their recorded `added_bus_km` from epoch 2 on (3,293.0) is wrong, the true cost is 1,658.7. |
| Provenance: prior-day report unchecked, multimodal input and engine spec of the day unchecked, epochs without placement indistinguishable (R2, major) | Repaired: the state carries the epoch's multimodal input identity (which contains the lineage chain, so epochs differ) and the campaign's run spec; records of another input or spec and reports that are not the completed day of epoch n are refused. |
| Legacy adapter (no SE) turns C/C2 into a hard top-K (R2, major) | Repaired: tie-band rules refused with the legacy adapter. |
| A's pending is mechanical; C2's better stability not shown (R2, major) | Agreed; Section I states both. |
| Perturbation metrics floored; C/C2 evaluated on A's trajectory; budget edge cases; silent fallbacks in the legacy adapter; module doc without the job cap (R2, minor) | Repaired (exact half-L1 with pending; C3 also on its own trajectory; empty plan = `arterial-base`; budgets validated; refusals; doc). |
| First-ride attribution with replans; SE treats car occupants as independent (about 10 % low); summaries carry wall time (R2, minor) | Documented here and in Sections C, F, H. |
| Bus detours turn back at both stop junctions, which the manifest forbids (R1, major) | Confirmed by `detour_oracle.py`. Repaired: exhaustive cell-to-cell search under the turn restrictions, from the previous leg's last cell to a cell that turns legally into the next leg; the runtime refuses an illegal junction. L4 rerun (Section E); earlier detour results withdrawn. |
| Detours invisible in bus-km and passenger-km (R1, major) | Repaired (driven lengths). |
| Bus legs offered before the step start (stop handled at the next pass) book the lag to the step start as inherited time, not source wait (R1, minor) | Kept: the engine's convention for offers before the step start, as under the birth law; dynamics unaffected; at Δt = 5 s 22,125 bus-leg seconds of offer-to-entry time vs 131 s booked as wait. |
| Detour inputs not versioned; non-finite offers accepted after the clamp; chain numbers above 64 overflow (R1, minor) | Repaired (schema `qim_multimodal_input_v1+bus_detour`, refused by earlier binaries; refusals). |
| Audit label, decode cache, tag deduplication, closures as a union of windows (R1, minor) | Documented; no effect on the recorded runs. |
| `V1Road::rates` of the frozen V03 lane refactored through a weight closure (R1, note) | Reverted: `rates` is byte-identical to the base commit; the weighted variant is a separate function used only by QIM. |
| Missing tests (detours, weighted restart, ...); evidence binaries not tied to commits (R1, minor) | Detour legality checked by the oracle on every detour input; the m2 runs use binaries built from the committed sources (SHA-256 in each run directory); the remaining tests are open (Section M). |

Regression after m2: unit tests 40 passed (the 37 earlier ones and 3 new); the four closure runs
without detours reproduce their earlier digests; the L2 plans are unchanged.

## M. What is done, and what remains (minimal next problems)

Done in this round: offer-time admission under its own identity (B); per-line transit metrics and
prior-day line selection with budgets (C); weighted source admission under its own identity, a
negative result (D); legal bus detours under announced closures (E, after review); the full-denominator
accessibility record and the two D08 adapters (F); the calendar mechanism read and stated (G); the
multi-epoch operator with causal lag, provenance checks, replay and conservation (H); growth rules A,
B, C, C2 audited and C3 added (I); 35 + 8 Valley campaigns of five epochs and the policy comparison
(J). Not claimed: endogenous mode choice, induced demand, calibrated growth, a complete LUTI.

Open, smallest first:

1. Transfer conventions (Section B): boarding closes at a bus's arrival, the departure is decided at
   the arrival event, a bus's road exit is handled at the next event pass (its next leg is late by
   less than one step, never early). Exact removal needs an in-pass event scheduler.
2. Bus legs offered before the step start book the lag to the step start as inherited time (L).
3. Detours: the decision uses the scheduled leg time (a late bus can still meet the closure); the
   closed set is the union of all closure windows; the prepare search has no unit test (the oracle
   checks every produced input).
4. At this baseline, weighted sources had no restart test or Δt study and the receiving bound was
   checked only by reading. The [continuation](QIM_LUTI_CONTINUATION_20261202.md) records a
   fresh-process restart on the Valley bottleneck and a prepare-side regression for the detours in item 3.
5. Growth: no rule here is both discrete and insensitive to sub-resolution score changes; C3 removes
   the label dependence but its trajectories still diverge under small perturbations (Section J), so
   campaigns are samples and should be reported as ensembles; A's pending is mechanical; the response
   of growth to accessibility is not calibrated, so the size of transport policy's effect on where the
   city grows is not identified by these runs.
6. Feedback: weak by construction under the fixed work target (G); the block-level attribution of
   accessibility losses to growth is not established (no control group after epoch 0).
7. Demand: no induced demand, destination, timing or mode response; the prior-day expected transit
   cost was reviewed and not implemented (F).
8. Scope: multi-epoch runs in Valley only, one representative weekday per epoch; River and Coastal
   only as single days (C).
9. The impedance SE ignores that car occupants share one vehicle (about 10 % too small).
10. Erratum carried by the recorded B, C and C2 `prior:load` campaigns: `added_bus_km` from epoch 2
    on is the upgraded chain's full bus-km (3,293.0), not the upgrade cost (1,658.7).

## N. Reproduction

```
WT=/home/cosmosapjw/metroflow_qim_luti_20261202      # branch research/qim-luti-feedback-20261202
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202   # raw outputs (backup: research_backups/)
MAT=$WT/scenarios/v1/release_matrix.json
cd $WT
cargo build --release --features native-cli -p metroflow-rust --bin metroflow-qim-run \
  --bin metroflow-qim-mm-prepare --bin metroflow-qim-luti --bin metroflow-qim-transit-plan
cargo test --release --features native-cli -p metroflow-rust --lib -- qim transit_plan   # 40 passed

# one campaign of five epochs (configs: artifacts/qim_luti_feedback_20261202/luti/cfg/)
LUTI_RUN_BIN=$WT/target/release/metroflow-qim-run LUTI_BIN=$WT/target/release/metroflow-qim-luti \
  scripts/lane_luti.sh NAME CONFIG.json 5 offer|offer_dyn|birth
#   day n : run_qim.sh DIR day_n DIR/manifest_n.dt5.json "kinematic-wave;admit=offer[;routing=dynamic];mm=DIR/mm_n.json"
#           with METROFLOW_QIM_ACCESS_OUT=DIR/access_n.json (env -i, prlimit --as=8 GiB, time -v)
#   step  : metroflow-qim-luti step $WT $MAT DIR n DIR/access_n.json DIR/day_n.json
scripts/batch_luti.sh LIST P                                  # batches (artifacts/.../luti/batch*.list)
metroflow-qim-luti perturb DIR n DIR/access_n.json EPS 40     # growth-rule sensitivity
scripts/replay.sh CAMPAIGN n                                  # step n -> n+1 and day n replayed, compared
metroflow-qim-transit-plan REPORT MM_INPUT RULE[@BUS_KM]      # prior-day plan
metroflow-qim-mm-prepare $WT $MAT CASE MANIFEST SERVICE OUT bus_detour; python3 scripts/detour_oracle.py MANIFEST OUT
python3 scripts/{luti_analyze,policy_compare,feedback_control,access_identity_check,cost_report,transit_tables}.py ...
```

The scripts are copied in `artifacts/qim_luti_feedback_20261202/scripts/`; `RAW_SHA256SUMS` lists
every raw file; each run directory holds the SHA-256 of the binaries that produced it. The code
history of the round: L1 `26338a6d`, C1-C6 (`d808c1f9` ... `3b2a6adf`), m2 (review repairs) and this
report's commit.
