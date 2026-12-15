# AUDIT A — MetroFlow scientific report vs. its stored evidence

- Target: `docs/research/metroflow_scientific_report.md` (791 lines, dated 2026-12-06) at commit `51d03e51`
  (`/home/cosmosapjw/metroflow_q05_replay_20261205`).
- Evidence read: `results/A01..A12`, `results/presentation_audit_20261206/`, `docs/adaptive_routing/*.md`,
  `docs/qim/RESEARCH_SSOT_KO.md`, `artifacts/q05_integration_20261205/`, raw A11 campaign under
  `/home/cosmosapjw/metroflow_city_morphology_raw_20261207/a11_evidence/`, measured binary
  `a11_bin/metroflow-qim-run` (sha256 `43e5ec9d…6d2f`, verified).
- Audit date: 2026-12-07. Nothing in the repository or evidence directories was modified. All audit scratch
  (scripts, logs, ten audit runs) is under `/tmp/rv_report/`.
- Role: adversarial referee. A claim is credited only where it was recomputed or re-run here.

## 0. What was done

1. Independent Python (standard library) recomputation of every table number in "수치 실험" and "연구 재현 자료"
   and of the abstract from the raw per-cell `trips.csv` / `day.json` / `stdout` frames
   (`/tmp/rv_report/recompute.py`, `onset.py`, `onset2.py`, `frames.py`, `curves.py`).
2. Code reading at HEAD of `crates/metroflow-rust/src/v1_qim_{engine,road,route,stream,adaptive_*}.rs`,
   `adaptive_policy.rs`, `v1_road.rs` (Motion), `qim_luti.rs`, and the two readout binaries in
   `crates/metroflow-control/src/bin/`. `git diff --stat c38a8727 51d03e51 -- crates/` shows that none of the
   engine/road/route/adaptive files changed between the commit that built the measured binary (`c38a8727`,
   `results/A11/binary_binding.json`) and HEAD; only `v1_qim_stream.rs` (class observer) and new readout bins did.
3. Ten audit runs with the measured binary (single thread, `nice -n 10`, <= 4 concurrent, longest 397 s wall),
   launcher `/tmp/rv_report/launch.sh`, outputs under `/tmp/rv_report/runs/`. The only input edit is a copy of the
   baseline manifest with `static.windows` emptied and the two identity seals recomputed
   (`/tmp/rv_report/ryujson.py` reproduces the original manifest/mm bytes and seals exactly before the edit;
   `/tmp/rv_report/mk_nowin.py`).

## 1. Decisive regime experiment (audit runs)

Same city, same calendar (`calendar_content_sha256 c786d445…`), same measured binary `43e5ec9d…`.
"window" = `static.windows = [[44, 21600, 86400, 0.1]]`, i.e. capacity x0.1 from 06:00 to 24:00 on link 44 =
`s:g10:22>g10:23|0`, the two-lane arterial link (1.1 veh/s -> 0.11 veh/s) immediately downstream of the west river bridge
`b:g10:20>g10:22|0` (one of only two bridges, `g10` and `g34`).

| run (dir under /tmp/rv_report/runs) | window | law | horizon | persons completed / 121,198 | outward cars completed / 46,357 | outward mean / p95 (s) | max on road | on road + pending at end |
|---|---|---|---|---:|---:|---:|---:|---:|
| stored A11_M_H0_B0 | yes | A11 B0 (adaptive=finite, enroute=off) | 86,400 | 36,566 | 25,575 | 1000.78 / 3780.30 (completed only) | 18,893 | 18,891 + 26,372 |
| stored A11_M_H0_B2 | yes | A11 B2 (adaptive=finite, enroute=on) | 86,400 | 23,010 | 15,926 | 603.72 / 1301.06 (completed only) | 20,293 | 20,291 + 25,978 |
| `q05law_win_86400` | yes | legacy Q05 law (`routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off`) | 86,400 | **120,836** | **46,357** | 677.58 / 1247.59 | 2,373 | 0 + 0 |
| `b0_nowin_86400` | **no** | A11 B0 | 86,400 | **120,836** | **46,357** | 653.41 / 1164.74 | 2,466 | 0 + 0 |
| `b2_nowin_86400` | **no** | A11 B2 | 86,400 | **120,836** | **46,357** | 648.27 / 1141.72 | 2,399 | 0 + 0 |
| `b0_noswitch_win_43200` | yes | A11 B0 with `route_abs=1e9` (no route switch possible) | 43,200 | 34,300 (at 12:00) | 26,031 (at 12:00) | 1054.42 / 4677.01 (completed only) | 10,405 | 10,314 + 10,099 |

- `q05law_win_86400/trips.csv` sha256 = `8ec8494d8405660f27fe9418e12ab215542a746f3a41bdca083f603a28cf9024`, identical to
  `complete_trip_csv_sha256` of the Q05 gate (`artifacts/q05_integration_20261205/native_validation.json`). The measured
  A11 binary therefore reproduces the Q05 gate byte for byte on the A11 inputs when given the Q05 law.
- The A11 inputs ARE the Q05 inputs: `inputs/baseline/manifest.json` sha256 `94447057…465b`, `mm.json` `94b76941…0e56`,
  `inputs/detour/manifest.json` `c2d64c14…5306` are the hashes listed as `consumed_files` in the Q05 gate, and
  `metroflow-adaptive-refine-input.rs:11-25` hard-codes them as "the exact Q05 bytes". The capacity window, the
  initial speed 0 (`classes[k][11] = 0.0`), demand, mode shares (car 0.9697, transit 0.0279, non-motorised 0.0025),
  bus service (6 lines, 810 runs) are therefore identical in Q05 and A11. The ONLY difference is the law string:
  Q05 `…routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off`
  vs A11 `…routing=dynamic;enroute={off|on};adaptive={finite|instant|frozen};activity_tau={120|0};activity_kappa=1;info_latency=60`.
- What `adaptive=` changes in code: (i) information: delays are used only on the current link and links within two
  legal turns (`v1_qim_adaptive_route.rs:62-76,92-98,294-297`), released 60 s late (`:182-192`); the legacy law uses
  network-wide delays in a time-dependent search (`v1_qim_route.rs:720-746`); (ii) every departing car is evaluated
  (`v1_qim_adaptive_route.rs:280-289`), with gate `max(60,0.15 T_o)(1+kappa(1-a))` and `a=0` at departure;
  (iii) link traversal carries the exit speed across the stop line (`v1_qim_road.rs:1229-1234,1907-1916`) instead
  of the legacy "free speed unless waited > 2 s" mark (`:1246-1248`).
- Paired B2-B0 difference over all 46,357 outward trips without the window (no censoring): mean -5.15 s,
  median 0.00 s, 10,122 trips differ at all. With the window the report quotes +11,038.35 s.

Conclusion: the collapse needs BOTH the declared capacity window AND the new local-information law. With the window
and the legacy law the day clears; with the new law and no window the day clears; with both, every arm (and a
no-switching control) ends in an absorbing gridlock. No A11-law run without the window exists anywhere in the
repository or the raw evidence (all 16 A11 processes, the two class replays and the A10/A08 fixtures were checked);
the two no-window runs above were made for this audit.

## 2. Regime of the eight A11 cells: onset and nature of the collapse

Sources: per-cell `day.json` (`hourly`, `series_per_minute`), `trips.csv`, `stdout` frames (= `results/A11/timeseries.jsonl`),
class replay `results/presentation_audit_20261206/visual/*_class_stock.json.gz`. Scripts: `onset.py`, `onset2.py`,
`series.py`, `frames.py`, `gridlock.py`.

Outward releases are identical in all cells: 15,573 (07-08 h), 18,961 (08-09 h), 11,823 (10-11 h).

Outward door-to-door completions per clock hour (07,08,09,10,11 h; zero in every later hour of every cell):

| cell | 07 h | 08 h | 09 h | 10 h | 11 h | last outward completion (s) | last car road exit (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| H0 B0 | 10,563 | 9,907 | 1,946 | 2,749 | 410 | 41,125 | 68,700 |
| H0 B1 | 10,578 | 4,278 | 162 | 580 | 75 | 40,311 | 68,700 |
| H0 B2 | 10,779 | 4,376 | 161 | 546 | 64 | 40,188 | 68,700 |
| H0 B3 | 10,921 | 5,584 | 151 | 487 | 63 | 40,188 | 68,700 |
| H1 B0 | 10,617 | 10,028 | 1,953 | 2,589 | 536 | 41,420 | 68,700 |
| H1 B1 | 11,690 | 12,327 | 891 | 948 | 94 | 40,318 | 69,011 |
| H1 B2 | 11,687 | 12,099 | 710 | 882 | 97 | 40,318 | 69,011 |
| H1 B3 | 11,701 | 10,085 | 384 | 861 | 95 | 40,318 | 68,700 |

Car road exits per 10 minutes from 07:00 (H0 B2): 830 2261 2063 2221 2030 1649 1289 1203 740 423 284 222 100 1 0 0 0 0 | 60 110 101 100 100 95 44 0 …
(H1 B2: … 907 443 40 0 0 0 0 | 107 202 175 …). In both B2 cells NOT ONE car leaves the road between 09:20 and 10:00
while 12,800 (H0) / 8,590 (H1) cars are on it. The exits after 10:00 are the 10-11 h departures on still-free links.
In the B0 cells the 10-minute exit count falls below 10 % of its peak from 09:10 and never recovers.

`hourly` rows of `day.json` (admissions / sinks / link-to-link transfers), H0 B2: 07 h 16,107/12,365/197,473; 08 h 13,561/4,842/87,420;
09 h 729/399/2,797; 12 h 186/168/168; 20 h 152/138/126; 22 h 0/0/0; 23 h 0/0/0. H0 B0: 08 h 15,705/11,135/170,693; 09 h 2,102/2,449/30,252;
11 h 984/507/8,439; 12 h 204/180/173; 22 h 0/0/0; 23 h 0/0/0. From 22:00 to 24:00 there is no admission, no transfer and no exit anywhere
in any of the four cells inspected (H0/H1 x B0/B2); after 12:00 the only exits are bus legs (96-168 per hour until the last run ends at 21:55) and return cars generated by the morning's completed trips (at most 694 exits in the 17 h hour of H0 B2; last car exit 19:05-19:10).

On-road / pending stock (H0 B2): 08:00 3,756/229; 09:00 12,475/5,994; 09:30 12,796/6,525; 10:00 12,805/6,531; 12:00 16,502/14,117; 24:00 20,291/25,978.
(H0 B0): 09:00 8,181/4,633; 09:30 7,826/4,645; 10:00 7,834/4,304; 12:00 12,655/8,225; 24:00 18,891/26,372.
Under the legacy law on the same inputs the on-road stock never exceeds 2,373.

Which links fill first (frame at 07:30, >= 90 % of storage at 5 m per car): the throttled bridge `b:g10:20>g10:22|0`
(110 of 116 car places; in 295, out 185 in 30 min = the 0.11 veh/s the window allows) and its approach chain
`s:g10:16>g10:17|0`, `s:g10:17>g10:18|0`, `s:g10:18>g10:19|0`, `s:g10:19>g10:20|0` plus the row-18 arterial links feeding
`g10:18` (`s:g8:18>g9:18|0`, `s:g9:16>g9:17|0`, `s:g11:18>g12:18|1` … `s:g14:18>g15:18|1`): 14 links at 07:30, 36-39 at 08:00,
128 (B0) / 217 (B2) at 09:00, 345 (B0) / 382 (B2) at 24:00. Link 44 itself never queues (occupancy 0-2): it is the meter.
In H0 B2 the bridge is EMPTY again from 08:30 (occupancy 0, cumulative out 554 -> 580 by 10:00): the lock-up is upstream of the bottleneck.

Nature of the end state (H0 B2 and H1 B2 at 24:00, exact class footprints 5/10/12 m): 587 (550) occupied links, 389 (357) with
< 5 m free; 585 (549) of the occupied links have at least one successor with < 5 m free; no occupied link has all successors
with >= 12 m free; 389 of 389 (355 of 357) full links survive iterative removal of full links without a full successor,
i.e. the full links form closed blocking cycles. This is the "physical-gridlock" end state that the engine's own ring tests
admit (`v1_qim_road.rs:3232`), not a detectable reservation or service defect. It is absorbing: the model has no mechanism that
resolves it, so every statistic taken after ~09:20 measures how many vehicles were trapped, not how fast traffic moves.

Classification asked for in the brief: (a) declared intervention - necessary (no-window runs clear); (b) new routing/information law -
necessary (legacy law clears with the window; the new law's departure re-evaluation gives 25,575 outward completions against 26,031
for no route switching at all, i.e. it does not use the alternative crossing); (c) code defect - not found (necessary-condition test
above passes); the state is a model artefact in the sense that total, permanent standstill of 20,000 vehicles for 13+ hours has no
resolution rule. Verdict: (a) x (b), ending in an absorbing model gridlock.

What the report tells the reader: one sentence that a window of factor 0.1 from 06:00 to 24:00 is applied to "one link" (report line 60);
the 24:00 stock table at the very end (report lines 778-785); completion counts in the first results table; a generic remark that finite
storage does not prove absence of permanent deadlock (report line 265). What it omits: that the link is the exit of one of two river bridges;
that the added H1 bridge is a bypass of exactly that link; that every arm is in total gridlock from about 09:20 and that no outward
car completes after 11:30 in any arm; that the legacy law completes 120,836 of 121,198 journeys on the same inputs (stated in
`docs/qim/RESEARCH_SSOT_KO.md:47`, not in the report); that without the window the policies differ by 5 s; that B0 is not a neutral
baseline but already 84,270 person journeys worse than the pre-existing law.

## 3. Recomputation of the reported numbers (item 1)

Method: `recompute.py` parses each cell's `trips.csv` (outward cars = first 46,357 car rows, as in
`metroflow-adaptive-contrast.rs:139,184-187,208`), percentile = element `round(p(n-1))` of the sorted sample (same rule as
the producer); persons/vehicles/cargo from `day.json`. Output: `/tmp/rv_report/recompute_cells.json`, `recompute_pairs.json`.

### 3.1 Table "전일 도시 결과" (report lines 646-655) - all 40 entries reproduce

| cell | outward completed | mean (s) | p95 (s) | persons completed | en-route switch events |
|---|---:|---:|---:|---:|---:|
| H0 B0 | 25,575 | 1000.78 | 3780.30 | 36,566 | 0 |
| H0 B1 | 15,673 | 601.94 | 1342.13 | 22,644 | 1,530 |
| H0 B2 | 15,926 | 603.72 | 1301.06 | 23,010 | 1,792 |
| H0 B3 | 17,206 | 656.91 | 1659.92 | 24,764 | 2,838 |
| H1 B0 | 25,723 | 1043.47 | 4183.85 | 36,684 | 0 |
| H1 B1 | 25,950 | 743.78 | 1926.99 | 36,800 | 6,883 |
| H1 B2 | 25,475 | 748.98 | 1949.21 | 35,798 | 6,937 |
| H1 B3 | 23,126 | 681.04 | 1708.25 | 32,776 | 3,122 |

Text below the table: 397.06 s, 2,479.24 s, +13,556 unfinished; -294.50 s, -2,234.65 s, +886: reproduced.

Denominators that differ inside this one table (only the first two are stated in the report):
- column 3: 46,357 outward car trips; columns 4-5: the completed subset, a different set in every row (15,673 to 25,950);
- column 6: 121,198 person journeys = car 115,892 + internal 1,632 + multimodal 3,674, both directions. Return legs exist only after
  the outward leg completed, so most of the "unfinished" returns were never created (`person_unreleased_total` 39,374 in H0 B2).
  1,632 internal journeys never touch a road and 158 walk/bike journeys do not interact with traffic: 1,790 completions are
  identical in all eight rows by construction. Car person journeys completed: 20,754 of 115,892 (H0 B2), 34,000 (H0 B0);
- column 7: switch EVENTS over all car trips including returns (H0 B2: 1,792 events on 1,485 trips, 1,788 of them on outward trips;
  car trips created 62,283) - neither "trips switched" nor restricted to the 46,357 population. Not defined in the report.
- not in the table at all: route switches AT DEPARTURE, 27,155 to 29,791 per cell (40-47 % of the departing cars evaluated), against
  0 to 6,937 en-route events. B0 ("출발 재평가") alone re-routes 29,791 (H0) / 29,752 (H1) trips at departure. Without the window the same law
  switches 111 (B0) / 101 (B2) of 91,858 departures; the legacy law with the window switches 8,142 of 92,714.

### 3.2 Table of all-trip same-day differences (report lines 661-668) - all 24 entries reproduce

| pair (B2 minus control) | restricted-mean difference (s) | control only / B2 only / both exited |
|---|---:|---|
| H0 B0 | +11,038.35 | 10,981 / 1,332 / 14,594 |
| H0 B1 | -328.24 | 715 / 968 / 14,958 |
| H0 B3 | +1,570.11 | 1,693 / 413 / 15,513 |
| H1 B0 | -254.95 | 5,633 / 5,385 / 20,090 |
| H1 B1 | +548.85 | 1,206 / 731 / 24,744 |
| H1 B3 | -2,783.94 | 529 / 2,878 / 22,597 |

Road-exit status and door-to-door completion status coincide for every outward trip of every cell
(`out_exit_notcomplete = 0`), so the mixed definitions the report warns about (line 670) make no numerical difference.
"약 3.07시간" = 11,038.35/3600 = 3.066 h; "약 4.25분" = 254.95/60 = 4.249 min: reproduced.

### 3.3 Table "다중 교통수단 장부의 해석" (report lines 676-688) - all 22 entries reproduce (H0 B2 / H1 B2)

car trips created 62,283 / 71,832; car road exits 16,617 / 26,651; bus legs offered 6,160 / 7,072, ended 5,577 / 6,522;
freight legs offered 28 / 34, ended 8 / 14; transit requested 3,398 / 3,398, completed 466 / 759; walk 78 / 78; bike 80 / 80;
cargo 2.625 / 9.120 kg.
Unstated in the table: "car trips created" = 46,357 outward + returns created on completion (15,926 / 25,475), so the first row is
itself an outcome; walk requested 112 (34 unreachable, `no_legal_path`), bike requested 164 (84 unreachable), transit 244
unreachable (`no_stop_within_access`); cargo denominator 998.825 kg (0.26 % / 0.91 % delivered); planned bus runs 810, completed
227 / 260 (`product.bus.vehicle_runs_completed`); 20 of 20 trucks still on the road at 24:00 (`freight.trucks_completed = 0`).
The A11 `persons` array lists bus = 0 because the legacy bus ledger is unused; the 3,398 transit journeys sit in the column
named `unsupported_outward_tree` (3,674 = 3,398 + 112 + 164). The report's 3,398 is traceable to
`day.json: multimodal.by_mode.transit.requested`, but the mapping is nowhere explained and the evidence label is wrong.

### 3.4 Other numbers

| report statement | source checked | result |
|---|---|---|
| 103,000 residents, 245 blocks, 234 gates, land-use table (133/85/14/2/11; 45,536/57,464; 2,537/29,389/7,709/365; 40,000 jobs) | `inputs/base_city.json` | reproduced (green+buffer = 6 open_space + 5 buffer) |
| 1,586 links, 3,314 turns; bridge 290.432 m, 8.118 m/s, 0.45 veh/s, 290.432 m, 4 turns | manifests, `mdiff.py` | reproduced |
| class table (10 m/s, 2 s, 2 m/s2, 4 m/s2, 5/10/12 m), entry speed 0 | `static.classes` | reproduced |
| 125 m, 64 x 64 terrain; area 5,000-180,000 m2, 2A/P >= 20 m, slope <= 0.12 | `base_city.json`, `atlas_zoning.rs:233-236`, `network.py:234,244` | reproduced |
| work 40,000, school 5,150, service 15,450; 121,200 and 1,000 kg; 121,198; 46,357; 57,946 | `calendar.targets`, `calendar_totals_fluid`, `integerization` | reproduced |
| 6 lines, 810 runs, 16,200 connections, capacity 60, 300/600 s headway, 900 s access, 300 s transfer, dwell 10+2.5b+1.5a | `mm.json` | reproduced |
| walk 1.4/(1+3g), bike 4.5/(1+8g), 1,500 m | `mm.json: rules` | reproduced |
| freight 998.825 kg, 464 consignments, 2 waves, 20 tours, 394 stops; 20 stops / 2,000 kg caps | `day.json: freight.plan`, run spec | reproduced |
| T_u = 60 s, latency 60 s, tau_a = 120 s, kappa = 1, 60 s / 0.15, 300 s, 32, 2 | `v1_qim_adaptive_information.rs:41-44,346-351`, `v1_qim_route.rs:47`, `adaptive_policy.rs:26` | reproduced |
| refinement: 17,280 / 34,560 / 69,120 intervals; byte-identical trip CSV | sha256 of the six `trips.csv` (`7dc19149…` x3, `b575cd1d…` x3) | reproduced |
| restart at 43,200 s gives the same final state | `verified.json` state hashes (`d85d6775…`, `03031516…`) | reproduced |
| 14 day runs + 2 restarts; 1,581.72 s; 679,612,416 B (648.13 MiB); 19,352.81 s | `run_manifest.json` (16 process receipts) | reproduced |
| eligible blocks 118 vs 13; both 12; lost 106; gained 1 | `slow_feedback.json` | reproduced (see M5 for the denominator) |
| 76,128 + 76,176 = 152,304 link-frames | 1,586 x 48, 1,587 x 48 | reproduced |
| 24:00 class table (19,917/20/354/25,749/0/229; 19,008/20/310/26,173/0/240) | class replay final frame; class totals = offered - exited in `trips.csv` | reproduced |
| A09: 71.80, 19.01, 11.26, 8.31, 5.53 ms; 12.99, 10.96, 2.38; 20 warm-ups + 60 measurements | `results/A09/benchmark.jsonl` medians of 3 | reproduced |
| A10: 158 runs, 5 restarts, 0 vs 3 switches at tau = 600 s | `results/A10/readout.json` | reproduced (see M3) |
| A05: 277.100038 s, 300/360 s, 382.9 s, 405 s, 30 s vs 180.494 s | `results/A05/feedback_witness.json` | reproduced |
| split passage 10.288914049385017 s, exit 5 m/s, 1.426 s, 30 m vs 6.2 m rank flip | `v1_qim_adaptive_passage.rs:66-84` (test constants) | consistent (see m3) |
| binary sha256 `43e5ec9d…` and `a71e8839…` | `a11_bin`, `class_replay/*/launch.json` | reproduced |

No reported table number failed to reproduce. Numbers that cannot be traced to stored evidence: none found.

## 4. The headline estimand (item 3)

Definition in the readout code (`metroflow-adaptive-contrast.rs:45-54,68,258-260`): for each of the 46,357 outward car trips,
accrued = `bounded_end(complete) - release`, with `bounded_end(t) = t` if `0 <= t <= 86400` and finite, else 86,400. A trip that
never completed, including one that was never admitted to its first link and physically never left its origin, contributes
`86400 - release` (50,400 to 61,200 s). The policy difference is the mean of `bounded_end(B2) - bounded_end(control)`.
Censored share: 44.8 % (H0 B0), 65.6 % (H0 B2), 44.5 % (H1 B0), 45.0 % (H1 B2).

### 4.1 The +11,038 s is the completion deficit multiplied by the clock

Restricted-mean difference B2 - B0 recomputed for earlier horizons H' (trips released by H'), `recompute_pairs.json`:

| H' | 08:00 | 09:00 | 10:00 | 12:00 | 14:00 | 16:00 | 18:00 | 20:00 | 22:00 | 24:00 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| H0 (s) | -20.9 | +203.1 | +894.6 | +2,046.5 | +3,545.1 | +5,043.8 | +6,542.4 | +8,041.1 | +9,539.7 | +11,038.4 |
| H1 (s) | -66.6 | -316.8 | -557.4 | -486.1 | -447.5 | -409.0 | -370.5 | -332.0 | -293.5 | -255.0 |

After 12:00 both rows are exactly linear: slope 749.3 s per hour on H0 = 3600 x (25,575 - 15,926)/46,357, and +19.26 s per hour on
H1 = 3600 x (25,723 - 25,475)/46,357, because no outward trip completes after 11:30 in any arm. Hence
`T_H(B2) - T_H(B0) = 2,046.5 s + 0.20815 x (H - 43,200 s)` on H0: "3.07 hours" is 0.208 x 12 h plus what had accumulated by noon.
The figure is a function of the arbitrary closing time; it restates "20.8 % more of the outward cars never arrive".
It is not a travel time and, with a deadlocked network, it has no finite limit.

### 4.2 Sign under other censoring conventions

Unfinished trips charged `86400 - release + P`:

| pair | P = 0 | P = 3,600 s | P = 86,400 s |
|---|---:|---:|---:|
| H0 B2 - B0 | +11,038.4 | +11,787.7 | +29,022.1 |
| H1 B2 - B0 | -254.95 | -235.69 | **+207.27** |
| H0 B2 - B1 | -328.2 | -347.9 | -799.8 |
| H1 B2 - B1 | +548.9 | +585.7 | +1,434.2 |
| H0 B2 - B3 | +1,570.1 | +1,669.5 | +3,955.8 |
| H1 B2 - B3 | -2,783.9 | -2,966.4 | -7,162.0 |

The H1 B2 - B0 sign reverses once an unfinished trip is charged more than about 47,700 s (13.2 h) beyond midnight, or equivalently
for any horizon later than about 37.2 h if the frozen state persists (it must: nothing moves after 22:00). The H0 sign is stable for
every horizon from 09:00 on and every P >= 0. By completion counts B2 < B0 on BOTH networks (15,926 < 25,575; 25,475 < 25,723), and by
persons completed likewise (23,010 < 36,566; 35,798 < 36,684).

### 4.3 Full-population completion-time distributions (no censoring convention needed)

Share of the 46,357 outward trips completed within t of release (`curves.py`):

| cell | 10 min | 15 min | 20 min | 30 min | 45 min | 1 h | 2 h | 4 h | ever | q25 (s) | median (s) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| H0 B0 | .285 | .449 | .487 | .502 | .515 | .523 | .540 | .552 | .552 | 556 | 1,689 |
| H0 B1 | .212 | .301 | .318 | .329 | .335 | .338 | .338 | .338 | .338 | 687 | undefined |
| H0 B2 | .214 | .305 | .324 | .335 | .340 | .343 | .344 | .344 | .344 | 680 | undefined |
| H0 B3 | .223 | .320 | .342 | .355 | .365 | .369 | .371 | .371 | .371 | 658 | undefined |
| H1 B0 | .285 | .447 | .486 | .502 | .515 | .524 | .541 | .555 | .555 | 556 | 1,714 |
| H1 B1 | .280 | .438 | .490 | .527 | .551 | .558 | .560 | .560 | .560 | 560 | 1,314 |
| H1 B2 | .274 | .429 | .479 | .516 | .540 | .548 | .550 | .550 | .550 | 567 | 1,491 |
| H1 B3 | .271 | .415 | .454 | .477 | .494 | .498 | .499 | .499 | .499 | 571 | undefined |

- H0: `F_B2(t) - F_B0(t) < 0` at every t (from -0.007 at 5 min to -0.208). B0 first-order dominates B2. The 397 s fall of the
  completed-sample mean coexists with FEWER trips completed within every duration; it is pure selection (the report says so, correctly).
- H1: the two distribution functions cross twice (B2 lower up to 20 min, higher from 25 min to 2 h, lower again from 3 h and in
  ultimate completion). Neither policy dominates; any scalar summary takes the sign of its weighting. "The sign changes with the
  network" is therefore a statement about the summary chosen, not about the policies.
- Matched trips that completed under both policies: H0 n = 14,594, mean road-time difference -189.93 s, median 0, 10,418 identical
  (`refinement_readout.json: H0_B0_5_to_B2_5`); H1 n = 20,090, mean -381.37 s, median 0. This third estimand is in the stored evidence
  and is not reported.

### 4.4 One realization, deterministic policies, and sensitivity to a one-second parameter change

`results/A11/run_manifest.json` marks the registered seed replicates `A11_M_H{0,1}_B2_PS{11,23}_DT5` as
`NOT_APPLICABLE: registered deterministic policy consumes no draw`; `seed_consumed: false` in every `day.json`. There is one demand
realization and one trajectory per arm; no dispersion can be attached to any difference.

Audit runs on H1 (window present, measured binary, to 12:00; outward completions are final by 11:30 in every stored cell, and the
frozen-state extrapolation reproduces the stored -254.95 s exactly), `perturb.py`:

| arms | outward completions B0 / B2 | B2 - B0 completions | restricted mean B2 - B0 at 12 h (s) | extrapolated to 24 h (s) |
|---|---|---:|---:|---:|
| stored: tau_a = 120 s, latency 60 s | 25,723 / 25,475 | -248 | -486.06 | -254.95 |
| B2 tau_a = 119 s | 25,723 / 25,507 | -216 | -497.55 | -296.26 |
| B2 tau_a = 121 s | 25,723 / 25,375 | -348 | -462.13 | -137.83 |
| both arms latency 61 s | 25,733 / 26,322 | **+589** | -670.92 | -1,219.80 |

A one-second change of the publication latency moves B2's completions by +847 trips, reverses the sign of the completion difference
and multiplies the reported H1 effect by 4.8; a one-second change of the memory time moves it by a factor of two. The quoted
-254.95 s (and "about 4.25 minutes") has no stable digits. The restricted-mean sign on H1 stayed negative in these four settings.

## 5. Time-grid claim (item 4)

- In `--stream` mode the manifest value `static.step_s` (5, 2.5, 1.25) is the length of a REPORTING slab; the stream argument
  `1800` is the frame interval. With `clock=anchors` the engine runs `advance_events` (`v1_qim_engine.rs:1664-1765`):
  "Event times subdivide the reporting slab; no hidden fixed microstep is introduced." Inside a slab the road is advanced from
  event to event (`next = min(heap event, slab end, route_next_boundary)`, preview and replay to the first road exit); crossing
  times and service epochs are absolute (`QimServiceEpoch`), information refresh/release times are owned anchors
  (`v1_qim_route.rs:581-599`). The slab length only has to satisfy `dt*v_max < L` and `dt*w < L` (`v1_qim_road.rs:453-454`;
  shortest link 123.6 m, so any dt < 12.3 s qualifies).
- The engine's own unit tests assert the invariance and call the quantity a reporting grid:
  `v1_qim_engine.rs:2941` "reporting dt={dt} postponed feedback", `:3534-3535` "report grid dt={dt} changed refresh count",
  `:3548` "modeled routing state changed with reporting dt={dt}", `:2139` "event-clock checkpoint reporting step differs".
- Consequence: byte-identical trip tables for 5, 2.5 and 1.25 s are the designed behaviour. The exercise is a regression test of an
  implementation invariant (useful: it shows no leak through 86,400 s of a heavily queued run), not a refinement study. It carries no
  information about discretization or modelling error. The report half-says this ("보고 간격의 변화에 불변", line 704) but still
  presents it under "시간 격자 … 검증", calls Delta a "계산 구간" with a stability condition (line 278), and discusses an undefined
  convergence order (lines 698-704). The final state hashes of the three runs differ (`d85d6775…`, `5cf178b8…`, `1c9bc1fc…`) only
  because dt is part of the checkpoint (`v1_qim_engine.rs:2139`).
- Parameters that do control behaviour and were held fixed in every city run: information refresh `route_update` 60 s, publication
  latency 60 s, memory time 120 s, kappa 1, gates 60 s / 0.15, review gap 300 s, at most 2 en-route switches and 32 reviews, support radius
  of two legal turns (hard-coded, `v1_qim_adaptive_route.rs:62-76`), backward wave speed 5 m/s, footprints 5/10/12 m, the bisection
  tolerance of the passage solver (100 halvings, `v1_road.rs:3540-3547`), and the window itself. City-scale sensitivity to any of them:
  none in the stored evidence (A10 varies tau, latency, kappa and refresh only on 3-trip and 40-trip fixtures). The audit's one-second
  perturbations (section 4.4) show that the city outcome is sensitive to them at the level of the reported effects.

## 6. Kernel speed-up claim (item 3, A09)

`results/A09/benchmark.jsonl`: 80 rows = 20 warm-ups + 60 measurements, 3 measurements per configuration, one digest per workload across
all 40 configurations (same ordered outputs: verified). Medians reproduce (71.80 / 19.01 / 11.26 / 8.31 / 5.53 ms; 12.99; 10.96; 2.38).

- 12.99 = SCALAR 1 thread (8,192 searches executed, 1,503,632 labels settled) divided by OPTIMIZED 8 threads (2,048 searches, 375,908
  labels). The workload is 2,048 contexts each repeated exactly four times, so the grouped path does one quarter of the work by
  construction: OPTIMIZED on ONE thread is already 3.78x. The 8-thread parallel gain proper is 19.01/5.53 = 3.44x (43 % efficiency).
  13x = 3.78 (built-in duplication factor 4) x 3.44 (threads).
- With real query streams the duplication factor is unknown; `optimization_decision.md` says it "has not been demonstrated for online
  sequential city queries", and the city runs are scalar. The abstract nevertheless calls the workload "대표" (representative).
- "Cold" means an empty result cache; the warm variant preloads one quarter of the inputs (speed-ups 11.26 and 2.38). Kernel times are
  1-70 ms with n = 3 (one 4-thread sample 14.05 ms against a 8.31 ms median); process wall time is 0.1 s vs 0.03 s.

## 7. Other major findings

### M3. Evidence for the memory mechanism is quoted selectively (report line 640)

`results/A10/readout.json`, fixture F6 (three trips; a "native test-only sensor" injects the early perceived delay,
`SHORT_EXPERIMENTS.md`): of the 22 pairs with matched recorded pre-history, 20 give identical trip rows, including `A10_F6_NOMINAL`
(tau 120 s, latency 60 s, kappa 1 - the city's parameters) and every tau = 120 s case; only the two tau = 600 s, kappa = 1 cases
differ (0 vs 3 en-route switches, exit times up to 20 s apart). The report cites the two positive cases and not the 20 nulls, nor that
the delay history was injected by a test sensor.

### M4. "Slow land-use feedback" is not exercised

Exogenous in-migration and pending are zero (`slow_feedback.json: source_binding.scope` = "inherited zero influx and pending make
Rule-B placement/stock response identically zero"). With M = 0 the allocation is `x_z = 0` for any accessibility, so nothing passes
from accessibility to stock. The "epoch 1" days (`A11_L_H0_B{0,2}_E1`) use the byte-identical manifest and law of epoch 0
(`epoch1_manifest_sha256 = 94447057…`), so their identical trip CSV and state hash are a determinism re-run, not a feedback step.
"계산 통로는 검증되었으나" (line 712) and the abstract's/conclusion's "느린 … 입지 판정으로 이어지는 사상" rest on this.

### M5. Accessibility judgement: denominator and stated rule

- 27 of the 245 blocks have no residents (14 commercial, 2 industrial, 11 open/buffer) and can never be eligible. Among the 218 blocks
  with residents the full-denominator median exists (at least half of the requested persons arrive at all) in 129 blocks under B0 and
  13 under B2; eligible 118 and 13. "245개 블록 가운데 118개와 13개" (line 710) uses the wrong base, and the collapse 118 -> 13 is the
  gridlock (205 of 218 residential blocks have fewer than half of their residents arriving anywhere by midnight under B2).
- The report states that blocks without requests are undefined and must not be recorded as 0 (lines 491, 499). The stored judgement rows
  record all 27 zero-resident blocks with `no_observation = false`, `score = 0.0`, `cost = null` (`slow_feedback.json`).
- `A_z = (J/n_z) sum exp(-C_i/1200 s)` is J times a mean decay over realized trips of block z; J is one city-wide constant, so the
  "unit of jobs" is cosmetic and the index contains no opportunity distribution. It is not a Hansen accessibility [9]; the report concedes
  this two sentences later, which makes the citation a starting-point reference only.

### M6. Multimodal and freight ledgers

- Mode shares are an exogenous input never stated in the report: car 96.97 %, transit 2.79 %, walk/bike 0.25 % (`calendar.modes`).
  Person journeys: car 115,892, internal 1,632, transit 3,398, bike 164, walk 112.
- Walk 78 of 112 and bike 80 of 164 complete in every cell; the remainder are `no_legal_path` (30 % and 51 % unreachable). Reported
  without denominators.
- Transit under B2: 466 (H0) / 759 (H1) of 3,398 complete; 1,189 persons are still waiting at stops and 366 are on board at 24:00 in H0;
  mean wait including unfinished 25,298 s; 227 / 260 of 810 planned bus runs finish. Under the legacy law on the same inputs 3,154 transit
  journeys and 810 runs complete (audit run `q05law_win_86400`: persons `[115892, 1632, 0, 3312]`).
- Cargo delivered, of 998.825 kg: H0 B0 106.35, B1 1.575, B2 2.625, B3 2.625; H1 B0 99.99, B1 9.12, B2 9.12, B3 2.925. All 20 trucks are
  on the road at midnight in the B2 cells. Legacy law: 998.825 kg. The report shows the two B2 values only.
- The route-cost forecast that drives every decision is not evaluated at city scale: of the 15-19 recorded probe decisions per cell
  only 2-7 trips ever left the road (mean forecast error between -87 s and +520 s), the other 11-14 are censored
  (`summary.json: selected_probe_forecast`). Snapshot FIFO violations: 1,206 with excess up to 6,233 s (H0 B0), 110 / 550 s (H0 B2).
  Neither is in the report.

### M7. Model description versus code, and asserted statements (item 5)

| report statement | code | assessment |
|---|---|---|
| activity ODE, exact update with `expm1`, `u = r/(1+r)` (lines 383-405) | `v1_qim_adaptive_information.rs:124-131,181-188` | agrees |
| gate `G = T_o - T_n - max(60,0.15T_o)[1+kappa(1-a)]`; 300 s; 32; 2 (lines 436-449) | `adaptive_policy.rs:18-27`; `v1_qim_adaptive_information.rs:346-351` | agrees; the 2-switch and 32-review limits do not count the departure choice |
| "현재 경로와 다른 합법 후보 하나를 Dijkstra 탐색으로 얻는다" (line 430) | `v1_qim_adaptive_route.rs:306-323`: minimum-cost suffix; rejected if equal to the current one | wording: the search does not look for a different candidate |
| candidate search uses "정적 경로 사전비용" | `costs = router.free` = length / LINK speed (`v1_qim_route.rs:1-5`), not capped by the 10 m/s class speed (class/manifest free-time ratio mean 1.42, `day.json: multimodal_realized.route_cost_verification`); re-scored with the class characteristic afterwards | not stated: search and re-scoring use different free times |
| support = current link + two legal turns; elsewhere static prior (line 379) | `:62-76, 92-98, 294-297` | agrees; consequence (a queue more than two turns ahead is invisible, any detour looks free) is not discussed |
| partial capacity loss is not forecast (line 432) | `adaptive_movement_open` counts only `factor <= 0` (`:33-40`) | agrees; hence the x0.1 window is invisible to the predictor except through delays inside the two-turn support |
| delay estimate `max{o, n/q, h, b}` and halving rule (lines 360-374) | `v1_qim_route.rs:626-652` | agrees |
| stop-line law `v_next = max(0, v0 - B*omega)` (line 205) | `v1_qim_adaptive_passage.rs:57-59`, `v1_qim_road.rs:1229-1234` | agrees; asserted, not derived; excess residence caused only by FIFO following also brakes the mark |
| free characteristic, saturation switch, bisection (lines 156-176) | `v1_road.rs:3493-3545` | agrees; independent re-implementation reproduces 10.288914049385017 s, 5 m/s, 5.6918 s vs 4.9300 s |
| hole delay `L/w`, w = 5 m/s (line 237) | `v1_qim_road.rs:1227` | agrees; w, storage (1 x L on local and collector links, 2 x L on arterials), rate caps (0.45 / 0.5 / 1.1 veh/s) and free speed are four independent inputs; the mapping to the triangular diagram written at line 220 is not given |
| progressive filling with weights (lines 252-263) | `V1Road::rates`, weights `groups[i][5]` | agrees in structure; integer vehicles are served through a per-link FIFO queue, so one head vehicle waiting for a full link blocks every lane and movement of its link - the gridlock mechanism - which the text never states |
| `Delta*v_max < L`, `Delta*w < L` (line 281) | `v1_qim_road.rs:453-454` | agrees |
| integerization error "< 1" (line 307) | `day.json: integerization` | per chain only: three person ledgers are rounded separately (car persons 57,946.63 -> 57,946, internal 816.02 -> 816, multimodal 1,837.35 -> 1,837), 60,600.00 -> 60,599 outward, doubled by the return legs: 121,200 -> 121,198; the car-person ledger alone loses 0.63 |
| accessibility, eligibility, growth rule (lines 485-522) | `qim_luti.rs:24-34,65,409-411` | agrees (median <= 1,800 s; exp(-c/1200); max(1, K/20); 10 projects) |
| PDMP reference kinetics, Beta stationary law, energy balance (lines 92-137) | not used by the city engine (stated at line 137) | algebra checked and correct; no object of this section enters any experiment |
| lumpability sentence with [6] (line 152) | - | [6] proves the autonomous, fixed-submersion case; the time-dependent, contextual, hybrid and random-jump extensions are asserted |
| "교차로 … 영구 교착 부재를 증명하지는 못한다" (line 265) | `v1_qim_road.rs:3232` accepts "physical-gridlock" as an end state | the report never says that this end state is what all eight cells reached |
| the experimental city has signals / closures | `static.signals`: 1,586 nulls; one window | not stated that the city has no signal at all |

Dimensions and limits of every displayed formula in lines 70-470 were checked; no dimensional or sign error was found.

## 8. Citations (item 6)

Bibliographic data of [1]-[5], [7]-[10] checked against the auditor's own knowledge of the literature (journal, volume, pages, DOI
plausible and mutually consistent); [6] verified on the web (arXiv 1607.01237; Differential Geometry and its Applications 48 (2016) 46-60).

| ref | sentence it supports (report line) | verdict |
|---|---|---|
| [1] Lighthill-Whitham 1955, [2] Richards 1956 | density conservation law as starting point (22); shock speed as chord slope (220) | supported |
| [3] Newell 1993 | cumulative counts linking boundary flows and wave propagation (22) | supported; cited again for the Rankine-Hugoniot relation (220), which Newell's cumulative-curve method deliberately avoids - loose |
| [4] Tampere et al. 2011 | node model with sending/receiving limits and a distribution rule (22); "progressive filling 알고리즘 [4]과 연결된다" (263) | first use supported. Second: [4] gives an iterative capacity-proportional algorithm and a list of requirements (invariance principle, conservation of turning fractions); the report neither uses that term's source nor shows that its fixed-weight rule meets those requirements - partial |
| [5] Davis 1984 | PDMP generator structure (104) | supported; the model it supports is not used in any experiment |
| [6] Horstmeyer-Atay 2016 | "exact reduction requires d_t P_c + D_x P_c X equal on each fibre and a unique reduced flow" (152) | the paper treats autonomous smooth vector fields and a fixed submersion (Prop. 1: lumpable iff D pi . v is constant on fibres). Time-dependent projections, external context, hybrid events and jump hazards in the same paragraph are the author's extension - partial |
| [7] Dijkstra 1959 | shortest paths for walk/bike link times (330) | supported (decorative but harmless) |
| [8] Dibbelt et al. 2018 | timetable search has the connection-scan label update (336) | supported by the description given |
| [9] Hansen 1959 | "Hansen형 접근성에서 출발하여" (485) | the index actually computed is not a Hansen accessibility (no sum over destination opportunities); starting-point citation only |
| [10] Edie 1963 | generalized q, k, v over a space-time region (583) | supported; the proceedings volume appeared in 1965 and the link is a Google Books record |

Missing where the claims need them (not errors of attribution): the link model is a link-transmission / spatial-queue construction
(Newell's simplified theory as implemented by Yperman's LTM, Daganzo's CTM) and is not cited as such; nothing is cited for gridlock
in closed networks or for the long-known result that en-route information can degrade a congested network; the "cumulative mean" is
a restricted mean with administrative censoring and is not named or referenced as such.

## 9. Minor findings

- m1 Provenance. The 16 A11 launch receipts carry four different `source_head` values (`f0932878`, `b50729b4`, `99facd92`, `2d23333d`);
  none is the commit that built the binary (`c38a8727`, `binary_binding.json`), and `b50729b4` precedes it in history. The binary hash is
  constant and pinned, so the science is unaffected, but the field is not what its name says. The report's reproduction links point to
  `ccad958f`; the engine sources are unchanged from `c38a8727` to `51d03e51` (`git diff --stat`), only `v1_qim_stream.rs` and readout
  binaries were added.
- m2 Legacy parity inside the campaign was run only to 25,560 s (07:06) (`results/A07/state_restart_receipts.json`, `a11_evidence/parity`);
  the full-day legacy control was never part of A11. (This audit ran it: byte-identical to Q05.)
- m3 Line 184: "정지 상태에서 매 구간을 다시 시작하면 …" is followed by "속도를 잘못 초기화한 … 약 1.426초". Restarting the second segment from
  rest costs +3.574 s; 1.426 s is the amount by which the LEGACY mark (entering at free speed) shortens the passage
  (`results/A03/passage_contract.md:7`). The two sentences describe different errors. The test uses tau = 10 s, A = 1, B = 2, not the
  city's tau = 2 s, A = 2, B = 4.
- m4 Policy table (line 621): en-route re-evaluation of B0 is "제한"; in the run it is off (`enroute=off`, 0 evaluations). B1 also differs
  from B2 at departure (its activity equals the driver immediately, so its departure gate is `(2-u) max(60,0.15T)` instead of `2 max(…)`),
  not only "in the activity time law".
- m5 The experimental city has no signal (`static.signals` all null) and exactly one schedule element, the window. Link inputs are
  not shown: 838 local links 0.45 veh/s and 490 collector links 0.5 veh/s, both with storage 1 x L; 258 arterial links 1.1 veh/s with
  storage 2 x L; node weights 1 / 2 / 3; total storage 337,568 m (67,514 car places) for 46,357 outward cars.
- m6 En-route switch counts are regime-confounded: the strictest gate (B3, a = 0) records the MOST en-route switches on H0 (2,838 vs 1,792
  and 1,530) because its network locked later and more link entries occurred; on H1 it records the fewest (3,122 vs 6,937 and 6,883).
- m7 "생성된 승용차 여정", "도로에 제시된 버스 구간": road legs of buses and trucks are counted per stop-to-stop leg; stated, but the 24:00 table
  then mixes cars (vehicles) with legs.
- m8 The same city is called "주민 103,000명" while the Q05 authority document calls its acceptance population 100,000 and this pair a
  separate "103,000명 … 별도 검토 대조쌍" evolved from Q04 (`RESEARCH_SSOT_KO.md:35`); the report does not say that the city is the product
  of an earlier growth run, nor that the work target (40,000) is the job-capped value (`qim_luti.rs:52-53`).
