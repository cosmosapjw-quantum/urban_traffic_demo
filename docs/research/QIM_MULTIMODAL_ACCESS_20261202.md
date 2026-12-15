# QIM-KW multimodal person transport and accessibility (2026-12-02)

Branch `research/qim-multimodal-access-20261202` from `research/qim-kw-routing-20261202` at
`d31fd56515c50ad8325a2ecb9115c000d37f55f2`. Research identities `qim-mm-v1` (runtime layer,
spec key `mm=<input>`) and `qim_multimodal_input_v1` (derived input). QIM-KW (`qim-road-v4`) is
the link law; QIM-SQ stays a reference. The original V03 exact lane, its checkpoints, its 0/9 and
0/3 acceptance states, failure records and canon are untouched; E1's open interacting kinetic
foundation and E9's separate approval stand. Δt = 5 s and the T04 tolerances are unchanged. Not a
release, main merge or E9 approval; no acceptance state is updated by this round.

Watchdog against the original PRD/spec (`0492364`) and constitution (`6524500`): the original
motivation couples the city, mesoscopic traffic, accessibility and lagged land use for 100,000
persistent citizens; "full public transit assignment" was out of the v1 scope. This round adds a
bounded line-following transit service with schedule-based planning, legal walking and cycling
graphs, and person-level ledgers, all consumed by the QIM runtime; it is not a transit assignment
equilibrium, and the mode of every person-leg is the calendar's exogenous mode (no mode choice).

*Review repairs.* An independent review found that persons denied by the last run of a line were
never replanned, a latent itinerary-extraction failure, and a contradictory top-level ledger
(Section P, `qim-mm-v2`). A second review of those repairs found that the replan picked the run
that had just left and that itineraries ending at stops near both doors were missed (Section Q,
`qim-mm-v3`, the final layer). Every multimodal run was repeated after each repair. Sections 0.2
to O report `qim-mm-v1`; Sections P and Q supersede their figures where they differ (Q over P).
Completion shares move by less than one point; the "no line connection" cause of unmet transit
demand turned out to be a search artifact; the conclusions stand.

## 0. Summary

### 0.1 QIM-KW science (separate from product progress)

1. *Routing-report errata.* The spillback agreement "12.5 s, 0 m, 27.5 s across Δt" holds for the
   10 % cut only; under the 20 % cut the last recovery differs by 167.5 s between Δt = 10 s and
   1.25 s. The next-step use of holes created inside a step, the node-first event-time source and
   the suffix-minimum storage rule are stated as approximations; the solver is not an exact
   continuous-event solver (`QIM_KW_ROUTING_20261202.md`, Section M, appended).
2. *Bus dwell on the QIM road.* A bus run is a chain of stop-to-stop road legs; at a stop the bus
   leaves the road (bay) and re-enters through the event-time source of its next leg. With
   node-first sources a bus pulling out yields to approach traffic, the physical rule of a bay;
   inside a spillback queue this starves the pull-out for hours (Section K).
3. *Unequal node weights on the randomized rings* (G0, limited scale): see Section K.
4. *Movement-level delays and a turn pocket* for the bridge-head bypass of the routing round: see
   Section J.

### 0.2 Product progress (MetroFlow)

1. *Bus passengers in the QIM runtime.* Person trips board real buses that run on the QIM-KW road
   in mixed traffic (stop queues, capacity, denied boarding, transfers, egress); a bus run is
   never a passenger completion; checkpoints carry passengers on board and at transfers and
   resume bit-identically (Sections C, H).
2. *Legal walking and cycling.* Graphs from the generator's cross-section policy with their own
   input identity; bridges and expressways are not walkable (Section B).
3. *Full denominator.* On 120,000 Valley person-legs, completion rises from 60.1 % (car-only) to
   67.4 % (walking and cycling only), 87.1 % (arterial-base lines) and 90.4 % (arterial-high); with
   bridge sidewalks 97.8 %. The manifest's 24-run fleet completes 293 of 30,346 transit legs.
   No mode is changed and no demand removed (Section D). River and Coastal confirm the pattern
   (87.3 % and 96.1 % with arterial-high; Section G). Doubling the frequency on the one loaded
   corridor instead of on every line reaches arterial-high's 90.4 % with 75 % of its bus-km in
   Valley; the single-chain rule fails in Coastal (Section M).
4. *Accessibility from the traffic state.* Causal expected and realized door-to-door measures by
   mode for real residents and jobs; realized measures conditional and unconditional; the
   manifest's free cost understates the car's physical traversal by a third (Section F).
5. *QIM-D08 adapter.* Realized QIM door-to-door costs drive one lagged growth step on real blocks
   (1,000 residents in 9 blocks), and the next epoch's city is run with the multimodal layer
   (Section I). Not a LUTI completion.
6. *Interventions.* The bottleneck and the closure leave transit completion intact but cost
   transit 1,425 s (fixed car routes, bottleneck) and 8,235 s (fixed, closure) of mean door-to-door
   time; buses keep their lines through the closure (Section E).
7. *Not done* (exact blockers in Section N): weighted-service source admission, a movement-level
   route search, transit detours, endogenous mode choice.

## A. What the car-only QIM model did not carry (census)

The calendar crosses homes, purposes (work, school, service), destinations and three modes with
fixed shares (car 0.60, bus 0.25, noncar 0.15). The registry carries car legs with a road route and
intrazonal legs; it leaves out every bus leg except those matching one of the four ring corridors,
and every interzonal noncar leg (no legal pedestrian graph; AKM4 E2). Integerized by the
unsupported census of `integerize` (unchanged), Valley has 47,884 such person-legs out of
120,002: 23,942 outward legs and as many returns. From the person-trip table of the multimodal run
(outward legs; `runs/valley_census.json`):

| Mode (calendar) | Outward person-legs | work / school / service | released 07-09 / 09-11 | crossing the river | mean crow-fly door distance |
|---|---|---|---|---|---|
| bus -> transit | 15,173 | 10,076 / 1,250 / 3,847 | 11,326 / 3,847 | 7,601 (50 %) | 2,451 m |
| noncar, <= 1.5 km -> walk | 2,595 | 1,740 / 227 / 628 | 1,967 / 628 | 925 (36 %) | 882 m |
| noncar, > 1.5 km -> bicycle | 6,174 | 4,134 / 523 / 1,517 | 4,657 / 1,517 | 3,460 (56 %) | 3,158 m |

Origins are spread over the residential blocks (largest: block 130 with 355 outward transit legs);
destinations follow the job blocks. Returns mirror the outward legs (return profiles 13:00-19:00).
The split of the noncar mode into walking and cycling is an exogenous rule of the input (crow-fly
door distance 1.5 km); it is not a mode choice, and no leg changes its calendar mode.

## B. Legal walking and cycling graphs (input `qim_multimodal_input_v1`)

Built by `metroflow-qim-mm-prepare` from the frozen source city (after the byte-verified binding of
`frozen_city::load`) under the generator's declared cross-section policy
(`map/section_compiler._roadside_profile_for_class`, `city/scalable_topology_adapter`): ground
surface or tunnel sections of hierarchy local, collector or arterial have the urban roadside profile
(2 m sidewalks); bridges and expressways have the limited-access profile (barrier and shoulder),
ramps the rural profile. Walking uses urban-profile sections in both directions at
1.4/(1 + 3g) m/s (g the section's maximum grade; 1.4 m/s is the speed of the existing access and
intrazonal laws); cycling uses the carriageway of urban-profile sections in the directions of the
motor lanes at 4.5/(1 + 8g) m/s, without contraflow and without interaction with motor traffic
(a free network travel-time law). Door to door = origin activity's walking access law + network
time + destination activity's walking law, the laws of the manifest's activity rows.

Consequence in Valley: all 791 street sections are walkable, the two arterial bridges are not, and
the walking and cycling graphs fall into two components (the river banks, 290 and 259 nodes).
Every noncar leg that crosses the river is unreachable under the generator's policy (925 walking
and 3,460 cycling outward legs). The counterfactual input option `bridge_urban` gives the bridges an
urban profile (a geometry intervention with its own identity): it makes every noncar leg reachable
(Section D).

## C. Transit in the runtime

*Service candidates* (all built by the same tool; every leg is a chain of legal turns):

| Candidate | Lines | Runs/day | Stops | Bus-km planned | Capacity | Residents within 5 / 10 / 15 min walk of a stop |
|---|---|---|---|---|---|---|
| original24 (manifest fleet: 4 ring corridors x 6 departures) | 4 | 24 | 4 | 124 | 40 | 4 % / 13 % / 30 % |
| k12paired48 (original + AKM2 G06/K12 paired rule: 12 OD pairs, 12:00 out, 21:00 home) | 28 | 48 | 12 | 222 | 40 | 28 % / 57 % / 80 % |
| arterial-base (arterial corridors, 10 min peak / 20 min base, 06:00-22:00) | 6 | 402 | 61 | 3,274 | 60 | 67 % / 89 % / 95 % |
| arterial-high (same lines, 5 / 10 min) | 6 | 810 | 61 | 6,598 | 60 | 67 % / 89 % / 95 % |

Arterial corridors are maximal chains of arterial sections (following the road through nodes with
two arterial sections, the straightest unused section within 40 degrees at junctions; chains of at
least 1.5 km; both directions). In Valley they are the inner ring over both bridges (12.2 km, 30
stops), the northern arterial (10.7 km) and a 1.5 km spur. Stops: chain ends, every node at least
350 m after the previous stop, shared nodes at least 150 m after it. Scheduled times: bus class free
traversal (10 m/s capped by the link speed) plus the base dwell at intermediate stops.

*Runtime* (`v1_qim_mm.rs`, child of the QIM engine): bus legs and noncar legs of the unsupported
census become one person trip per integer person (same integer counts as the census: the
multimodal requested total equals the census exactly, asserted at attach); returns are created
causally when the outward trip completes (activity dwell, return profile), as for road trips.
Transit: at release a person plans the earliest-arrival itinerary on the published timetable
(connection scan, walking access and egress within 900 s, transfers walking within 300 s, at least
one ride); no actual bus position, load or delay enters the plan. It then follows the plan by line:
queue (FIFO) at the stop, board the first bus of the line that arrives with room, never rerouted
by a late or full bus; it replans from the stop on the timetable only when no remaining run of its
line will reach the stop, and is stranded when no itinerary is left. A bus run is a chain of
stop-to-stop QIM road legs (class scheduled_bus); at a stop the bus leaves the road (bay),
passengers alight, queued passengers who reached the stop no later than the bus board in queue
order up to the capacity (the rest are denied and keep their place), the bus dwells (base +
2.5 s per boarding + 1.5 s per alighting person; zero when nobody boards or alights) and
re-enters through the source of the next leg. A bus run completing is never a passenger
completion; a passenger completes at the destination door plus the egress walk. Stop events are
handled at the event pass after the bus left the road; eligibility, waits and dwell use the exact
exit time; a departure within the step is offered in the same step (otherwise an event at the
departure time). State section QIMMM1 holds every person trip (plan, position, waits), runs (on
board, next stop) and stop queues.

*Approximations.* Buses keep fixed routes (no detours, also under announced closures); dwell
happens off the road (no lane blocking); walking and cycling have no congestion; a transfer walk
shorter than one step may miss a bus that leaves the stop within that step; a person who boards
replans nothing while riding; capacity is total persons (no seat/standee split).

## D. Person-level contract on the full denominator (Valley, Δt = 5 s, fixed car routes)

The denominator is every requested person-leg of the calendar (outward and return), integerized:
120,002 in the car-only reference and 120,000 with the multimodal layer (the two persons of the
legacy corridor groups are integerized with the other bus legs in one systematic pass; the
multimodal total equals the unsupported census exactly). Supported = released with a feasible
path or itinerary at its decision (still counted if later stranded or unfinished); unreachable =
no legal path or itinerary at the decision, including the returns of unreachable outward legs;
model-unsupported = car legs without a road route and external legs (none in Valley).

| Run | Supported | Completed | Transit completed / requested | Transit wait mean (p90) s | Transit door to door mean (p90) s | Persons denied at least once | Walk / bike completed | Car outward mean s | Wall s / RSS GiB |
|---|---|---|---|---|---|---|---|---|---|
| car-only reference | 60.1 % | 60.1 % | (not carried) | | | | (not carried) | 640.4 | 12.5 / 0.49 |
| walk + bike, no bus lines | 67.4 % | 67.4 % | 0 / 30,346 | | | | 3,340 / 5,190, 5,428 / 12,348 | 640.4 | 12.9 / 0.60 |
| original24 | 68.3 % | 67.6 % | 293 / 30,346 | 24,500 (45,251) | 26,675 (48,491) | 647 | same | 640.4 | 13.1 / 0.60 |
| k12paired48 | 76.8 % | 68.2 % | 944 / 30,346 | 27,023 (48,585) | 28,870 (50,342) | 5,480 | same | 640.4 | 12.9 / 0.60 |
| arterial-base | 90.1 % | 87.1 % | 23,601 / 30,346 | 6,066 (17,389) | 7,800 (19,377) | 19,371 | same | 640.6 | 13.5 / 0.60 |
| arterial-high | 90.4 % | 90.4 % | 27,648 / 30,346 | 622 (1,475) | 2,197 (3,387) | 8,903 | same | 640.7 | 12.8 / 0.60 |
| arterial-base, bridge sidewalks | 97.5 % | 94.7 % | 24,019 / 30,346 | 5,833 | 7,567 | 19,041 | 5,190 / 5,190, 12,348 / 12,348 | 640.6 | 12.2 / 0.60 |
| arterial-high, bridge sidewalks | 97.8 % | 97.8 % | 27,701 / 30,346 | 624 (1,494) | 2,198 (3,412) | 9,000 | all | 640.7 | 12.7 / 0.60 |

Support and completion are separate: k12paired48 supports 8.5 points more than original24 but
completes 0.6 points more, because its 24 added runs leave at 12:00 and 21:00 and fill (5,141
persons still wait at the end of the day). Completion gains never come from changing a mode or
dropping demand: the car and intrazonal ledgers are identical in every run, and every multimodal
person-leg keeps its calendar mode.

*Why the original bus demand is not met.* Unmet transit person-legs by cause (outward decisions;
the returns of unreachable outward legs are listed separately):

| Cause | original24 | k12paired48 | arterial-base | arterial-high |
|---|---|---|---|---|
| accessibility: no stop within 900 s walk of origin or destination | 14,071 | 5,068 | 1,197 | 1,197 |
| graph: stops reachable but no line connection | 401 | 4,177 | 409 | 205 |
| timetable/frequency: no run after the release | 293 | 569 | 120 | 0 |
| capacity: still queued after a denial at 24:00 | 312 | 5,141 | 3,119 | 0 |
| stranded: the planned line had no run left, no other itinerary | 96 | 102 | 42 | 0 |
| returns of unreachable outward legs | 14,472 | 9,242 | 1,406 | 1,296 |

Demand concentration is the capacity cause in arterial-base: the inner ring (both bridges) carries
27,600 boardings at load factor 0.81-0.83 and its buses run 830-890 s late (dwell of full buses),
while the northern line and the spur run at 0.13-0.19. Arterial-high doubles every frequency
(6,598 bus-km, peak fleet 33 instead of 18): it removes the capacity and timetable causes, but the
northern line and the spur then run at load factors 0.06-0.12, so half of the added bus-km carries
few passengers. The remaining unmet demand is spatial (5.5 % of residents live more than 15 min
from a stop) and the line graph (205 itineraries need a corridor that is not served).

*Road impact.* 810 bus runs (6,598 bus-km, 16,200 stop-to-stop road legs) add 0.3 s to the mean
car outward trip; buses run 480 s (base: 830 s) late on the inner ring, mostly from boarding dwell.

*Transfers.* Of the completed transit trips, 38 % (arterial-base) and 39 % (arterial-high) use two
or more rides and 5 % and 8 % three or more (River arterial-high 56 % and 21 %, Coastal 55 % and
13 %); the waits above include the transfer waits. Arrival against the timetable plan made at
release (realized minus planned arrival): arterial-base mean 6,132 s (median 2,669 s, p90
17,614 s), arterial-high mean 735 s (median 504 s, p90 1,645 s); the difference is the buses'
lateness in mixed traffic plus the denied boardings, which the causal plan cannot know.

## E. Congestion and intervention cases with the multimodal layer (Valley, Δt = 5 s)

Same demand and law; the through-link bottleneck (cell 44 at 10 % of its capacity, 06:00-10:00),
the second river crossing of the routing round (D2, with the bottleneck) and the announced closure
of both directions of the g10 bridge (07:00-12:00; derived at Δt = 5 s with the routing round's
rule). Multimodal runs use arterial-high; buses keep their lines (no detours). Car-only references
reproduce the routing round's B and C runs bit for bit (state digests at 12:00 and 24:00).

| Case | Car routes | Car outward mean s, car-only / multimodal | Transit completed | Transit wait mean s | Transit door to door mean s | Persons denied |
|---|---|---|---|---|---|---|
| base | fixed | 640.4 / 640.7 | 27,648 | 622 | 2,197 | 8,903 |
| bottleneck | fixed | 2,310.4 / 2,343.3 | 27,652 | 1,529 | 3,622 | 9,611 |
| bottleneck | dynamic | 685.2 / 686.4 | 27,648 | 633 | 2,225 | 9,223 |
| bottleneck + second crossing (D2) | dynamic | 648.3 / 650.6 | 27,648 | 629 | 2,207 | 9,128 |
| bridge closure | fixed | 12,838.5 / 12,833.3 | 27,650 | 6,753 | 10,432 | 14,747 |
| bridge closure | dynamic | 817.2 / 864.1 | 27,656 | 3,670 | 6,150 | 11,508 |

Transit completion barely moves (completion is not the sensitive measure here), but service quality
follows the road: under the fixed-route bottleneck the inner-ring buses queue behind the bottleneck
and the mean transit door-to-door time rises by 1,425 s; when cars reroute (dynamic), the queue
dissolves and transit recovers almost fully (+28 s), and the second crossing helps transit slightly
more (+10 s against base). The closure is the hard case for transit: the inner ring crosses the
closed bridge, its buses wait the closure out, and the mean door-to-door time rises to 10,432 s
with fixed car routes and 6,150 s with dynamic car routes, while cars that reroute lose only
47 s to the buses (864 against 817 s). A transit service that keeps its lines through an announced
closure is the main deficiency these runs expose; a detour or short-turn rule for lines is the
corresponding product gap (not implemented).

*Bus pull-outs in the spillback queues.* With node-first sources a bus at a stop re-enters only on
receiving rate and storage that no approach crossing needs (Section K). Its pull-out wait (first
entry of the next stop-to-stop leg minus its departure from the stop) is at most 15 s in the
base and dynamic-route bottleneck cases, but reaches 11,243 s with the fixed-route bottleneck,
20,020 s with the fixed-route closure and 17,954 s with the dynamic-route closure; in the last case
63 % of the bus legs' road delay is spent at the stops' sources. These are the stops inside the
spillback of the closed bridge; the long transit door-to-door times of the closure rows above
come from these pull-outs and from the fixed lines, not from boarding capacity.

## F. Accessibility from the traffic state

*Opportunities and units.* Opportunities are the jobs of the calendar's work target by block (40,000
in Valley); origins are the residential blocks with a door (218 in Valley), weighted by residents.
Two measures per origin and mode: cumulative jobs reachable within 1,800 s and 2,700 s, and the
impedance sum of jobs x exp(-c / 1,200 s) (c door to door, in seconds; units: jobs). A destination
without a legal path or itinerary contributes nothing (never cost 0). Mode availability: car legs
use the road, bus legs transit, noncar legs walking within 1.5 km crow-fly and cycling beyond;
the composite weights the modes by the calendar's shares (0.60, 0.25, 0.15).

*Causal expected cost* (snapshots at 07:00, 08:00, 12:00, 17:30): what a traveller can know at the
snapshot time. Car: the physical car-class traversal (length / min(class speed, link speed)) plus
the delays observed up to the snapshot (the route-choice state), time-dependent search from the
snapshot time with announced closures waited out; walking and cycling: network times; transit: the
published timetable from the snapshot time (actual bus delays and loads are not used, so the
expected transit cost ignores late buses); access and egress: the means of the activities' walking
laws. *Realized cost*: completion minus release of completed outward trips of every mode (car,
intrazonal, transit, walking, cycling), by origin and destination block. Two realized measures: over
the observed destinations only (with the share of jobs observed), and unconditional (jobs x share
of the requested outward persons completed within the budget; a trip not completed counts as not
reached).

*Route-choice cost and physical cost differ.* The manifest's free route cost (length / link speed,
the original router's comparison cost) is 1.44-1.47 times smaller than the car class's free
traversal in every hour (class speed 10 m/s against link speeds up to 16.7 m/s); realized road
times of completed car trips are 1.002-1.015 times the class free traversal (medians by offer hour,
trip table of the arterial-high run). Route choice keeps the manifest cost (the comparison is
consistent across routes), while accessibility uses the class traversal; using the manifest cost
as accessibility would understate car travel times by about a third.

Valley, resident-weighted means at 08:00 (jobs within 30 min / 45 min / impedance sum, thousands):

| Run | Car | Transit | Walk | Bicycle | Composite |
|---|---|---|---|---|---|
| walk + bike only | 40.0 / 40.0 / 23.9 | 0.3 / 0.3 / 0.2 | 8.4 / 12.7 / 4.8 | 18.8 / 20.0 / 9.5 | 26.9 / 27.1 / 15.6 |
| original24 | same | 0.3 / 0.3 / 0.2 | same | same | 26.9 / 27.1 / 15.6 |
| arterial-base | same | 26.6 / 36.1 / 10.5 | same | same | 33.4 / 36.0 / 18.1 |
| arterial-high | same | 31.7 / 36.5 / 12.1 | same | same | 34.7 / 36.1 / 18.6 |
| arterial-high, bridge sidewalks | same | 31.7 / 36.5 / 12.1 | 9.9 / 16.8 / 6.3 | 34.5 / 40.0 / 15.8 | 36.6 / 38.8 / 19.3 |
| bottleneck, fixed (arterial-high) | 40.0 / 40.0 / 22.5 | 31.7 / 36.5 / 12.1 | same | same | 34.7 / 36.1 / 17.7 |
| bridge closure, fixed (arterial-high) | 33.6 / 37.8 / 18.4 | 31.7 / 36.5 / 12.1 | same | same | 30.8 / 34.8 / 15.2 |

The city is small for cars (every job within 30 min at 08:00 except under the closure); transit and
cycling carry the differences between candidates and the river's walking barrier. The expected
transit row does not react to the bottleneck or the closure because the timetable is the causal
information; the realized measures do (Section F.1).

### F.1 Realized accessibility under the interventions

Valley, resident-weighted means of jobs within 30 / 45 min door to door. Unconditional: per
origin, the jobs of each requested destination times the share of its requested outward persons
completed within the budget. Conditional: observed destinations only, with the share of jobs
observed (coverage). The conditional measure falls when slow transit trips add observed
destinations (arterial-base 19,900 against 32,900 without lines), so comparisons use the
unconditional one (23,100 without lines, 24,000 arterial-base, 26,200 arterial-high, 28,000 with
bridge sidewalks).

| Case | Unconditional 30 / 45 min | Conditional 30 / 45 min (coverage) |
|---|---|---|
| base, arterial-high | 26,249 / 29,706 | 31,600 / 34,000 (0.86) |
| bottleneck, fixed | 19,600 / 22,700 | 17,200 / 20,000 (0.86) |
| bottleneck, dynamic | 26,100 / 29,400 | 30,900 / 34,000 (0.86) |
| bottleneck + second crossing, dynamic | 26,200 / 29,600 | 31,500 / 34,000 (0.86) |
| closure, fixed | 7,600 / 7,900 | 2,900 / 3,100 (0.86) |
| closure, dynamic | 24,700 / 26,000 | 18,100 / 19,600 (0.86) |

Dynamic car routes recover almost all of the realized accessibility lost to the bottleneck and
94 % (30 min) of the base under the closure, although the closure's transit trips stay slow.

## G. River and Coastal (same candidates, Δt = 5 s)

| City / run | Requested | Supported | Completed | Transit completed / requested | Transit wait mean s | Transit door to door mean s | Walk, bike completed | Wall s / RSS GiB |
|---|---|---|---|---|---|---|---|---|
| River car-only | 120,002 | 60.1 % | 60.1 % | | | | | 52.1 / 2.46 |
| River walk + bike only | 120,002 | 67.4 % | 67.4 % | 0 / 30,022 | | | 3,486 / 3,824, 5,290 / 14,088 | 55.3 / 3.13 |
| River original24 | 120,002 | 68.3 % | 67.6 % | 332 / 30,022 | 23,151 | 25,318 | same | 54.4 / 3.13 |
| River arterial-base | 120,002 | 87.1 % | 86.0 % | 22,375 / 30,022 | 4,596 | 6,423 | same | 54.3 / 3.13 |
| River arterial-high | 120,002 | 87.3 % | 87.3 % | 23,940 / 30,022 | 640 | 2,283 | same | 52.1 / 3.13 |
| Coastal car-only | 100,002 | 60.1 % | 60.1 % | | | | | 29.7 / 1.22 |
| Coastal walk + bike only | 100,002 | 75.0 % | 75.0 % | 0 / 25,008 | | | 4,206 / 4,206, 10,734 / 10,734 | 31.8 / 1.56 |
| Coastal original24 | 100,002 | 76.0 % | 75.2 % | 208 / 25,008 | 19,873 | 22,025 | same | 32.3 / 1.56 |
| Coastal arterial-base | 100,002 | 95.5 % | 94.1 % | 19,088 / 25,008 | 5,758 | 7,551 | same | 32.2 / 1.56 |
| Coastal arterial-high | 100,002 | 96.1 % | 96.1 % | 21,150 / 25,008 | 1,693 | 3,347 | same | 33.7 / 1.56 |

The candidate that worked in Valley carries over: arterial-high leaves no transit traveller
waiting at the end of the day in either city, and its remaining unmet transit demand is spatial
(River: 2,936 outward legs without a stop within 15 min walk at one end, 145 without a line
connection; Coastal: 1,778 and 190). River's walking and cycling graphs are split like Valley's
(8,798 of 14,088 cycling and 338 of 3,824 walking legs have no legal path); in Coastal every
walking and cycling leg has one and completes. Car outward times change by at most 0.3 s with the buses (River 675.9 to
676.2 s, Coastal 620.6 to 620.7 s). At 08:00 the expected composite accessibility (jobs within
30 min) rises from 27,000 (no lines) to 33,000 (River) and from 29,800 to 36,200 (Coastal).
River's arterial-base load factors stay at or below 0.53 on every line, but its longest line pair
(art-02, 12.3 km) runs 530-670 s late at the last stop, and the service denies 13,434 persons at
least once; arterial-high halves art-02's lateness and cuts the denials to 5,436.

## H. Checkpoint and restart with passengers on board

Saved states (Valley, arterial-high unless noted) and their content at the save time:

| Case | Saved at | State size | Completed | On board | Runs active | Waiting at a stop | Waiting at a transfer | Walking or cycling |
|---|---|---|---|---|---|---|---|---|
| base | 08:30 | 22.7 MB | 6,305 | 911 | 26 | 765 | 243 | 1,913 |
| base, arterial-base (low capacity) | 08:30 | 22.4 MB | 4,382 | 555 | 12 | 3,192 | 545 | 1,710 |
| bridge closure, dynamic car routes | 07:30 | 21.7 MB | 479 | 423 | 24 | 969 | 169 | 1,239 |

A fresh process resuming each state reaches the same state digests at 12:00 and 24:00 as the
uninterrupted run, bit for bit; the census runs of lane v3 reproduce the saved states' SHA-256.
Save takes 5.7-6.6 s of wall time (the run up to the save time), resume 9.8-13.4 s.

## I. QIM accessibility into D08 and one lagged land-use epoch

The adapter (`metroflow-qim-luti-step`) builds D08's native snapshot from the frozen sources, turns
the realized door-to-door times of completed QIM outward trips (all modes) into D08 observation
rows per block (persons-weighted mean, stamped at the end of the day, 86,400 s; source
"completed_QIM_person_trips"), runs D08's `compile_accessibility` and one growth step on the next
slow epoch (7 days later; eligibility: realized cost at most 1,800 s; site priority: rank of the
expected composite impedance accessibility at 08:00; sites of 5 % of the block's housing capacity,
25 m each, 10 sites per epoch; increment 1,000 residents) and materializes the next city and its
manifest. Causal chain: city state of epoch 0 -> demand -> multimodal QIM day -> realized
accessibility -> growth for epoch 1 -> city state of epoch 1 -> demand. Nothing of epoch 1 feeds
back into epoch 0.

From the arterial-high day (218 blocks observed, all eligible): 9 sites built, 1,000 residents
placed in blocks 102, 15, 24, 26, 29, 66, 71, 72 and 91 (realized mean door-to-door 829-950 s;
expected-accessibility ranks 209-217 of 218), status APPLIED; next city 91eaef8a, 101,000
residents. Rerunning the step reproduces the same summary and next manifest byte for byte (1.5 s,
29 MB).

The epoch-1 manifest has the same streets and doors, so its multimodal input is prepared with
`lineage=` (growth summary and the frozen city's manifest; the input records both). Epoch 1 with
arterial-high (12.8 s, 0.60 GiB): 120,400 requested person-legs (fluid total +400), supported
and completed 90.4 %, transit 27,518 of 30,236 completed (wait mean 619 s, door to door 2,191 s),
car outward 638.2 s. The work target is fixed (40,000 jobs), so the added residents redistribute
trips: outward multimodal legs from the grown blocks rise from 847 to 1,083 and those of the other
blocks fall from 23,095 to 22,939 (transit -216, walking +98, cycling -38). The resident-weighted
expected composite at 08:00 rises from 34,701 to 34,721 jobs within 30 min and the unconditional
realized one from 26,249 to 26,289, because the new residents live in better-served blocks. This is
one lagged update on real blocks, not a LUTI model: one growth rule, one step, no prices, no
relocation, no job growth.

Limitation: D08's observation rows are means over completed trips; a block whose trips often fail
is not penalized in the cost D08 sees (its completion share is in the QIM access output, not in
D08's input).

## J. Movement-level delays and a turn pocket at the bridge head (limited controls for D/D2)

Car-only, Valley, Δt = 5 s, the routing round's bottleneck (cell 44 at 10 %, 06:00-10:00) and
bridge-head bypass (cell 1586). The FIFO runs reproduce the routing round's D and D-fixed state
digests bit for bit.

*A. Observation in the same single-FIFO geometry.* Traversal delay beyond the class free time on
the bridge (cell 0), by the next cell taken (`METROFLOW_QIM_MOVEMENT_CELLS`):

| Run | to cell 44 (bottleneck) | to cell 48 | to cell 46 | to the bypass |
|---|---|---|---|---|
| D, dynamic | 6,549 cars, mean 58.6 s, max 724 s | 118, 135.9 s, 641 s | 33, 13.1 s, 426 s | none |
| D, fixed | 8,627, 126.0 s, 967 s | 147, 82.1 s, 967 s | 33, 0.7 s, 20 s | none |

Movements that do not use the bottleneck lose as much time on the bridge as the bottleneck
movement: the bridge is one FIFO lane group, and a vehicle's delay there is set by the queue it
joins, not by its next movement (the means differ by when each movement's vehicles arrive). No
vehicle overtakes, so a bypass-bound vehicle leaves the bridge no earlier than the through vehicles
ahead of it and then needs the bypass's free time (35.5 s) instead of the arterial's (18.4 s; the
bottleneck's delay is on the bridge, movements out of cell 44 lose 0.3-0.9 s). In this geometry the
bypass is never faster for any vehicle, so a movement-level route search would not choose it
either; it was not implemented (Section M).

*B. Turn-pocket geometry.* The last 75 m of the two-lane bridge become a one-lane main group (every
movement except the bypass) and a one-lane pocket (bypass only), from the existing lanes: each
group gets half the receiving and sending rate and 75 m x 1 lane of storage; the upstream 140.4 m
keep both lanes (derived manifests with their own identities, `manifests/POCKET_DERIVATION.json`;
a first derivation that left the manifest's fixed bus corridors jumping from the bridge to the
next link was found from the movement counts, superseded and rerun).

| Run | Car outward mean s | Bypass users | Delay of cars through the bottleneck, mean / p90 s | Movement delays at the bridge head |
|---|---|---|---|---|
| D, FIFO, dynamic | 685.2 | 0 | 196.9 / 466.8 | see A |
| D, pocket, dynamic | 654.1 | 1,671 | 166.8 / 253.6 | main 12.4 s, pocket 81.5 s; main to cell 44 12.9 s |
| D, FIFO, fixed | 2,310.4 | 0 | 2,027.3 / 7,464.0 | see A |
| D, pocket, fixed | 2,614.6 | 0 | 2,289.3 / 8,499.7 | main 118.2 s; main to cell 44 17.1 s |
| bypass only, FIFO, fixed | 640.4 | 0 | 144.3 / 210.1 | |
| bypass only, pocket, fixed | 640.9 | 0 | 147.7 / 213.6 | main 2.1 s (max 21.8 s) |

With the pocket and dynamic routes 1,671 cars take the bypass and the mean outward car time falls
by 31 s (4.5 %), close to the second crossing D2 of the routing round (648.3 s). With fixed
free-time routes nobody uses the bypass, the pocket's lane is idle and the through movement keeps
one lane of storage over the last 75 m, so the bottleneck queue reaches further upstream and the
mean rises by 304 s (13 %). Without the bottleneck the pocket costs 0.5 s. The routing round's
result "the bridge-head bypass is never used" was therefore a consequence of the single-FIFO
geometry, as its Section F.4 suspected; a pocket helps only where routes respond to it. These are
controls for interpreting D/D2, not a lane-group model of the city.

## K. Source admission: node-first in practice, the weighted candidate, unequal node weights

*Node-first in the runs.* Queue wait of road trips at their source (first-cell entry minus offer,
positive part), Valley with arterial-high:

| Case | Cars: mean / max s | Cars: share of road delay at the source | Bus pull-outs: max s | Bus legs: share of road delay at the source |
|---|---|---|---|---|
| base | 0.0 / 8.3 | 0.00 | 8.0 | 0.07 |
| bottleneck, fixed | 209 / 12,528 (one bank mean 414, the other 6) | 0.22 | 11,243 | 0.21 |
| bottleneck, dynamic | 0.0 / 14.9 | 0.00 | 15.1 | 0.07 |
| bottleneck + second crossing, dynamic | 0.1 / 484 | 0.00 | 5.2 | 0.07 |
| closure, fixed | 2,313 / 22,600 | 0.37 | 20,020 | 0.37 |
| closure, dynamic | 19 / 15,123 | 0.10 | 17,954 | 0.63 |

Inside spillback queues the node-first rule starves sources for hours: a car or a bus that wants
to enter a jammed link waits until no approach vehicle needs the space. Without spillback, and with
responsive routes under the bottleneck, sources wait seconds. Freight (394 trips) waits at most
18 s at its sources in the base and dynamic bottleneck cases, up to 867 s with the fixed-route
bottleneck and up to 2,973 s (fixed) and 6,882 s (dynamic) under the closure.

*Weighted-service candidate: not implemented (blocker).* In qim-road-v4 each node serves its
approaches in one event loop (progressive filling of receiving rates with the node weights,
contested storage by sequential apportionment of entitlements), and a cell's source is not an
approach of any node: it is admitted after that loop, on the residual rate and the suffix minimum
of the cell's storage profile. That ordering is what guarantees that a source admission never
invalidates a node crossing of the same step, which the G0 whole-footprint argument for sources
rests on. A source with a weight needs (i) the source queue as a contender inside the node loop of
the cell's upstream node, for rate and for contested storage, (ii) a storage claim for an
admitted source vehicle that later crossings of the step respect, and (iii) a new G0 search with
weighted sources. That is a new link/node law with its own identity and its own G0 evidence, not a
parameter; it did not fit this round next to the multimodal work, so no comparison of through
delay, source delay, accessibility, gridlock, transit/freight impact, completion and maximum wait
between the two rules exists yet. The table above is the node-first side of that comparison. A
weighted rule would move delay from sources to through traffic; whether that reduces total delay
is open (fair service does not by itself reduce congestion; see the unequal weights below).

*Unequal node weights on the randomized rings (G0, limited).* Ring and feeder weights drawn from
{1, 2, 3, 4} per seed (2-4 ring cells, cars or cars and trucks, random storages, lengths, routes
and offers; 300 seeds, 298 with offers): whole-footprint admission ends drained or in physical
gridlock (a cycle of full cells each waiting for the next) in every case under both QIM-SQ and
QIM-KW, never in a reservation deadlock (vehicles stuck while the storage they wait for exists).
Against equal weights on the same ring and offers the outcome changes in 7 (KW) and 4 (SQ) of 298
cases, in both directions (drained to gridlock 2 and 3, gridlock to drained 5 and 1): weights
change which queue forms first, not whether the admission rule can lock itself.

## L. Cost (prlimit AS 8 GiB on every run; design target 600 s / 4 GiB)

| Work | Wall | Peak RSS |
|---|---|---|
| Multimodal input (prepare), Valley / River | 0.36 s / 0.45 s | 16 / 30 MB |
| Valley day, car-only / multimodal | 12.5 s / 12-15 s | 0.49 / 0.60 GiB |
| River day, car-only / multimodal | 52.1 s / 52-55 s | 2.46 / 3.13 GiB |
| Coastal day, car-only / multimodal | 29.7 s / 31-34 s | 1.22 / 1.56 GiB |
| Save at 07:30-08:30 / resume to 24:00 (Valley) | 5.7-6.6 s / 9.8-13.4 s | 0.60 GiB |
| D08 adapter and growth step | 1.5 s | 29 MB |
| Valley chain prepare, day 0, growth, prepare (lineage), day 1 | about 28 s | 0.60 GiB |

Runs that overlapped with builds or tests took up to 22 s (Valley). All runs stay under the design
target; River's multimodal day is the largest (3.13 GiB). Lane totals: 103 s (v1), 187 s (v2),
465 s (v3), 119 s (v4), 164 s (v5), 13 s (v6).

## M. Targeted frequency instead of more buses everywhere

Arterial-high doubles every line, and half of its added bus-km run nearly empty (Section D). The
targeted candidate keeps arterial-base and halves the headways on one chain only, the chain with
the highest load factor of the arterial-base day (a planner's choice from an earlier day's
observed loads; prepare option `arterial-targeted:N`): Valley chain 1 (the inner ring over both
bridges), River chain 2, Coastal chain 5.

| City | Service | Bus-km planned | Peak buses | Completed (all modes) | Transit completed | Transit wait mean s | Transit door to door mean s | Persons denied |
|---|---|---|---|---|---|---|---|---|
| Valley | arterial-base | 3,274 | 18 | 87.1 % | 23,601 | 6,066 | 7,800 | 19,371 |
| Valley | targeted (chain 1) | 4,933 | 27 | 90.4 % | 27,628 | 700 | 2,313 | 9,607 |
| Valley | arterial-high | 6,598 | 33 | 90.4 % | 27,648 | 622 | 2,197 | 8,903 |
| River | arterial-base | 3,192 | 21 | 86.0 % | 22,375 | 4,596 | 6,423 | 13,434 |
| River | targeted (chain 2) | 4,872 | 27 | 87.2 % | 23,840 | 1,921 | 3,652 | 8,100 |
| River | arterial-high | 6,432 | 35 | 87.3 % | 23,940 | 640 | 2,283 | 5,436 |
| Coastal | arterial-base | 2,429 | 18 | 94.1 % | 19,088 | 5,758 | 7,551 | 12,569 |
| Coastal | targeted (chain 5) | 2,830 | 19 | 94.6 % | 19,598 | 4,976 | 6,743 | 11,641 |
| Coastal | arterial-high | 4,894 | 30 | 96.1 % | 21,150 | 1,693 | 3,347 | 6,254 |

In Valley the targeted service completes as many transit legs as arterial-high with 75 % of its
bus-km and 27 instead of 33 buses at the peak: the capacity problem was one corridor. In River it
recovers most of the gap (87.2 % against 87.3 %), with longer waits than arterial-high. In Coastal
the rule fails: demand is spread over several lines, the highest load factor belongs to a 3 km
chain, and 846 persons still wait at the end of the day; a rule on passenger-km or on denied
persons per line would be the next candidate there (not run). Car outward times are unchanged
within 0.1 s in all three cities.

## N. Not done, approximations and blockers

- *Weighted-service source admission*: not implemented; exact blocker in Section K. Node-first
  remains the only source rule, and its starvation of sources inside spillback queues (Section K)
  is a known model limitation, also for bus pull-outs.
- *Movement-level route search (A)*: not implemented; in the single-FIFO geometry it cannot make
  the bypass faster (Section J). The router remains link-based with turn restrictions.
- *Transit*: lines are fixed (no detours or short turns under closures); no transit assignment
  equilibrium; passengers plan on the published timetable and follow their line (no switching on
  crowding or lateness); capacity is total persons; dwell happens off the road (bay), so buses
  never block a lane; a transfer walk shorter than one step may miss a bus leaving within that
  step.
- *Walking and cycling*: free network travel times, no interaction with motor traffic, no
  congestion, no signals; bridge sidewalks only as the `bridge_urban` counterfactual.
- *Modes are exogenous*: the calendar's mode of every leg is kept; the walking/cycling split of
  noncar legs is a crow-fly rule (1.5 km). Nothing here is an endogenous mode choice, and the mode
  composition changes between epochs (Section I) come from the calendar's redistribution of fixed
  targets over new residents.
- *Accessibility*: expected transit costs ignore actual bus delays (timetable information);
  access and egress use the mean of each activity's walking law; D08 sees completed-trip means.
- *LUTI*: one lagged growth step on real blocks; no full LUTI claim.
- *QIM-KW*: the approximations of the routing report's Section M (holes created inside a step,
  node-first sources with suffix-minimum storage, early admission of cars with an access walk) are
  unchanged; the solver is not an exact continuous-event solver.
- *Acceptance states*: G0-G8 and T04 records are not updated by this round; the original V03 lane,
  its checkpoints, its 0/9 and 0/3 states and E9's separate approval are untouched.

## O. Reproduction

Worktree `/home/cosmosapjw/metroflow_qim_multimodal_20261202`, raw outputs
`/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202` (lanes v1-v8, binaries m2-m6 with
SHA-256 in `artifacts/qim_multimodal_access_20261202/BINARIES.sha256`). Every run goes through
`run_qim.sh` (`env -i`, `LC_ALL=C`, `RAYON_NUM_THREADS=1`, `prlimit --as=8 GiB`,
`/usr/bin/time -v`). Base manifests: `metroflow_qim_followup_raw_20261202/manifests` (Valley,
River, Coastal, Valley bottleneck, Δt = 5 s) and `metroflow_qim_routing_raw_20261202/manifests`
(second crossing, bypass). Inputs: `scripts/make_inputs.sh` and `lane_v7.sh` (prepare);
derived manifests: `make_closure_dt5.py`, `make_pocket_manifests.py`. Analyses:
`analyze_mm.py`, `mm_detail.py`, `census_mm.py`, `source_wait.py`, `lane_v4_analyze.py`,
`v5_check.py`, `epoch_modes.py`, `collect_misc.py`. Binaries m4 and m6 reproduce the earlier runs'
state digests and inputs byte for byte (Sections J, K; prepare m6 reproduces the arterial-base and
arterial-high inputs). Lane v8 runs the binary of the committed code (m6, commit 8683e63e) on the
car-only reference, multimodal arterial-high and the dynamic-route closure: all three state
digest sets equal the earlier lanes'.

## P. Independent review, repairs (qim-mm-v2) and reruns

An independent reviewer (separate agent, read-and-run only) checked commits M1-M3 against the
contract. Causality, bus completion versus passenger completion, capacity and boarding balance,
the legal walking and cycling graphs, restart and the diagnostics held. It found the following;
each was repaired once (first repair), the layer's identity moved to `qim-mm-v2`, and every
multimodal run was repeated with the repaired binary (m7, lane `w`). The numbers of Sections 0.2,
C-I and M were computed with `qim-mm-v1`; where they differ, the tables of this section supersede
them.

1. *A person denied by the last run of a line waited for ever* (major). The "no remaining run
   reaches this stop" test ran only when a person arrived at a stop; a person denied by the last
   run, or arriving after it inside the same step, stayed waiting to the end of the day (v1:
   3,119 in arterial-base, 5,141 in k12paired48, 312 in original24 at 24:00). Repair: when a run
   leaves a stop and no other run of the line will reach it, every person still queued there
   replans from the stop on the timetable at that time or is stranded. The persons' waits at the
   abandoned stop are kept, and a new statistic includes the waits of persons who did not
   complete (stranded, or censored at the report time).
2. *Itinerary extraction could fail although the scan found an itinerary* (major, latent). A stop
   first reached on foot kept only that label, so a walk relaxed from a later ride arrival could
   point to a stop whose label was a walk, and the extraction gave up (the reviewer built the
   case; it did not occur in the delivered runs). Repair: separate ride-arrival labels; every
   transfer walk and every extraction step refers to the ride label, and walks are relaxed from
   every improved ride arrival. New test `itinerary_with_a_walk_after_a_ride_survives_a_better_walk_label`
   (with and without the faster competing line).
3. *The top-level person ledger contradicted the multimodal one* (major, report only):
   `persons` showed the 47,884 multimodal persons as requested but never released or completed,
   and `product.bus` counted stop-to-stop road legs as runs. Repair: with the layer attached, mode 3
   of `persons` reports the layer's released, completed and unreachable persons, `product.person_legs`
   gives the multimodal totals, and `product.bus` gives runs and road legs separately (the stored
   counters and the state are unchanged).
4. *The lineage check did not test where the growth step started* (minor). Repair: the growth
   summary's start city must equal D08's native snapshot identity of the frozen case.
5. *Event order inside a step* (minor). A walk to a stop ending inside the current step waited for
   the next event pass, so a person could miss a run starting later in the same step; and queue
   order was handling order. Repair: such arrivals are handled at once at their exact time, and
   queues are kept in order of arrival at the stop (checked as an invariant).
6. *Unsupported admission modes failed mid-run* (minor). Repair: attaching the layer requires
   event-time sources and whole-footprint admission.
7. *Smaller gaps* (minor). A replan now updates the planned arrival; lines whose scheduled arrival
   precedes the departure from the previous stop, legs with turns the manifest does not allow and
   illegal turns at stops are rejected when the layer is attached (all delivered inputs pass).
8. *Determinism* (minor): the crow-fly distance uses products instead of `powi`.

Tests: the qim filter passes (28 passed, 2 ignored), including the new extraction test and the
contract test extended to the end of the day (no person waits at a stop that no run will reach;
the top-level ledger carries the layer's totals).

*Reruns (qim-mm-v2, binary m7; v1 completion in parentheses).* Valley, Δt = 5 s:

| Run | Supported | Completed (v1) | Transit completed / requested | Stranded after the last run | Transit wait mean s, completed | Transit wait mean s, incl. unfinished | Transit door to door mean s | Persons denied | Car outward mean s |
|---|---|---|---|---|---|---|---|---|---|
| walk + bike, no lines | 67.4 % | 67.4 % (67.4 %) | 0 / 30,346 | 0 | | | | 0 | 640.4 |
| original24 | 68.3 % | 67.6 % (67.6 %) | 291 / 30,346 | 412 | 24,429 | 34,746 | 26,600 | 649 | 640.4 |
| k12paired48 | 76.8 % | 68.2 % (68.2 %) | 944 / 30,346 | 5,245 | 27,070 | 19,141 | 28,915 | 5,482 | 640.4 |
| arterial-base | 90.1 % | 87.2 % (87.1 %) | 23,714 / 30,346 | 3,056 | 6,086 | 7,453 | 7,817 | 19,399 | 640.6 |
| targeted (chain 1) | 90.4 % | 90.4 % (90.4 %) | 27,628 / 30,346 | 0 | 693 | 693 | 2,305 | 9,573 | 640.7 |
| arterial-high | 90.4 % | 90.4 % (90.4 %) | 27,648 / 30,346 | 0 | 622 | 622 | 2,196 | 8,792 | 640.7 |
| arterial-base, bridge sidewalks | 97.5 % | 94.8 % (94.7 %) | 24,153 / 30,346 | 2,779 | 5,882 | 7,088 | 7,614 | 19,110 | 640.6 |
| arterial-high, bridge sidewalks | 97.8 % | 97.8 % (97.8 %) | 27,701 / 30,346 | 0 | 623 | 623 | 2,196 | 9,011 | 640.7 |
| bottleneck, fixed (arterial-high) | 90.4 % | 90.4 % (90.4 %) | 27,651 / 30,346 | 0 | 1,525 | 1,525 | 3,621 | 9,519 | 2,346.5 |
| bottleneck, dynamic | 90.4 % | 90.4 % (90.4 %) | 27,648 / 30,346 | 0 | 632 | 632 | 2,223 | 9,125 | 686.3 |
| bottleneck + second crossing, dynamic | 90.4 % | 90.4 % (90.4 %) | 27,648 / 30,346 | 0 | 627 | 627 | 2,203 | 8,995 | 648.6 |
| closure, fixed | 90.4 % | 90.4 % (90.4 %) | 27,650 / 30,346 | 0 | 6,731 | 6,731 | 10,405 | 14,853 | 12,835.2 |
| closure, dynamic | 90.4 % | 90.4 % (90.5 %) | 27,655 / 30,346 | 0 | 3,671 | 3,671 | 6,151 | 11,297 | 864.1 |
| epoch 1 (rerun growth step), arterial-high | 90.2 % | 90.2 % (90.4 %) | 27,456 / 30,102 | 0 | 596 | 596 | 2,165 | 8,740 | 639.0 |

Unmet transit demand by cause (v2; replaces the "capacity: still queued at 24:00" and "stranded"
rows of Section D):

| Run | no stop within 900 s walk | no line connection | no run after the release | stranded after the last run left (replanned, no itinerary) | returns of unreachable outward legs |
|---|---|---|---|---|---|
| original24 | 14,071 | 401 | 289 | 412 | 14,472 |
| k12paired48 | 5,068 | 4,177 | 567 | 5,245 | 9,242 |
| arterial-base | 1,197 | 410 | 116 | 3,056 | 1,406 |
| targeted (chain 1) | 1,197 | 220 | 0 | 0 | 1,301 |
| arterial-high | 1,197 | 205 | 0 | 0 | 1,296 |

What changed. Nobody waits at a stop after the last run of the line any more: the persons left
behind by full last runs (and the 24 paired runs of k12paired48, each a single run) replan from
the stop on the timetable and, finding no itinerary, are stranded; in arterial-base 95 of the
3,151 who replanned found another itinerary. Completion moves by at most 0.1 point except epoch 1
(Section P, LUTI below); arterial-high, the targeted service and every intervention run change by
seconds (queue order and same-step arrivals). The waits including unfinished persons show what
the completed-only statistic hid in arterial-base (7,453 s against 6,086 s). The conclusions of
Sections D, E, F, M stand: the capacity cause in arterial-base is now "stranded after the last
run" (3,056 outward persons) instead of "still queued at 24:00"; arterial-high and the targeted
service leave nobody behind.

Top-level ledger (arterial-base): `persons.completed` = [71,370, 746, 0, 32,482] of
[71,370, 746, 0, 47,884] requested (87.2 %), `persons.unreachable[3]` = 11,899;
`product.bus` = 402 runs, 8,040 road legs, 34,471 boardings and as many alightings.

Restart (v2): the three saved states (base 08:30, arterial-base 08:30, dynamic closure 07:30;
on board 919, 557, 423; waiting at a transfer 242, 544, 169) resume in a fresh process to the
uninterrupted v2 digests bit for bit. The car-only reference is unchanged (same digests as v1).
Node-first source waits (Section K) are unchanged to within the run-to-run differences above
(maxima: cars 12,232 s with the fixed-route bottleneck, 23,133 s and 15,123 s under the fixed and
dynamic closure; bus pull-outs 11,289 s, 20,020 s and 17,954 s; 63 % of the bus legs' road delay at
sources in the dynamic closure).

*LUTI rerun.* The growth step on the v2 arterial-high day selects the same 9 blocks, but two blocks
with nearly equal expected accessibility swap ranks (blocks 15 and 29, ranks 210 and 209): block 15
receives 176 residents instead of 80 and block 29 29 instead of 125. The next city therefore differs
(7fdd0f66 instead of 91eaef8a; 101,000 residents either way), and epoch 1 completes 90.2 % of
120,400 person-legs (transit 27,456 of 30,102). The growth rule's site ranking is sensitive to
small accessibility differences between near-equal blocks; a tie tolerance or a smoother
allocation would be a property of the growth model, which this round does not change.

River and Coastal (v2; v1 completion in parentheses):

| Run | Supported | Completed (v1) | Transit completed / requested | Stranded after the last run | Transit wait mean s, completed | Transit wait mean s, incl. unfinished | Transit door to door mean s | Persons denied | Car outward mean s |
|---|---|---|---|---|---|---|---|---|---|
| River walk + bike | 67.4 % | 67.4 % (67.4 %) | 0 / 30,022 | 0 | | | | 0 | 675.9 |
| River original24 | 68.3 % | 67.6 % (67.6 %) | 335 / 30,022 | 370 | 23,370 | 33,199 | 25,565 | 643 | 675.9 |
| River arterial-base | 87.1 % | 86.1 % (86.0 %) | 22,456 / 30,022 | 1,199 | 4,612 | 5,104 | 6,437 | 13,487 | 676.0 |
| River targeted (chain 2) | 87.3 % | 87.2 % (87.2 %) | 23,841 / 30,022 | 17 | 1,894 | 1,899 | 3,624 | 8,130 | 676.1 |
| River arterial-high | 87.3 % | 87.3 % (87.3 %) | 23,940 / 30,022 | 0 | 638 | 638 | 2,279 | 5,363 | 676.2 |
| Coastal walk + bike | 75.0 % | 75.0 % (75.0 %) | 0 / 25,008 | 0 | | | | 0 | 620.6 |
| Coastal original24 | 76.0 % | 75.2 % (75.2 %) | 209 / 25,008 | 425 | 19,897 | 29,922 | 22,054 | 580 | 620.6 |
| Coastal arterial-base | 95.5 % | 94.2 % (94.1 %) | 19,182 / 25,008 | 1,186 | 5,685 | 6,406 | 7,480 | 12,633 | 620.7 |
| Coastal targeted (chain 5) | 95.5 % | 94.7 % (94.6 %) | 19,678 / 25,008 | 808 | 4,914 | 5,412 | 6,683 | 11,624 | 620.7 |
| Coastal arterial-high | 96.1 % | 96.1 % (96.1 %) | 21,150 / 25,008 | 0 | 1,667 | 1,667 | 3,321 | 6,193 | 620.7 |

The targeted candidate keeps its verdicts under v2: it matches arterial-high in Valley (90.4 %,
4,933 instead of 6,598 bus-km), nearly so in River (87.2 % against 87.3 %; 17 persons stranded
after the last run), and fails in Coastal (94.7 % against 96.1 %; 808 persons stranded after the
last run, where v1 left 846 waiting at the end of the day).

Cost of the reruns (lane `w`, 26 runs, a growth step and 3 save/resume pairs, up to four lanes
in parallel): Valley 12.0-14.1 s per day, River 50.4-53.7 s, Coastal 31.2-31.5 s; peak RSS
unchanged (0.60, 3.13 and 1.56 GiB); about 12 minutes of wall time in all.

## Q. Second review of the repairs (qim-mm-v3) and reruns

A second independent review of the repair commit (df4baa28) confirmed that the drain terminates,
handles every queued person once, keeps restart bit-identical, and that the ride labels, the
same-step arrivals, the report totals, the lineage and the attach checks behave as intended. It
found one major defect in the first repair of finding 1 and three minor points:

1. *A drained person replanned onto the run that had just left* (major). The replan ran at the
   bus's arrival time, when that run's timetable connection from the stop still departed at or
   after it (at the first stop exactly at it, at later stops after the base dwell), so the plan
   chose the departed run again, the line test failed, and the identical replan repeated until
   its bound of 8, after which the person was stranded "with no itinerary left" even when a later
   line existed (v2: 509 such persons in Valley arterial-base, 4,994 in k12paired48, 158 in
   original24, 285 in River and 336 in Coastal arterial-base). Second repair (a different
   mechanism, as the two-repair rule requires): a replan at a stop cannot board, at that stop, a
   run that has already left it (`runs[r].done || runs[r].next > pos`, which the person at the
   stop has seen; the plan from home stays timetable-only). Reaching the bound is now its own
   stranded reason (`replan_limit`, expected 0) next to `no_itinerary_left`. New test
   `replan_at_a_stop_skips_runs_that_already_left_it` (a later line remains; with every run gone
   there is no itinerary).
2. *Itineraries missed at stops near both doors* (minor, present since v1). A ride arriving at an
   egress stop that already had an earlier access label (the stop is within the access walk of the
   origin as well) never produced a target, and a walk after a ride produced one only if it improved
   the stop's earliest label. Repair: targets are taken from every improved ride arrival and from
   every walk relaxed from it, with the extraction starting from the recorded ride or walk (new test
   `egress_at_a_stop_with_an_access_label`).
3. *Test gaps* (minor): the contract test compared the layer's requested persons with the census
   only because Valley has no model-unsupported persons; it now compares the walking, cycling and
   transit totals and the model-unsupported total separately, and asserts that no replan reaches
   its bound.
4. *Statistic definition* (minor): `wait_incl_unfinished_s` now includes persons walking between
   two rides (they have waited already).

The layer's identity is `qim-mm-v3`; every multimodal run was repeated (binary m8, lane `x`).
Section Q supersedes Section P where they differ.

*Reruns (qim-mm-v3, binary m9, lane `y`; v2 completion in parentheses).* Valley, Δt = 5 s:

| Run | Supported | Completed (v2) | Transit completed / requested | Stranded after the last run | Transit wait mean s, completed | Transit wait mean s, incl. unfinished | Transit door to door mean s | Persons denied | Car outward mean s |
|---|---|---|---|---|---|---|---|---|---|
| walk + bike, no lines | 67.4 % | 67.4 % (67.4 %) | 0 / 30,346 | 0 |  |  |  | 0 | 640.4 |
| original24 | 69.1 % | 67.6 % (67.6 %) | 210 / 30,346 | 893 | 24,278 | 39,398 | 26,390 | 1,069 | 640.4 |
| k12paired48 | 79.3 % | 68.2 % (68.2 %) | 904 / 30,346 | 6,798 | 32,883 | 23,022 | 34,697 | 7,161 | 640.4 |
| arterial-base | 90.6 % | 87.4 % (87.2 %) | 24,012 / 30,346 | 3,318 | 6,156 | 7,620 | 7,857 | 19,533 | 640.6 |
| targeted (chain 1) | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 722 | 722 | 2,317 | 10,045 | 640.7 |
| arterial-high | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 649 | 649 | 2,209 | 9,202 | 640.7 |
| arterial-base, bridge sidewalks | 97.9 % | 95.1 % (94.8 %) | 24,468 / 30,346 | 2,928 | 6,010 | 7,247 | 7,713 | 19,204 | 640.6 |
| arterial-high, bridge sidewalks | 98.0 % | 98.0 % (97.8 %) | 27,952 / 30,346 | 0 | 642 | 642 | 2,202 | 9,136 | 640.7 |
| bottleneck, fixed (arterial-high) | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 1,568 | 1,568 | 3,644 | 10,040 | 2,343.5 |
| bottleneck, dynamic | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 662 | 662 | 2,239 | 9,413 | 686.4 |
| bottleneck + second crossing, dynamic | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 651 | 651 | 2,214 | 9,342 | 649.1 |
| closure, fixed | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 6,836 | 6,836 | 10,490 | 15,440 | 12,854.2 |
| closure, dynamic | 90.7 % | 90.7 % (90.4 %) | 27,952 / 30,346 | 0 | 3,757 | 3,757 | 6,214 | 12,039 | 863.9 |
| epoch 1 (v3 growth step), arterial-high | 90.6 % | 90.6 % (90.2 %) | 27,814 / 30,236 | 0 | 643 | 643 | 2,200 | 9,396 | 638.2 |

River and Coastal:

| Run | Supported | Completed (v2) | Transit completed / requested | Stranded after the last run | Transit wait mean s, completed | Transit wait mean s, incl. unfinished | Transit door to door mean s | Persons denied | Car outward mean s |
|---|---|---|---|---|---|---|---|---|---|
| River walk + bike | 67.4 % | 67.4 % (67.4 %) | 0 / 30,022 | 0 |  |  |  | 0 | 675.9 |
| River original24 | 69.2 % | 67.5 % (67.6 %) | 195 / 30,022 | 1,015 | 24,483 | 39,871 | 26,650 | 1,179 | 675.9 |
| River arterial-base | 87.5 % | 86.5 % (86.1 %) | 23,004 / 30,022 | 1,064 | 4,448 | 4,912 | 6,247 | 13,571 | 676.0 |
| River targeted (chain 2) | 87.5 % | 87.5 % (87.2 %) | 24,127 / 30,022 | 23 | 1,881 | 1,888 | 3,592 | 8,190 | 676.1 |
| River arterial-high | 87.5 % | 87.5 % (87.3 %) | 24,150 / 30,022 | 0 | 646 | 646 | 2,275 | 5,437 | 676.2 |
| Coastal walk + bike | 75.0 % | 75.0 % (75.0 %) | 0 / 25,008 | 0 |  |  |  | 0 | 620.6 |
| Coastal original24 | 76.8 % | 75.2 % (75.2 %) | 169 / 25,008 | 854 | 20,890 | 33,284 | 22,974 | 977 | 620.6 |
| Coastal arterial-base | 96.1 % | 94.9 % (94.2 %) | 19,911 / 25,008 | 1,136 | 5,411 | 6,010 | 7,171 | 12,771 | 620.7 |
| Coastal targeted (chain 5) | 96.1 % | 95.4 % (94.7 %) | 20,377 / 25,008 | 742 | 4,735 | 5,119 | 6,475 | 11,928 | 620.7 |
| Coastal arterial-high | 96.4 % | 96.4 % (96.1 %) | 21,452 / 25,008 | 0 | 1,627 | 1,627 | 3,264 | 6,045 | 620.7 |

Unmet transit demand by cause (v3; outward decisions):

| Run | no stop within 900 s walk | no line connection | no run after the release | stranded after the last run (no itinerary left) | returns of unreachable outward legs |
|---|---|---|---|---|---|
| mm_original24 | 14,071 | 0 | 209 | 893 | 14,071 |
| mm_k12paired48 | 5,068 | 2,632 | 667 | 6,798 | 7,700 |
| mm_arterial-base | 1,197 | 0 | 152 | 3,318 | 1,197 |
| mm_targeted1 | 1,197 | 0 | 0 | 0 | 1,197 |
| mm_arterial-high | 1,197 | 0 | 0 | 0 | 1,197 |
| river_mm_arterial-base | 2,936 | 0 | 7 | 1,064 | 2,936 |
| river_mm_arterial-high | 2,936 | 0 | 0 | 0 | 2,936 |
| coastal_mm_arterial-base | 1,778 | 0 | 333 | 1,136 | 1,778 |
| coastal_mm_targeted5 | 1,778 | 0 | 317 | 742 | 1,778 |
| coastal_mm_arterial-high | 1,778 | 0 | 0 | 0 | 1,778 |

What changed with v3. No replan reaches its bound in any run (replan_limit 0; no person with 8 or
more replans); the stranded persons are those for whom no itinerary is left after the last run
of their line left the stop (Valley arterial-base 3,318, k12paired48 6,798, original24 893). The
egress repair removes the "no line connection" cause in the arterial services and original24
(v2: 410, 205 and 401 outward legs): it was an artifact of the search, not of the line graph. The
remaining unmet transit demand of arterial-high and of the targeted service is entirely spatial
(1,197 outward legs without a stop within a 15 min walk at one end, and their returns). With more
persons holding an itinerary, the supported share rises (arterial-high 90.4 % to 90.7 %), and the
overloaded services strand more: original24 now supports 69.1 % instead of 68.3 % of the
person-legs, but its 24 runs complete 210 transit legs instead of 291, and 893 persons are
stranded after the last runs (k12paired48: 904 completed, 6,798 stranded); in those two services
the seats, not the itineraries, limit completion. The targeted service and arterial-high complete
the same 27,952 transit legs (90.7 % of all person-legs). Transit completion is the same 27,952
under the bottleneck and the closure, with fixed or dynamic car routes; mean door-to-door times
and waits move by at most about 100 s against v2 (closure with fixed car routes: wait 6,836 against
6,731 s), and the conclusions of Sections E, F, K and M stand.
Restart: the three saved states resume to the uninterrupted v3 digests bit for bit; the car-only
reference keeps its digests.

*LUTI with v3.* The one-to-all fix raises the expected transit accessibility slightly (arterial-high
composite at 08:00: 34,768 against 34,701 jobs within 30 min), and the growth step's ranking of the
two near-tied blocks 15 and 29 flips back: v1 and v3 place 80 and 125 residents in them (next city
91eaef8a), v2 placed 176 and 29 (7fdd0f66); the other seven blocks and their increments are the
same in all three. The growth rule's site ranking turns on accessibility differences of a few
jobs between near-equal blocks; a tie tolerance or a smoother allocation would belong to the growth
model, which this round leaves unchanged. A second lane with the m8 build of v3 (before the
one-to-all fix) reproduces every state digest of the final lane, so that fix changes the
accessibility outputs and the growth step only, not the transport dynamics.

River and Coastal keep the picture: the "no line connection" cause is 0 in every arterial service;
the targeted service matches arterial-high in River (87.5 % against 87.5 %) and still falls short
in Coastal (95.4 % against 96.4 %, 742 persons stranded after the last runs), so the verdicts of
Section M stand. Node-first source waits (Section K) are unchanged in kind (maxima with v3: cars
12,520 s with the fixed-route bottleneck, 22,790 s and 15,012 s under the fixed and dynamic closure;
bus pull-outs 11,429 s, 20,216 s and 17,954 s; 63 % of the bus legs' road delay at sources in the
dynamic closure). Restart with v3: the three saved states (on board 935, 540 and 426; waiting at a
transfer 270, 558 and 180) resume to the uninterrupted digests bit for bit; the car-only reference
keeps its digests. Cost of lane `y` (26 runs, the growth step, 3 save/resume pairs): Valley
12.3-14.6 s per day, River 50.6-54.5 s, Coastal 31.3-32.6 s, peak RSS 0.60, 3.13 and 1.56 GiB.

Two repairs were spent on the stranded-person cause (v2: drain and replan; v3: no boarding of a
run that has left the stop); under the two-repair rule a further failure of the same cause would
be recorded as a blocker. Tests with v3: 30 passed, 2 ignored.

## R. Erratum (2026-12-02, LUTI round)

*River in Section Q.* Section Q treats River targeted and arterial-high as equal in completion.
Only the rounded person completion (87.5 %) is equal. v3 runs: transit completed 24,150
(arterial-high) vs 24,127 (targeted, 23 persons stranded at 24:00); mean wait of completed persons
646.1 vs 1,880.6 s; door to door 2,275.4 vs 3,592.4 s; denied boardings 18,591 vs 41,977; bus-km
6,432 vs 4,872. Coastal: 21,452 vs 20,377 (742 stranded), mean wait 1,627.5 vs 4,734.9 s. Valley:
27,952 both, mean wait 649.5 vs 722.5 s. Arterial-high remains the reference; targeted service is a
low-cost candidate for Valley only. Prior-day line selection under equal budgets, per-line service
metrics and offer-time admission are in `QIM_LUTI_FEEDBACK_20261202.md` (Sections B and C).
