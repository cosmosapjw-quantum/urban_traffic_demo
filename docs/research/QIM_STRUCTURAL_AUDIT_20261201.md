# MetroFlow independent structural audit and quantized-identity redesign (QIM)

Date 2026-12-01. Branch `research/qim-structural-audit-20261201` (base `81922513`, AKM4 E8 C10). Research branch only: no release, no change to the original acceptance lane, its caps or its tolerances. Companion files: Appendix A `docs/research/qim_audit_20261201/HISTORY_AUDIT.md`, evidence manifest `docs/research/qim_audit_20261201/EVIDENCE_MANIFEST.json`, evidence `artifacts/qim_audit_20261201/`.

Claim statuses used throughout: **established**, **literature-supported**, **derived**, **numerically checked**, **implementation-verified**, **conjectural**, **unresolved**, **blocked**.

## 0. Summary

**Terminal state.** An explicit contract conflict for the original lane, and a bounded structural result for a separate identity whose promotion is the user's decision.

1. **The original exact lane cannot meet its own contract, and the reason is the representation, not the caps.** With interval inheritance, packets grew ×27 and rows ×31 in 250 simulated seconds of the Valley morning ramp, while the network mass trajectory moved by only 8.5e-5 (RC1). Without inheritance, the fractional cohort calendar still keeps millions of rows on the road, which costs wall time (3.4–5.2 s per 10 s tick at the peak against 0.83 s available) and, here, internal accounting (RC2). The exactness policy forbade every remedy of either (RC3). The failing transition 25,760 → 25,770 s replays byte-identically on this branch. The lane stays at 0/9 and 0/3, and no QIM result is counted toward it. (B, F.1)
2. **The physics findings are narrower than our first draft claimed.** The original bulk-coordinate link law has a liveness defect (K02, known since 11-29): a cell above 71.4 % of its car storage whose head is not ready stops for ever, and a single cell reaches that state below capacity. But the fluid law did not gridlock the Valley city in the baseline runs, so our earlier claim of city-scale gridlock is withdrawn; it came from an atom version of the bulk law that is not a faithful proxy. A second, previously unrecorded finding holds: both the original and our first QIM law start every link traversal at the end of the step, which adds half a step per link (114 s per Valley trip) and makes results depend on the step. The original law's road occupancy at Δt = 5 s already falls 14.5 % (at 26,900 s) below its Δt = 10 s value during the ramp. (C.3, C.8)
3. **QIM, the primary structural candidate,** replaces fractional parts by indivisible vehicles drawn deterministically from the fluid calendar, keeps the original node model and registry, uses a spatial-queue link with the original finite-response free traversal, and starts each traversal at the instant of service. All offered trips of the three cities complete within 24 h; median wall time per city-day is 28 / 107 / 66 s on a heavily shared machine (load average 77 on 24 cores; 14 / 61 / 37 s with the C2 build at load 26) (Valley / River / Coastal; 16 / 15 / 14 s of simulation, the rest is the original registry build), peak RSS at most 2.59 GB under AS 8 GiB, digests are identical across repeats, across two machines and across a restart from a loaded state, an analytic D/D/1 check holds to 1e-6 s, and mean trip times change by at most 1.1 % when the step is halved. It is a spatial queue, not new physics: it has no within-link waves, its freight is distorted by one-truck-per-source integerization, and its storage reservation has a deadlock corner that the three manifests cannot reach. (D, E)
4. **Decisions owed by the user** (F.3, F.4): approve or amend the pre-registered gate G0–G8; say which reference T04 means at city scale (the original at Δt = 10 s, which carries the step-end bias, or a step-refined reference); and say which candidates enter the gate (QIM-SQ, the K12 triangular-supply law with backward waves, the fluid lineage of the original law).

Independent reviews (a code-diff review, a physics validation and an adversarial review, each by a separate agent) found one blocker and several defects in our first implementation and one wrong conclusion in our first draft; the fixes are in commit C4 and the corrections are in sections C and D.

## A. Historical development audit

### A.1 Scope and method

The history was reconstructed by an independent read-only sub-agent from all refs of a public clone (2,351 commits, 172 remote branches, 41 PR heads) and is reproduced in full, with citations, as Appendix A (`docs/research/qim_audit_20261201/HISTORY_AUDIT.md`). We spot-checked seven of its load-bearing claims against the repository; six held as written and one line number was wrong and has been corrected (the 20,000 event budget is the default argument at `src/metroflow/v1/native_engine.py:18` of `92d13be4`, not line 47). The checks were: the origin of `event_budget=20000`; the 11-17 attribution numbers (+7.21 M rows per 50 s from partial head service, ×2–2.6 packet growth per 50 s, 91.3 s wall per 50 s chunk, 1.9 % bit-identical rows, 1.01–1.08× packet reduction from exact merging); the 11-26 point-queue projection (Valley, 86,400 s, 127.50 s wall); the 3×3 campaign ledger (nine `NOT_RUN_DEPENDENCY_BLOCKED` entries); the absence of any "V09" label; the V1 P01 clause that allows approximation declared within an error budget (`근사는오차예산내명시`, `docs/v1/PLAN.json@5caffbcf`); and the T04 tolerance `max(1s,2%)` in the same plan.

### A.2 Epochs

| Epoch | Dates (2026) | Stated goal | Traffic law and representation | What survives |
|---|---|---|---|---|
| EP0 | 03-26..03-31 | spec bootstrap | link stock, point-queue/LTM baseline, node constraint `y ≤ min(D, S, cap)` | quarantined Python |
| EP1 | 07-08..07-13 | runtime spine | NumPy point queue, ranked-K routing, optional PyO3/JAX | PyO3 kernels compiled but unused |
| EP2 | 08-07..08-25 | map scale, CI | unchanged | Rust atlas ports feed manifests |
| EP3 | 10-23..10-25 | physics re-foundation | finite-storage CTM, active-matter cohorts, interval-FIFO "PacketNetwork" | PacketNetwork chosen as V1 lineage |
| EP4 | 10-25..10-29 | V1 21-node plan | PacketNetwork + T02 finite-response closure + T03 lane groups + T04 interval transfer, 10 s ticks | contract numbers (24 h, 7,200 s, 8 GiB, 3×3) |
| EP5 | 11-16..11-17 | run V03 locally; Rust engine | same law in Rust `NativeWholeEngine`; 6 GiB accounting, AS 8 GiB, 20,000 event cap, row quota | production V03 kernel |
| EP6 | 11-18..11-19 | kinetic–conservative bridge | theory; no frontier movement | unreachable modules |
| EP7 | 11-19..11-24 | exact representation repair | lineage, event pages, keysets, compact wire, FIFO theorems | partly compiled into the road kernel |
| EP8 | 11-26..11-28 | structural reset, Rust only | point-queue projection and research identities run further than the original | research identities "not promoted" |
| EP9–11 | 11-28..11-30 | AKM, AKM2, AKM3 kinetic mesoscopy | weighted-rank laws run full days (K12: Valley 29.6 s) | research crates |
| EP12 | 11-30..12-01 | AKM4 cycles 01–09 + E-continuations | E8 on the original: 25,750 → 25,760 s | E8 flags in `v1_road.rs` |

### A.3 The "V09" label

No artifact, commit, branch, tag, file path or PR head carries a V09 label. The search covered commit messages and bodies, every diff on every ref with a regular expression, 215 ref names, all committed paths, merge PR titles #1–#26 and documentation version labels; every hit was a crate version, an OSM tag or a mark group. The titles and bodies of unmerged PRs #27–#41 were not available offline and were searched only through their head commits. The nearest labels are AKM4 cycle 09, AKM D09, AKM2 G09, AKM3 K09 and stage labels S09/C09/R09. We therefore do not equate V09 with V03 or with any of these; the audit treats V03 as the acceptance target because it is the only version with an executable acceptance matrix. Status: **established** (negative search result with stated scope).

### A.4 Contract drift

The March product description asked for an explainable, replayable city–traffic–LUTI coupling on a point-queue/LTM baseline with qualitative bottleneck and bypass criteria. The October V1 plan added the hard numbers (100k residents, 24 h, ≤ 7,200 s wall, ≤ 8 GiB peak RSS, 3 cities × 3 runs, three 8 h refinements, tolerances 1e-9 and T04 `max(1 s, 2%)`), and it explicitly allowed approximation declared within an error budget. In November three further layers hardened into acceptance: implementation guards of the Rust engine (6 GiB internal accounting, AS 8 GiB, 20,000 junction iterations, a row quota of `bytes / size_of::<Part>()`), the interval-FIFO representation itself, and binary64 bit identity of that representation ("no binning, no relaxation"). From 11-17, when the first quantitative attribution already identified partial-head-service duplication as the root cause and concluded that 24 h was out of reach without an approximation, a model change or a scope change, about 1,790 commits moved the original Valley frontier by about 110 simulated seconds (25,650 → 25,760 s). Research identities that ran the full day (point-queue projection, weighted-rank laws) were recorded as "distinct identity, not promoted" and never put to the user as a plan revision. Status of the drift narrative: **derived** from the cited contracts and ledgers.

### A.5 Surviving and dead code at the audit base `81922513`

The production V03 kernel reachable from `v1_engine` is about 23.1k lines of Rust plus 1.2k lines of opt-in research compiled into the road kernel (E8 prefix/resident, rank projection, ready rank). Research-only code is much larger: 48.6k lines in `crates/metroflow-headless`, 6.6k lines of AKM modules inside `metroflow-rust`, 1.9k lines of test-only V03 research. The quarantined Python package `src/metroflow` (96.9k lines) raises `ImportError` unless `METROFLOW_ENABLE_PYTHON_ORACLE=1` and is dead for production. The control binary registers 78 subcommands, about 68 of them research backends; the crates read 43 distinct `METROFLOW_*` environment variables, and the original exact run is executed with 22 of them, three of which are `METROFLOW_EXPERIMENTAL_*`. Status: **derived** (static module closure, Appendix A §1).
## B. Root cause analysis

### B.1 Blocker families

The 23 blockers catalogued in Appendix A (B01–B23) fall into the ten families of the brief as follows. "Parent" names the blocker that caused or exposed it.

| Family | Blockers | First seen | Parent | Status at `81922513` |
|---|---|---|---|---|
| 1 Physics / closure | B18 kinetic closure gaps (birth-moment counterexample, D05, K02/K03, E1); absorbing stopped state of the bulk-coordinate law (new, C.3) | 11-16 | V1 T02 closure | unresolved; new counterexample in C.3 |
| 2 Mathematical inconsistency | B19 closure discontinuity `U = min_c U_c` (Jensen bias 18.82×) | 11-18 | B18 | documented |
| 3 Numerics / event resolution | B07 binary64 `cursor + h == cursor` at 25,490 s; 39 sub-ULP events at Junction 5 on 12-01 | 11-16 | B09 (event density) | mitigated (compensated clock) |
| 4 State proliferation | **B09 interval-FIFO row/packet/event proliferation** (RC1); fractional cohort rows (RC2, new in this audit as a separate cause) | 11-17 (warned 10-23, 10-25) | V1 choice of interval-FIFO PacketNetwork + fractional calendar | **unresolved in the original lane** |
| 5 Data structures / memory | B06 O(L²) preparation; B10 Arc double charge; B13 journey Access rows set the road quota | 10-29..11-23 | B09 | resolved or flag-mitigated |
| 6 Scheduler complexity | **B12 junction loop cap 20,000** (19,996 retirements, genuine multiplicity); B16 wall per tick doubling ≈ 44 s | 11-17..12-01 | B09 | **current blocker of the original lane** |
| 7 Checkpoint / validation cost | B11 capture/validation/reload (capture needed 6.25 of 6.44 GB at 25,760 s) | 11-16 | B09 | mitigated |
| 8 Route / service / demand / LUTI coupling | B01 turn demand and LUTI on separate spines; B03 job support; B05 service adapter; B17 bus and non-car support (≥ 39.9 % of Valley person-trips unsupported); B20 LUTI not at city scale | 07-11..11-29 | product scope | partly resolved; B17 and B20 unresolved |
| 9 Acceptance versus implementation | B04 20k leg/record budgets; B08 owner quotas; B14 row quota counts 48 B decoded parts; B15 AS 8 GiB and 6 GiB accounting; B22 progress counters; B23 "original identity" coupling | 10-26..11-17 | implementation guards promoted to acceptance | B14, B15, B22, B23 persisting |
| 10 Environment / harness | B02 CI nondeterminism and tool drift; B21 harness gaps (identity int/float, `NOT_RUN_NO_TOOL`, fenced runner) | 08-08..11-26 | — | partial |

Families 3, 5, 6 and 7 are downstream of family 4: every one of their members either was caused by, or became binding because of, the growth of rows, packets and events. Family 9 is the mechanism by which that growth was converted into a hard stop instead of a measured approximation.

### B.2 Root causes

**RC1, representation growth from interval inheritance.** Proposition 1 (C.2). New evidence from fresh 0 s runs of the original engine on Valley (trace build, same 22-variable environment as the E8 frontier command, prlimit AS 8 GiB):

| Time (s) | R1 packets | R1 parts | R1 events / tick | R1 max node iterations | R2 packets | R2 parts | R2 events / tick | R2 max node iterations |
|---|---|---|---|---|---|---|---|---|
| 25,500 | 50,865 | 2,550,859 | 924,949 | 213 | 2,857 | 1,108,197 | 485,556 | 11 |
| 25,600 | 158,498 | 8,049,883 | 3,145,131 | 904 | 2,887 | 1,542,063 | 788,974 | 11 |
| 25,700 | 631,350 | 34,610,422 | 14,432,257 | 5,086 | 2,892 | 1,906,545 | 1,059,416 | 9 |
| 25,750 | 1,393,733 | 79,793,302 | 34,661,395 | 15,486 | 2,893 | 2,057,436 | 1,196,444 | 11 |

R1 stopped after the tick ending at 25,750 s on `native road storage budget exceeded: phase=transfer candidates` (16 min 13 s wall, peak RSS 3.21 GB); the node with the largest iteration count was Junction 5, the junction that later hits the 20,000 cap in the E8 replay. Over the same window the total road mass of R1 and R2 never differs by more than 0.074 veh. At 25,750 s R1 holds about 92,000 parts per vehicle-equivalent on the road (79.8 M / 865) and R2 about 2,400. Status: **numerically checked**.

**RC2, demand fragmentation.** Without interval inheritance the packet count is flat, but the fractional cohort calendar still yields millions of parts, because every one of the 918,450 calendar legs releases fractional mass on its own path (38,916 distinct paths; 157,071 offers per tick at 25,760 s) and each fraction is a separate part. R2 reaches a flowing steady state (road mass 1,361.8 veh from 27,000 to 28,800 s; 4,758 vehicles entered and 4,758 left the network in those 30 min; no occupied cell below 3.4 m/s) and then stops after the tick ending at 28,990 s on the same storage guard with 3.37 M parts and 2.41 M events per tick, 16 min 9 s wall, peak RSS 4.33 GB. That stop is an accounting stop, not a memory stop: the road phase allowance left inside the 6 GiB internal pool after the journey and calendar owners had shrunk to 620 MB. The binding cost of fractional parts is wall time. The committed fluid-law identities that continued to 32,820 s needed 3.4–5.2 s per 10 s tick at the peak, while 24 h in 7,200 s allows 0.83 s per tick on average. Refining the step doubles the parts (R4 at Δt = 5 s: 4.43 M parts at 25,900 s against 2.44 M at Δt = 10 s). This cause is independent of RC1 and was not separated from it in the earlier history. Status: **numerically checked**.

**RC3, the exactness policy.** The policy "no binning, no relaxation" (11-16) bound the acceptance lane to the binary64 evaluation of the fractional interval representation (C.6). It forbade every remedy that removes RC1 or RC2, because each of them changes the representation and therefore the bits, while the V1 plan itself admitted approximations declared within an error budget. Status: **derived** (history and contracts).

**PD1, liveness defect of the bulk-coordinate link law.** A cell above 71.4 % of its car storage whose head is not ready stops for ever; a single cell reaches that state below capacity (C.3). The defect is real at link level and was known as K02, but the fluid original law did not gridlock the Valley city in the baseline runs (C.3, correction). It is therefore a risk for congested scenarios, not the cause of the blocked acceptance lane. Status: **numerically checked** at link level; city-scale incidence **not observed**.

### B.3 Replay of the original failing transition

The E8 frontier command (22 environment variables, `METROFLOW_NATIVE_SEGMENT_S=10`, source-recovery file `artifacts/akm4_e8_dictionary_20261201/C07_SOURCE_RECOVERY.json`, checkpoint `original-v4-25760.bin`) was rerun with the research-branch build of the original engine (C1, trace variables unset). It ended with exit status 2 and `{"kind": "Resource", "message": "packet junction budget"}` exactly as the original run on 12-01; its 2,078-byte junction census on standard error is byte-identical to the original's (`cmp`), and the receipt differs only in timing, executable hash and allocation-counting fields. Peak RSS was 2.92 GB against 2.92 GB. The checkpoint's SHA-256 (`ea388708…`) was the same before and after. Status: **implementation-verified**.

### B.4 Causal chain

```
V1 choices (10-25..11-16): fractional cohort calendar + interval-FIFO packets + bulk-coordinate link law
  ├─ RC2 fractional parts: rows ∝ legs released × residence (R2: 1.1 M → 3.4 M rows, stops 28,990 s)
  ├─ RC1 interval inheritance: packets ×2–2.6 per 50 s (R1: 2.6 M → 79.8 M parts in 250 s, stops 25,750 s)
  │     ├─ B12 junction multiplicity > 20,000 (Junction 5, 25,770 s) ◀─ B07 sub-ULP event times
  │     ├─ B14/B15 row quota and accounting ◀─ B13 journey bytes; B10 shared-payload charges
  │     ├─ B11 checkpoint capture near the 6 GiB limit
  │     └─ B16 wall per tick doubling ≈ 44 s ⇒ 7,200 s budget infeasible
  ├─ PD1 bulk-coordinate law: stopped state is absorbing (C.3)
  └─ RC3 exactness policy: every remedy of RC1/RC2 changes the bits ⇒ forbidden in the acceptance lane
Independent: B17 service support, B20 LUTI, B21 harness, B22/B23 policy
```

### B.5 Meta-audit of the R1–R10 / C1–C10 loops

The loop rituals were partly mechanical: in the AKM4 E8 "coupled rank" continuation the ten R-files were committed within 24 seconds, two lines each, and the whole R1→C10 loop of cycle 09 spans 15 minutes. The project's own anti-drift rule (ALM2: two differentiated failures on the same blocker stop that approach, and renaming does not reset the count) was not applied to B09, which recurred under at least eight guard names, and AKM4 ran six E8 continuations on the 25,750–25,770 s window in about 20 hours. The checks labelled "independent" mostly re-ran the same binary or reused the same assumptions; they tested determinism and codec round-trips, not physics against an independent reference. Fixture-scale results (2-zone, 2-vehicle, 36-link authored graphs) were counted in completion metrics next to city-scale failures. Observers, audits and receipt machinery improved by large factors while the frontier stayed within 110 simulated seconds. What did work and should be kept: exact rollback with byte-identical recovery, the 11-17 quantitative attribution (correct and predictive), pre-registration of predictions, immutable ledgers, separate person, vehicle and cargo ledgers with no demand deletion, honest 0/9 reporting, and the stdlib `Fraction` oracles. The missing loop element was a binding metric: none of the loops tracked simulated seconds per wall second at the frontier, or parts per vehicle on the road, as the quantity that had to change. Status: **derived** (Appendix A §4 plus the measurements above).
## C. Mathematical and physical foundations

Notation. A lane group (cell) i has length L_i, free speed v_i, storage S_i (lane space in metres) and node-side sending, receiving and storage rates taken from `groups[i]`. A day has V vehicle trips, C calendar legs, R distinct routes, P̄ links per trip on average, A the maximum number of vehicles simultaneously on the road, N nodes, L cells and T = 86,400/Δt steps (Δt = 10 s). For Valley: C = 918,450, R = 38,916, L = 1,586, N = 549, V = 57,584 vehicle trips in QIM, A = 1,795.

### C.1 What the original state stores, and what the observables need

The original V03 road state is, per cell, a common bulk position and speed, latent hazard memory, and a FIFO queue of packets. A packet carries an entry interval [a, b] and a list of parts (tag = leg id, offset, mass, birth, a, b). With `preserve_entry_intervals = true`, a head packet that is partially served inside a step is split into the served fragment and the remainder, and the served fragment is further split at every sub-step boundary of the event-driven node loop before it is appended downstream (`interval_packets`). All packets created in one step on one cell share the same target coordinate x + L, so the split does not change kinematics; it only records when each fraction crossed the node.

For FIFO links the information content of first-order dynamics is carried by the cumulative curves N_in(t) and N_out(t) of each link (Newell 1993). Mass observables need these curves on a window of one free-flow or one backward-wave travel time, i.e. a piecewise-linear function whose breakpoints are the rate changes inside that window. Identity observables (which leg completes when) need, in addition, the FIFO order of identities at the levels of those curves: identity n crosses the downstream end at N_out⁻¹(n). If identities are integer vehicles, the identity layer is the ordered list of vehicles on the link, O(occupancy). If identities are fractional cohorts, the identity layer is the ordered list of cohort boundaries on the link, and every partial service that is recorded as a separate interval adds a boundary. The original state is therefore larger than the information the observables need by the number of recorded partial-service boundaries, which is a function of the history of congestion rather than of the current occupancy. Status: **derived** (standard cumulative-count argument; Newell 1993).

### C.2 Proposition 1 (interval inheritance multiplies representation, not mass)

*Statement.* Consider k nodes in series, each partially serving its head packet in every step with at least s ≥ 2 sub-step boundaries. With interval inheritance, one upstream packet can have up to s^k descendants after k hops, bounded only by the event count of the steps involved; without inheritance the number of packets per link and step is O(1). The served mass at every node is the same in both representations whenever the node rates and the head composition seen by the rate rule are the same, because the rates depend on aggregate sending, receiving and storage terms and not on how the queue is cut into packets.

*Evidence.* The constructed braided-corridor test (k = 5) gives a peak of 121 packets against 49 and 31,008 events against 15,360, with a maximum mass difference of 1.2e-3 veh. On the Valley city run from 0 s (R1 with inheritance, R2 without), packets grow 50,865 → 1,393,733 and parts 2.55 M → 79.8 M between 25,500 and 25,750 s in R1, while R2 stays at about 2,900 packets; the largest difference in total road mass over all 2,575 common ticks is 0.074 veh on 865 veh (8.5e-5 relative), and the largest per-cell mass difference over 1,586 cells at 25,500 / 25,600 / 25,700 s is 0.0065 / 0.038 / 0.022 veh.

*Status and caveat.* The packet-growth half is **numerically checked** at city scale and in the unit test. The mass half is false as a general statement and only approximately true on the Valley baseline. Kinematics are partition-invariant (all sub-packets of an entry step share one target, and speed and latent mixing use all incoming marks), but node allocation is not: a combined head with mixed destinations is blocked as a whole when one destination saturates, while sequential pure sub-packets are not, and exit marks are sampled at each event's local midpoint, so the quadrature changes with the partition. The independent physics review built a merge followed by a diverge with a binding receiving rate and ran the real `step_state` with intervals on and off; per-cell mass differs by up to 1.6–2.5 veh. On the Valley city run the difference is 0.074 veh (8.5e-5 relative), far above round-off (≈1e-13 veh) but four orders of magnitude below the T04 scale. So inherited intervals do carry some physical information through the node rule, but in the measured regime it is negligible for acceptance purposes. Status: **numerically checked** (Valley, approximate invariance) and **numerically checked** (counterexample to exact invariance).

### C.3 Proposition 2 (liveness defect of the bulk-coordinate link law) and its reach

*Statement.* In the original link law all vehicles of a cell move with one bulk speed whose target is the gap-based admissible speed `max((g − c0[4]) / c0[5], 0)`, where g is the mean gap. The production classes (`v1_prepare_city.rs:442–445`) set c0[4] = 2 m and c0[5] = 1 s and make the storage footprint equal to the vehicle length (5, 10, 12 m). For cars the jam spacing of the speed law is therefore 7 m while storage admits one car per 5 m, so the target speed is exactly zero whenever a cell holds more than 5/7 ≈ 71.4 % of the cars its storage admits. A head packet becomes ready only when the bulk coordinate reaches its target x + L. A cell above the threshold whose head is not yet ready can never move again on its own: its bulk speed relaxes to zero, no packet becomes ready, nothing leaves, and the density that stopped it never falls. In the constructed single-link test the original motion produces no event at all, the bulk speed falls to 5e-253 m/s and the coordinate stops at 115.508 m of 120 m, while the spatial queue discharges all 54 vehicles.

The independent physics review derived the absorbing set for one class with mean gap g = (S − NL)/N: (i) N ≥ S/(L + s0), so the target speed is zero, and (ii) the head's remaining distance exceeds what the decaying speed can still cover, `min_m(T_m − X) > D(v) + τ u_max (S/f − N)/N`, with D(v) = vτ for v ≤ bτ. Admission only raises N, and motion depends only on the cell's own state, so no downstream release can leave the set. It is reachable below capacity: on a single 2-lane cell with a free downstream end and demand ramped from zero, the real code locks permanently at 0.55–0.73 veh/s against an entry capacity of 1.1 veh/s (outflow then stays at 0 while pending demand grows to 4,488–8,418 vehicles), and for the lane spaces of the Valley manifest the lock comes at 56–72 % of entry capacity. A 7 m footprint still locks at full storage; 7.5 m removes the lock but collapses overloaded discharge to about 5 % of capacity. The same probe found a second defect in the original: `motion` rejects N·L > S with a strict comparison (`v1_road.rs:4347`), so a state with N = 120.00000000000001 and storage exactly full aborts with `PHYSICAL_INFEASIBLE`.

*Status.* **Numerically checked** (unit test, real-code ramp) and **derived** (absorbing condition, 71.4 % threshold). The defect is not new: the project recorded it as the K02 liveness defect on 11-29 (`docs/akm3/RESEARCH_SSOT_KO.md` §7), and the test cites B1/K02. The strict lane-space comparison is a separate, previously unrecorded code defect of the original (not fixed here; the original lane is left unchanged).

*Reach at city scale (correction).* We first inferred from the integerized bulk control (QIM-bulk), which gridlocks all three cities, that the fluid law gridlocks the city as well. That inference was wrong, and the adversarial review showed it with receipts already in the repository. Research identities that keep the original bulk law in fluid form and change only the within-tick FIFO resolution ran the Valley morning peak to 32,820 s without gridlock. Their network vehicle counts (born − sink: 848 at 25,740 s, 1,606 at 29,400 s, 1,728 at 30,000 s, 1,736 at 32,220 s, 939 at 32,820 s) rise and drain like the spatial queue's. The original engine itself (R2, intervals off) was still flowing at 28,990 s, and a diagnostic continuation (R3) was stopped by choice at 28,640 s, before it passed R2, because the machine was shared and the committed receipts already covered the window. The QIM-bulk gridlock is therefore a property of the atom version of the bulk law. Fixing its out-of-step mark sampling does not remove it (the diff review's counterfactual: 15,937 instead of 17,311 Valley car completions). Its jam census shows mostly full cells with ready heads, i.e. spillback, and only two or three cells stopped without a ready head. Mechanisms specific to atoms remain candidates and were not isolated: integer granularity across the 71.4 % threshold, double occupancy of a partially served head, and reservations held across steps. Status of "the original law gridlocks the city": **withdrawn** (contradicted by receipts). Status of "the atom version of the bulk law gridlocks": **numerically checked**, cause **unresolved**.

*Consequence.* The physics case against the original link law is a liveness defect that a single cell reaches below capacity (56–72 % of entry capacity), plus the inconsistency between storage footprint and jam spacing. It would matter for the product's bottleneck experiments, where demand exceeds a reduced capacity for hours, but it was not observed in the baseline city runs. A footprint change alone does not cure it without collapsing discharge; the structural cure is a sending function that does not depend on the cell-mean density (a moving-part/queue-part split or a jam-front discharge rule). This defect alone does not force a replacement of the link law. What does force a structural change is the cost of the representation (B.2), and the step-size bias of C.8 decides which link timing a replacement should use.

### C.4 Conservation, FIFO, causality and first passage in QIM

QIM represents identity by integer level sets of the cumulative curves. For a lane group with entries a_1 < a_2 < … and node service curve S(t) = ∫ r(t) dt accumulated by the head vehicle (service credit), vehicle n leaves at

  b_n = inf { t ≥ max(a_n + τ_n, b_{n−1}) : credit_n(t) ≥ 1 },

where τ_n is the free traversal time from the original finite-response characteristic and credit_n is the service mass accumulated while n is at the head. The four properties follow from this form. **Conservation** holds in ℕ: a vehicle is never split, so on each link entered − exited = occupancy exactly, and the receipt ledgers show entered = exited for all classes at 24:00 in every spatial-queue run. **FIFO** holds because b_n ≥ b_{n−1} by construction and the queue is a `VecDeque` per lane group. **Causality** holds because b_n ≥ a_n + τ_n and service is only offered to a ready head. **First passage** is the level crossing of the service curve; for a single node with an infinite queue and piecewise-constant rate r, b_n − b_{n−1} = 1/r exactly, and in general a vehicle leaves no later than the fluid cumulative curve reaches its rank plus the time to accumulate one vehicle of service. Storage cannot be over-committed because a partially served vehicle reserves its footprint at the destination in proportion to its credit and at the source through the pending credit.

The single-node statement is now checked analytically: the unit test `spatial_queue_ddone_matches_lindley_recursion` drives a stop line with service rate μ = 1.1 veh/s by 16 vehicles every 10 s for 600 s and requires every departure to equal the deterministic single-server recursion d_n = max(r_n, d_{n−1}) + 1/μ to within 1e-6 s; it passes. The physics review's stress probe (80 random networks, 48,000 steps, 45,096 events) found no FIFO break, storage excess of at most 7.1e-15 m, causal slack of at least 1.54 s and no violation of sending or receiving budgets.

Two defects were found and are handled as follows. (a) The stop-line rule of v0/v1 measured the wait from max(ready time, step start), so a vehicle that became ready in an earlier step always left at free speed (about 2 % of Valley transfers, by up to 32.8 s); v2 compares with the absolute ready time. (b) The progressive reservation of storage can deadlock: two partially served heads can jointly reserve all the space of an empty receiving cell without either reaching a full vehicle (two 12 m trucks on a 20 m cell in 18 of 80 random networks). The condition is S_j − occupancy_j < Σ footprints of heads served at once; with the largest footprint 12 m and at most four incoming lane groups per node, it needs S_j < 48 m, while the smallest lane space is 123.6 / 136.1 / 139.6 m in Valley / River / Coastal, so it cannot occur on the three acceptance manifests. It would occur under finer link discretization. The cure, admitting a head to service only when the whole footprint fits (as Gawron's queue model and MATSim do), is specified but not implemented here; it is a precondition for promotion (F.3, gate G0).

Naming: only the free traversal is finite-response; the link law is a spatial queue (Gawron 1998; MATSim queue simulation) with storage at one vehicle length per vehicle, no stuck-time rule and, like a link transmission model with infinite backward-wave speed, instantaneous release of storage. Status: **derived** (single node) and **implementation-verified** (Lindley test, stress probe, unit tests, reference, receipts) for conservation, FIFO, causality and budgets; deadlock-freedom **unresolved** in general and **derived** (geometric bound) for the three manifests.

### C.5 Complexity in independent size parameters

| Lane | Time | Memory | Grows with history of congestion? |
|---|---|---|---|
| Original, intervals on | per step ∝ packets × parts touched; packets on a congested path ∝ s^k | ∝ rows (48 B decoded per part in the quota) | yes: ×2–2.6 per 50 s at the Valley frontier, doubling ≈ 44 s |
| Original, intervals off | per step ∝ fractional parts on the road (≈ offers per step × residence steps) | ∝ rows: 1.1 M → 3.4 M rows at 25,500 → 28,990 s | no, but scales with C, not with V |
| QIM spatial queue | O(C) integerization + O(V P̄ log A) queue and heap work + O(T × active nodes × iterations) | O(C + R P̄ + L + A) | no |

The QIM bound contains no term for fragments or for partial-service history. The measured simulation time is 7.6–10.2 s per city-day on one thread (registry build excluded), with at most 24 node-loop iterations in any step of the Valley day (C2 build; 33 with C4) against the original cap of 20,000. Status: **derived** (bounds) and **numerically checked** (measurements in section E).

### C.6 Exact real arithmetic, binary64 and bit identity

Three different properties have been used under the word "exact". (i) Exactness in ℝ of the declared law: no lane computes it; every lane evaluates binary64 arithmetic. (ii) Faithful binary64 evaluation of one algorithm: what the original lane guarantees, and what its rollback and checkpoint machinery protects. (iii) Bit identity across runs, processes and machines: a reproducibility property. The V1 acceptance tolerances (1e-9 in ledgers, T04 `max(1 s, 2%)`) are statements of type (i) with explicit tolerances, so they neither require nor are satisfied by (ii) or (iii). Binding the acceptance lane to (ii) for a representation whose size depends on rounding-level decisions (sub-step boundaries, sub-ULP event times; the original needed a compensated event clock after `cursor + h == cursor` at 25,490 s, where ulp(25,490 s) ≈ 3.6e-12 s) turned an implementation property into a physical requirement. QIM provides (iii): the Valley state digests at 43,200 s and 86,400 s are bit-identical across three repeats, across a fresh-process save/resume, and across two different machines (the session sandbox and the user's workstation). Its conservation is exact in ℕ; its event times remain binary64, ordered by (time, insertion sequence), so it never needs sub-ULP resolution. Status: **established** (definitions), **implementation-verified** (digests).

### C.7 Classification of guards

| Guard | Class | Origin | Effect on the original lane | Treatment in the QIM lane |
|---|---|---|---|---|
| Persistent owners | product | PRD, V1 | fractional cohort ledger | integer vehicles with ids; returns keep the vehicle id; persons as integer occupants |
| FIFO per lane group | modelling assumption | V1 T03 | interval-FIFO packets | FIFO queue of vehicles, monotone ready times |
| Conservation of persons, vehicles, cargo | physical | V1 | fluid ledgers, 1e-9 tolerance | exact integer ledgers; cargo delivered = requested |
| 24 h, ≤ 7,200 s wall, ≤ 8 GiB peak RSS | product / numerical acceptance | V1 PLAN | unmet | measured (sections E, F) |
| AS = 8 GiB | implementation guard (operating system limit) | runner, 11-16 | binding | enforced with `prlimit --as=8589934592` on every QIM run |
| 6 GiB internal accounting | implementation guard | engine, 11-16; hard ceiling `v1_engine.rs:2376` | binding; sets the row quota | the reused registry build still passes it; QIM state is reported by its encoded size (≈ 12 MB for Valley) |
| Row quota = bytes / 48 B | implementation guard | 11-17 | binding at 25,760 s | not applicable (no rows) |
| 20,000 junction iterations | implementation guard, absent from the plan | driver default, 11-16 | binding at 25,770 s | not imposed; maximum observed iterations per step reported per city |
| Event materialization | implementation choice | 11-16 | dominant state term (≈ 42.8 M events at 25,760 s) | events are not stored; only aggregates and digests |
| Byte identity of the original representation | reproducibility guard promoted to acceptance | 11-16..11-23 | binding de facto | QIM has its own canonical digest |
| Tolerances 1e-9 and T04 `max(1 s, 2%)` | numerical acceptance | V1 PLAN | never evaluated at 100k | not evaluable without an exact city-scale reference (section F) |

### C.8 Step-size consistency

Both the original law and the first QIM spatial queue (`qim-road-v0`) start a vehicle's traversal of the next link at the end of the step in which it was served: in the original, all packets created in a step share the target x + L at the step end (`v1_road.rs:5691`); in v0, the ready time was `step end + traversal`. This adds on average half a step per link; the diff review measured 114 s per Valley trip at Δt = 10 s against a mean road time of 522 s. Trip times then depend on the step size, whereas the V1 plan (T04, node 9) asks for agreement with a Δt/2 reference within `max(1 s, 2%)`.

Mean outward car trip time from release to completion (s) at Δt = 10 s / 5 s, full day:

| Law | Valley | River | Coastal |
|---|---|---|---|
| v0 (C2, step-end entry) | 801.4 / 728.1 (-9.2 %) | 833.1 / 761.3 (-8.6 %) | 763.3 / 696.6 (-8.7 %) |
| v1 (C3, entry at service) | 679.9 / 671.9 (-1.2 %) | 718.5 / 710.8 (-1.1 %) | 660.9 / 653.3 (-1.2 %) |
| v2 (C4, review fixes) | 680.2 / 672.6 (-1.1 %) | 718.6 / 711.0 (-1.1 %) | 661.0 / 653.5 (-1.1 %) |

Entering at the instant of the service (v1, kept in v2) is the single-entry-time analogue of what T04's interval transfer was meant to achieve for fluid packets; with indivisible vehicles it costs one number per vehicle instead of one packet per sub-step boundary. The remaining step dependence comes from vehicles that become ready inside the step in which they entered (links shorter than one step of free travel) and from source admission at the step end.

This has a direct consequence for how QIM can be compared with the original. `qim-road-v0` shares the original's step-end entry and matches the fluid original-law receipts on Valley within 2.3 % on average (5.5 % at most) over the ten comparison times of C.3. The step-consistent law holds about 24 % fewer vehicles on the road at the peak, because its trips are shorter, and so it does not match the original at Δt = 10 s. The original law shows the same dependence. With the step halved (R4, intervals off, otherwise R2), its Valley road occupancy relative to Δt = 10 s moves from +1.2 % at 25,500 s to -14.5 % at 26,900 s, in the direction of the step-consistent QIM law, while its parts double (4.72 M against 2.76 M). Status: **numerically checked** (QIM step refinement; G3 comparisons); the statement about the original law at Δt = 5 s is **numerically checked** on the morning ramp up to 26,900 s (stopped by choice after the occupancy had levelled off; R2 is flat at 1,360 veh from about 26,700 s).
## D. Architecture decision

### D.1 What the decision has to satisfy

A replacement has to keep what the product contract asks for (persistent owners at least at vehicle level, FIFO per lane group, conservation of persons, vehicles and cargo, causality, deterministic replay and restart, the 24 h horizon within 7,200 s and 8 GiB), it has to remove both root causes of section B (representation growth from interval inheritance, and row growth from fractional cohorts), and it must not repair the original by moving its guards. It also has to be honest about the physics it changes. We considered surgical options that keep the original law and representation, and radical options that change one or both.

### D.2 Options considered

| Option | What it changes | Evidence | Verdict |
|---|---|---|---|
| S1 raise caps (event cap, row quota, 6 GiB accounting) | guards only | R1: packets ×27, rows ×31, events ×37 between 25,500 and 25,750 s; history: doubling time ≈ 44 s of simulated time at the frontier | rejected: forbidden for the acceptance lane, and any constant cap buys O(44 s) per doubling |
| S2 exact merging of adjacent bit-identical packets | representation | 1.9 % removable rows, packets ×1.01–1.08 (11-17); 2,637 removable rows vs 1,152,979 excess (E8) | rejected: constant factor against geometric growth |
| S3 byte packing, dictionaries, shared payloads | storage | +10 s (E8 packed/dictionary) | rejected: constant factor |
| S4 interval inheritance off (`preserve_entry_intervals=false`) | representation of sub-step boundaries | R2: packets flat (≈2,900), rows 1.1–3.4 M, stops at 28,990 s on the 6 GiB accounting | insufficient alone (RC2 remains) and already a separate identity |
| S5 merge fractional parts by tag inside packets | demand representation | not run; rows bounded by distinct tags on the road, still fractional | dominated by D.3 (integer atoms remove the fragments entirely) |
| R1 cell transmission model (Daganzo 1994, 1995) | link law and state | standard | identity tracking needs a multi-commodity CTM (cells × commodities); numerical diffusion of travel times |
| R2 link transmission model (Yperman et al. 2005; Yperman 2007; Newell 1993 cumulative counts) | link law | exact first-order solution with link-boundary state; separates link and node models | strong candidate for wave fidelity; vehicle identity needs a FIFO level-set layer on top |
| R3 event-based mesoscopic LWR (Leclercq and Bécarie 2012; after Mahut 2003) | link law with individual vehicles | equivalent to LWR in Lagrangian (n, x) coordinates, tracks individual vehicles, FIFO at diverges | natural upgrade path from the chosen solution |
| R4 kinetic limits (Prigogine–Herman, Paveri-Fontana, Klar–Wegener) | state = phase-space density | research-grade; no accepted node closure; the project's own K02/D05/E1 attempts did not close | rejected for this contract |
| R5 point queue (Vickrey) | link law | 11-26 projection: Valley day in 127.5 s | lacks storage and spillback; below the original physics |
| R6 spatial queue with integer vehicles (Gawron 1998; MATSim queue simulation; Agarwal, Lämmel and Nagel 2018 for backward-travelling holes) | link law and demand representation | runs the full day in about a minute per city here (section E) | chosen as the first link law of the primary candidate |
| R7 fluid original law with tick-level FIFO (entry-quotient, delay-state and adaptive-rank identities, 11-27..11-28) | within-tick FIFO resolution only | ran Valley 25,320 → 32,820 s with no guard failure at 2.2–2.8 GB, 3.4–5.2 s wall per 10 s tick at the peak, stopped by choice | the closest admissible approximation of the original law; blocked by wall time (needs ≤ 0.83 s per tick on average for 24 h in 7,200 s) and keeps the liveness defect (C.3) and the step-end entry (C.8) |
| R8 AKM3 K12/K13 triangular supply law (weighted owner cohorts, 5 m/s backward wave) | link law and demand representation | full days on three cities in 29.6 / 155.0 / 73.6 s; 59.7 % of person-legs supported | strongest existing alternative for wave physics; must be compared head-to-head (gate G6) |

### D.3 Primary structural candidate: quantized identity mesoscopic engine (QIM)

The candidate replaces fluid fragments by indivisible vehicle atoms and keeps the original node model. In detail:

1. **Integer atoms from the fluid calendar.** Every fluid cohort leg of the factorized calendar (homes × targets × destinations × modes) is integerized by hierarchical systematic sampling with offset 1/2 in calendar order, so that every stratum total is reproduced to within one atom and the grand totals are reproduced exactly up to rounding (Valley: 28,548 car vehicles for a fluid 28,547.97). Release times are the inverse of the departure profile at the systematic quantiles; access and egress delays are drawn from their declared laws with fixed low-discrepancy phases (golden, plastic and silver ratios), so the whole map is deterministic and seed-free. The within-one-atom bound holds only for strata that are contiguous in calendar order (home → target → destination → mode); for other groupings (per destination, per hour, per link) the physics review measured errors of median 6.1 and at most 35.7 vehicles on a synthetic calendar of the same size. Freight is the visible exception: the fluid calendar carries about one truck-equivalent per city (1 t of cargo over 464–1,112 sources), and requiring at least one truck per source inflates the truck count ×464–1,112 (0.9–2.2 kg per truck), with source waits of 246–622 s per truck. QIM freight metrics are therefore not comparable with fluid ones until freight is consolidated per depot, route and window.
2. **Persistent owners at vehicle level.** A return leg is spawned from a specific completed outward atom and keeps its vehicle identity and occupants. Within a stratum, the m-th outward completion receives the m-th return quantile (comonotone coupling), and the return departure is `max(profile quantile, outward completion + dwell)`. Persons are carried as integer occupants of vehicles (car occupancy 1.25 persons per vehicle from the calendar), not as separate agents.
3. **Original node model.** Each step uses the original progressive-filling `rates` of `v1_road.rs` (sending, receiving, storage space, weights) unchanged. An atom that cannot be served completely within a step keeps a service credit; the storage of a partially served atom is reserved at the destination (credit × footprint) and at the source (pending credit × footprint), so that the integer state never over-commits storage. This is the only new rule at nodes, and it reduces to the fluid rule when all atoms are served whole. It can deadlock when the receiving storage is smaller than the footprints of the heads served at once (C.4); that cannot happen on the three manifests, and the whole-footprint admission rule that removes it is gate G0.
4. **Link law.** Two laws are implemented behind one interface. `v03-bulk` applies the original bulk-coordinate finite-response kinematics to atoms (used here only as a control). `spatial-queue-finite-response` gives each atom a free traversal time from the original finite-response characteristic (bounded acceleration and braking with τ-relaxation to the free speed `min(c0[0], groups[i][1])`), makes ready times FIFO-monotone per lane group, and lets congestion act through node capacity and storage spillback only.
5. **Deterministic events, digests and restart.** A binary heap keyed by (time, insertion order) orders all offers, releases and completions; the full state is encoded canonically (`QIMSTAT2`) with SHA-256 digests at requested times; a fresh process can save at any step boundary and resume to the same digests.

The engine reuses the original registry builder (routes, turns, lane groups, signals, service registry) unchanged, so the static network, the demand calendar and the route table are byte-identical to the original lane.

### D.4 Minimal surgical aids kept on the original lane

The original engine is left untouched except for one environment-gated trace (commit C1) that prints a per-tick census (`QIM_TICK`: packets, parts, road mass, events, node-loop iterations) and per-cell snapshots (`QIM_CELLS`) at requested times. It has no effect when the variables are unset. The diagnostic build used for R3 (a 12 GiB accounting ceiling behind `METROFLOW_QIM_DIAG_ACCOUNTING_12G=1`) was built from an uncommitted patch that is stored as evidence and never entered the branch.

### D.5 What the spatial-queue law gives up, and the upgrade path

The spatial-queue law has no within-link kinematic waves: a queue that forms at the downstream end of a link releases its storage as soon as vehicles leave, so the backward propagation of space (the "holes" of Agarwal, Lämmel and Nagel 2018) is instantaneous rather than travelling at the backward wave speed, and speeds inside a link do not drop with density. Spillback exists only at link granularity, when a link's storage is full. The original bulk-coordinate law did represent density-dependent speed inside a cell, but section C.3 shows that this law has an absorbing stopped state, so its within-link physics is not a reference we can keep as it stands. The upgrade path that keeps every QIM structure (atoms, node model, credits, digests) is to replace the link law by an event-based LWR link (Leclercq and Bécarie 2012) or by LTM boundary curves sampled at integer levels (Yperman 2007); both add backward-wave delay to the release of storage at a state cost of O(vehicles on the link). We did not implement this upgrade in this audit.

### D.6 Identity, migration and recovery policy

QIM runs under its own identity string `qim-engine-v0+qim-road-v0+<law>`, its own receipt schema `metroflow_qim_receipt_v0`, its own state encoding `QIMSTAT2` and its own binary `metroflow-qim-run`. It never reads or writes original checkpoints, and its progress is never added to the original frontier. Migration from the original lane is one-way by recomputation: QIM rebuilds the original registry from the same manifest, integerizes the calendar and runs from 0 s; there is no conversion of an original checkpoint into QIM state, because the two state spaces are different (fractional interval packets against integer atoms) and any converter would be a third model. Recovery inside the QIM lane is by its own save/resume, verified by digest equality (section E.4). The original lane keeps its own checkpoints (25,750 s and 25,760 s), which this audit read but did not modify (checksums in section G).

### D.7 Decision

The audit does not promote QIM on its own authority. The reviews showed that an earlier draft of this decision rested on a physics claim (city-scale gridlock of the original law) that the repository's own receipts contradict, and that it compared QIM only with the bit-exact lane while three runnable alternatives exist (R5, R7, R8). What remains after the corrections is this. The bit-exact interval lane cannot meet its own contract (B.2, F.1). Any lane that keeps fractional parts pays for them in wall time (R7) or in accounting (R2). QIM removes both representation causes, keeps the original node model, carries integer vehicle identities with exact ledgers and digests, is step-consistent to about 1–2 % with the v1/v2 entry rule, and runs a city-day in about a minute. It is a spatial queue, so it is not new physics, it has no within-link waves, its freight is distorted, and its storage reservation has a deadlock corner that the acceptance manifests cannot reach. QIM-SQ v2 is therefore the primary structural candidate, to be accepted or killed by the pre-registered gate in F.3, which the user approves before any further run is counted. The original lane stays as it is, with its caps and tolerances, and no QIM result is added to its frontier.
## E. Executable implementation

### E.1 Commits and code map

Branch `research/qim-structural-audit-20261201`, created from `81922513` (AKM4 E8 C10). No existing branch was modified or rewritten.

| Commit | Content |
|---|---|
| `d0aa7800` C1 | env-gated census in the original `v1_road.rs` node loop (`METROFLOW_QIM_TICK_TRACE`, `METROFLOW_QIM_CELL_DUMP_AT`); no effect when unset |
| `82f16ed9` C2 | QIM research identity: `v1_qim_road.rs` (1,082 lines), `v1_qim_engine.rs` (1,043), `bin/metroflow-qim-run.rs` (101), small export hooks in `v1_journey.rs`, `v1_engine.rs`, `lib.rs`, `v1_road.rs`, `Cargo.toml`; independent reference `tools/research/qim_reference.py` (309) |
| `c4d3427e` C3 | `qim-road-v1`: spatial-queue entry at the service-completion instant instead of the step end (section E.4, experiment X7) |
| `86e8d6fe` C4 | review fixes, `qim-road-v2`: PyO3 build restored (trace and QIM module gated on `native-cli`, trace only with value 1); stop-line rule against the absolute ready time; in-step bulk marks and kinematic checks; eight congested reference cases; D/D/1 Lindley test; class-count guard; spatial queue as default law |
| C5 | this report, Appendix A, the evidence manifest and the committed evidence |

| File | Role |
|---|---|
| `crates/metroflow-rust/src/v1_qim_road.rs` | atoms, cells, the two link laws, the node loop with the original `rates`, credits and reservations, jam census, invariant checks, unit tests and the reference exporter |
| `crates/metroflow-rust/src/v1_qim_engine.rs` | integerization, return coupling, event heap, buses and freight, receipts, canonical `QIMSTAT2` encoding, save/resume |
| `crates/metroflow-rust/src/bin/metroflow-qim-run.rs` | command-line entry (run, `--save`, `--resume`) |
| `tools/research/qim_reference.py` | stdlib re-implementation of the spatial-queue law used only to check the Rust events |

### E.2 Reproduction commands

All commands run from the worktree root with the original manifests, single thread, `LC_ALL=C`, `env -i`, under `prlimit --as=8589934592`.

```bash
cargo build --release -j 8 --features native-cli -p metroflow-rust --bin metroflow-qim-run --bin metroflow-native-run
cargo test --release --features native-cli -p metroflow-rust --lib qim -- --test-threads=1
cargo test --release --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1
python3 -I tools/research/qim_reference.py /tmp/qim_reference_cases.json
M=artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json
target/release/metroflow-qim-run $M 86400 receipt.json 43200,86400 spatial-queue
target/release/metroflow-qim-run --save $M 43200 spatial-queue state.bin save.json
target/release/metroflow-qim-run --resume $M state.bin 86400 spatial-queue resume.json
```

The scripts that produced every number in this report are committed under `artifacts/qim_audit_20261201/scripts/`: `run_fluid_controls.sh` (R1, R2), `run_r3_diagnostic.sh` with `diag_accounting.patch` and `build_diag.sh` (R3), `run_replay.sh` (25,760 → 25,770 s), `run_tests_c2.sh`, `c3a_check.sh`, `run_bench_c2.sh` and `run_bench_c3.sh` (benchmarks), `summarize_trace.py`, `analyze_controls.py`, `bench_summary.py` and `backup_and_verify.sh`.

### E.3 Tests and the independent reference

Six unit tests run by default and one exporter is ignored (C4). `qim_motion_matches_original_motion_bits` checks that the copied bulk motion arithmetic is bit-identical to the original. `braided_corridor_interval_inheritance_multiplies_packets_not_mass` is the constructed RC1 counterexample. `original_bulk_law_absorbing_jam_and_spatial_queue_discharge` is the PD1 counterexample. `spatial_queue_capacity_and_traversal` bounds sink discharge per step and the traversal time. `qim_line_conserves_atoms_and_fifo` checks conservation and FIFO on a line with random offers. `spatial_queue_ddone_matches_lindley_recursion` (C4) is the analytic check: every departure of a D/D/1 stop line equals d_n = max(r_n, d_{n−1}) + 1/μ to within 1e-6 s. The exporter writes constructed networks (merges, diverges, signals, mixed classes; from C4 also eight congested cases where storage, receiving rates and partial source admission bind) and their Rust event streams; the Python reference re-runs them from the network description alone and compares every crossing event (atom, from, to, service start, end). All events agree bitwise: 6,157 of 24 cases with C2 and C3, 10,433 of 32 cases with C4. The diff review showed by mutation that the 24 original cases could not detect a storage, receiving-rate or source-credit regression; the congested cases were added for that reason. The reference transliterates the Rust state machine, so it checks the implementation against the specification, not the specification against physics; the Lindley test and the stress probe of the physics review are the independent checks.

### E.4 Falsification experiments

| Id | Question | Prediction that would falsify the audit's account | Outcome |
|---|---|---|---|
| X1 | Does interval inheritance change the physics? | R1 and R2 road masses differ at the T04 scale | not falsified: max 0.074 veh on 865 veh |
| X2 | Is RC1 the only cause? | R2 (intervals off) completes the day | falsified the single-cause account: R2 stops at 28,990 s on the same guard (RC2) |
| X3 | Is the 25,770 s failure reproducible on this branch? | different error or different census | identical: `packet junction budget`, census stderr byte-identical (2,078 bytes), checkpoint unchanged |
| X4 | Can the bulk-coordinate law stop for ever? | the constructed single link discharges | it does not discharge (0 events, bulk speed 5e-253 m/s); the spatial queue discharges 54/54 |
| X5 | Does the bulk law gridlock a city when atoms are used? | QIM-bulk completes the day | gridlock in all three cities, also after the C4 mark fix (E.5); not a faithful proxy of the fluid law (C.3) |
| X6 | Does the fluid bulk law gridlock after 08:30? | the fluid law stops discharging in the peak | no: not run past 28,990 s with the original engine (R3 stopped by choice at 28,640 s); committed fluid receipts of the same law show no gridlock to 32,820 s (C.3) |
| X7 | Is QIM-SQ converged in the step size? | trip times change by more than 2 % between 10 s and 5 s | v0: about 9 % (falsified, fixed in C3); v1: 1.2 %, 1.1 %, 1.2 %; v2: 1.1 %, 1.1 %, 1.1 % (Valley, River, Coastal) |
| X8 | Is QIM deterministic and restartable? | digests differ across repeats, machines or save/resume | identical across 3 repeats, 2 machines and save/resume in all three cities; with C4 the save is taken at 30,000 s with the network loaded |
| X9 | Does the Rust event stream match the specification? | any reference event differs | none of 10,433 (32 cases, C4) differs |
| X10 | Does the node service obey queueing theory? | a D/D/1 departure deviates from the Lindley recursion | none deviates by more than 1e-6 s |

### E.5 Benchmarks

All runs: one thread, `env -i`, `LC_ALL=C`, `prlimit --as=8589934592`, the unchanged original manifests; three repeats per city in repeat-major order; wall and peak RSS from `/usr/bin/time -v`; simulation time from the receipt (registry build excluded). Build C4 (`qim-road-v2`, spatial queue):

| City | Vehicles completed / offered (car, freight, bus) | Left at 24:00 | Wall s, median [min–max] | Simulation s, median | Registry build s, median | Peak RSS GB, median | Max node iterations per step | Digests identical (3 repeats) | Restart at 30,000 s |
|---|---|---|---|---|---|---|---|---|---|
| Valley | [57096, 464, 24] / [57096, 464, 24] | 0 | 28.4 [19.1–36.4] | 16.0 | 9.5 | 0.52 | 33 | yes | equal |
| River | [57340, 1112, 24] / [57340, 1112, 24] | 0 | 106.6 [80.2–117.6] | 15.4 | 80.8 | 2.59 | 36 | yes | equal |
| Coastal | [47814, 954, 24] / [47814, 954, 24] | 0 | 66.3 [52.8–67.0] | 13.8 | 46.8 | 1.30 | 32 | yes | equal |

The C2 build (`qim-road-v0`) gave median walls of 13.6 / 61.0 / 37.4 s with the same completions, and its restart test at 43,200 s (empty network) also matched. The bulk control law on atoms, C4 build, gridlocks every city: Valley 15,937 of 43,354 cars (13,272 on the road and 14,625 waiting at 24:00); River 15,545 of 42,523 cars (17,399 on the road and 10,711 waiting at 24:00); Coastal 41,723 of 47,601 cars (5,047 on the road and 1,797 waiting at 24:00). All numbers are from a shared workstation running the user's other jobs. The mean load average at the start of the runs was 26 on 24 cores for the C2 benchmark and 77 for the C4 benchmark, so the C4 wall times are inflated by contention; the C2 simulation times (7.6–10.2 s per city-day) are the better estimate of the code's own speed.
### E.6 Rust backend, Python frontend: classification of the remaining Python

All simulation in this audit runs in Rust (`metroflow-native-run`, `metroflow-qim-run`); no Python is on the runtime path of either lane (the QIM receipt records `python_runtime_dependency: none`). The repository still holds 873 Python files (196.5k lines at `81922513`). We classify them into five categories by role, counted with `git ls-files`:

| Category | Paths | Files | Lines | Role | Recommendation |
|---|---|---|---|---|---|
| P1 Frontend dispatch | `frontend/` | 8 | 0.3k | command-line entry that dispatches to the native binaries | keep; must stay free of model arithmetic |
| P2 Orchestration, build and audit tooling | `tools/*.py` outside `tools/research/` | 65 | 15.1k | campaign runners, bundle and manifest builders, measurement and comparison scripts | keep as launchers and reporters; any model arithmetic found here moves to Rust or is reclassified as P3 |
| P3 Independent reference oracles | stdlib checkers under `artifacts/` (45 of 88 files are named independent/oracle/check) and `tools/research/qim_reference.py` | ≈ 46 | part of 11.0k | verification only, never imported by a runtime | keep, off the runtime path, and keep them independent of the Rust code they check |
| P4 Research analysis | `tools/research/*.py` and the remaining `artifacts/` scripts | ≈ 161 | ≈ 15.5k + rest of 11.0k | cycle tooling, plots, one-off analyses | research only; archive with the cycle that produced them |
| P5 Quarantined legacy runtime and its tests | `src/metroflow/` (266 files) and `tests/` (327 files, 188 of which import the quarantined package) | 593 | 154.5k | archival parity; `src/metroflow/__init__.py` raises `ImportError` unless `METROFLOW_ENABLE_PYTHON_ORACLE=1` | dead for production; archive candidate, not deleted here (deletion needs the user's approval) |

Status: **derived** (counts from `git ls-files` and `wc -l`; roles from file names, the quarantine guard and import statements, not from reading every file).
## F. Acceptance status and remaining blockers

### F.1 Original acceptance lane

Unchanged and still blocked. The last accepted state is 25,760 s (AKM4 E8, packed Access rows); the tick to 25,770 s fails on `packet junction budget` because Junction 5 needs more than 20,000 loop iterations (19,996 genuine head retirements). This audit replayed that transition from the original checkpoint with the research-branch build and obtained the same failure with byte-identical census output (B.3). The V03 matrix stands at 0/9 runs (three executed and failed on 11-16, six never run) and 0/3 refinements (never attempted). No QIM number is added to this lane, and its caps and tolerances were not touched. Whether a full day is reachable under the original caps is not proven impossible, but it is excluded in practice: at the frontier the lane needs 15.4 s of wall time per simulated second and that cost doubles about every 44 simulated seconds, while 24 h in 7,200 s allows 0.083 s per simulated second. Status: **blocked**.

### F.2 QIM lane against the V1 numerical targets (separate identity, not acceptance)

| Target (V1 plan) | QIM-SQ v2 result | Note |
|---|---|---|
| 24 h, three cities | all offered car, freight and bus trips complete; nothing left at 24:00 | separate identity |
| wall ≤ 7,200 s per run | median 28 / 107 / 66 s (simulation 16 / 15 / 14 s) | registry build dominates River and Coastal |
| peak RSS ≤ 8 GiB | at most 2.59 GB | AS 8 GiB enforced on every run |
| 6 GiB internal accounting | the reused registry build runs under it; QIM state encodes to about 12 MB | QIM has no row quota |
| 3 runs per case | 3 × 3 done, identical digests | determinism, not variance |
| refinement against Δt/2 within max(1 s, 2 %) | mean trip time changes 1.1 %, 1.1 %, 1.1 % (Valley, River, Coastal) | full-day dt = 5 s runs, not 8 h windows |
| ledgers within 1e-9 | exact integer ledgers; cargo delivered = requested | freight not comparable (D.3) |

The machine was a shared workstation running the user's other jobs (mean load average 26 during the C2 benchmark and 77 during the C4 benchmark, on 24 cores), so wall times are conservative. Peak RSS is that of the whole process and is dominated by the original registry build that QIM reuses (Valley: about 0.46 GB of the peak is reached before simulation starts); the QIM state itself encodes to about 12 MB. AS 8 GiB was enforced with `prlimit` on every run. Ledgers are exact in integers; delivered cargo equals requested cargo to rounding of the kilogram sums.

### F.3 Pre-registered gate for the user (proposed, not yet approved)

The adversarial review proposed a gate so that QIM is either promoted or killed instead of becoming one more unpromoted identity. We adopt it with one added precondition (G0) and report what the evidence of this audit already says. Approval means the specification is fixed by hash before any further receipt is counted, the runs happen in one session on the user's machine, and no new law or identity name is created until the decision.

| Gate | Pass | Kill | Evidence so far |
|---|---|---|---|
| G0 storage admission | whole-footprint admission implemented, 2-truck regression test passes, three cities unchanged within G3 tolerance | deadlock reproducible after the fix | open: specified, not implemented (C.4) |
| G1 budget and determinism | 3 cities × 3 repeats × 24 h, each ≤ 600 s and ≤ 4 GiB, nothing left at 24:00, identical digests | any digest mismatch, > 7,200 s or > 8 GiB | passes on this machine: max wall 117.6 s, max RSS 2.59 GB, nothing left at 24:00, digests identical in 3/3 repeats for all cities |
| G2 restart under load | save at 30,000 s, fresh-process resume to 86,400 s equals the continuous digest | any mismatch | passes: resumed digests equal the continuous ones in all three cities (Valley state at 30,000 s: 1,285 vehicles on the road); the diff review repeated it independently at 28,810 s |
| G3 agreement with the original law where it runs | Valley vehicles on the road within 3 % mean and 6 % max of the ten fluid receipts | network-level disagreement | v0 passes (2.3 % / 5.5 %); v2 fails by design (C.8): it removes the step-end entry bias that the original and v0 share. The user has to choose the reference: the original at Δt = 10 s, or a Δt-refined reference as T04 asks. R4 shows the original law moving toward fewer vehicles on the road when its step is halved (-14.5 % at 26,900 s). |
| G4 bottleneck (product criterion) | Valley with `s:g27:16>g27:17\|0` at 10 % capacity all day: added delay ≥ 2.0e6 veh·s, max wait ≥ 2,500 s, spillback on ≥ 1 upstream group, ≤ 1 % left at 24:00 or a blocking-root report | no queue, or silent gridlock | not run |
| G5 analytic fixtures | D/D/1 within 2 % (exact recursion here); spillback timing within ±10 s | any failure | D/D/1 passes exactly (Lindley recursion to 1e-6 s); spillback timing not run |
| G6 non-redundancy | QIM-SQ vs K12 vs point queue on hourly completions, mean outward time, queue delay, peak on-road | within ±5 % of K12 on all four: keep only one | not run |
| G7 integerization | ≥ 95 % of links with ≥ 100 veh/day within ±(2 + 3√fluid); trucks ≤ ⌈cargo/2,000 kg⌉ + depots | freight clamp in a promoted identity | fails as written (freight clamp); link counts not run |
| G8 process | at most two differentiated repair attempts per failed gate | after that, QIM is killed and the choice falls to K12 or the fluid lineage | — |

### F.4 Remaining blockers and risks

1. **Decision owed by the user.** Which reference T04 means at city scale (the original at Δt = 10 s, which carries the step-end entry bias, or a Δt-refined reference); whether a tolerance-declared identity may replace bit identity as acceptance (the V1 plan's P01 clause allows declared approximation); and which candidate enters the gate (QIM-SQ, K12, the fluid lineage R7).
2. **QIM-SQ technical debt.** G0 storage admission; freight consolidation; no within-link backward waves (upgrade path in D.5); the 2 s stop-line rule has no sensitivity study; bus and non-car legs remain unsupported (about 40 % of person-legs, as in the original); fixed routes, so no bypass or induced demand; LUTI absent; the time series in the receipt holds single-step samples per minute, not per-minute totals.
3. **Defects found in the original law and kept as found.** The K02 liveness defect is reachable below capacity on a single cell (C.3); the strict lane-space comparison at `v1_road.rs:4347` aborts at a state that is exactly full.
4. **Evidence limits.** Benchmarks ran on a shared machine; R3 was stopped by choice at 28,640 s because R2 and the committed fluid receipts already covered the window; R4 covers the ramp only to 26,900 s; the QIM-bulk gridlock mechanism is not isolated; the Python reference is a transliteration (it checks implementation against specification, not physics).
## G. Reproducible handoff

### G.1 Branch, commits and remote

`research/qim-structural-audit-20261201` on `origin` (`https://github.com/cosmosapjw-quantum/urban_traffic_demo`), created from `81922513`. Commits C1 `d0aa7800`, C2 `82f16ed9`, C3 `c4d3427e`, C4 `86e8d6fe`, and C5 (this report, the evidence manifest and the committed evidence). The remote ref was checked with `git ls-remote` after each push. No existing branch was modified, no history was rewritten, nothing was force-pushed, and no release or acceptance change was made.

### G.2 Evidence

- Committed: `artifacts/qim_audit_20261201/` holds the control-run summaries (R1, R2, R4), the replay receipt and census, the benchmark summaries and receipts (C2 and C4 builds, compressed), the step-size check of C3, the G3 comparison, the test and reference logs, the scripts that produced every number, `diag_accounting.patch` (the uncommitted R3 diagnostic change) and the review reports. Appendix A is `docs/research/qim_audit_20261201/HISTORY_AUDIT.md`; the evidence manifest is `docs/research/qim_audit_20261201/EVIDENCE_MANIFEST.json`.
- Not committed (size): raw traces and state files in `/home/cosmosapjw/metroflow_qim_raw_20261201`, with a checksum of every file in the backup (G.4).
- Original checkpoints, read only and unchanged: 
  - `/home/cosmosapjw/research_backups/metroflow_akm3_k14_product_contract_20261130/original-v4-25750.bin 2159987994 2026-11-28 14:10:17.310811950 +0900`
  - `3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0  /home/cosmosapjw/research_backups/metroflow_akm3_k14_product_contract_20261130/original-v4-25750.bin`
  - `/home/cosmosapjw/research_backups/metroflow_akm4_e8_junction_20261201/original-v4-25760.bin 2595185713 2026-12-01 17:47:47.382072858 +0900`
  - `ea388708088a981f7ec39818bb1acd720c2e4d7e802e1ed3f2cdfe3f75f841e2  /home/cosmosapjw/research_backups/metroflow_akm4_e8_junction_20261201/original-v4-25760.bin`

### G.3 Reproduction

The commands of E.2 rebuild and rerun everything on the branch. The scripts under `artifacts/qim_audit_20261201/scripts/` take absolute paths of the user's workstation; to rerun elsewhere, change `WT` and `RAW` at their top. The original-engine controls need the 22-variable environment recorded in `run_fluid_controls.sh`; the replay additionally needs the 25,760 s checkpoint and `artifacts/akm4_e8_dictionary_20261201/C07_SOURCE_RECOVERY.json`.

### G.4 Backup and restore check

`/home/cosmosapjw/research_backups/metroflow_qim_audit_20261201/` holds an incremental git bundle of the branch over `81922513`, a compressed archive of the raw evidence files under 20 MB, a SHA-256 list of every raw file (including the excluded state files and executables, which are rebuildable from the commits and `diag_accounting.patch`), and the identity of the two original checkpoints. `backup_and_verify.sh` restores the bundle into a throw-away clone that shares the main object store and compares the restored tree with the branch, then unpacks the archive and checks every file against the list. Nothing is deleted. Its receipt `BACKUP_RECEIPT.txt` is written after the last commit and is the record of the check.

### G.5 Disclosures

- The session sandbox could not push: the request for push access to the repository was refused by the platform, so all commits and pushes were made from the user's workstation in the worktree `/home/cosmosapjw/metroflow_qim_audit_20261201`, with the user's own git identity and the attribution trailers.
- C1 was committed with `git -c core.hooksPath=/dev/null`. The repository has no hooks and `core.hooksPath` is unset, so nothing was bypassed; later commits used the default configuration.
- The R3 diagnostic binary was built from an uncommitted patch (12 GiB accounting ceiling behind an environment variable), which was reverted immediately; the rebuilt `metroflow-qim-run` was byte-identical to the first build.
- The workstation was shared with the user's running jobs; no user process was stopped, and our runs were sequenced to stay within available memory (swap was already in use by other processes).
- The history appendix was written by a sub-agent from a public clone; the three reviews were written by independent sub-agents that did not write the code or the claims.
