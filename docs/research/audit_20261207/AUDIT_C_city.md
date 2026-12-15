<!-- Assembled on 2026-12-07 from the independent reviewer draft pieces in /tmp/rv_city/doc after the reviewer process ended on an API error (HTTP 529) before writing this file. Pieces are unedited; order: p1, p2a, t_cities, p2b, t_osm, p2c, t_all, p2d, t_styles, p2e, t_sep, p3a, t_sims, p4a, t_sweep, p4b, p5. -->
# AUDIT C - Synthetic city inputs and travel demand (MetroFlow, commit 51d03e51)

Independent adversarial realism audit. Date 2026-12-07. Read/run only; all scratch under `/tmp/rv_city/`.
Scope: the city snapshot and demand manifest simulated in the last campaign (A11), the 38 frozen release maps, the Rust
city generator (`atlas_*`), the snapshot consumers (`frozen_city`, `v1_prepare_city`, QIM engine), the project's own
realism contract (PRD) and published street-network / travel-survey envelopes.

Role of this document: it reports measurements and failure margins. It does not rewrite the generator and it does not
take promote/kill decisions.

## 0. Material, identities, method

| item | path | identity |
|---|---|---|
| repository | `/home/cosmosapjw/metroflow_q05_replay_20261205` | HEAD 51d03e51 |
| simulated city snapshot | `.../a11_evidence/inputs/base_city.json` | schema `metroflow_city_v1`, identity `1e789fdb...6977`, kind `valley`, seed 7, style `corridor`, requested_population 103000 |
| simulated manifest | `.../a11_evidence/inputs/baseline/manifest.json` | sha256 `94447057...465b`, static identity `aeeb003b...b247`, **`static.windows = [[44, 21600, 86400, 0.1]]`** |
| campaign cell used as "simulated day" | `.../a11_evidence/city/A11_M_H0_B0_PS7_DT5/` | spec `kinematic-wave;...;routing=dynamic;enroute=off;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60` |
| frozen release maps (38) | `artifacts/v1/map_audit/*.json.xz` + portal patches `artifacts/v1_portal_resolution_20261027/NN.patch.json.xz` | matrix cities: index 04 (river_weekday_s17), 11 (coastal_weekend_s41), 12 (valley_weekday_s7) |
| generator binaries (run only) | `/home/cosmosapjw/metroflow_city_morphology_20261207/target/release/metroflow-atlas-generate`, `metroflow-native-city` | checkout at the same commit 51d03e51, clean; the eight generator/consumer sources are byte-identical to the audited checkout (`cmp`) |
| engine binary (run only) | `.../a11_bin/metroflow-qim-run` | sha256 `43e5ec9d...6d2f` = the campaign's `binary_sha256` |

Important context found while reading the inputs:

* The "baseline" manifest of the campaign is **not** an un-intervened city. It carries one capacity window:
  link index 44 = `s:g10:22>g10:23|0` (the 2-lane arterial link that continues north from the western bridge),
  factor 0.1 from 06:00 to 24:00. Every one of the 16 campaign cells uses a manifest with this window. No
  un-throttled day existed in the evidence; I produced one (section 2.6).
* The simulated road network is **identical** to frozen map 12 (`primary_valley_city_s7`): same 549 nodes,
  793 sections, 245 blocks, all morphology numbers equal to 4 significant digits. Only the stock differs
  (103,000 instead of 100,000 residents; the 3,000 extra residents come from the lagged-growth campaign,
  `inputs/history/checkpoint.json`: `initial_requested_inmigrants: 3000`).
* The demand in the manifest is not what `v1_prepare_city` emits by default (mode shares 0.60/0.25/0.15,
  `v1_prepare_city.rs:415-417`). It was post-processed by the campaign tools `metroflow-qim-mode-next`
  (city-wide logit `qim_lagged_city_mode_logit_v1` on mean door-to-door seconds only,
  `bin/metroflow-qim-mode-next.rs:15,164`) and `metroflow-qim-work-balance` (destination weights), see
  `inputs/history/job.json`.

### How nodes and segments are derived (exact statement)

* A manifest link id has the form `<p>:<start>><end>|<d>`, e.g. `s:g10:19>g10:20|0`.
  `p` = `s` (surface) or `b` (bridge) (`atlas_roads.rs:247,355`); `<start>`, `<end>` are node ids
  `g<i>:<j>` = lattice column i, row j (`atlas_seed.rs:327`; radial meshes use `r<ring>:<k>` and `v0`,
  `atlas_seed.rs:252,265`); `|0` is the direction start->end, `|1` the direction end->start
  (`frozen_city.rs:301-318`, id `format!("{}|{d}", s.id)` at line 308).
* **Physical segment** = the id with the `|d` suffix stripped = one `roadmap.sections[]` entry of the snapshot.
  A two-way street is therefore ONE segment. Check performed: 1586 link ids -> 793 distinct stripped ids, every
  one present in the snapshot, every one with both directions, and `static.route_arcs` (tail, head) equal to the
  snapshot (start, end) for `|0` and (end, start) for `|1` for all 1586 links (`out/demand.json:
  link_id_derivation_ok = true`).
* **Nodes** = union of section end points = `roadmap.nodes` (549).
* **Raw graph** = these nodes and segments as emitted. **Simplified graph** (used for every comparison with
  Boeing's indicators) = degree-2 nodes removed and chains merged, as in OSMnx strict simplification; nodes are
  then dead ends (degree 1) and intersections (degree >= 3).
* Segment length = 2-D polyline length of `points` (differs from the stored 3-D `length_m` by 0.05 % in total).
* Blocks = `blocks[]` of the snapshot (bounded faces). Independent re-derivation by a half-edge face walk on the
  node-to-node straight edges reproduces 245 bounded faces with the same total area (13.933 km2).
* "Developed" block = `housing_capacity > 0 or job_capacity > 0` (234 of 245).
* Three area denominators are reported because the choice changes every density: developed blocks (10.09 km2),
  all bounded faces (13.93 km2), convex hull of road nodes (20.05 km2).

### Scripts (all under `/tmp/rv_city/scripts/`, Python 3.12 + numpy, run with `python3 -I`)

| script | purpose | output |
|---|---|---|
| `morph.py` | all morphology metrics of one snapshot | `out/base_city.json`, `out/map_NN.json` |
| `run_all.py` | `morph.py` over the 38 frozen maps (+ portal patches) | `out/map_00..37.json`, `out/table_all.txt` |
| `tab.py`, `tab2.py`, `tab3.py`, `sep.py`, `extra.py` | tables, PRD gate tally, envelopes, style separation, dispersion | `out/table_*.txt`, `out/separation.txt` |
| `osm_metrics.py` | same indicators on the committed OSM extracts | `out/osm_metrics.json` |
| `demand.py`, `demand2.py` | fluid OD from the manifest calendar, trip lengths, river cut, static assignment, screenlines, door loads | `out/demand.json`, `out/demand2.json` |
| `trips.py`, `day.py`, `day2.py`, `day3.py` | campaign `trips.csv` / `day.json` readers | console |
| `gen_sweep.py` | generator limit sweep with the existing binary | `out/gen_sweep.json`, `out/gen_sweep.txt`, `gen/*.json` |
| `mkman.py`, `mkman2.py`, `sim/run.sh` | manifest variants and engine runs | `sim/<variant>/day.json` |
| `seam.py` | snapshot-seam acceptance tests | `seam/out_*` |


## 1. Morphology of the simulated city and of the three matrix cities

### 1.1 Measured table

The simulated city (first column) has the road network of frozen map 12; the second column is that frozen map
itself (100,000 residents). Columns 3-4 are the other two release-matrix cities.


| metric | simulated (103k) | valley_weekday_s7 (map 12) | river_weekday_s17 (map 04) | coastal_weekend_s41 (map 11) |
|---|---|---|---|---|
| generator style / terrain | corridor | corridor | polycentric | polycentric |
| terrain kind | valley | valley | river | coast |
| raw nodes | 549 | 549 | 992 | 849 |
| physical segments (sections) | 793 | 793 | 1579 | 1348 |
| directed links | 1586 | 1586 | 3158 | 2696 |
| raw degree 1 / 2 / 3 / 4 | 1 / 190 / 227 / 131 | 1 / 190 / 227 / 131 | 0 / 199 / 412 / 381 | 0 / 180 / 340 / 329 |
| simplified nodes | 359 | 359 | 793 | 669 |
| simplified segments | 603 | 603 | 1380 | 1168 |
| average degree, simplified (streets per node) | 3.359 | 3.359 | 3.480 | 3.492 |
| average degree, raw | 2.889 | 2.889 | 3.183 | 3.176 |
| dead-end share | 0.0028 | 0.0028 | 0.0000 | 0.0000 |
| 3-way share | 0.632 | 0.632 | 0.520 | 0.508 |
| 4-way share | 0.365 | 0.365 | 0.480 | 0.492 |
| segment length raw: median m | 188.6 | 188.6 | 192.4 | 191.9 |
|   mean m | 180.2 | 180.2 | 192.3 | 192.0 |
|   p5 m | 132.6 | 132.6 | 158.8 | 159.1 |
|   p95 m | 230.1 | 230.1 | 224.4 | 226.2 |
|   max m | 290.0 | 290.0 | 371.1 | 244.5 |
|   share < 10 m | 0.000 | 0.000 | 0.000 | 0.000 |
| segment length simplified: median m | 199.2 | 199.2 | 196.1 | 193.8 |
|   mean m | 237.0 | 237.0 | 220.0 | 221.6 |
|   p5 m | 134.2 | 134.2 | 159.3 | 161.3 |
|   p95 m | 444.7 | 444.7 | 392.4 | 390.2 |
|   max m | 3411 | 3411 | 1563 | 3043 |
| total street length km | 142.9 | 142.9 | 303.6 | 258.8 |
| lane-km (both directions) | 337.4 | 337.4 | 654.9 | 553.9 |
| developed block area km2 | 10.09 | 10.09 | 28.76 | 24.27 |
| all bounded faces km2 | 13.93 | 13.93 | 32.86 | 27.91 |
| convex hull km2 | 20.05 | 20.05 | 39.20 | 34.82 |
| street density km/km2: developed / faces / hull | 14.2 / 10.3 / 7.1 | 14.2 / 10.3 / 7.1 | 10.6 / 9.2 / 7.7 | 10.7 / 9.3 / 7.4 |
| intersection density per km2: developed / faces / hull | 35.5 / 25.7 / 17.9 | 35.5 / 25.7 / 17.9 | 27.6 / 24.1 / 20.2 | 27.6 / 24.0 / 19.2 |
| blocks (bounded faces) / developed | 245 / 234 | 245 / 234 | 588 / 557 | 500 / 478 |
| block area, all faces: median m2 | 29154 | 29154 | 38538 | 38363 |
|   p95 m2 | 113854 | 113854 | 118564 | 118100 |
|   max m2 | 2092705 | 2092705 | 1147960 | 528798 |
| block area, developed: median m2 | 29000 | 29000 | 38566 | 38115 |
|   p95 m2 | 86166 | 86166 | 111593 | 111752 |
|   max m2 | 167727 | 167727 | 164389 | 151415 |
| orientation entropy Ho (simplified, nats) | 2.828 | 2.828 | 2.776 | 2.749 |
| orientation order phi | 0.569 | 0.569 | 0.600 | 0.616 |
| length-weighted entropy Hw | 3.025 | 3.025 | 2.915 | 2.829 |
| Ho / phi on raw sections | 2.632 / 0.679 | 2.632 / 0.679 | 2.585 / 0.703 | 2.613 / 0.688 |
| circuity, Boeing edge-based (simplified) | 1.0735 | 1.0735 | 1.0389 | 1.0304 |
| circuity, raw sections | 1.0000 | 1.0000 | 1.0000 | 1.0000 |
| route circuity (200 sources x all nodes): mean | 1.667 | 1.667 | 1.381 | 1.300 |
|   median | 1.298 | 1.298 | 1.316 | 1.276 |
|   p95 | 3.441 | 3.441 | 1.830 | 1.532 |
|   sum(network)/sum(straight) | 1.460 | 1.460 | 1.353 | 1.280 |
| resident-weighted distance to nearest road: mean m | 30.1 | 30.1 | 36.3 | 35.6 |
|   p95 m | 68.8 | 68.8 | 83.7 | 82.9 |
|   max m (developed blocks, 20 m grid) | 136.3 | 136.3 | 192.6 | 126.9 |
| resident-weighted straight distance to the block door node: mean m | 207.5 | 207.3 | 212.2 | 202.7 |
|   max m | 1077 | 1077 | 889 | 763 |
| PRD: max branch-free developed corridor m | 1112 | 1112 | 1016 | 894 |
| portals / distinct portal nodes | 234 / 198 | 234 / 198 | 557 / 495 | 478 / 424 |
| residents / jobs | 103000 / 40000 | 100000 / 40000 | 100000 / 40000 | 100000 / 40000 |
| housing capacity / job capacity | 135320 / 75787 | 135236 / 75787 | 341168 / 139854 | 293191 / 166278 |
| residents per km2: developed / hull | 10211 / 5137 | 9914 / 4987 | 3478 / 2551 | 4120 / 2872 |
| residents per occupied block: median / p95 / max | 424 / 1079 / 2399 | 407 / 1050 / 2354 | 126 / 542 / 1204 | 154 / 601 / 1264 |
| bridges | 2 | 2 | 2 | 0 |
| max grade | 0.0799 | 0.0799 | 0.0745 | 0.0795 |
| meshedness alpha (simplified) | 0.344 | 0.344 | 0.372 | 0.375 |

Hierarchy (sections, km, lane-km, lanes fwd+bwd):

* simulated (103k): arterial/bridge 2 sections, 0.56 km, 2.3 lane-km, 2+2; local 419 sections, 74.05 km, 148.1 lane-km, 1+1; collector 245 sections, 43.07 km, 86.1 lane-km, 1+1; arterial 127 sections, 25.23 km, 100.9 lane-km, 2+2
* valley_weekday_s7 (map 12): arterial/bridge 2 sections, 0.56 km, 2.3 lane-km, 2+2; local 419 sections, 74.05 km, 148.1 lane-km, 1+1; collector 245 sections, 43.07 km, 86.1 lane-km, 1+1; arterial 127 sections, 25.23 km, 100.9 lane-km, 2+2
* river_weekday_s17 (map 04): arterial/bridge 2 sections, 0.72 km, 2.9 lane-km, 2+2; local 1095 sections, 210.74 km, 421.5 lane-km, 1+1; collector 362 sections, 69.08 km, 138.2 lane-km, 1+1; arterial 120 sections, 23.10 km, 92.4 lane-km, 2+2
* coastal_weekend_s41 (map 11): local 827 sections, 158.85 km, 317.7 lane-km, 1+1; collector 427 sections, 81.86 km, 163.7 lane-km, 1+1; arterial 94 sections, 18.12 km, 72.5 lane-km, 2+2

Land use (blocks; km2):

* simulated (103k): open_space 6 (3.515); mixed 85 (3.202); residential 133 (6.222); commercial 14 (0.585); buffer 5 (0.331); industrial 2 (0.079)
* valley_weekday_s7 (map 12): open_space 6 (3.515); mixed 85 (3.202); residential 133 (6.222); commercial 14 (0.585); buffer 5 (0.331); industrial 2 (0.079)
* river_weekday_s17 (map 04): residential 417 (21.739); mixed 91 (4.865); commercial 21 (1.007); buffer 24 (1.218); industrial 28 (1.144); open_space 7 (2.888)
* coastal_weekend_s41 (map 11): residential 309 (15.723); commercial 27 (1.602); industrial 24 (1.190); buffer 14 (1.014); mixed 118 (5.753); open_space 8 (2.630)


Dispersion (script `extra.py`): coefficient of variation of raw segment length 0.194 (simulated), 0.108 (river),
0.103 (coast), 0.021 (planned/flat), 0.135 (radial/flat). Every section in every map is a straight node-to-node
line (`straight_sections_share = 1.0`; raw edge circuity 1.0000). 63 % of the developed blocks of the simulated
city are quadrilaterals (92 % in planned/flat); 51 % have an area within +-10 % of the median.

Lanes and capacity by hierarchy of the simulated city (from `static.groups`, `frozen_city.rs:265-270,313-314`):

| class | sections | km | lanes per direction | capacity per direction veh/s (veh/h per lane) | link speed m/s after grade/curvature (mean, min-max) | speed actually reachable by a car m/s |
|---|---|---|---|---|---|---|
| arterial, surface | 127 | 25.23 | 2 | 1.10 (1980) | 15.59 (13.49-16.56) | 10.0 |
| arterial, bridge | 2 | 0.56 | 2 | 1.10 (1980) | 14.05 (13.89-14.22) | 10.0 |
| collector | 245 | 43.07 | 1 | 0.50 (1800) | 12.89 (11.21-13.82) | 10.0 |
| local | 419 | 74.05 | 1 | 0.45 (1620) | 7.59 (6.72-8.29) | 7.59 |
| total | 793 | 142.9 | 337.4 lane-km | - | - | - |

The last column is not a property of the snapshot. The engine caps every vehicle at the class speed
`classes[k][0] = 10 m/s` (`v1_prepare_city.rs:442-445`, `v1_qim_road.rs:514-516`), so the arterial and collector
speeds written by `frozen_city` are never reached, while route costs still use them (`route_costs = length/speed`,
`v1_prepare_city.rs:446`). The campaign's own `day.json` records the consequence
(`multimodal_realized.route_cost_verification.class_free_over_manifest_free`: mean 1.42, p50 1.45 at hour 7).

### 1.2 Comparison with the PRD thresholds and with published envelopes

Sources: [B19] Boeing 2019 (100 cities; values re-read from the paper, not from the repo), [B20] Boeing 2020
(497 US urbanized areas, all above 50,000 inhabitants; 19,655 US cities and towns), [UNH] UN-Habitat five
principles, [OSM] the seven committed real extracts recomputed with `osm_metrics.py`. No published envelope
specific to cities of about 100,000 inhabitants was found; [B20] states no population-size breakdown. The
urbanized-area sample is the closest published population and is used as such.

| indicator | simulated city | PRD (frozen) | PRD verdict | published envelope | verdict against envelope |
|---|---|---|---|---|---|
| weak components | 1 | exactly 1 | pass | - | - |
| physical segment median | 188.6 m (raw sections); 199.2 m simplified | 40-180 m | **FAIL, +8.6 m (+4.8 %)** | [B19] median segment 23.2 (Venice) - 233.0 (Shanghai); project envelope 0.8*min..1.2*max of its 8 cities = 42.8-140.6 m; [OSM] 52-122 m | inside the 100-city range only at its extreme top; **outside the project envelope by +42 %**; 1.6-3.8x the seven real extracts |
| segments shorter than 10 m | 0 % | at most 2 % | pass | [OSM] 1.5-5.1 % | below real extracts (no short connectors exist) |
| segment length dispersion (CV) | 0.19 | none | - | [OSM] 0.64-1.29 | **3.3-6.6x too uniform** |
| bounded-block median area | 29,154 m2 | 3,000-30,000 m2 | pass, 2.8 % below the cap | [UNH] street spacing 111 m, i.e. about 12,300 m2 | 2.4x the UN-Habitat model block |
| bounded-block p95 area | 113,854 m2 | at most 120,000 m2 | pass, 5.1 % margin | - | - |
| largest bounded face | 2,092,705 m2 (open-space face) | none | - | - | - |
| max branch-free developed corridor | 1,112 m | at most 800 m | **FAIL, +39 %** | - | - |
| max developed-cell road access distance | 136 m | at most 400 m | pass | - | - |
| developed block frontage | 100 % (blocks are faces) | 100 % | pass | - | - |
| dead-end share | 0.0028 (1 node of 359) | project envelope 0.0216-0.3456 | **FAIL, 7.7x below the lower bound** | [B19] 0.027-0.395; [B20] urbanized areas 0.077-0.416, median 0.207; [OSM] 0.10-0.21 | **outside: 9.7x below the minimum of 100 cities, 74x below the US median** |
| 3-way share | 0.632 | - | - | [B20] 0.444-0.778, median 0.591 | inside |
| 4-way share | 0.365 | project envelope 0.111-0.691 | pass | [B19] 0.061-0.576; [B20] 0.054-0.422, median 0.178 | inside |
| average degree (streets per node) | 3.359 | project envelope 2.04-4.26 | pass | [B19] 2.348-3.548; [B20] 2.223-3.217, median 2.770 | inside [B19]; 4.4 % above the US urbanized-area maximum |
| circuity, edge-based | 1.0735 | project envelope 1.0-1.364 | pass | [B19] 1.011-1.148; [B20] 1.023-1.140 | inside (but it arises only from merged degree-2 chains; no street is curved) |
| orientation entropy / order | 2.828 / 0.569 | 1.666-4.298 / 0.0016-1 | pass | [B19] 2.083-3.582 / 0.002-0.899 | inside |
| intersection density per km2 | 17.9 (hull), 25.7 (faces), 35.5 (developed) | none | - | [B20] urbanized areas 12.5-49.4, median 26.0; [OSM] cores 22.5 (Charlotte) and 60-131 (six others) | inside the US urbanized-area range; 1.7-3.7x below the six dense real cores |
| street density km/km2 | 7.1 (hull), 10.3 (faces), 14.2 (developed) | none | - | [B20] 4.2-11.8, median 7.2; [UNH] at least 18 | inside [B20]; 21 % below the UN-Habitat floor even on developed land |
| residents per km2 of developed blocks | 10,211 | none | - | [UNH] at least 15,000 | 68 % of the UN-Habitat floor |

Matrix cities against the PRD: river_weekday_s17 fails segment median (192.4 m), block median (38,538 m2, +28 %)
and corridor (1,016 m); coastal_weekend_s41 fails segment median (191.9 m), block median (38,363 m2, +28 %) and
corridor (894 m). valley_weekday_s7 equals the simulated network (fails segment median and corridor).

Consistency problem between grain and density: the simulated city has the intersection density of a US
urbanized area (median 26/km2) and blocks of 2.9 ha, but 10,200 residents per km2 of block area, with single
blocks holding up to 2,399 residents. Real places with that resident density in the committed extracts have
60-131 intersections per km2.

### 1.3 The same indicators on the committed real extracts (computed here, not transcribed)

Seven core bounding boxes (5-12 km2). Degree shares are computed on nodes at least 150 m inside the bounding box
to limit truncation artefacts; `dead_end_share_all` is the uncorrected value. (c) OpenStreetMap contributors, ODbL.


| file | bbox_km2 | raw_nodes | raw_edges | simp_nodes | simp_segments | k_avg_inner | dead_end_share_inner | three_way_inner | four_way_inner | dead_end_share_all | seg_median | seg_mean | seg_p5 | seg_p95 | seg_cv | seg_lt10 | Ho | phi | circuity | street_km_per_km2 | intersections_per_km2_inner |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| barcelona.osm | 5.86 | 3573 | 3853 | 463 | 743 | 3.354 | 0.106 | 0.354 | 0.516 | 0.162 | 116.2 | 102.2 | 12.9 | 199.1 | 0.64 | 0.028 | 2.825 | 0.571 | 1.025 | 13.0 | 86.0 |
| charlotte.osm | 11.6 | 4730 | 4843 | 282 | 395 | 2.861 | 0.205 | 0.542 | 0.234 | 0.23 | 121.8 | 155.5 | 16.8 | 414.5 | 0.94 | 0.015 | 3.398 | 0.162 | 1.043 | 5.3 | 22.5 |
| chicago.osm | 6.69 | 3439 | 3656 | 424 | 641 | 3.114 | 0.183 | 0.375 | 0.419 | 0.219 | 115.5 | 135.4 | 10.8 | 384.0 | 0.92 | 0.034 | 1.937 | 0.937 | 1.037 | 13.0 | 60.4 |
| paris.osm | 6.74 | 3058 | 3311 | 555 | 808 | 3.017 | 0.143 | 0.578 | 0.256 | 0.186 | 80.0 | 95.7 | 13.1 | 229.6 | 0.81 | 0.026 | 3.434 | 0.132 | 1.023 | 11.5 | 84.4 |
| prague.osm | 5.3 | 2840 | 2969 | 388 | 517 | 2.75 | 0.198 | 0.66 | 0.136 | 0.237 | 66.2 | 90.1 | 11.0 | 253.0 | 1.02 | 0.037 | 3.469 | 0.101 | 1.088 | 8.8 | 73.6 |
| seoul.osm | 7.79 | 2439 | 2723 | 597 | 881 | 3.009 | 0.11 | 0.671 | 0.209 | 0.136 | 60.6 | 84.4 | 13.5 | 229.3 | 1.07 | 0.024 | 3.072 | 0.412 | 1.027 | 9.5 | 83.1 |
| tokyo.osm | 7.92 | 4004 | 4496 | 940 | 1432 | 3.081 | 0.102 | 0.635 | 0.244 | 0.117 | 52.2 | 77.0 | 10.0 | 200.5 | 1.29 | 0.051 | 3.453 | 0.115 | 1.052 | 13.9 | 131.4 |


Cross-check of the instrument: phi for Chicago 0.937 and Seoul 0.412 agree with the values the project reports for
the same files (0.938, 0.412; `docs/map/URBAN_MORPHOLOGY_DIVERSITY.md`). The eight Boeing rows transcribed in
`src/metroflow/city/morphology_reference.py:72-81` were re-read from the paper and are correct
(Chicago 0.899 / 2.083 / 105.3 / 1.016 / 3.343 / 0.074 / 0.507, ..., Buenos Aires 0.151 / 3.411 / 104.8 / 1.011 /
3.548 / 0.027 / 0.576). The file's status "hand-transcribed, unverified" can be lifted for these eight rows.

Note on the PRD gate "segments shorter than 10 m at most 2 %": six of the seven real extracts exceed 2 % under
OSMnx-style simplification (2.4-5.1 %). That gate rejects real cities as measured here; it was probably written
for the project's own compiler output, not for OSM topology.

### 1.4 All 38 frozen maps (4 styles x 5 terrains, resolution 42 everywhere)

Columns: N raw nodes, S sections, sN/sS simplified nodes/segments, k average degree, Pde dead-end share, P3/P4
3-way/4-way share, rawMed/simMed median segment length (m), p5/p95 raw (m), Ho, phi, circB edge circuity,
rcSum/rcMed route circuity (sum ratio, median), blk blocks, bMed/bP95/bMax block area all faces (m2),
devkm2/hullkm2, SD street density (km/km2) on developed and hull area, ID intersection density, res/unpl/jobs,
corr max branch-free developed corridor (m), br bridges, dRoad/dDoor resident-weighted distance to nearest road /
to the door node (m), port portals, Lkm total street length.


| label | N | S | sN | sS | k | Pde | P3 | P4 | rawMed | simMed | p5 | p95 | Ho | phi | circB | rcSum | rcMed | blk | bMed | bP95 | bMax | devkm2 | hullkm2 | SDdev | SDhull | IDdev | IDhull | res | unpl | jobs | corr | br | dRoad | dDoor | port | Lkm |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base_city_103k | 549 | 793 | 359 | 603 | 3.36 | 0.003 | 0.632 | 0.365 | 188.6 | 199.2 | 133 | 230 | 2.828 | 0.569 | 1.073 | 1.460 | 1.298 | 245 | 29154 | 113854 | 2092705 | 10.09 | 20.05 | 14.2 | 7.1 | 35.5 | 17.9 | 103000 | 0 | 40000 | 1112 | 2 | 30.1 | 207 | 234 | 142.9 |
| 00_primary_planned_flat_s7 | 1012 | 1857 | 951 | 1796 | 3.78 | 0.001 | 0.220 | 0.779 | 190.6 | 190.7 | 184 | 197 | 1.542 | 0.995 | 1.017 | 1.278 | 1.307 | 846 | 36354 | 72215 | 3264738 | 32.52 | 38.80 | 10.9 | 9.1 | 29.2 | 24.5 | 100000 | 0 | 40000 | 765 | 0 | 31.6 | 158 | 829 | 353.8 |
| 01_primary_planned_flat_s17 | 1017 | 1861 | 947 | 1791 | 3.78 | 0.001 | 0.214 | 0.785 | 190.4 | 190.7 | 184 | 197 | 1.548 | 0.995 | 1.020 | 1.276 | 1.306 | 845 | 36309 | 72182 | 3339458 | 32.44 | 38.98 | 10.9 | 9.1 | 29.2 | 24.3 | 100000 | 0 | 40000 | 756 | 0 | 31.8 | 159 | 827 | 354.5 |
| 02_primary_planned_flat_s41 | 1010 | 1846 | 944 | 1780 | 3.77 | 0.001 | 0.226 | 0.773 | 190.4 | 190.6 | 184 | 197 | 1.540 | 0.995 | 1.018 | 1.279 | 1.307 | 837 | 36363 | 72257 | 3340591 | 32.43 | 38.72 | 10.8 | 9.1 | 29.1 | 24.4 | 100000 | 0 | 40000 | 580 | 0 | 31.7 | 158 | 820 | 351.7 |
| 03_primary_polycentric_river_s7 | 990 | 1547 | 743 | 1300 | 3.50 | 0.000 | 0.501 | 0.499 | 192.5 | 196.9 | 159 | 226 | 2.801 | 0.586 | 1.051 | 1.358 | 1.330 | 558 | 39170 | 136997 | 1304816 | 28.77 | 38.86 | 10.4 | 7.7 | 25.8 | 19.1 | 100000 | 0 | 40000 | 1643 | 2 | 35.8 | 214 | 537 | 298.7 |
| 04_primary_polycentric_river_s17 | 992 | 1579 | 793 | 1380 | 3.48 | 0.000 | 0.520 | 0.480 | 192.4 | 196.1 | 159 | 224 | 2.776 | 0.600 | 1.039 | 1.353 | 1.316 | 588 | 38538 | 118564 | 1147960 | 28.76 | 39.20 | 10.6 | 7.7 | 27.6 | 20.2 | 100000 | 0 | 40000 | 1016 | 2 | 36.3 | 212 | 557 | 303.6 |
| 05_primary_polycentric_river_s41 | 965 | 1548 | 775 | 1358 | 3.50 | 0.001 | 0.492 | 0.507 | 192.0 | 195.3 | 160 | 227 | 2.814 | 0.578 | 1.038 | 1.313 | 1.306 | 584 | 38143 | 122328 | 700217 | 27.72 | 38.57 | 10.8 | 7.7 | 27.9 | 20.1 | 100000 | 0 | 40000 | 1169 | 3 | 36.6 | 206 | 550 | 298.4 |
| 06_primary_radial_flat_s7 | 1043 | 1845 | 970 | 1772 | 3.65 | 0.000 | 0.348 | 0.651 | 190.8 | 190.8 | 150 | 250 | 3.576 | 0.006 | 1.018 | 1.163 | 1.171 | 803 | 40302 | 87454 | 154068 | 35.38 | 38.40 | 10.1 | 9.3 | 27.4 | 25.3 | 100000 | 0 | 40000 | 903 | 0 | 35.3 | 179 | 780 | 357.5 |
| 07_primary_radial_flat_s17 | 1049 | 1853 | 958 | 1762 | 3.68 | 0.000 | 0.324 | 0.675 | 190.8 | 190.8 | 150 | 249 | 3.578 | 0.005 | 1.023 | 1.169 | 1.178 | 805 | 40324 | 85795 | 292707 | 34.96 | 38.66 | 10.3 | 9.3 | 27.4 | 24.8 | 100000 | 0 | 40000 | 859 | 0 | 35.2 | 181 | 775 | 359.3 |
| 08_primary_radial_flat_s41 | 1046 | 1863 | 972 | 1789 | 3.68 | 0.000 | 0.321 | 0.678 | 190.8 | 191.5 | 150 | 250 | 3.576 | 0.007 | 1.020 | 1.161 | 1.168 | 818 | 40463 | 80155 | 129080 | 35.24 | 38.57 | 10.3 | 9.4 | 27.6 | 25.2 | 100000 | 0 | 40000 | 859 | 0 | 34.9 | 178 | 793 | 361.8 |
| 09_primary_polycentric_coast_s7 | 802 | 1261 | 613 | 1072 | 3.50 | 0.000 | 0.502 | 0.498 | 193.6 | 197.5 | 161 | 228 | 2.768 | 0.604 | 1.032 | 1.321 | 1.310 | 460 | 40108 | 121971 | 594615 | 22.63 | 33.59 | 10.8 | 7.3 | 27.1 | 18.3 | 100000 | 0 | 40000 | 1359 | 0 | 36.3 | 204 | 430 | 244.9 |
| 10_primary_polycentric_coast_s17 | 890 | 1402 | 688 | 1200 | 3.49 | 0.000 | 0.512 | 0.488 | 190.6 | 192.8 | 156 | 222 | 2.695 | 0.645 | 1.032 | 1.265 | 1.260 | 513 | 37809 | 124594 | 1161937 | 24.53 | 35.32 | 10.9 | 7.6 | 28.0 | 19.5 | 100000 | 0 | 40000 | 1228 | 0 | 35.8 | 214 | 488 | 266.7 |
| 11_primary_polycentric_coast_s41 | 849 | 1348 | 669 | 1168 | 3.49 | 0.000 | 0.508 | 0.492 | 191.9 | 193.8 | 159 | 226 | 2.749 | 0.616 | 1.030 | 1.280 | 1.276 | 500 | 38363 | 118100 | 528798 | 24.27 | 34.82 | 10.7 | 7.4 | 27.6 | 19.2 | 100000 | 0 | 40000 | 894 | 0 | 35.6 | 203 | 478 | 258.8 |
| 12_primary_corridor_valley_s7 | 549 | 793 | 359 | 603 | 3.36 | 0.003 | 0.632 | 0.365 | 188.6 | 199.2 | 133 | 230 | 2.828 | 0.569 | 1.073 | 1.460 | 1.298 | 245 | 29154 | 113854 | 2092705 | 10.09 | 20.05 | 14.2 | 7.1 | 35.5 | 17.9 | 100000 | 0 | 40000 | 1112 | 2 | 30.1 | 207 | 234 | 142.9 |
| 13_primary_corridor_valley_s17 | 533 | 758 | 343 | 568 | 3.31 | 0.003 | 0.679 | 0.318 | 193.4 | 202.7 | 134 | 230 | 2.822 | 0.573 | 1.089 | 1.317 | 1.267 | 226 | 28653 | 138616 | 1194934 | 9.33 | 19.73 | 14.8 | 7.0 | 36.7 | 17.3 | 100000 | 0 | 40000 | 1076 | 3 | 31.1 | 224 | 215 | 138.4 |
| 14_primary_corridor_valley_s41 | 526 | 766 | 352 | 592 | 3.36 | 0.003 | 0.628 | 0.369 | 187.8 | 201.4 | 131 | 230 | 2.843 | 0.560 | 1.089 | 1.307 | 1.256 | 241 | 28690 | 114797 | 1246889 | 9.53 | 19.91 | 14.5 | 6.9 | 36.8 | 17.6 | 100000 | 0 | 40000 | 1608 | 3 | 30.2 | 201 | 229 | 137.9 |
| 15_primary_polycentric_lake_s7 | 912 | 1399 | 650 | 1137 | 3.50 | 0.000 | 0.502 | 0.498 | 191.9 | 195.6 | 159 | 225 | 2.795 | 0.589 | 1.074 | 1.424 | 1.324 | 488 | 38686 | 143123 | 5398762 | 22.45 | 39.01 | 12.0 | 6.9 | 29.0 | 16.7 | 100000 | 0 | 40000 | 1098 | 0 | 35.3 | 195 | 453 | 268.8 |
| 16_primary_polycentric_lake_s17 | 946 | 1466 | 698 | 1218 | 3.49 | 0.000 | 0.510 | 0.490 | 191.1 | 194.8 | 158 | 223 | 2.782 | 0.597 | 1.041 | 1.302 | 1.293 | 521 | 38090 | 140471 | 4208753 | 25.08 | 39.68 | 11.2 | 7.1 | 27.8 | 17.6 | 100000 | 0 | 40000 | 1173 | 0 | 36.6 | 212 | 483 | 279.9 |
| 17_primary_polycentric_lake_s41 | 926 | 1448 | 691 | 1213 | 3.51 | 0.001 | 0.485 | 0.514 | 192.0 | 194.9 | 159 | 226 | 2.846 | 0.559 | 1.047 | 1.328 | 1.307 | 523 | 37938 | 134443 | 4272223 | 23.76 | 39.50 | 11.7 | 7.1 | 29.0 | 17.5 | 100000 | 0 | 40000 | 1169 | 0 | 35.7 | 202 | 489 | 278.8 |
| 18_mixed_planned_flat_s7 | 1012 | 1857 | 951 | 1796 | 3.78 | 0.001 | 0.220 | 0.779 | 190.6 | 190.7 | 184 | 197 | 1.542 | 0.995 | 1.017 | 1.278 | 1.307 | 846 | 36354 | 72215 | 3264738 | 32.52 | 38.80 | 10.9 | 9.1 | 29.2 | 24.5 | 100000 | 0 | 40000 | 765 | 0 | 31.6 | 158 | 829 | 353.8 |
| 19_mixed_planned_river_s17 | 983 | 1766 | 901 | 1684 | 3.74 | 0.001 | 0.259 | 0.740 | 190.4 | 190.7 | 184 | 197 | 1.575 | 0.993 | 1.025 | 1.409 | 1.355 | 784 | 36280 | 72193 | 3339832 | 29.97 | 39.04 | 11.2 | 8.6 | 30.0 | 23.1 | 100000 | 0 | 40000 | 573 | 1 | 31.6 | 157 | 767 | 336.6 |
| 20_mixed_planned_coast_s41 | 1027 | 1853 | 923 | 1749 | 3.79 | 0.000 | 0.210 | 0.790 | 190.5 | 190.7 | 184 | 197 | 1.486 | 0.998 | 1.010 | 1.279 | 1.306 | 827 | 36399 | 71899 | 615372 | 30.70 | 40.63 | 11.5 | 8.7 | 30.1 | 22.7 | 100000 | 0 | 40000 | 577 | 0 | 31.5 | 156 | 794 | 353.0 |
| 21_mixed_planned_valley_s7 | 482 | 775 | 359 | 652 | 3.63 | 0.003 | 0.359 | 0.638 | 190.4 | 191.1 | 184 | 197 | 1.769 | 0.970 | 1.061 | 1.361 | 1.326 | 294 | 36334 | 72718 | 941045 | 11.10 | 22.43 | 13.4 | 6.6 | 32.3 | 16.0 | 100000 | 0 | 40000 | 582 | 3 | 31.6 | 156 | 287 | 148.2 |
| 22_mixed_planned_lake_s17 | 972 | 1616 | 755 | 1399 | 3.71 | 0.000 | 0.294 | 0.706 | 190.4 | 190.7 | 184 | 197 | 1.599 | 0.991 | 1.024 | 1.380 | 1.361 | 645 | 36374 | 73841 | 4394361 | 24.63 | 41.58 | 12.5 | 7.4 | 30.7 | 18.2 | 100000 | 0 | 40000 | 770 | 0 | 32.3 | 161 | 610 | 307.8 |
| 23_mixed_polycentric_flat_s41 | 994 | 1646 | 840 | 1492 | 3.55 | 0.002 | 0.440 | 0.557 | 191.7 | 194.2 | 161 | 226 | 2.747 | 0.616 | 1.029 | 1.270 | 1.269 | 653 | 37997 | 111082 | 271188 | 30.36 | 37.64 | 10.4 | 8.4 | 27.6 | 22.3 | 100000 | 0 | 40000 | 928 | 0 | 35.4 | 197 | 624 | 316.3 |
| 24_mixed_polycentric_river_s7 | 990 | 1547 | 743 | 1300 | 3.50 | 0.000 | 0.501 | 0.499 | 192.5 | 196.9 | 159 | 226 | 2.801 | 0.586 | 1.051 | 1.358 | 1.330 | 558 | 39170 | 136997 | 1304816 | 28.77 | 38.86 | 10.4 | 7.7 | 25.8 | 19.1 | 100000 | 0 | 40000 | 1643 | 2 | 35.8 | 214 | 537 | 298.7 |
| 25_mixed_polycentric_coast_s17 | 890 | 1402 | 688 | 1200 | 3.49 | 0.000 | 0.512 | 0.488 | 190.6 | 192.8 | 156 | 222 | 2.695 | 0.645 | 1.032 | 1.265 | 1.260 | 513 | 37809 | 124594 | 1161937 | 24.53 | 35.32 | 10.9 | 7.6 | 28.0 | 19.5 | 100000 | 0 | 40000 | 1228 | 0 | 35.8 | 214 | 488 | 266.7 |
| 26_mixed_polycentric_valley_s41 | 419 | 633 | 290 | 504 | 3.48 | 0.003 | 0.514 | 0.483 | 190.5 | 199.3 | 159 | 227 | 2.934 | 0.504 | 1.117 | 1.369 | 1.335 | 215 | 38054 | 81316 | 1294649 | 9.53 | 21.14 | 12.8 | 5.8 | 30.3 | 13.7 | 100000 | 0 | 40000 | 867 | 3 | 34.6 | 181 | 209 | 121.6 |
| 27_mixed_polycentric_lake_s7 | 912 | 1399 | 650 | 1137 | 3.50 | 0.000 | 0.502 | 0.498 | 191.9 | 195.6 | 159 | 225 | 2.795 | 0.589 | 1.074 | 1.424 | 1.324 | 488 | 38686 | 143123 | 5398762 | 22.45 | 39.01 | 12.0 | 6.9 | 29.0 | 16.7 | 100000 | 0 | 40000 | 1098 | 0 | 35.3 | 195 | 453 | 268.8 |
| 28_mixed_radial_flat_s17 | 1049 | 1853 | 958 | 1762 | 3.68 | 0.000 | 0.324 | 0.675 | 190.8 | 190.8 | 150 | 249 | 3.578 | 0.005 | 1.023 | 1.169 | 1.178 | 805 | 40324 | 85795 | 292707 | 34.96 | 38.66 | 10.3 | 9.3 | 27.4 | 24.8 | 100000 | 0 | 40000 | 859 | 0 | 35.2 | 181 | 775 | 359.3 |
| 29_mixed_radial_river_s41 | 1004 | 1757 | 910 | 1663 | 3.65 | 0.001 | 0.344 | 0.654 | 190.8 | 191.5 | 150 | 250 | 3.580 | 0.003 | 1.030 | 1.252 | 1.219 | 754 | 40079 | 83396 | 1051437 | 31.82 | 38.52 | 10.7 | 8.9 | 28.6 | 23.6 | 100000 | 0 | 40000 | 949 | 2 | 34.6 | 178 | 730 | 341.5 |
| 30_mixed_radial_coast_s7 | 787 | 1364 | 703 | 1280 | 3.64 | 0.000 | 0.361 | 0.637 | 190.2 | 190.8 | 150 | 249 | 3.579 | 0.004 | 1.022 | 1.165 | 1.174 | 578 | 40234 | 86837 | 288100 | 25.17 | 32.38 | 10.5 | 8.2 | 27.9 | 21.7 | 100000 | 0 | 40000 | 940 | 0 | 35.2 | 181 | 555 | 264.1 |
| 31_mixed_radial_valley_s17 | 456 | 656 | 275 | 475 | 3.45 | 0.011 | 0.516 | 0.469 | 189.6 | 191.5 | 149 | 253 | 3.528 | 0.050 | 1.074 | 1.447 | 1.315 | 201 | 39419 | 119053 | 1483474 | 8.65 | 23.34 | 14.5 | 5.4 | 31.5 | 11.7 | 100000 | 0 | 40000 | 997 | 3 | 35.4 | 179 | 192 | 125.8 |
| 32_mixed_radial_lake_s41 | 920 | 1586 | 812 | 1478 | 3.64 | 0.001 | 0.356 | 0.643 | 190.8 | 191.5 | 151 | 251 | 3.579 | 0.004 | 1.022 | 1.222 | 1.211 | 667 | 40156 | 87404 | 4237638 | 28.29 | 40.47 | 11.0 | 7.7 | 28.7 | 20.0 | 100000 | 0 | 40000 | 670 | 0 | 35.1 | 177 | 631 | 310.6 |
| 33_mixed_corridor_flat_s7 | 834 | 1234 | 575 | 975 | 3.39 | 0.003 | 0.598 | 0.398 | 157.3 | 196.3 | 132 | 227 | 2.703 | 0.641 | 1.062 | 1.340 | 1.309 | 401 | 29232 | 117517 | 308018 | 17.80 | 30.13 | 12.0 | 7.1 | 32.2 | 19.0 | 100000 | 0 | 40000 | 1321 | 0 | 32.6 | 206 | 383 | 213.2 |
| 34_mixed_corridor_river_s17 | 833 | 1190 | 524 | 881 | 3.36 | 0.004 | 0.626 | 0.370 | 158.9 | 199.7 | 132 | 226 | 2.761 | 0.608 | 1.083 | 1.371 | 1.336 | 358 | 29761 | 136394 | 1904180 | 15.46 | 29.95 | 13.5 | 7.0 | 33.8 | 17.4 | 100000 | 0 | 40000 | 1838 | 3 | 32.3 | 210 | 332 | 208.7 |
| 35_mixed_corridor_coast_s41 | 812 | 1167 | 517 | 872 | 3.37 | 0.002 | 0.621 | 0.377 | 162.0 | 193.8 | 131 | 223 | 2.746 | 0.617 | 1.052 | 1.360 | 1.338 | 356 | 29601 | 167011 | 1110552 | 16.03 | 26.59 | 12.6 | 7.6 | 32.2 | 19.4 | 100000 | 0 | 40000 | 1239 | 0 | 33.3 | 214 | 335 | 201.5 |
| 36_mixed_corridor_valley_s7 | 549 | 793 | 359 | 603 | 3.36 | 0.003 | 0.632 | 0.365 | 188.6 | 199.2 | 133 | 230 | 2.828 | 0.569 | 1.073 | 1.460 | 1.298 | 245 | 29154 | 113854 | 2092705 | 10.09 | 20.05 | 14.2 | 7.1 | 35.5 | 17.9 | 100000 | 0 | 40000 | 1112 | 2 | 30.1 | 207 | 234 | 142.9 |
| 37_mixed_corridor_lake_s17 | 699 | 976 | 417 | 694 | 3.33 | 0.005 | 0.657 | 0.338 | 165.0 | 203.1 | 133 | 228 | 2.819 | 0.575 | 1.123 | 1.430 | 1.409 | 278 | 29061 | 116694 | 4529507 | 11.46 | 34.42 | 15.1 | 5.0 | 36.2 | 12.1 | 100000 | 0 | 40000 | 1483 | 0 | 30.4 | 220 | 261 | 172.8 |


Per-style envelope over the frozen set and gate tally:


| style | n | k | Pde | P3 | P4 | rawMed | simMed | Ho | phi | circB | rcSum | bMedAll | bP95All | bMedDev | bP95Dev | SDdev | SDhull | IDdev | IDhull | corr | devkm2 | res/km2dev | dDoor | dRoad | maxRoad | blocks | Lkm | bridges |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| planned | 8 | 3.632..3.79 | 0..0.002786 | 0.2102..0.3593 | 0.6379..0.7898 | 190.4..190.6 | 190.6..191.1 | 1.486..1.769 | 0.9696..0.9979 | 1.01..1.061 | 1.276..1.409 | 3.628e+04..3.64e+04 | 7.19e+04..7.384e+04 | 3.628e+04..3.639e+04 | 7.116e+04..7.289e+04 | 10.84..13.36 | 6.607..9.119 | 29.08..32.26 | 15.96..24.49 | 573.1..769.6 | 11.1..32.52 | 3075..9012 | 156.2..160.9 | 31.52..32.29 | 89.99..178.7 | 294..846 | 148.2..354.5 | 0..3 |
| polycentric | 14 | 3.476..3.552 | 0..0.003448 | 0.4405..0.5195 | 0.4805..0.5571 | 190.5..193.6 | 192.8..199.3 | 2.695..2.934 | 0.5039..0.6453 | 1.029..1.117 | 1.265..1.424 | 3.781e+04..4.011e+04 | 8.132e+04..1.431e+05 | 3.747e+04..3.977e+04 | 7.997e+04..1.285e+05 | 10.38..12.75 | 5.752..8.402 | 25.83..30.31 | 13.67..22.26 | 866.9..1643 | 9.534..30.36 | 3294..1.049e+04 | 181.3..214.1 | 34.57..36.64 | 110.2..192.6 | 215..653 | 121.6..316.3 | 0..3 |
| radial | 8 | 3.455..3.681 | 0..0.01091 | 0.321..0.5164 | 0.4691..0.678 | 189.6..190.8 | 190.8..191.5 | 3.528..3.58 | 0.002842..0.0503 | 1.018..1.074 | 1.161..1.447 | 3.942e+04..4.046e+04 | 8.016e+04..1.191e+05 | 3.908e+04..4.04e+04 | 8.01e+04..9.704e+04 | 10.1..14.55 | 5.387..9.38 | 27.41..31.46 | 11.65..25.26 | 670..997.3 | 8.645..35.38 | 2826..1.157e+04 | 177.1..181.4 | 34.64..35.4 | 137.5..174.2 | 201..818 | 125.8..361.8 | 0..3 |
| corridor | 8 | 3.312..3.391 | 0.001934..0.004796 | 0.5983..0.6793 | 0.3178..0.3983 | 157.3..193.4 | 193.8..203.1 | 2.703..2.843 | 0.5604..0.6407 | 1.052..1.123 | 1.307..1.46 | 2.865e+04..2.976e+04 | 1.139e+05..1.67e+05 | 2.85e+04..2.935e+04 | 8.5e+04..1.12e+05 | 11.98..15.08 | 5.021..7.578 | 32.18..36.82 | 12.06..19.4 | 1076..1838 | 9.33..17.8 | 5618..1.072e+04 | 201..223.5 | 30.1..33.27 | 129.6..188 | 226..401 | 137.9..213.2 | 0..3 |
| ALL38 | 38 | 3.312..3.79 | 0..0.01091 | 0.2102..0.6793 | 0.3178..0.7898 | 157.3..193.6 | 190.6..203.1 | 1.486..3.58 | 0.002842..0.9979 | 1.01..1.123 | 1.161..1.46 | 2.865e+04..4.046e+04 | 7.19e+04..1.67e+05 | 2.85e+04..4.04e+04 | 7.116e+04..1.285e+05 | 10.1..15.08 | 5.021..9.38 | 25.83..36.82 | 11.65..25.26 | 573.1..1838 | 8.645..35.38 | 2826..1.157e+04 | 156.2..223.5 | 30.1..36.64 | 89.99..192.6 | 201..846 | 121.6..361.8 | 0..3 |

```
PRD gate failures over 38 maps: {'segmed': 34, 'blkmed': 30, 'blkp95': 13, 'corr800': 29}
project envelope 0.8min..1.2max of 8 cities {'simp_avg_deg': (2.0368, 4.2576), 'dead_end_share': (0.0216, 0.3456), 'four_way_share': (0.1112, 0.6912), 'simp_len.median': (42.8, 140.64), 'circuity_boeing_simp': (1.0, 1.3644), 'Ho_simp': (1.6664, 4.2984), 'phi_simp': (0.0016, 1.0)}
   maps outside (of 38): {'dead_end_share': 38, 'four_way_share': 7, 'simp_len.median': 38, 'Ho_simp': 7}
Boeing 100-city observed min..max {'simp_avg_deg': (2.348, 3.548), 'dead_end_share': (0.027, 0.395), 'four_way_share': (0.061, 0.576), 'simp_len.median': (23.2, 233.0), 'circuity_boeing_simp': (1.011, 1.148), 'Ho_simp': (2.083, 3.582), 'phi_simp': (0.002, 0.899)}
   maps outside (of 38): {'simp_avg_deg': 16, 'dead_end_share': 38, 'four_way_share': 15, 'Ho_simp': 8, 'phi_simp': 8, 'circuity_boeing_simp': 1}
```


Reading: **none of the 38 frozen maps passes all PRD gates.** 34 fail the segment-median gate (lattice spacing
8000/42 = 190.5 m; only four corridor maps on non-valley terrain pass, at 157-165 m, because that style
compresses y by 0.76), 30 fail the block-median gate, 13 the block-p95 gate, 29 the 800 m corridor gate. All 38
fail the project's own dead-end envelope and median-segment envelope. Against the observed range of Boeing's
100 cities, 38 are outside on dead-end share, 16 on average degree (all planned and most radial maps
exceed the maximum 3.548), 15 on 4-way share (all planned and seven radial maps, 0.64-0.79 against a maximum of 0.576).

Style separation (pooled within-style SD over terrains and seeds; `*` = ranges disjoint):


```
pairwise separation d = |mean1-mean2| / pooled SD (within style, across terrains+seeds); axes with d>3 listed
corridor vs planned : phi=18.7* k=9.3* Pde=2.5 P4=9.4* segMed=3.9* rawMed=1.4 blkMed=32.3* blkP95=3.2* circ=3.0 IDdev=3.2 SDdev=2.3
corridor vs polycentric : phi=0.1 k=6.5* Pde=2.6 P4=6.3* segMed=1.5 rawMed=1.5 blkMed=17.9* blkP95=0.8 circ=1.4 IDdev=4.4* SDdev=3.0
corridor vs radial : phi=24.6* k=5.0* Pde=0.6 P4=5.3* segMed=3.7* rawMed=1.4 blkMed=29.4* blkP95=1.6 circ=2.6 IDdev=3.9* SDdev=2.2
planned vs polycentric : phi=15.4* k=6.2* Pde=0.4 P4=6.3* segMed=3.7* rawMed=2.1 blkMed=4.0* blkP95=4.6* circ=1.2 IDdev=1.8 SDdev=0.5
planned vs radial : phi=75.0* k=1.7 Pde=0.2 P4=1.8 segMed=1.5 rawMed=0.4 blkMed=12.3* blkP95=3.8* circ=0.3 IDdev=1.3 SDdev=0.4
polycentric vs radial : phi=21.3* k=2.5 Pde=0.4 P4=2.7 segMed=3.3* rawMed=1.7 blkMed=3.3 blkP95=2.7 circ=0.9 IDdev=0.3 SDdev=0.1
phi_simp generator range 0.002842..0.9979 | Boeing 0.002..0.899 | covered share of Boeing range: 99.9%
simp_avg_deg generator range 3.312..3.79 | Boeing 2.348..3.548 | covered share of Boeing range: 19.7%
dead_end_share generator range 0..0.01091 | Boeing 0.027..0.395 | covered share of Boeing range: 0.0%
four_way_share generator range 0.3178..0.7898 | Boeing 0.061..0.576 | covered share of Boeing range: 50.1%
simp_len.median generator range 190.6..203.1 | Boeing 23.2..233 | covered share of Boeing range: 6.0%
circuity_boeing_simp generator range 1.01..1.123 | Boeing 1.011..1.148 | covered share of Boeing range: 81.4%
Ho_simp generator range 1.486..3.58 | Boeing 2.083..3.582 | covered share of Boeing range: 99.9%
```


## 2. Demand realism of the simulated day and supply against demand

All demand numbers are recomputed from `manifest.calendar` with the same factorisation as
`v1_calendar.rs:86-110` (`mass = total * (home_mass/population) * destination_mass/support * share`, with the
`destination_choice` overrides) and cross-checked against `day.json` (`calendar_totals_fluid = [121200, 94153.9,
1000]`; `persons.requested = [115892 car, 1632 internal, 0 bus, 3674 multimodal]`).

### 2.1 Structure of the demand (what the manifest contains)

| element | value | where it is fixed |
|---|---|---|
| residents / jobs | 103,000 / 40,000 (0.388 jobs per resident) | zoning: jobs = 0.4 x requested population, `atlas_zoning.rs:317` |
| purposes (outward person trips) | work 40,000; school 5,150; service 15,450; total 60,600 | work = min(0.5 x population, jobs); service 0.2 x population split 25 % school / 75 % service, `v1_prepare_city.rs:296-299,311-316,395-399` |
| workers who never travel | 11,500 (requested 51,500, allocated 40,000) | "unassigned_home" policy; zoning creates 0.4 jobs per resident but demand requests 0.5 workers per resident |
| every outward trip has exactly one return trip | 121,200 person trip legs per day | `v1_calendar.rs:131-170` |
| departure windows (uniform inside each) | work out 07-08 (51.08 %) and 08-09 (48.92 %), back 17-19; school out 08-09, back 15-16; service out 10-11, back 13-14 | `v1_prepare_city.rs:258-270`; `prepare_city` emits a uniform 07-09 work window, this manifest carries the weights 0.5108 / 0.4892 |
| destination choice | proportional to job stock, with a per-home re-weighting table (654 rows) that keeps the stock totals | base: independent OD (`demand_representation = exact_factorized_independent_OD`); table added by `metroflow-qim-work-balance` |
| mode shares | car 0.9697, bus 0.0279, non-car 0.0025; car occupancy 1.25, bus 25 | defaults 0.60 / 0.25 / 0.15 (`v1_prepare_city.rs:415-417`), driven to 0.97 by `metroflow-qim-mode-next` |
| external (through, inbound, outbound) trips | 0 | `config = [population, 0.2, 0.0, 3600, 1000]`, external fraction literal 0 (`v1_prepare_city.rs:430`) |
| freight | 1,000 kg per day in total, 20 truck tours | `v1_prepare_city.rs:363,430` |
| dwell | 3,600 s for every activity | same config |
| signals | none (`signals = [null] x 1586`) | `v1_prepare_city.rs:446` |

### 2.2 Measured demand indicators against travel surveys

Survey sources: [NHTS] 2017 National Household Travel Survey, Summary of Travel Trends; [BTS] NHTS quick facts
(2001-02 survey); [MiD] Mobilitaet in Deutschland 2017, Kurzreport (row "Stadtregion - Mittelstaedte, staedtischer
Raum" where a settlement type is quoted). Derived comparators are marked "derived".

| indicator | simulated day | survey values | deviation |
|---|---|---|---|
| person trips per resident per day | 1.177 (121,200 / 103,000) | 3.37 [NHTS Table 3b]; 3.1 [MiD] | **35-38 % of survey level** |
| share of trips that are work trips | 66.0 % of outward trips | to/from work 17.4 % [NHTS Table 10b]; work 16 % + business 11 % [MiD] | 2.4-3.8x over-represented; shopping, leisure, escort are absent |
| travelling workers per resident | 0.388 | workers / persons 156,988k / 321,419k = 0.488 [NHTS Tables 1b-1c, derived] | 80 % |
| mode share, car (person trips) | 96.97 % in the calendar; 95.6 % of realised requests (115,892 / 121,198) | private vehicle 82.6 % [NHTS Table 9b]; car driver 46 % + passenger 15 % = 61 % [MiD Mittelstadt] | **+14 to +36 points** |
| mode share, walk + bicycle | 0.25 % "non-car" in the calendar; 79 of 60,600 outward persons realised on foot or by bicycle (0.13 %) | walk 10.5 % [NHTS]; walk 21 % + bicycle 10 % [MiD Mittelstadt] | **two orders of magnitude too low** |
| mode share, public transport | 2.79 % | 2.5 % [NHTS]; 8 % [MiD Mittelstadt] | inside the range |
| car occupancy | 1.25 | 1.67 all purposes, 1.18 to/from work [NHTS Table 16]; about 1.5 [MiD] | plausible for a commute-dominated day |
| car vehicle trips per resident per day | 0.900 (92,714 / 103,000) | 1.67 (3.37 x 0.826 / 1.67, derived from [NHTS]); 1.43 car-driver trips (3.1 x 0.46, derived from [MiD]) | 54-63 % |
| busiest hour, share of daily car vehicle trips | 20.4 % (18,970 of 93,021, hour 08-09) | 06-09 holds 16.6 % of person trips in three hours, 16-19 holds 22.1 % [NHTS Table 29]; 08-09 holds 5.5 %, the busiest hour 7.4 % [BTS] | **2.8-3.7x too peaked** |
| hours of the day with any car departure | 7 of 24 (07, 08, 10, 13, 15, 17, 18) | trips in every period of the day [NHTS Table 29] | - |
| car vehicle departures in the busiest hour per resident | 0.184 | 0.12 (1.67 x 7.4 %, derived [NHTS, BTS]); 0.11 (1.43 x 7.4 %, derived [MiD, BTS]) | 1.5-1.7x |
| trip length over the network, person-weighted (door node to door node, time-shortest path) | mean 3.28 km, median 3.27, p5 0.55, p95 6.24, max 9.37 | mean person trip 10.70 miles = 17.2 km, commute 11.46 miles = 18.4 km [NHTS Tables 3b, 27]; 39 km per day / 3.1 trips = 12.6 km (derived [MiD]) | 18-26 % of survey means; bounded by the 8 km domain (network diameter 12.3 km) |
| straight-line trip length | mean 2.37 km, median 2.18, p95 4.99 | - | - |
| share of trips shorter than 0.5 / 1 / 2 / 5 km (network) | 4.6 % / 13.6 % / 30.3 % / 80.3 % | mean walk trip 1.5 km, mean bicycle trip 3.9 km [MiD] | most trips lie in the walking and cycling distance band while 0.13 % are walked or cycled |
| free-flow duration at manifest link speeds | mean 229 s, median 227 s, p95 424 s (cars in `trips.csv`: mean 222 s, median 217 s, p95 420 s) | commute 26.6 min [NHTS Table 27]; 79 min per person per day [MiD], about 25 min per trip (derived) | 14-15 % |
| free-flow duration at the speed a car can reach (10 m/s cap) | mean 334 s, median 332 s, p95 631 s | same | 21-22 % |
| in-block walk to the single door | resident-weighted mean 144 s (201 m at 1.4 m/s), max 716 s (1,002 m) | - | added to both ends of every trip |
| trips crossing the river | 38.7 % of inter-block person trips (work 36.1 %, school 47.0 %, service 42.5 %); 50.1 % if destinations were chosen by stock alone | not comparable (city-specific) | residents south 48,557 / north 54,443; jobs south 20,820 / north 19,180 |
| trip circuity (network / straight line, summed) | 1.37 | - | - |

Reading. The peak-hour vehicle load per resident (0.18) is about 1.5-1.7x a survey-derived level, although the
daily volume is only 54-63 % of it: too few trips, all of them by car, squeezed into seven clock hours. A city
whose trips are 80 % shorter than 5 km with a 97 % car share is outside every survey row quoted above.

### 2.3 Supply

| quantity | value |
|---|---|
| street length / lane-km | 142.9 km / 337.4 lane-km (1.39 km of street and 3.28 lane-km per 1,000 residents) |
| capacity per lane | local 1,620, collector 1,800, arterial and bridge 1,980 veh/h (`frozen_city.rs:265-270`) |
| intersection model | progressive filling over receiving supply; no conflict between crossing movements, no signal (`v1_road.rs:4617-4670`, `green()` at `v1_road.rs:4309` never restricts because every signal is null) |
| jam spacing | 5 m per car (`classes[*][6]`), i.e. 200 veh/km per lane; total storage 67,514 vehicles |
| backward wave speed | 5 m/s (`v1_qim_road.rs:46`) |
| river cut | 2 bridges, each 2 lanes per direction: 2.2 veh/s = 7,920 veh/h per direction |
| doors | 234 blocks load at 198 intersection nodes (36 % of all nodes); residents per door node median 428, p95 1,213, max 2,652; jobs per door node max 1,590 (`g6:25`) |

Realism of the supply parameters. A signalised approach lane carries the saturation flow times the green ratio;
the FHWA signalised-intersection guide quotes a default ideal saturation flow of 1,900 vehicles per hour and a
planning value of about 1,710 vehicles per hour for the sum of critical lane volumes of a whole intersection
[FHWA-SIG]. Each one-lane approach of a MetroFlow intersection can discharge 1,620-1,980 veh/h simultaneously with
its crossing approach. The model's node capacity is therefore roughly twice what a signalised junction of two
streets can serve. Jam density in the literature is usually 185-250 vehicles per mile per lane, i.e. 115-155
per km [WIKI-TF]; the model stores 200 per km. Both choices make the model network more forgiving than a real one.

### 2.4 Heaviest cut and peak-hour demand over it (static, from the manifest OD)

| hour | south -> north veh/h | v/c | north -> south veh/h | v/c |
|---|---|---|---|---|
| 07-08 | 2,443 | 0.31 | 3,221 | 0.41 |
| 08-09 | 3,182 | 0.40 | **4,105** | **0.52** |
| 10-11 | 2,271 | 0.29 | 2,770 | 0.35 |
| 13-14 | 2,770 | 0.35 | 2,271 | 0.29 |
| 17-18, 18-19 | 3,153 | 0.40 | 2,391 | 0.30 |

Capacity 7,920 veh/h per direction. The river is the heaviest cut: 27 screenlines perpendicular to the valley axis
(x = 750 ... 7,250 m, every 250 m) peak at v/c 0.21 in the same hour (`out/demand2.json: screenlines_x_h8`).

Static assignment of the hourly car OD on the 1,586 links (all-or-nothing on class-capped free times, then 40
MSA iterations with a BPR cost; `demand.py`):

| hour | vehicles | max link v/c | links with v/c > 0.8 | bridges v/c | throttled link `s:g10:22>g10:23|0`: assigned flow / capacity at factor 0.1 |
|---|---|---|---|---|---|
| 07-08 | 15,673 | 0.56 | 0 | 0.24-0.48 | 1,420 / 396 veh/h = 3.6 |
| 08-09 | 18,970 | 0.69 | 0 | 0.32-0.61 | 1,842 / 396 veh/h = 4.7 |
| 17-18 | 15,341 | 0.55 | 0 | 0.24-0.47 | 1,778 / 396 veh/h = 4.5 |

With the model's own capacities no link reaches 70 % of capacity. If the lanes carried a signalised 850 veh/h
(1,900 x 0.45), the same flows would give v/c 1.4 on the western bridge approach and 1.5 on the most loaded
collector in the 08-09 hour. That counterfactual was also simulated (next section).

### 2.5 Is the network under-supplied without any capacity intervention? Direct measurement

Engine runs with the campaign binary (sha256 43e5ec9d...), the campaign spec of cell `A11_M_H0_B0_PS7_DT5`, the
same `mm.json`, and manifests that differ from the campaign manifest only in the stated field
(`sim/run.sh`, `mkman.py`, `mkman2.py`). "control" is the byte-identical campaign manifest.


| run | car person legs completed / requested | car vehicle trips completed / offered | max vehicles on road | vehicles on road at 24:00 | road offer->exit mean s | p50 s | p95 s | departure switch rate | note |
|---|---|---|---|---|---|---|---|---|---|
| campaign A11_M_H0_B0_PS7_DT5 | 34000 / 115892 (29.3 %) | 27182 / 71932 | 18893 | 18891 | 712 | 321 | 3235 | 0.4142 | evidence; window factor 0.1 |
| control (my rerun, byte-identical manifest) | (not finished) | | | | | | | | window 0.1; reproduces the campaign cell |
| throttle025 | (not finished) | | | | | | | | window factor 0.25 (990 veh/h) |
| throttle050 | 115892 / 115892 (100.0 %) | 92714 / 92714 | 2473 | 0 | 365 | 355 | 704 | 0.0009 | window factor 0.5 (1980 veh/h) |
| nothrottle | 115892 / 115892 (100.0 %) | 92714 / 92714 | 2466 | 0 | 365 | 353 | 701 | 0.0012 | windows = [] |
| nothrottle_cap045 | (not finished) | | | | | | | | windows = [], every link capacity x 0.45 |
| q04spec (window 0.1) | (not finished) | | | | | | | | window 0.1, spec without adaptive/activity/info_latency terms |


## 3. Generator limits for city types

### 3.1 What is hard-coded (file:line, all under `crates/metroflow-rust/src/`)

| item | value | where |
|---|---|---|
| street-pattern styles | whitelist `planned`, `polycentric`, `radial`, `corridor`; anything else -> "mesh domain" | `atlas_seed.rs:238-242` |
| mesh resolution | 12..=90 cells per side; spacing = size / resolution | `atlas_seed.rs:239,248` |
| non-radial meshes | all three are the same (n-1) x (n-1) quad lattice: `planned` +-2.5 % jitter; `corridor` sinusoidal axis `0.48 L + 0.12 L sin(1.6 pi x/L - 0.5)`, y compressed by 0.76, +-6 % jitter; `polycentric` sinusoidal warp 2.8 % / 2.5 % of L, +-12 % jitter | `atlas_seed.rs:301-345` (arms at 308-324) |
| radial mesh | centre (0.49 L, 0.50 L); rings every `spacing`; node count doubles when arc > 1.45 x spacing; 96 radial chains | `atlas_seed.rs:250-300` |
| centres | 2-3 fixed coordinates per style / terrain | `atlas_seed.rs:348-384` |
| terrain kinds | whitelist `flat`, `river`, `coast`, `valley`, `lake`; size >= 1000 m | `atlas_seed.rs:105-110` |
| terrain raster | `n = 64` cells per side (125 m at 8 km) regardless of mesh resolution | `atlas_seed.rs:159` |
| heights | closed-form per kind (one Gaussian hill, quadratic valley, etc.) | `atlas_seed.rs:160-201` |
| water | one polygon: N-S river (half-width 0.010 L +- 0.003 L), E-W valley river (half-width 0.007 L = 56 m), west coast, central lake ellipse | `atlas_seed.rs:113-153` |
| protected area | one ellipse | `atlas_seed.rs:154-158` |
| admissible street | both ends clear of water / protected by 14 m, grade <= 8 % | `atlas_roads.rs:213-244` |
| bridges | straight mesh chain across water, 40 m < length < 900 m, detour < 1.12, at most 3, mutual distance >= 0.13 L, always arterial 2+2 lanes, 8 m arch | `atlas_roads.rs:293-408` (limits 319-321, 336, 359-362, 395-399) |
| gateways | four fixed points (0.08 L / 0.92 L on both axes) used as arterial targets; no demand ever uses them | `atlas_roads.rs:420-427` |
| arterials | bend-penalised routes centre 0 -> other centres and gateways, plus centre chain; radial adds one orbital ring at 0.23 n | `atlas_roads.rs:429-481` |
| developed footprint | nodes with Gaussian intensity >= 0.24; radius 0.31 L (planned), 0.30 L (radial), 0.235 L (polycentric), anisotropic 0.24 L x 0.13 L (corridor) | `atlas_roads.rs:491-514` |
| infill | each admissible lattice edge inside the footprint is kept with probability 0.92 / 0.68 / 0.85 / 0.52 (planned / polycentric / radial / corridor) | `atlas_roads.rs:533-548` |
| dead ends | every degree-1 node that is not a centre, gateway or arterial end is pruned iteratively | `atlas_roads.rs:555-578` |
| hierarchy and lanes | arterial = backbone (2+2 lanes); collector = access-tree edge carrying >= max(4, targets/150) nodes (1+1); everything else local (1+1); facility only `surface` / `bridge`, layer 0, never one-way | `atlas_roads.rs:250-252,585-596,606` |
| blocks | bounded faces of the road graph; count = E - N + 1 (no parameter): 245 here, 201-846 over the frozen set | `atlas_zoning.rs:129-207` |
| developable block | simple cycle, 5,000 <= area <= 180,000 m2, 2A/P >= 20 m, clear of water / protected, raster slope <= 12 % | `atlas_zoning.rs:233-248` |
| land use | industrial within 0.085 L of a fixed "port" point; mixed within 0.10 L of a centre; commercial within 0.15 L when `face index % 5 == 0`; otherwise residential; 120 m buffer around industry | `atlas_zoning.rs:212-216,250-259,287-292` |
| densities | per net hectare (net = 0.65 x block area): residential 170 residents + 15 jobs; mixed 320 + 250; commercial 450 jobs; industrial 140 jobs | `atlas_zoning.rs:294-303` |
| allocation | residents and jobs apportioned with weight capacity x exp(-distance to nearest centre / 0.30 L); jobs = 0.4 x population | `atlas_zoning.rs:309-331` |
| doors | exactly one synthetic entry per active block, at a boundary node of the largest legal-turn component; capacity 1 veh/s | `atlas_portals.rs:125-207` (187, 197) |
| scenario matrix | population must equal 100000, horizon 86400, 3 cases, repeat 3 | `frozen_city.rs:186-203` |
| demand | work 0.5, service 0.2 of population (weekday); fixed clock windows; modes 0.60 / 0.25 / 0.15; external fraction 0; vehicle classes with 10 m/s speed cap | `v1_prepare_city.rs:258-270,296-299,415-417,430,442-445` |
| physical link parameters | speed 8.33 / 13.89 / 16.67 / 25 m/s, capacity 0.45 / 0.50 / 0.55 / 0.60 veh/s per lane by hierarchy; speed / (1 + 3 x grade); curvature cap sqrt(2/k) | `frozen_city.rs:265-299` |

### 3.2 Measured limits (existing binary `metroflow-atlas-generate`, outputs in `/tmp/rv_city/gen/`)

Reproduction check: `corridor valley 8000 42 7 100000` gives 549 nodes / 793 sections / 245 blocks, as frozen map 12.


| tag | ok | wall | nodes | sect | links | blocks | devblk | res | unplaced | portals | unserved | bridges | k | Pde | P4 | rawMed | bMed | bP95 | corr | devkm2 | Ho | phi | SDdev | IDdev | dDoor | hcap | msg |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| planned_flat_8000_42_s7_p100000 | True | 0.16 | 1012 | 1857 | 3714 | 846 | 829 | 100000 | 0 | 829 | 0 | 0 | 3.777 | 0.0011 | 0.779 | 190.6 | 36354 | 72215 | 765 | 32.52 | 1.542 | 0.995 | 10.9 | 29.2 | 158 | 374823 | None |
| planned_flat_8000_48_s7_p100000 | True | 0.22 | 1326 | 2454 | 4908 | 1129 | 1110 | 100000 | 0 | 1110 | 0 | 0 | 3.795 | 0.0016 | 0.798 | 166.7 | 27829 | 55106 | 503 | 33.21 | 1.51 | 0.997 | 12.3 | 37.8 | 136 | 386607 | None |
| planned_flat_8000_56_s7_p100000 | True | 0.29 | 1793 | 3332 | 6664 | 1540 | 1521 | 100000 | 0 | 1521 | 0 | 0 | 3.803 | 0.0012 | 0.806 | 142.9 | 20458 | 40552 | 440 | 33.41 | 1.502 | 0.997 | 14.2 | 51.0 | 116 | 387236 | None |
| planned_flat_8000_64_s7_p100000 | False | 0.23 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "degenerate centreline" } |
| planned_flat_8000_72_s7_p100000 | False | 0.26 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Resource, message: "road group bound" } |
| planned_flat_8000_80_s7_p100000 | False | 0.3 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Resource, message: "road group bound" } |
| planned_flat_8000_90_s7_p100000 | False | 0.38 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Resource, message: "road group bound" } |
| corridor_valley_8000_48_s7_p100000 | True | 0.86 | 743 | 1076 | 2152 | 334 | 317 | 100000 | 0 | 317 | 0 | 3 | 3.343 | 0.002 | 0.347 | 166.1 | 22197 | 115390 | 1610 | 10.66 | 2.799 | 0.586 | 16.0 | 46.5 | 202 | 145568 | None |
| corridor_valley_8000_56_s7_p100000 | True | 0.95 | 1015 | 1471 | 2942 | 457 | 446 | 100000 | 0 | 446 | 0 | 3 | 3.38 | 0.003 | 0.386 | 140.3 | 16428 | 73641 | 730 | 12.04 | 2.822 | 0.573 | 16.5 | 54.7 | 174 | 164705 | None |
| corridor_valley_8000_64_s7_p100000 | True | 1.08 | 1374 | 1981 | 3962 | 608 | 590 | 100000 | 0 | 590 | 0 | 1 | 3.373 | 0.0 | 0.373 | 120.9 | 12776 | 48290 | 812 | 12.25 | 2.823 | 0.572 | 19.0 | 72.1 | 151 | 164890 | None |
| corridor_valley_8000_72_s7_p100000 | True | 0.95 | 803 | 1172 | 2344 | 370 | 356 | 84701 | 15299 | 356 | 15299 | 0 | 3.327 | 0.0018 | 0.331 | 95.1 | 9974 | 47713 | 869 | 6.03 | 2.776 | 0.6 | 19.9 | 92.0 | 130 | 84701 | None |
| polycentric_river_8000_56_s17_p100000 | True | 1.04 | 1763 | 2821 | 5642 | 1059 | 1025 | 100000 | 0 | 1025 | 0 | 3 | 3.501 | 0.0 | 0.501 | 144.2 | 21834 | 67932 | 1306 | 31.09 | 2.743 | 0.619 | 13.1 | 45.4 | 173 | 368405 | None |
| radial_flat_8000_56_s7_p100000 | False | 0.22 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "degenerate ground centreline" } |
| polycentric_river_8000_64_s17_p100000 | True | 1.19 | 2309 | 3742 | 7484 | 1434 | 1380 | 100000 | 0 | 1380 | 0 | 3 | 3.512 | 0.0 | 0.512 | 125.6 | 16517 | 50830 | 1410 | 31.68 | 2.728 | 0.627 | 14.9 | 59.8 | 150 | 373670 | None |
| radial_flat_8000_64_s7_p100000 | False | 0.3 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "degenerate ground centreline" } |
| planned_flat_4000_21_s7_p100000 | True | 0.05 | 242 | 424 | 848 | 183 | 177 | 81774 | 18226 | 177 | 18226 | 0 | 3.776 | 0.0049 | 0.785 | 190.7 | 36375 | 72006 | 764 | 6.86 | 1.639 | 0.987 | 11.8 | 29.8 | 154 | 81774 | None |
| planned_flat_4000_42_s7_p100000 | True | 0.2 | 1011 | 1851 | 3702 | 841 | 809 | 91910 | 8090 | 809 | 8090 | 0 | 3.776 | 0.0011 | 0.778 | 95.3 | 9090 | 18076 | 382 | 7.98 | 1.545 | 0.995 | 22.1 | 118.4 | 81 | 91910 | None |
| planned_flat_6000_42_s7_p100000 | True | 0.17 | 1013 | 1857 | 3714 | 845 | 828 | 100000 | 0 | 828 | 0 | 0 | 3.779 | 0.0011 | 0.781 | 142.9 | 20452 | 40602 | 574 | 18.31 | 1.545 | 0.995 | 14.5 | 51.8 | 116 | 210869 | None |
| planned_flat_12000_42_s7_p100000 | True | 0.16 | 1016 | 1860 | 3720 | 845 | 824 | 100000 | 0 | 824 | 0 | 0 | 3.777 | 0.0011 | 0.779 | 285.8 | 81794 | 162529 | 858 | 72.44 | 1.555 | 0.994 | 7.3 | 13.1 | 234 | 835721 | None |
| planned_flat_12000_63_s7_p100000 | True | 0.37 | 2276 | 4223 | 8446 | 1948 | 1925 | 100000 | 0 | 1925 | 0 | 0 | 3.794 | 0.0009 | 0.795 | 190.5 | 36370 | 72650 | 760 | 76.2 | 1.5 | 0.997 | 10.6 | 28.5 | 160 | 884519 | None |
| planned_flat_16000_84_s7_p100000 | False | 0.35 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Resource, message: "road group bound" } |
| corridor_valley_8000_42_s7_p20000 | True | 0.8 | 549 | 793 | 1586 | 245 | 234 | 20000 | 0 | 234 | 0 | 2 | 3.359 | 0.0028 | 0.365 | 188.6 | 29154 | 113854 | 1112 | 10.09 | 2.828 | 0.569 | 14.2 | 35.5 | 207 | 135236 | None |
| corridor_valley_8000_42_s7_p50000 | True | 0.78 | 549 | 793 | 1586 | 245 | 234 | 50000 | 0 | 234 | 0 | 2 | 3.359 | 0.0028 | 0.365 | 188.6 | 29154 | 113854 | 1112 | 10.09 | 2.828 | 0.569 | 14.2 | 35.5 | 207 | 135236 | None |
| corridor_valley_8000_42_s7_p200000 | True | 0.81 | 549 | 793 | 1586 | 245 | 234 | 135236 | 64764 | 234 | 64764 | 2 | 3.359 | 0.0028 | 0.365 | 188.6 | 29154 | 113854 | 1112 | 10.09 | 2.828 | 0.569 | 14.2 | 35.5 | 211 | 135236 | None |
| corridor_valley_8000_42_s7_p300000 | True | 0.87 | 549 | 793 | 1586 | 245 | 234 | 135236 | 164764 | 234 | 164764 | 2 | 3.359 | 0.0028 | 0.365 | 188.6 | 29154 | 113854 | 1112 | 10.09 | 2.828 | 0.569 | 14.2 | 35.5 | 211 | 135236 | None |
| corridor_valley_8000_42_s7_p500000 | True | 0.86 | 549 | 793 | 1586 | 245 | 234 | 135236 | 364764 | 234 | 364764 | 2 | 3.359 | 0.0028 | 0.365 | 188.6 | 29154 | 113854 | 1112 | 10.09 | 2.828 | 0.569 | 14.2 | 35.5 | 211 | 135236 | None |
| planned_flat_8000_42_s7_p200000 | True | 0.19 | 1012 | 1857 | 3714 | 846 | 829 | 200000 | 0 | 829 | 0 | 0 | 3.777 | 0.0011 | 0.779 | 190.6 | 36354 | 72215 | 765 | 32.52 | 1.542 | 0.995 | 10.9 | 29.2 | 158 | 374823 | None |
| planned_flat_8000_42_s7_p500000 | True | 0.21 | 1012 | 1857 | 3714 | 846 | 829 | 374823 | 125177 | 829 | 125177 | 0 | 3.777 | 0.0011 | 0.779 | 190.6 | 36354 | 72215 | 765 | 32.52 | 1.542 | 0.995 | 10.9 | 29.2 | 159 | 374823 | None |
| planned_flat_8000_42_s7_p1000000 | True | 0.21 | 1012 | 1857 | 3714 | 846 | 829 | 374823 | 625177 | 829 | 625177 | 0 | 3.777 | 0.0011 | 0.779 | 190.6 | 36354 | 72215 | 765 | 32.52 | 1.542 | 0.995 | 10.9 | 29.2 | 159 | 374823 | None |
| gridiron_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| organic_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| superblock_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| linear_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| cul_de_sac_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| grid_core_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| ring_radial_flat_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| planned_hills_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "landscape domain" } |
| planned_delta_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "landscape domain" } |
| planned_island_8000_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "landscape domain" } |
| planned_flat_8000_11_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| planned_flat_8000_91_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "mesh domain" } |
| planned_flat_900_42_s7_p100000 | False | 0.0 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | Error: CoreError { kind: Value, message: "landscape domain" } |


Reading of the sweep:

* **Resolution is the only grain control and it is fragile.** planned/flat at 8 km: n = 48 and 56 succeed and move
  the segment median to 166.7 m and 142.9 m and the block median to 27,829 m2 and 20,458 m2 (the four PRD geometry
  gates I compute then pass); n = 64 fails with "degenerate centreline" (the lattice coincides with the 64-cell
  terrain raster, `frozen_city.rs:225-243`); n = 72, 80, 90 fail with "road group bound" (more than 10,000
  directed links, `frozen_city.rs:343`). radial/flat fails at n = 56 and 64 ("degenerate ground centreline",
  `terrain_validation.rs:116`). So the documented range 12..=90 is not usable above about 60 at 8 km.
* corridor/valley (the simulated type): n = 56 gives 140 m segments, block median 16,428 m2, corridor 730 m,
  100,000 residents placed. n = 64 keeps a single bridge. n = 72 loses all bridges and half the city
  (803 nodes, 84,701 residents placed, 15,299 unplaced) because blocks fall under the 5,000 m2 floor and the
  bridge rule finds no straight chain.
* **Streets do not depend on population.** 20,000, 50,000 and 100,000 residents give the identical 549-node
  network (7.1, 2.9, 1.4 km of street per 1,000 residents). Above the fixed density capacity (135,236 for
  valley/corridor, 374,823 for planned/flat at 8 km / 42) residents are reported as unplaced and
  `v1_prepare_city.rs:300-306` then refuses the city.
* Domain size works as a scale factor (6 km / 42 gives 143 m blocks) but 4 km / 42 (95 m blocks) can place only
  91,910 of 100,000 residents: grain and population are coupled through the fixed density table.
* Unknown styles (`gridiron`, `organic`, `superblock`, `linear`, `cul_de_sac`, and the retired generator's
  `grid_core`, `ring_radial`) and unknown terrains are rejected.

### 3.3 City forms: what exists today and what cannot be produced

Produced today (38 frozen maps): one lattice family in three deformations plus a ring-radial mesh, each on five
analytic terrains, with 0-3 bridges and 2-3 fixed centres. Orientation order separates planned (0.97-1.00),
polycentric / corridor (0.50-0.65) and radial (0.003-0.05). In grain all are one city: simplified median segment
190.6-203.1 m (6 % of the range of Boeing's 100 cities), dead-end share 0-0.011 (0 % of that range, and outside
it), block median 28,650-40,460 m2. `corridor` and `polycentric` are indistinguishable in orientation (d = 0.1)
and differ only through the infill probability and the 0.76 compression.

| form | status | blocking mechanism |
|---|---|---|
| gridiron, square, 190 m | produced (`planned`) | - |
| gridiron, fine (60-120 m) or rectangular (e.g. 80 x 270 m) | not producible at 8 km | isotropic lattice; link cap 10,000 (`frozen_city.rs:343`); n = 64 degeneracy with the terrain raster (`atlas_seed.rs:159`) |
| radial-concentric | produced (`radial`), fixed centre, one orbital, fails at n >= 56 on flat terrain | `atlas_seed.rs:250-300`, `atlas_roads.rs:441-481` |
| organic / irregular | not producible: only a smooth sinusoidal warp of the lattice, every street a straight node-to-node line, segment-length CV 0.10-0.19 against 0.64-1.29 in the real extracts | `atlas_seed.rs:319-324`; `atlas_roads.rs:60-80` (`ground` samples a straight line) |
| linear / corridor | one hard-wired E-W sinusoidal axis with fixed amplitude and wavelength | `atlas_seed.rs:312-318,361-374` |
| polycentric | 3 fixed centres; the number, position and weight of centres are not parameters | `atlas_seed.rs:348-384` |
| superblock (arterial grid with a different inner pattern) | not producible: hierarchy follows routes between centres, not position; no periodic arterial grid; only 2+2 / 1+1 lanes; no one-way | `atlas_roads.rs:429-439,585-596` |
| cul-de-sac suburban / dendritic | not producible: dead ends are pruned and a face containing a spur is zoned as open space | `atlas_roads.rs:555-578`, `atlas_zoning.rs:233` |
| expressway / ramps / grade separation | not produced by `atlas_*` although the consumers accept `expressway`, `mainline`, `ramp`, layer 1 | consumer: `frozen_city.rs:269-294`; a separate road-only fixture generator exists (`restored_atlas.rs:446`, styles `grid_core`, `organic`, `superblock_mixed`, `ring_radial`, 400 m grid, no blocks, no snapshot) |
| mixed fabric in one city (core, extension, fringe) | not producible: one style string per city | `atlas_generate.rs:14-24` |
| population-dependent extent | not producible | roads are built before and without the population (`atlas_generate.rs:24-27`) |

### 3.4 Minimal seams for a new street-pattern grammar

1. **External snapshot seam (no Rust change).** `metroflow-native-city prepare MATRIX CASE THREADS STEP OUT_DIR
   CITY_JSON` (`bin/metroflow-native-city.rs:14-35`) feeds any `metroflow_city_v1` JSON to
   `v1_prepare_city::prepare_snapshot` (`v1_prepare_city.rs:278-286`) -> `frozen_city::bind_snapshot`
   (`frozen_city.rs:421-439`). Tested here: a snapshot with `identity: ""` is accepted and bound
   (`seam/out_blank_identity`); a wrong identity is rejected ("native snapshot digest differs"). The identity is
   the SHA-256 of the serde_json bytes with a blank identity, so a generator in another language should leave it
   blank. Wrinkle: the receipt then prints `city_identity: ""` although the manifest carries the computed one.
2. **Candidate-graph seam inside the generator.** `atlas_seed::mesh` (`atlas_seed.rs:237-346`) returns
   `Mesh { xy, pairs, chains }` (`atlas_seed.rs:216-236`): candidate nodes, candidate undirected edges, and
   straight chains (used only to propose bridges). Admissibility, bridges, backbone, access trees, infill, zoning
   and doors are downstream and pattern-agnostic. A new grammar is one more arm of `mesh`.
3. **Style-conditioned constants outside `mesh`** that a grammar must also own: centres
   (`atlas_seed.rs:348-384`), footprint intensity (`atlas_roads.rs:491-511`), infill probability
   (`atlas_roads.rs:533-539`), orbital rule (`atlas_roads.rs:441-481`), hierarchy and lanes
   (`atlas_roads.rs:585-596`), dead-end pruning (`atlas_roads.rs:555-578`).
4. **Block extraction** `atlas_zoning::faces` / `zoning` (`atlas_zoning.rs:129-207,209-331`): needs spur removal
   before the simple-cycle test for any pattern with dead ends, and a land-use / density rule per grammar.
5. **Doors** `atlas_portals::generate` (`atlas_portals.rs:125-207`).

### 3.5 Format a new generator must emit, and the invariants the consumers check

Snapshot `metroflow_city_v1` (struct `RawCity`, `frozen_city.rs:99-109`; unknown keys are ignored, so `roadmap.style`,
`roadmap.rejected`, `landscape.kind`, `landscape.seed`, `blocks[].xy` and `blocks[].use` are **not consumed**).

| field | content | invariant | checked at |
|---|---|---|---|
| `schema`, `identity_scheme` | `metroflow_city_v1`, `metroflow_native_city_v1` | exact strings | `frozen_city.rs:422-426` |
| `identity` | `""` or SHA-256 of the snapshot serialised with blank identity | must match when non-empty | `frozen_city.rs:427-434` |
| `requested_population`, `unplaced_residents` | integers | sum of block residents + unplaced = requested; preparation requires unplaced = 0 | `frozen_city.rs:519-526`; `v1_prepare_city.rs:300-306` |
| `roadmap.terrain` | `n`, `spacing_m`, `heights_m[(n+1)^2]`, `water[]`, `protected[]` (rectangles), `bridge_rows[]` | 1 <= n <= 4096, finite heights, valid rectangles | `terrain_validation.rs:47-70` |
| `landscape.terrain` | same object | must equal `roadmap.terrain` exactly | `terrain_validation.rs:286-290` |
| `landscape.water[]`, `.protected[]` | polygons `points`, `bounds` | >= 3 finite points, `bounds` = bounding box, simple polygon | `terrain_validation.rs:291-299` |
| `roadmap.nodes[]` | `id`, `layer`, `xyz` | unique non-empty id, layer 0 or 1, finite | `frozen_city.rs:441-456` |
| `roadmap.sections[]` | `id`, `start`, `end`, `facility`, `hierarchy`, `points[]`, `length_m`, `max_grade`, `forward_lanes`, `backward_lanes`, `ramp_purpose`, `failure_group` | unique id; start != end, both registered; >= 2 finite points; first / last point equal the node `xyz` exactly; length > 0; 0 <= grade <= 0.12; at least one lane | `frozen_city.rs:244-264,325-333` |
| - `hierarchy` | `local`, `collector`, `arterial`, `expressway` | whitelist (sets speed, capacity, priority) | `frozen_city.rs:265-270` |
| - `facility` and layers | `surface` / `bridge`: both ends layer 0; `mainline`: both layer 1, forward only; `ramp`: `on_ramp` 0->1 or `off_ramp` 1->0, exactly one forward lane | whitelist and layer rules | `frozen_city.rs:271-295` |
| - geometry against terrain | surface points lie on the terrain (1e-7 m); `length_m` and `max_grade` equal the recomputed ground profile (1e-6, 1e-8); non-surface needs a non-empty `failure_group`; deck never below ground (mainline >= 5 m) | exact recomputation | `terrain_validation.rs:337-377` |
| - footprint | half-width (3.5 x lanes + 2)/2 clear of protected polygons; surface and ramp also clear of water | | `terrain_validation.rs:378-387` |
| - planarity | no self-crossing; two sections may touch only at a shared end node (otherwise 5 m vertical clearance) | | `terrain_validation.rs:388-397,398-490` |
| - centreline | consecutive distinct points must not be nearly coincident ("degenerate centreline"); curvature caps speed | | `frozen_city.rs:225-243,297-300` |
| - size | at most 10,000 directed links | | `frozen_city.rs:343-345` |
| derived by the consumer | directed links `<id>|0`, `<id>|1`, capacity = per-lane capacity x lanes, storage = length x lanes, all turns except U-turns | not supplied by the generator | `frozen_city.rs:301-375` |
| `blocks[]` | `id`, `boundary[]` (node ids), `area_m2`, `perimeter_m`, `residents`, `jobs`, `housing_capacity`, `job_capacity` | unique id; >= 3 layer-0 nodes; every consecutive boundary pair is a registered surface / bridge section; counter-clockwise shoelace area and perimeter equal the stored values (1e-5 + 1e-8 relative); residents <= housing capacity; jobs <= job capacity | `frozen_city.rs:457-518` |
| - developed blocks | capacity > 0 | simple polygon, <= 256 vertices, no repeated vertex, non-zero area; clear of water and protected polygons | `frozen_city.rs:540-556`; `v1_area.rs:108-161`; `terrain_validation.rs:302-312` |
| - active blocks (residents or jobs > 0) | | same polygon rules; with both residents and jobs at most 141 triangles (pair budget 20,000); access law at most 256 two-second bins | `v1_prepare_city.rs:96-106`; `v1_area.rs:331-338,351-358` |
| `portals[]` | `id`, `block_id`, `node_id` | unique id; block exists; node is on that block's boundary and on layer 0; door must lie on the boundary polygon | `frozen_city.rs:527-538`; `v1_area.rs:295-301` |
| - one door per block | not checked, **silently required**: a block with two portals loses its car node (`car = None`, empty `car_law`) | tested (`seam/out_two_portals`: 3 activities with null car node, no error) | `v1_prepare_city.rs:108-118` |
| - a block with stock and no portal | not checked: empty access laws, no error | | `v1_prepare_city.rs:119-125` |
| job support | sum of block jobs > 0 | | `v1_prepare_city.rs:307-310` |
| fixed bus fleet | >= 2 door stops with unique geometry and a legal route between consecutive stops | | `v1_prepare_city.rs:171-252` |
| engine (QIM) | every link longer than step x fastest class speed (50 m at the campaign's 5 s step, 12.5 m at 1.25 s) and than step x wave speed; a vehicle footprint must fit the storage of every link on its route | | `v1_qim_road.rs:450-456,688` |
| scenario matrix | population = 100000 etc.; not compared with the snapshot population on the `prepare` path (the 103,000 city proves it) | | `frozen_city.rs:186-203`; `v1_prepare_city.rs:300-306` |

Manifest `metroflow_native_declaration_v1` is produced from the snapshot by `prepare_city`
(`v1_prepare_city.rs:287-449`); a new generator does not write it. Its `static` block holds `step_s`, budgets,
`activities`, `intrazonal_laws`, `groups` ([length, speed, capacity, capacity, storage, priority] per directed
link), `signals` (all null; the engine accepts `[cycle, green, offset]` per link, `v1_qim_route.rs:120`),
`classes`, `class_names`, `incoming`, `windows`, `link_ids`, `route_arcs`, `route_costs`, `allowed_turns`,
`corridors`, `corridor_routes`, depot; its `calendar` block holds `labels`, `profiles`, `homes`, `targets`,
`modes`, `laws`, `freight`, `config`, `constants`, `freight_profile` (+ `destination_choice` added by campaign tools).

Consequence for realistic grain: the engine's rule "link longer than step x 10 m/s" excludes links shorter than
50 m at the campaign step. The PRD allows a segment median down to 40 m, and the real extracts have 5 % of
segments under 10-17 m. A realistic fine-grained map therefore needs either a smaller step or a link-merging rule
in the compiler; this is a consumer-side blocker, not a generator one.


## 4. Proposed acceptance criteria and where the current city stands

All criteria are computable from a snapshot (and, for group C, a manifest) with the scripts above. Thresholds come
from the PRD (unchanged), from the observed ranges in [B19] / [B20], from [UNH], from the surveys, or from the
committed real extracts; the origin is given for each. "Current" = the simulated 103,000-resident city.

### 4.1 (i) "A realistic 100,000-resident city map"

| id | criterion | threshold | origin | current | verdict and margin |
|---|---|---|---|---|---|
| A1 | weak components | 1 | PRD | 1 | pass |
| A2 | physical segment median | 40-180 m | PRD | 188.6 m | **fail, +4.8 %** |
| A3 | segments shorter than 10 m | at most 2 % | PRD | 0 % | pass (the gate itself rejects 6 of 7 real extracts, and the engine rejects links under 50 m at a 5 s step) |
| A4 | bounded-block median area | 3,000-30,000 m2 | PRD | 29,154 m2 | pass, 2.8 % from the cap |
| A5 | bounded-block p95 area | at most 120,000 m2 | PRD | 113,854 m2 | pass, 5.1 % margin |
| A6 | longest branch-free developed corridor | at most 800 m | PRD | 1,112 m | **fail, +39 %** |
| A7 | developed-cell road access distance | at most 400 m | PRD | 136 m | pass |
| A8 | developed block frontage | 100 % | PRD | 100 % | pass |
| B1 | dead-end share (simplified graph) | 0.05-0.40 | [B19] 0.027-0.395; [B20] urbanized areas 0.077-0.416 | 0.0028 | **fail, 18x below the floor** |
| B2 | 4-way share | 0.05-0.58 | [B19] 0.061-0.576 | 0.365 | pass |
| B3 | streets per node | 2.2-3.55 | [B19] 2.348-3.548; [B20] 2.223-3.217 | 3.359 | pass (above every US urbanized area) |
| B4 | median segment length, simplified graph | 50-150 m | project envelope 42.8-140.6 m; [OSM] 52-122 m; [B20] city / town median of mean segment length 145 m | 199.2 m | **fail, +33 %** |
| B5 | coefficient of variation of segment length | at least 0.5 | [OSM] 0.64-1.29 | 0.19 | **fail, 2.6x below** |
| B6 | edge circuity, and curved streets present | 1.01-1.15; share of non-straight sections > 0 | [B19] 1.011-1.148 | 1.0735; 0 % curved | pass / **fail** (every section is a straight node-to-node line) |
| B7 | orientation entropy | 2.08-3.58 nats | [B19] | 2.83 | pass |
| B8 | arterial spacing | 800-1,000 m, i.e. 2.0-2.5 km of arterial per km2 | [UNH] | 2.56 km/km2 of developed area (about 780 m) | marginal: 2 % denser than the band |
| B9 | street length per resident at the stated density | at least 1.2 m (18 km/km2 at 15,000 residents/km2) | [UNH], derived | 1.39 m | pass |
| B10 | street density on developed land | at least 18 km/km2 | [UNH], applied to developed land | 14.2 km/km2 | **fail, -21 %** |
| C1 | resident-weighted distance from dwelling to the point where the block loads onto the network | mean at most 100 m, max at most 400 m | PRD access distance applied to the door instead of the nearest road | 201 m (geodesic), max 1,002 m | **fail, 2.0x / 2.5x** |
| C2 | doors | at least one per street frontage of a block, or one per 150 m of frontage | proposed | exactly 1 per block, at a corner intersection | **fail** (format also degrades silently with more than one door) |
| C3 | river / barrier crossings: peak cut v/c with one crossing removed | at most 0.9 | proposed (N-1 rule) | 4,105 / 3,960 = 1.04 with model capacities | **fail, +15 %** |
| C4 | lane capacity and junction model | approach capacity at most 1,900 x green ratio; crossing movements share the junction | [FHWA-SIG] | 1,620-1,980 veh/h per lane on every approach at once, no signals | **fail, about 2x** |
| C5 | jam spacing | 6.4-8.7 m per car (185-250 vehicles per mile per lane) | [WIKI-TF] | 5.0 m | **fail, -22 %** |
| C6 | car free-flow speed consistent with the link speeds used for routing | ratio realised / routing free time within 1 +- 0.1 | internal consistency | 1.42-1.46 | **fail** |
| C7 | person trips per resident per day | 2.5-4.0 | [NHTS] 3.37; [MiD] 3.1 | 1.18 | **fail, -53 %** |
| C8 | car share of person trips; walk + bicycle share | at most 0.85; at least 0.10 | [NHTS] 0.826 / 0.105; [MiD] 0.61 / 0.31 | 0.97; 0.0013 | **fail, +12 points; 77x below** |
| C9 | share of daily car trips in the busiest hour | at most 0.12 | [BTS] busiest hour 7.4 % | 0.204 | **fail, +70 %** |
| C10 | work share of trips | at most 0.30 | [NHTS] 17.4 %; [MiD] 16 % + 11 % | 0.66 | **fail, 2.2x** |
| C11 | external (inbound, outbound, through) trips | greater than 0, stated share | proposed | 0 | **fail** |
| C12 | workers with a job inside the model | requested workers = allocated workers, or the remainder commutes out | internal consistency | 11,500 of 51,500 stay home | **fail, 22 %** |

Tally for the current city: group A (PRD) 6 of 8 pass; group B 5 of 10 pass (B6 counted as fail, B8 counted as pass); group C 0 of 12.

### 4.2 (ii) "Morphologically distinct city types"

Axis groups: orientation {phi}; connectivity {streets per node, dead-end share, 4-way share}; grain {median segment
length, segment-length CV, block median, block CV}; shape {edge circuity, share of curved sections}; hierarchy
{arterial spacing, lane mix}; footprint {elongation, number of centres}.

| id | criterion | threshold | current (38 frozen maps, 4 declared styles) | verdict |
|---|---|---|---|---|
| D1 | every type passes the realism gates of 4.1 groups A and B | all | 0 of 38 maps pass group A; 38 of 38 fail B1 and B4 | **fail** |
| D2 | every pair of types differs by at least 25 % of the [B19] range and by d >= 3 (pooled within-type SD over terrains and seeds) on axes from at least three groups | all pairs | 1 of 6 pairs (corridor - planned); planned - radial and polycentric - radial differ on orientation only; corridor - polycentric on 4-way share only (`out/separation2.txt`) | **fail, 5 of 6 pairs** |
| D3 | the type set spans at least 50 % of the [B19] range on at least 5 of 7 indicators (phi, Ho, streets per node, dead-end share, 4-way share, median segment, circuity) | 5 of 7 | phi 99.9 %, Ho 99.9 %, circuity 81 %, 4-way 50.1 %, streets per node 19.7 %, median segment 6.0 %, dead-end share 0 % -> 4 of 7 | **fail** (grain and dead ends) |
| D4 | pre-registered signature per type, tested on at least 3 seeds x 3 terrains: gridiron phi >= 0.6 and 4-way >= 0.40 ([B19] Chicago, Detroit, Seattle); organic phi <= 0.1, 4-way <= 0.25, median segment <= 80 m ([B19] Boston, Seoul; [OSM] Prague); cul-de-sac suburban dead-end share >= 0.25, streets per node <= 2.7, circuity >= 1.06 ([B19] Charlotte); radial-concentric >= 70 % of street length within +-15 degrees of radial or tangential to the centre; linear footprint elongation >= 3 with >= 60 % of arterial length within +-20 degrees of the axis; polycentric >= 3 job peaks each >= 10 % of jobs and >= 1.5 km apart; superblock arterial cells of 16-100 ha containing >= 4 local blocks | each declared type | `planned` meets the gridiron signature (phi 0.97-1.00, 4-way 0.64-0.79); `radial` not evaluated on the radial / tangential test; organic, cul-de-sac, superblock have no generator; `corridor` and `polycentric` not evaluated on elongation / job peaks | **needs evidence**; three signatures unreachable today |
| D5 | segment length and block size respond to a documented grain parameter over at least a factor 2 without validator failure | factor 2 | resolution 42 -> 56 gives a factor 1.33; 64 and above fail on planned / flat and radial / flat | **fail** |
| D6 | street network extent responds to population | monotone | identical network for 20,000, 50,000, 100,000 residents | **fail** |

