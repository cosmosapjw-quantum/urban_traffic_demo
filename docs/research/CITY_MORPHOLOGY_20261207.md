# City morphology, limits and a grown 100,000-resident city (2026-12-07)

Branch `research/city-morphology-audit-20261207`, from `51d03e51`. Research identity throughout:
no main merge, no release, no change to the original V03 exact lane, its 0/9 and 0/3 status, the
original checkpoint, or the AKM4 E1 and E9 verdicts. The 600 s / 4 GiB design targets and the
7,200 s / 8 GiB hard limits are unchanged; every run below is under `prlimit --as=8589934592`
and `timeout 7200`.

## 1. What was asked and what this round did

After the adversarial audit (`docs/research/audit_20261207/`, appendix of
`metroflow_scientific_report.md`) the request was a wider range of city types and a realistic
city of about 100,000 residents, simulated. The first generator of this round (`atlas_morph`,
lattice-based, commit `b6809bc8`) produced valid cities, but its maps read as planned towns
without fine local streets. Mapped towns were therefore studied (aggregate statistics only;
no geometry transplanted, nothing fetched at runtime), the two limits that kept generated
cities coarse were reconsidered, and a second generator (`atlas_grow`) grows the street
fabric by subdivision.

## 2. Limits reconsidered

**Link guard.** Frozen cities are compiled with a bound of 10,000 directed links. Mapped towns
of this size need more: over the 38 towns of section 3 the street network (drivable roads,
pedestrian streets and service alleys) has 1,744 to 19,120 directed links (median 6,600) and
the access network 2,156 to 20,348 (median 9,800); 8 towns exceed 10,000 on the first, 17 on
the second. The bound for native snapshots is now 40,000 (`frozen_city::SNAPSHOT_LINK_BOUND`);
frozen cities keep 10,000. The engine cost grows with links: about 3.7 ms per link per
simulated day on the lattice cities at a 2.5 s step, and 172 s of simulation for the 8,636
links of the grown city of section 6 at 1.25 s (on a machine shared with other jobs). Scaled to
20,000 links that is under 7 minutes, well inside the 7,200 s limit.

**Memory.** The dense demand calendar emits an outward and a return leg for every home block,
purpose, destination block and mode, so it grows as 18·H·D (H home blocks, D job blocks). Five
lattice cities with the same 57,400 car trips used 0.98 to 4.67 million legs and 0.69 to
3.19 GB peak RSS, 0.68 to 0.75 kB per leg whatever the number of links
(`results/city_morphology_20261207/limits/dense_scaling.json`). A town with fine blocks has
many more H and D, so the dense calendar, not the road network, would hit 8 GiB first. The
8 GiB limit stays; the calendar changed instead. With `calendar.realization =
"systematic_integer_v1"` the same systematic sampling that QIM applies to the dense calendar
runs while the calendar is enumerated, and only legs that receive a vehicle or a person are
stored, with their fractional amounts unchanged and their dense row ordinals kept as phase keys.
On the lattice flagship this kept 105,859 of 2,603,009 legs, cut peak RSS from 1.79 to 0.166 GB
and wall time from 72.9 to 31.0 s, with every vehicle trip (81,644 rows) and person trip
(47,960 rows) identical to the dense run; the same held with signals and a bridge closure, on
the organic coast city (4,669,659 to 105,965 legs, 3.195 to 0.201 GB), and across a save at
43,200 s and resume (`results/city_morphology_20261207/limits/realization_*.json`). The
realization needs `replica=1` and the multimodal layer; other runners refuse such a manifest.

## 3. Street fabric of 38 mapped towns

**Sample.** 38 towns of roughly 100,000 residents in 14 countries
(`tools/research/osm_cities.json`): 7 Korean, 3 Japanese, 3 Dutch, 3 German, 3 English,
2 Spanish, 9 United States towns, and Tartu, Luxembourg, Limoges, Bhaktapur, Kandy, Galle,
Kairouan and Salto. Data © OpenStreetMap contributors (ODbL 1.0), Geofabrik regional extracts
of 2026-12-07; the extracts and the 8 km windows stay outside the repository.

**Fingerprint.** `tools/research/street_fabric.py` computes the same statistics for a mapped
window and for a generated snapshot: topology from shared node ids, degree-two chains merged,
roundabouts and segments under 12 m contracted, twin carriageways merged, an urban mask where
the junction density (Gaussian, σ = 300 m) exceeds 25 per km²; then degree shares, segment
lengths, strokes (continuation within 45°), orientation order globally and per 1 km tile,
junction geometry and sinuosity, and from a 2 m raster the blocks (land more than 5 m from a
centreline), their depth and elongation. Three nested networks are kept for mapped towns
(drive, street, access); comparisons use the street network. Korean minor streets are mapped
more thinly than elsewhere (about 2,000 highway ways per window), so Korean values understate
the fine grain.

**Groups.** `tools/research/fabric_envelope.py` places a generated city in the range of a group
(minimum to maximum, widened by 10 % of the range on each side) and gives the group median:
compact (7 Korean towns, Cáceres, Badajoz, Salto), finegrain (3 Japanese towns, Bhaktapur,
Kairouan), estates (Bath, Lincoln, Cambridge), gridiron (9 United States towns) and mixed
(3 German, 3 Dutch towns, Tartu, Luxembourg, Limoges). The estates group has three towns, so its
ranges are narrow; a value near its median can still fall outside.

**What mapped towns look like.** Over the 38 towns (street network, inside the urban mask;
minimum, median and maximum over the towns):

| statistic | min | median | max |
|---|---|---|---|
| segment median (m) | 53 | 75 | 109 |
| segment length CV | 0.64 | 0.98 | 2.33 |
| segments under 26 m | 2.0 % | 8.6 % | 15.5 % |
| segments under 50 m | 13 % | 31 % | 45 % |
| dead-end share of junctions and ends | 5.1 % | 16.1 % | 35.6 % |
| three-way share | 40 % | 61 % | 71 % |
| four-way share | 5.7 % | 20.5 % | 50.7 % |
| block median (m²) | 3,000 | 7,030 | 22,900 |
| block area Gini | 0.45 | 0.67 | 0.75 |
| block depth median (m) | 23 | 31 | 54 |
| block elongation median | 1.37 | 2.11 | 3.09 |
| global orientation order | 0.005 | 0.066 | 0.80 |
| stroke median (m) | 96 | 175 | 403 |
| stroke p90 (m) | 433 | 729 | 1,714 |
| segments with sinuosity over 1.05 | 3.8 % | 13.4 % | 39.1 % |
| main-road share of length | 17 % | 28 % | 46 % |

Dead ends separate the regions: 34 to 36 % in the English towns, 19 to 29 % in the Japanese,
5 to 17 % in the Korean and 7 to 21 % in the United States towns. Global orientation order is
high only in grid towns (up to 0.80 in the United States sample, 0.76 in Salto).

**The lattice baseline.** Against the compact group the lattice flagship (composite, river,
seed 11) lies inside 15 of 27 ranges. It has no segment under 26 m (towns: 6 to 15 %), a
segment median of 114 m (towns 58 to 107 m), a segment-length CV of 0.44 (towns 0.64 to 2.3),
a block-area Gini of 0.33 (towns 0.45 to 0.75), almost no sharp corners, and two thirds of its
length in strokes over 1 km (towns 0.25 to 0.62). Its global orientation order of 0.71 is inside
only because one town of the group is a grid town; the group median is 0.08.

## 4. The grown generator

`crates/metroflow-rust/src/atlas_grow.rs`, styles `patch-compact`, `patch-finegrain`,
`patch-estates`, `patch-gridiron`, `patch-mixed` of `metroflow-morph-city generate`. The domain
is a planar mesh: a square frame, cut by chords. Every cut lies inside one face, so the network
stays planar by construction; the mesh keeps, for every directed ring edge, the cell on its left,
and a test checks that cuts, forks, loops, dead ends and corridor streets leave a tiling of the
frame with simple counter-clockwise rings.

1. *Main web.* Two arms leave the centre in roughly opposite directions as one main street; the
   other arms leave that street at junctions 130 to 430 m from the centre. One or two ring roads
   join the arms. Main roads then cut the cells of the web down to district size (9 to 45 ha
   depending on type and distance from the centre); a street that ends on a cell near its middle
   is extended through it, so main roads run on across several cells. A cell larger than `web`
   districts is cut by a main road, a smaller one by an ordinary street. A cell is beyond the
   town only when all of it is farther than 2.3 nominal radii plus 500 m.
2. *Districts.* Each district draws a tissue from a zone-dependent mix: old core, narrow-block
   grid, square grid, estate, housing complex, works, or open land. A grid district takes the
   frame of the town with a type-dependent probability (always in the gridiron type, with one
   lattice for the whole town), otherwise the dominant direction of its own boundary.
3. *Blocks.* Chords cut a district down to blocks: along its lattice (grids) or freely (old core,
   estates), with a lognormal block size, small direction noise and frame drift; a chord may
   bend, continues a street that ends on the far side of the cell, ends on an existing street as
   a T unless it reaches a junction, and may pull the street it meets into a fork. Cells more
   than 4.2 times longer than wide are cut across; some cells stay large (a school, a works, a
   park), never more than half the largest developable block.
4. *Access.* Dead ends per hectare of block (straight, with an elbow, off an earlier dead end of
   the block, or continuing a street from the far side) and loop streets with a small island.
   Finally no junction-free street of the fabric is longer than 650 m: a longer one gets a
   junction near its middle and a short access street into each side.
5. *Shared tail* (`atlas_morph::finish`, used by both generators): terrain admission, bridges,
   the largest component, faces, land use by tissue, a connected footprint grown face by face
   in order of travel cost from the centre until housing and jobs fit, pruning of streets with
   no footprint face beside them, stock and doors. Grown cities keep the first section of every
   main road that leaves the footprint (roads out of town) and, where a fringe segment would
   exceed 800 m, of a leaving local street. The lattice generator does not; its identities are
   unchanged (composite, river, seed 11 is still `2cdae6102bd79c46`).

The snapshot validator (`frozen_city::bind_snapshot`) accepts or refuses every city. In
addition the grown generator refuses a city outside any frozen check of
`docs/PRD_REALISTIC_SYNTHETIC_CITY.md` (segment median 40 to 180 m, segments under 10 m at most
2 %, block median 3,000 to 30,000 m², block p95 at most 120,000 m², access distance at most
400 m, junction-free corridor at most 800 m), the 1.25 s engine minimum (sections longer than
12.5 m; the generator keeps them at 13.5 m or more and declares `engine_step_s` 1.25), the
40,000-link snapshot bound, one component, or an unplaced resident. Every emitted grown city
therefore meets all of them.

**Parameters.** Block sizes, spreads, bend and fork probabilities, dead-end and loop rates,
the share of large cells, snapping radii, the tissue mixes, densities and the housing per net
hectare are engineering priors chosen while comparing fingerprints with the groups of
section 3. They are not calibrated physical values, and the comparison groups are not training
data: no mapped geometry or statistic is read by the generator. Base tissue rules (block size
across × along in m, before the type's size factor; dead ends per ha; probability of a bend,
of a fork, of continuing a street):

| tissue | block m | spread | bends | forks | dead ends/ha | loops/ha | continue |
|---|---|---|---|---|---|---|---|
| old core | 56 × 100 | 0.50 | 0.50 | 0.50 | 0.45 | 0.02 | 0.6 |
| narrow-block grid | 52 × 120 | 0.30 | 0.14 | 0.08 | 0.20 | 0 | 0.7 |
| square grid | 86 × 108 | 0.30 | 0.14 | 0.05 | 0.10 | 0 | 0.7 |
| estate | 92 × 180 | 0.40 | 0.70 | 0.45 | 0.90 | 0.07 | 0.2 |
| housing complex | 210 × 290 | 0.35 | 0.30 | 0.20 | 0.35 | 0.06 | 0.2 |
| works | 170 × 250 | 0.40 | 0.08 | 0.05 | 0.12 | 0.01 | 0.5 |

Town types scale these (dead ends ×0.45 to ×2.3, block size ×1.16 to ×1.6 except the old core,
curvature ×1.0 to ×1.7, share of large cells ×1 to ×4) and set the main web (4 to 7 arms, ring
roads, district sizes), the tissue mix by zone, and the residents per km² of the nominal
footprint (3,000 to 8,500).

## 5. Grown cities against mapped towns

**Envelopes** (`results/city_morphology_20261207/grown/envelope_flat_s11.json`; flat terrain,
seed 11, 12 km domain, 100,000 residents). Statistics of 27 inside the range of the type's group:

| type | group | inside | directed links | blocks | footprint km² |
|---|---|---|---|---|---|
| compact | 10 towns (KR, ES, UY) | 27 | 9,908 | 1,301 | 17.8 |
| finegrain | 5 towns (JP, NP, TN) | 23 | 14,576 | 1,637 | 19.9 |
| estates | 3 towns (GB) | 13 | 18,940 | 1,206 | 36.3 |
| gridiron | 9 towns (US) | 23 | 16,892 | 1,972 | 47.3 |
| mixed | 9 towns (DE, NL, EE, LU, FR) | 26 | 11,696 | 1,158 | 23.1 |
| lattice baseline (composite, river, 8 km) | compact group | 15 | 5,250 | 740 | 14.3 |

Deviations shared by the grown types: the segment-length CV is 0.67 to 0.78, below most mapped
towns (group medians 0.80 to 1.04), because mapped towns also have very long rural or bypass
segments and very short ones at complex junctions; sinuosity and very elongated blocks (p90
elongation) are somewhat lower than mapped. The estates type sits near the medians of its three
towns in most statistics but outside their narrow ranges in 14; the gridiron type is more
ordered than the median United States town (global orientation order 0.72 against 0.50) and
has fewer acute corners.

**Robustness** (`results/city_morphology_20261207/grown/sweep.json`): 5 types × 5 terrains
(flat, river, valley, coast, lake) × 4 seeds at 100,000 residents on a 12 km domain. 95 cities
were emitted and every one passed the snapshot validator and every frozen check (directed
links 5,846 to 20,756, generation at most 5.3 s, doors placed in one round, longest
junction-free surface segment at most 797 m). 5 were refused with the reason stated: 2 for a
junction-free segment of 939 and 1,005 m (mixed coast 3, estates flat 3) and 3 for
insufficient developable capacity on the valley terrain (estates 29 and 47, gridiron 3): the
steep valley sides leave too little land for these low-density types, or, in estates 29, the
river splits the footprint where no main road gives a bridge (441 of 1,230 developable faces
reachable).

## 6. A grown city of 100,000 residents, simulated for 24 hours

**City.** `patch-compact` on the river terrain, 12 km domain, seed 11 (identity
`933845ebbf0d81f3`): 4,318 sections (8,636 directed links), 1,119 blocks of which 824 hold homes
and 201 jobs, 6 bridges, a footprint of 14.9 km², every frozen check met, longest junction-free
surface segment 632 m, shortest section 13.5 m or more. Results are in
`results/city_morphology_20261207/grown_sim/`.

**Set-up.** Case `morph_weekday_a` of `scenarios/morph/matrix.json` (120,000 person journeys:
71,962 by car, 46 inside one zone, 47,992 not carried by a car and served by walking, cycling or
bus), engine step 1.25 s, `kinematic-wave;admit=offer;routing=dynamic` with the multimodal layer
(bus lines along arterial chains; option `bridge_urban`, an explicit counterfactual in which
bridges carry sidewalks and cyclists as urban streets do, as in the lattice runs), the integer
realization of the
demand calendar, one thread, `prlimit --as=8 GiB`, `timeout 7200`. The calendar has 2,981,433
dense legs; the realization keeps 92,689.

**Baseline day.** All 57,570 car trips, 396 freight trips and 13,500 bus road legs were
completed; the regime verdict is `cleared` (no physical gridlock, no frozen hour with vehicles on
the road, last exits in hour 21). Car trips from release to completion took 465.5 s on average
(median 450.5 s, p95 769.5 s, maximum 1,173.9 s; 78.2 s on average over the free-flow time of
the chosen route); at most 951 vehicles were on the road at once. Of the 120,000 person
journeys 117,238 were completed. The other 2,762 are bus journeys
left in the ledger as unreachable: 1,291 outward journeys with no stop within the access
distance, 90 with no line connection, and the 1,381 returns of those journeys, which were not
created. None of them was given a cost or moved to another mode. Bus riders waited long:
6,637 persons were denied boarding at least once, and the bus door-to-door time averaged
2,366 s (p95 5,572 s). Walking (6,620) and cycling (11,498) journeys were all completed. Wall
time 188.6 s (registry 14.8 s, simulation 172.0 s), peak RSS 0.21 GB.

**Determinism.** A repeat run gave the same four state digests (28,800, 43,200, 64,800,
86,400 s). A save at 43,200 s and a resume in a new process reached the same final state hash
as the continuous run (`6b98aa474aac…`). The dense calendar on the same city (2,981,433 legs,
peak RSS 2.15 GB, wall 244 s) produced the same 71,466 vehicle trips and 46,611 person trips,
row for row, as the integer realization.

**Signals.** Fixed-time two-phase signals (cycle 60 s, green 27.5 s, engineering prior) at the
150 junctions where at least three main approaches meet: car trips took 554.1 s on average
(p95 928.9 s, maximum 1,441.2 s; 157.3 s over free flow), up to 1,295 vehicles were on the
road, and 5,968 drivers switched route at departure and 4,323 en route. Every journey that
the baseline completed was completed; verdict `cleared`. Wall time 321.5 s.

**Bridge closures, 07:00 to 10:00.** The scenario rule closes the bridge nearest the centroid
of the developed blocks (rank 0, `b485-4426`). That bridge carried no vehicle in the baseline,
so closing it changed nothing: the state digests and every trip equal the baseline's. We keep
this null result and closed the busiest bridge instead (rank 2, `b4363-6506`, about 3,100
vehicles per direction per day in the baseline):

- *Closed.* Demand does not adapt beyond route choice (no cancelled or shifted trips, no change
  of mode). 15,968 drivers switched route at departure and 1,907 en route, onto the five other
  crossings, which are minor (together 685 vehicles per direction per day in the
  baseline). Queues reached 3,480 vehicles on the road by 09:00 and did not dissolve when the
  bridge reopened at 10:00; the evening peak raised them to 9,700 by 19:00, and from 20:00 the
  count stayed at 9,587. The verdict is `absorbing_gridlock`: at the last digest a closed cycle
  of 7 full links holds, 10,354 vehicles are on the road and 2,921 wait to enter, and the hours
  22 and 23 have vehicles on the road with no exit. The locked cycle is a ring of about 380 m at
  the eastern head of the closed bridge: the two arterial links next to the bridge and five
  local links of the block beside them. 40,962 of 53,688 car trips that were created
  were completed (12,726 unfinished); completed trips took 653.0 s on average with a tail to
  11,417 s (p99 9,654 s); bus journeys completed fell from 27,112 to 14,306; person completion
  fell from 97.7 % to 69.7 %. Wall time 184.9 s.
- *Half capacity.* With the same bridge at half capacity for the same window, nothing that
  matters changed: car trips took 465.5 s on average as in the baseline, at most 950 vehicles
  were on the road, no driver switched route, and the verdict is `cleared`. The bridge carries
  far less than its capacity; it is the full closure, which sends its traffic to minor
  crossings and local streets, that locks the network.

The grown network concentrates the river crossing on one arterial bridge, as the main web of
this type and seed laid it out; its minor bridges were not designed as relief routes. With
rigid demand the model has no mechanism that dissolves a locked cycle of full links, so this is
a stress test of the network's redundancy, not a forecast of what drivers would do.

## 7. Limitations

- **Morphology is compared, not calibrated.** The groups of mapped towns are small (3 to 10
  towns), Korean minor streets are mapped thinly, and the envelope widens each range by 10 %.
  Inside a range means "not distinguishable from these towns by this statistic", nothing more.
  The grown cities have a narrower spread of segment lengths than mapped towns and somewhat
  fewer sinuous segments and very elongated blocks. Generator parameters are engineering
  priors.
- **Terrain and footprint.** Five synthetic terrains on a 12 km square; no rail, no motorway
  junctions, no buildings. The footprint grows by travel cost from one centre; real towns have
  several centres, villages absorbed at the fringe and land held back from development.
- **Demand is the existing synthetic calendar** (`morph_weekday_a`): 1.2 trips per resident, three
  purposes whose destinations are job blocks chosen in proportion to jobs and independent of
  distance, fixed mode shares (car 0.60, bus 0.25, non-car 0.15), no external trips. A larger or
  more irregular footprint therefore lengthens trips by construction, and it stresses the bus
  layer in a way an observed origin-destination matrix might not.
- **Transit design.** Bus lines are laid along arterial chains by `metroflow-qim-mm-prepare`
  (`arterial-high`); stops are not placed for coverage. In the grown city some origins have no
  stop within the access distance; they stay in the ledger as unreachable, with no cost assigned
  and no change of mode.
- **Road model.** Speed by street class; no turning delays except the fixed-time signals of the
  scenario; a dead end with no demand is inert under the U-turn rule. Signal timings are an
  engineering prior.
- **Open from the audit.** The adaptive-law status of audit B is unchanged by this round.

## 8. Reproduction

Binaries from this branch (`cargo build --release -p metroflow-rust --bin <name>`); the run
limits are those of section 6.

```text
# generated city (identity 933845ebbf0d81f3)
metroflow-morph-city generate patch-compact river 12000 11 100000 city.json receipt.json
# demand, multimodal layer, integer realization
metroflow-native-city prepare scenarios/morph/matrix.json morph_weekday_a 8 1.25 prep city.json
metroflow-qim-mm-prepare . scenarios/morph/matrix.json morph_weekday_a prep/manifest.json arterial-high mm.json bridge_urban snapshot=city.json
python3 tools/research/qim_realize.py prep/manifest.json manifest.sparse.json
# one day (add METROFLOW_QIM_TRIP_TABLE, _MM_TRIPS, _CELL_FLAGS for trip tables and link volumes)
env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 timeout 7200 prlimit --as=8589934592 -- \
  metroflow-qim-run manifest.sparse.json 86400 day.json 28800,43200,64800,86400 \
  "kinematic-wave;admit=offer;routing=dynamic;mm=mm.json"
metroflow-qim-regime day.json
# scenarios: derived manifests, then their own multimodal input and realization
python3 tools/research/morph_scenarios.py signals city.json prep/manifest.json signals.json
python3 tools/research/morph_scenarios.py closure city.json prep/manifest.json closure2.json 25200 36000 0 2
python3 tools/research/morph_scenarios.py closure city.json prep/manifest.json halfcap2.json 25200 36000 0.5 2
# fingerprint and envelope
python3 tools/research/street_fabric.py city city.json fabric.json
python3 tools/research/fabric_envelope.py results/city_morphology_20261207/osm/fabric compact fabric.json
```

Figures: `results/city_morphology_20261207/figures/fig_maps_generated_vs_mapped.png` is drawn by
`tools/research/morph_map_figure.py` where the mapped windows are (they are not in the
repository). The envelope and simulation figures are drawn from the files in
`results/city_morphology_20261207/{osm,grown,grown_sim}/`.

## 9. Independent review of the grown generator, and corrections

A separate reviewer agent, which read and ran code but did not edit it, reviewed `cda5edd8`
(the diff `5760fa6d..cda5edd8`). It worked on a clean clone, with probe tests and read-only
counters in a scratch worktree. It found no blocker, two important defects and six minor
ones. All tests of that commit passed on its own build. The corrections are in `91f2e4b9`.
The results of the corrected generator are in `results/city_morphology_20261207/grown/review/`.
The files of section 5 stay as they were, so section 5 still matches the files it cites.

**1. A fork broke the clearance of dead ends laid earlier** (important). `Mesh::fork` moves a
new junction up to about 12 m into its block. Its test looked only at the vertices of the
block's ring, never at the block's dead ends. A dead end laid earlier could therefore end up
nearer to the moved street than its rules allow (tip 13 m from the streets of its block,
pieces 9 m). The reviewer found tips 5.84, 5.94 and 7.15 m from a street in emitted cities.
We generated the same 200 cities (seeds 3, 11, 29, 47 and 5, 7, 13, 17) with the `cda5edd8`
binary and measured every node of degree one (`tools/research/city_dead_ends.py`):

- 41 tips lay under 9 m from a street, in 35 of the 191 cities (smallest 4.44 m);
- 94 cities had a node of degree one under 12.5 m from a street.

All 35 of those cities are among the 141 that the correction below changes; the 59 cities it
leaves byte-identical had none.

*Correction.* `fork` now refuses a move that would bring either half of the crossed street
nearer to a dead end of its cell than the rules allow. A piece must stay 9 m away, or, where
it starts at the far end of a half, at 30° from it there; a tip must stay 13 m away. This holds
for the dead ends already laid and for the dead end about to be laid from the junction. A dead
end that was already nearer than a rule before the move may not get nearer still.

These tests only refuse a move; they draw no random number. A city in which no such move
occurs is therefore byte-identical to before. With the corrected binary, on the same 200
cities:

- no tip lies under 9 m from a street;
- 4 cities have a node of degree one under 12.5 m (10.7 to 12.4 m), and none of these is a
  tip near a street it does not touch:
  - one is a dead end 11.2 m from a bridge deck, which the terrain step adds after the street
    fabric;
  - in the other three, the nearby section meets the node's own section at the junction at
    its base. Two are main roads kept where they leave the footprint, about 30° from a
    neighbouring street. One is a branched dead end, 12.4 m from its other branch; the rules do
    not hold a tip 13 m from another branch of its own dead end.

The two per-city comparisons are `compare_cda5edd8_seeds_*.json`.

**2. Sections shorter than 13.5 m** (important). A fork shortened a half of the crossed street
to about 0.82 of its length, so a half could fall to about 13.1 m. The receipt nevertheless
declared `shortest_section_m` 13.5, and section 4 and the commit said that grown cities keep
sections of 13.5 m or more.

*Correction.* `fork` keeps both halves at least 13.5 m long. The receipt now reports the
measured shortest section (`shortest_section_m`, along the ground) beside the design value
(`design_shortest_section_m`). The fabric check names the value it tests (12.5 m).

A street laid at 13.5 m can still end up to 0.85 m shorter. The reason is the 0.3 m
displacement (in each coordinate) of a junction made on an existing street, which keeps three
boundary nodes from lying exactly in a line, as the door search needs. The test of the mesh
asserts this floor (12.65 m). The engine minimum, 12.5 m along the ground with refusal below,
is unaffected. The shortest section over the corrected sweeps is 13.12 m.

**Minor findings.**

3. *Kept main roads into holes.* `exits()` also keeps main roads that lead into an undeveloped
   hole inside the town, not only roads out of town. The open-space block of such a hole then
   holds the kept section as a spur of its boundary. No consumer reads the boundary of an
   inactive block, and the street fingerprint builds its blocks from the sections itself. The
   comment is corrected; the behaviour is kept, because changing it would change most grown
   cities.
4. *Plan length in `exits()`.* `exits()` measures junction-free runs in plan, whereas the
   frozen check measures along the ground. A run of 794 to 800 m in plan on a steep slope would
   therefore be refused rather than repaired. This is not changed: every corridor refusal in the
   400 sweep runs (both binaries) reported a run of 811 m or more along the ground. At the
   12 % grade limit that is more than 805 m in plan, a run `exits()` already tries to break. The
   second exit counter (`exit_sections_kept.local`) counted streets of any class; it is now
   `corridor_breaks`.
5. *Faces below the block size.* Forks and the displacement of split junctions act after the
   face-size test, so 0 to 21 faces per fabric fall below 520 m². These faces cannot be
   developed and no check depends on them. Recorded, not changed.
6. *Tests that could not fail.* The subdivision test now covers six tissues on 18 seeds each,
   including the seeds on which the reviewer saw it fail. It checks the tip and piece clearance
   of the dead ends after the dead ends and again after the corridor breaks, and the section
   floor. On `cda5edd8` it failed in its first case (a tip 8.30 m from a street). After the
   correction it passes: smallest tip clearance 12.80 m, piece clearance 9.06 m, street
   13.387 m over 108 meshes.

   Its claim that the cells tile the frame now rests on simple counter-clockwise rings with
   every street used once in each direction (the winding numbers then sum to one), not on the
   sum of areas alone. A new test refuses a morphology whose frozen check is false, missing or
   anything but `true`.
7. *Skips that were not counted.* The receipt now counts arms that are not laid or that start
   at the centre node, ring sectors with no cell, and faces whose centroid lies in no district
   ring. None of these occurs in the flagship city or in the five envelope cities. Two cases are
   recorded but not changed:
   - a continuation junction is used up by a failed dead-end attempt;
   - district rings are copied before later forks, so a fork near a district edge can make them
     stale.
8. *Statements that said more than the code does.*
   - "Planar by construction" (module documentation and section 4) is wrong as stated: cuts
     are chords inside one face, forks and dead ends are tested against their block, and the
     snapshot validator refuses any crossing that remains.
   - A large site is entered by no dead end or loop street, but a corridor access street may
     enter it.
   - Three of the ten frozen gate entries (the 40,000-link bound, one component and no unplaced
     resident) cannot be the named failure in practice, because the snapshot validator and
     `finish` refuse such a city first. The gate stays as a second line of defence.
   - The lattice baseline `2cdae6102bd79c46` is composite style, river terrain, 8,000 m domain,
     seed 11, 100,000 residents, grain 1. It was regenerated identically after the correction.

**Effect on the results.**

- *Flagship.* The flagship city is unchanged: identity `933845ebbf0d81f3`, regenerated by the
  corrected binary. Its smallest tip clearance is 13.03 m and its shortest section 14.94 m.
  Section 6 stands as written.
- *Lattice generator.* Its identities are unchanged.
- *Envelope* (`grown/review/envelope_flat_s11.json`). The compact and gridiron cities are
  unchanged (27 and 23 of 27). Finegrain, estates and mixed changed:

  | type | inside | directed links | blocks | footprint km² |
  |---|---|---|---|---|
  | finegrain | 24 | 14,268 | 1,620 | 19.1 |
  | estates | 11 | 17,774 | 1,093 | 33.7 |
  | mixed | 26 | 10,864 | 1,101 | 20.0 |

  The estates count moves most because its group is three towns with narrow ranges.
- *Sweep* (`grown/review/sweep.json`, seeds 3, 11, 29, 47).
  - 92 cities were emitted, every frozen check met; directed links 5,846 to 21,196; generation
    at most 3.0 s on an idle machine; doors in one round; longest junction-free surface segment
    at most 797 m.
  - 8 were refused: 5 for a junction-free segment of 813 to 1,005 m, and 3 for capacity on the
    valley terrain (the same three as before).
  - On the second hundred (seeds 5, 7, 13, 17), 98 were emitted and 2 refused.
  - Over all 200 cities, the corrected binary refuses 10 and `cda5edd8` refused 9. This
    difference is not evidence of a change in robustness: 59 of the 200 cities are identical,
    and in the others a refused fork reshapes everything grown after it, as a different seed
    would.

Open after the review:

- the plan-versus-ground measure in `exits()` (item 4);
- spurs in the boundary rings of open-space blocks (item 3);
- faces under 520 m² (item 5);
- sharp wedges between streets at a few fabric junctions. A test mesh shows two streets leaving
  one junction 16° apart; the 30° rule binds new streets and forks, not every pair of streets
  at a junction.

### 9.1 Re-review of the corrections

The same reviewer re-checked `0c3536d1..91f2e4b9` and the record in `376e7f60`. It used:

- an audit of its own of every executed fork move, separate from `dead_ends_clear`: 85,475
  moves in 20 full fabrics and 470,764 in 720 test meshes;
- builds in which each new rule is switched off in turn;
- regenerated cities.

It found no blocker and nothing important.

- *What the audit found.*
  - No executed move broke a piece, tip or angle rule, including for the dead end being laid
    from the junction.
  - The shortest half of a crossed street after a move was 13.97 m.
  - In the 20 fabrics, the dead-end pieces lying within 9 m of a moved street fell from 41 with
    `cda5edd8` to 0.
  - The three emitted cities named in the first review now have their nearest tip at 12.84,
    13.00 and 13.02 m.
- *Agreement with the record.*
  - 38 regenerated sweep runs match the result files exactly.
  - The flagship city and the lattice baseline are byte-identical between the two binaries.
  - Generation time is unchanged within run-to-run noise.
- *Correction to item 2.* The fork mechanism described there was possible in principle but did
  not occur.
  - None of 122,057 fork moves of `cda5edd8` (20 fabrics and the 108 test meshes) left a half
    under 13.5 m; the shortest half was 14.50 m.
  - Every short section that was cited comes from the 0.3 m displacement of split junctions,
    which item 2's second paragraph describes: 13.37 to 13.48 m in the test meshes and in
    finegrain lake 7, and the sweep minimum of 13.16 m.
  - The guard that keeps halves at 13.5 m stays in place, but it has never fired, and the
    test's street floor (12.65 m) would not notice its removal.
  - The same correction applies to the SSOT line and to the message of `91f2e4b9`.
  - A true 13.5 m floor would need the displacement applied before the length test of
    `admissible`. This is not done: the engine minimum is met with margin, and the change would
    alter most cities.
- *Correction to item 1.* The bridge case is a tip 11.2 m from a section that it does not
  touch. The 13 m tip rule binds the street fabric; a bridge deck added at the terrain step is
  not held to it.
- *Tests.* Some of the new rules were never exercised by the tests.
  - The subdivision meshes never trigger the planned-dead-end rule or the angle rule; either
    could be switched off with every test passing.
  - Both rules bind in emitted cities. Without the planned rule, finegrain river 11 keeps a tip
    11.16 m from the street it leaves. Without the angle rule, 3 of 50 cities change.
  - A unit test now checks each rule of `dead_ends_clear` on a constructed case. With each rule
    switched off in turn, it fails four times out of four.
  - The subdivision test now states its tolerances: 0.5 m for a tip, 1 m for a piece.
  - The comment of `SHORT` now says that a street can end up to 0.85 m shorter than laid.
- *Also seen.* In finegrain lake 7, two pairs of streets (not dead ends) lie 8.62 m apart.
  This belongs to the open item on sharp wedges.

## 10. Second-generation generator: tissue numbers from OSM towns (2026-12-08)

Branch `research/city-generator-v2-20261207` (from the audit branch at `056ab302`). The request:
resolve the open issues of the grown generator; upgrade the generator so that its numbers come
from external OSM data instead of hand-set values, after a survey of city-morphology work and
open code; show the zones of the city on the map of the real-time viewer.

### 10.1 Prior work

`docs/research/CITY_GENERATOR_PRIOR_WORK_20261207.md` (28 sources, each DOI resolved). No published
generator calibrates a block-level network on measured towns and tests it on towns left out.
Three findings shaped the design. Block areas share a heavy tail across cities, so what separates
types is area and shape together (Louf and Barthelemy 2014). Pooling towns gives a mixture wider
than any town, so towns are combined by averaging quantile functions (a typical town). Arterials
laid before the fabric carry the realistic betweenness (Strano 2012, Barthelemy 2025). The closest
open pipeline, CityStack (Post 2026), publishes no geometric check against real cities.

### 10.2 Data

`results/city_morphology_20261207/osm/fab2/`: 111 towns (73 added), each reduced to quantile
functions (20 mid-mass levels) and 1 km tiles; land use from mapped polygons, unmapped blocks
counted as residential (the mapped share is kept per town). Families by country, as in §3:

| family | towns | mask density (residents / km², median) | arterial crossings at r = R |
|---|---|---|---|
| compact (KR, ES, UY) | 26 | 7,792 | 4.3 |
| fine-grain (JP, NP, TN) | 24 | 3,858 | 5.7 |
| estates (GB) | 17 | 3,666 | 7.9 |
| gridiron (US) | 24 | 2,754 | 7.5 |
| mixed (DE, NL, EE, LU, FR) | 18 | 3,367 | 7.6 |

Two Sri Lankan towns belong to no family and are not used. Korean densities divide municipal
populations, which include rural areas, by the urban mask; they are used as measured.

### 10.3 The generator `fabric-*` (Rust `atlas_fabric`)

A separate identity: style names `fabric-compact` … `fabric-mixed`, schema of the receipt
`metroflow_fabric_city_receipt_v1`; v1 (`patch-*`) and the lattice baseline regenerate
byte-identically (flagship `933845ebbf0d81f3`, lattice `2cdae6102bd79c46`, the five `patch-*`
flat seed-11 identities of §9). The table `crates/metroflow-rust/data/fabric_calibration_v2.json` is
compiled in; `metroflow-morph-city generate-with TABLE …` takes another table.

Drawn from the data (family barycentre or a donor tile):

1. arms: as many as the mean count of arterial crossings of r = R; steps from main-road segment
   lengths, turns of drawn size from through deflections, each turning back towards the arm's
   bearing;
2. main-road cells: areas by band of r / R and elongations, cut by the rule of step 4;
3. districts: dominant land use by band (water excepted: the terrain owns water); a donor tile of
   the band, weighted by its share of that use;
4. blocks: areas and elongations from the tile. A cell wider than the drawn block's long side
   first gets a street along its long side at that depth (a row, which keeps the draw); rows are
   then peeled into blocks of drawn areas. A street that ends on the cell is continued instead
   (a four-way) while the district's four-way share is below the tile's. Every street is squared
   to the sides it crosses, then turned by a drawn stem angle and bent to a drawn sinuosity;
   forks move a junction until the crossed street turns by a drawn deflection;
5. block land use from the family's mix for the district's use;
6. dead ends at the tile's density and lengths, into built blocks only;
7. corridor breaks (junction-free streets over 650 m) with family stem angles and dead-end
   lengths, into a built block where one lies alongside.

Declared, not calibrated: the engine's feasibility rules (`SHORT` 13.5 m, `NEAR` 9 m, `TIP` 13 m,
`ANGLE` 30°, `SNAP` 16 m, smallest block 520 m², smallest district 12,000 m²); the 650 m corridor
break; bridges 450 m apart; the 120 m industry buffer; lots of 600 m² and 9 m width; capacity in use
0.75 and the job densities of the grown generator; the frozen gate. A rectangle prototype
(cloud cell, 400 districts) showed why rows keep their draw: re-drawing at every visit narrows the
realised block areas (W1 in log 0.15 against the target), rows reproduce them (0.05).

### 10.4 The four open issues of the grown generator

*Corrected in §10.9.*

| issue (§9) | change in `fabric-*` | 48 generated cities |
|---|---|---|
| `exits()` measured in plan, the gate along the ground | `Finish::ground_corridor`: runs and the 400 m crossing measured along the ground | corridor gate passes in every emitted city |
| dead ends in open-space blocks | dead ends only into built blocks; corridor breaks prefer a built block | 77 remain, all corridor breaks beside unbuilt land that the 800 m rule needs |
| faces under 520 m² | forks keep the cells at the junction at 520 m² or more; a smaller face joins a neighbour (its longest local street goes, where no dead end or sharp corner results) | 0 (73 joined) |
| sharp corners | bends keep their corner at 30° or more; a corner under 30° loses a dead end or a local street on the same terms | 20 under 30°, 1 under 20° (before: 115 and 2) |

Sweep: 5 styles × 5 terrains × seeds 11 and 12 (`results/city_morphology_20261207/fabric_v2/sweep_audit.json`);
48 of 50 cities generated. `fabric-mixed` on the valley terrain is refused both times: the
12 km domain holds housing for 95,049 and 67,918 of the 133,334 places that 100,000 residents need at
the family's density. The remaining corner under 20° (18.8°, `fabric-finegrain`, valley, seed 11) is
a bend between two local streets at a node with no third street; the tidy step removes a street only
where no dead end results, so it leaves such a bend.

### 10.5 Held-out validation

*Corrected in §10.9; the build `3b47d067` is validated there.*

`tools/research/fabric_validate.py`: each of the 109 family towns is left out, the table is rebuilt
without it, two cities are generated (flat, 100,000 residents) and measured like the towns.
212 of 218 cities were generated; 6 were refused by the gate (4 corridor, 2 snapshot bound for
large `mixed` cities). For each statistic the median distance to the held-out town is divided by
the median distance of the held-out town to the barycentre of the other towns
(`fabric_v2/validation_holdout.json`, figure `fabric_v2/fig_fabric_holdout_validation.png`):

| statistic | compact | fine-grain | estates | gridiron | mixed |
|---|---|---|---|---|---|
| block area | 1.34 | 1.20 | 2.24 | 1.24 | 1.30 |
| block elongation | 1.04 | 1.01 | 1.45 | 1.81 | 1.00 |
| main-road cell area | 1.20 | 1.20 | 1.33 | 1.49 | 1.64 |
| through-street deflection | 1.20 | 1.15 | 2.27 | 1.07 | 1.43 |
| four-way share | 0.84 | 1.07 | 3.06 | 0.80 | 0.91 |
| grid order ψ4 | 0.91 | 0.70 | 0.79 | 2.97 | 1.48 |
| dead-end share | 1.24 | 1.28 | 4.25 | 2.00 | 2.82 |
| segment length | 1.88 | 1.11 | 1.50 | 2.22 | 1.34 |
| dead-end length | 2.01 | 1.55 | 2.95 | 2.99 | 2.34 |
| street km per km² | 2.11 | 2.41 | 3.45 | 1.79 | 1.33 |
| stem angle off 90° | 3.41 | 5.92 | 5.94 | 3.01 | 1.78 |
| junctions per km² | 5.03 | 2.59 | 6.58 | 4.32 | 3.03 |

A ratio of 1 means as close as a typical town of the family. Block area and shape, main-road
cells, deflection, four-way share and grid order lie within 1.0-1.6 of that spread for compact,
fine-grain and mixed towns, and mostly for gridiron towns. Four gaps remain:

- junctions and street length per km² are too high. The generated blocks match by count, but the
  largest 10% of blocks hold 33-40% of block area in generated cities against 42-52% in towns
  (median by family), so a generated city packs 1.6-2.8 times as many blocks into a km². A Pareto
  tail on drawn areas was tried and changed nothing measurable (the cells bound the draws), and was
  withdrawn; the missing large blocks are whole districts (campuses, parks, works, farmland) that
  the footprint by capacity does not take in as towns do;
- stems leave streets 3-6 times further from 90° than in towns: snapping to nearby junctions and
  squaring to diverging sides add angle to the drawn one;
- dead ends are too long or too short by 1.5-3 times the spread;
- the estates family (GB) is the weakest: block area 2.24, dead-end share 4.25.

### 10.6 A `fabric-compact` city simulated for 24 h

`fabric-compact`, river terrain, 12 km, seed 11, 100,000 residents: identity `5950dcbac5304679`,
794 blocks, 2,716 sections, nominal radius 2,021 m, 39 zones. The grown flagship pipeline
(§6, 1.25 s step, sparse integer calendar, dynamic routing):

| run | persons completed | car offer-to-exit mean / p95 / p99 (s) | wall (s) | peak RSS (MB) |
|---|---|---|---|---|
| baseline | 116,691 of 119,998 (97.24%) | 205 / 379 / 444 | 46 | 164 |
| fixed-time signals | 116,668 | 273 / 520 / 624 | 98 | 196 |
| bridge closed 07:00-10:00 | 116,690 | 281 / 391 / 4,304 | 51 | 164 |

2,440 persons are unreachable in every run (outward legs on the unsupported tree), as in §6. A
repeat gives equal state digests (4 of 4); the dense calendar gives equal receipt sections; a
save at 43,200 s and resume ends in the same final state (`0ba19b5a…`). No physical gridlock.
The design targets (600 s, 4 GiB) and the hard limits (7,200 s, 8 GiB, address space enforced)
hold with a wide margin.

### 10.7 Zones on the map

A zone is a connected group of blocks that no collector or arterial separates (a cell of the
main-road network), computed from the city input (`frontend/src/metroflow_frontend/zones.py`);
the fabric receipt, when given, names the district each zone lies in (drawn land use, band, donor
town). The detailed observatory shows zone outlines and names (Outline / Colour / Off), a zone
selector, a zone panel (area, blocks, residents, jobs, land-use mix, district) and a header taken
from the city. The single-run spatial replay takes `--city` and `--zones` and draws blocks by land
use under the traffic layer, with the same zones. The delivered A11 review was re-rendered from
its embedded, hash-bound data (`tools/adaptive_routing/rerender_detailed.py`); the browser check
of `capture_detailed.cjs` passes (layout, 4 frames, no overflow).

### 10.8 Reproduction

```
python tools/research/osm_landuse.py PBF EXTRACT tools/research/osm_cities.json WIN_DIR
python tools/research/street_fabric_v2.py osm WIN_DIR/KEY.json.gz OUT/KEY.json
python tools/research/fabric_calibration.py FAB2_DIR crates/metroflow-rust/data/fabric_calibration_v2.json --summary
cargo build --release -p metroflow-rust --bin metroflow-morph-city
target/release/metroflow-morph-city generate fabric-compact river 12000 11 100000 city.json receipt.json
python tools/research/city_fabric_audit.py city.json
python tools/research/fabric_validate.py FAB2_DIR WORK OUT.json --seeds 11,12 --terrain flat
python -m metroflow_frontend spatial.json --html --city city.json --zones receipt.json > view.html
```

Tests: `cargo test --release -p metroflow-rust --lib` 526 passed, 8 ignored (8 new for
`atlas_fabric`); frontend `python -m unittest discover -s tests` 40 passed, 3 skipped.

### 10.9 Independent review, corrections and a second repair (2026-12-08)

*Corrected in §10.10.*

§10.3-10.6 describe the build `5175fe68`. This section records the independent review of that
build, corrects §10.4-10.5 where they said more than the files show, and reports two later builds:
`f8b7d6af` (the review fixes) and `3b47d067` (rows cut to a plan of drawn block areas).

The review (a scientific-diff-reviewer agent, read-and-run, range `056ab302..5175fe68`) found no
blocker and five important issues. v1 output is unchanged by construction: the new fork code runs
only when `atlas_fabric` sets it, and the plan length of `exits()` equals the old inline one.

1. **A silent fallback.** A draw from an empty quantile list returned NaN, which `min` and `max`
   dropped without a trace. 47 compiled tiles have no dead-end lengths (dead-end nodes are counted
   by tile, their segments by midpoint); five of them have dead ends (es_caceres band 2, jp_anan 0,
   jp_hofu 1, us_lawton 1, us_greeley 2), and a district given one laid dead ends of full block
   depth. Now the table loader refuses a family that lacks one of its own lists and a tile list
   missing in both tile and family; an empty tile list is the family's, and the ledger counts the
   districts given a list they draw from (`districts_with_family_lists`).
2. **Forks.** The tile's fork share was read and thrown away, and every fork turned its street
   (`kink` = 1). That rate is kept and declared: every fork draws its deflection from the family's
   measured through deflections, which hold the straight-through forks, so a separate share would
   count those twice. The unused read is gone. Forks as a cause of the stem-angle gap are measured
   below.
3. **Squaring.** `cut` squared a street to the sides crossed by the line through the centroid of
   the cell, not through the cut point. It now squares the line where the street runs and places
   it again.
4. **Undeclared numbers**, now declared in the module doc and here: the reach of the town,
   2.3 R + 500 m, beyond which cells stay open land; arm bearings uniform within k equal sectors;
   the octave (a factor of √2) within which a continued street counts as the planned block; five
   tries for each dead end; and the family's axis alignment, the share of its tiles whose street
   axis follows the town's, used as the probability that a district takes the town's axis. The
   √2 stop rule of the block cut is gone (repair 2 below). The receipt no longer says that every
   morphology number is drawn from OpenStreetMap. The ledgers held shortfalls that §10.3-10.4 did
   not report: in the 48 cities of `5175fe68`, 57 of 324 calibrated arms were not laid (gridiron
   20 of 80) and 855 blocks were left uncut.
5. **Provenance of the validation.** `fabric_validate.py` reused any output file that existed and
   recorded neither failures nor versions, so a rerun in an old directory returned old numbers.
   It now keeps its outputs under a key that hashes the binary, the fingerprints and the measuring
   scripts, records every failed step with the end of its log, and writes the git revision, those
   hashes and the city identities into the report. The statement of §10.5 that a Pareto tail
   "changed none of these numbers" is withdrawn: that run left no record and cannot be told apart
   from a reuse of old outputs. The design of the generator was settled while looking at results
   on these same 109 towns, so the held-out ratio tests the calibration of a town the table did not
   see, not the design.

Corrections to §10.4-10.5:

- the 77 open spurs of the `5175fe68` sweep are corridor breaks of the 650 m rule beside unbuilt
  land; whether the frozen 800 m rule needs each of them was not checked;
- the stem-angle ratios (1.8-5.9) compare distances (generated city to held-out town, against town
  to town) and carry no direction. The direction is in the quantiles: the generated stems of the
  seed-11 held-out cities lie 9-14° off 90° at the median, against 1-5.5° in the towns;
- the mixed family's main-road cells are at 1.64, outside "1.0-1.6"; gridiron grid order ψ4 (2.97)
  and block elongation (1.81) are gaps too;
- the cause given for the block-size gap (whole districts that the footprint by capacity does not
  take in) is withdrawn, here and in the SSOT;
- "1.6-2.8 times as many blocks per km²" came from comparisons that the repository did not keep.
  `tools/research/fabric_block_diagnosis.py` now measures every held-out city against its own town
  (`fabric_v2/block_size_diagnosis_5175fe68.json`): 1.42-2.56 times the blocks per km² of the held-out town (median by family: compact 1.59, fine-grain 1.42, estates 2.56, gridiron 1.71, mixed 1.95), the largest 10% of blocks holding 33-40% of block area against 43-52% in the towns, and unbuilt land a similar share of block area in both (generated 0.07-0.19, towns 0.05-0.23).

Minor findings acted on: `open_sharp_corners` and `join_small_faces` remove a street only where its
ends stay joined (`joined_without`; a test builds a corner whose shorter street is the only link
and checks that the other street goes), and every sharp pair at a node is tried; a street with no
length along the ground stops the city instead of falling back to its plan length; the spatial view
refuses a city when the projection names none, and `--city`/`--zones` are refused where they do not
apply (a test); `osm/README.md` declares `mask.centre_offset_m`. Not changed: a face merged by a
join takes its land use from the old block that holds its centroid, as before.

**The block-size gap after two repairs.** Three measurements on `5175fe68` split the gap
(`fabric_v2/block_size_mechanisms_5175fe68.json`, with the scripts and the instrumentation patch):

- the tiles: a town's own 1 km tiles, pooled by their block counts, give the town's block areas at
  the middle levels (0.95-1.08 of the town's at levels 4-14 of 20) but not its top (0.81-0.89 at the
  92.5% level, 0.61-0.73 at 97.5%). The tile pool leaves out 3-15% of a town's blocks (tiles less
  than half urban or with fewer than 8 blocks) and summarises each tile by 10 levels; which of the
  two loses the top was not measured. Weighted as the generator draws them, the districts of a
  generated city hold a mixture at 0.84-1.01 of the family's median and 0.53-0.73 of its 97.5% level;
- the cut: a trace of refine (4 seeds × 5 families) found 67-72% of blocks finishing as the piece
  cut for a draw, at a median 0.99-1.00 of it, and 28-32% as cells accepted whole, at a median 0.67-0.77
  of their draw: the remainders of peeling;
- against that tile mixture the generated faces lie at 0.82-0.94 at the median and 0.67-0.81 at
  97.5%.

Repair 2 (`3b47d067`) removes the remainders: a cell is planned as a row of blocks whose areas are
successive draws, as many as bring their sum closest in ratio to the cell's area, scaled to fill it,
and after every cut the planned blocks are dealt to the two pieces, so a row ends on a planned block.
The √2 stop rule is gone with it. The result (`fabric_v2/block_size_diagnosis_3b47d067.json`): 1.51-2.56
times the blocks per km² of the held-out town, the largest 10% of blocks 34-40% of block area (towns
42-52%), the median block 0.73-0.92 of the town's and the 97.5% level 0.41-0.62. The remainders were
not what kept the blocks small. With the Pareto attempt this is the second repair for the same cause,
so the cause is recorded as open: the tile pool lacks the towns' largest blocks, and a shortfall of
8-27% at the median of the faces is not explained. Following one block from its draw to its face,
through dead ends, corridor breaks and joins, is the next step. Repair 2 is kept: it removes a fixed
rule at the same fit, and it was refused in 1 of 218 held-out cities (4 before) and left 244 blocks
uncut in the sweep (463 before), at the cost of more corners under 30° (23 against 11 in 46 cities).

**Stem angles.** With every fork switched off, the generated stems lie 10-15° off 90° at the median;
with every bend switched off, 8-15°; with both, as built, 9-14° (4 cities per family, flat terrain;
towns 1-5.5°; `fabric_v2/stem_attribution_3b47d067.json`). Neither forks nor bends make the gap, and its
cause is not found. Snapping to junctions within 16 m and squaring to diverging sides were not tested.

**Validation of `3b47d067`** (`fabric_v2/validation_holdout_3b47d067.json`, figure
`fabric_v2/fig_fabric_holdout_validation_r2.png`; ratios as in §10.5, `5175fe68` in brackets):

| statistic | compact | fine-grain | estates | gridiron | mixed |
|---|---|---|---|---|---|
| block area | 1.38 (1.34) | 1.21 (1.20) | 2.04 (2.24) | 1.38 (1.24) | 1.27 (1.30) |
| block elongation | 1.15 (1.04) | 1.28 (1.01) | 1.38 (1.45) | 1.65 (1.81) | 1.02 (1.00) |
| main-road cell area | 1.22 (1.20) | 1.24 (1.20) | 1.65 (1.33) | 1.70 (1.49) | 1.65 (1.64) |
| through-street deflection | 1.13 (1.20) | 1.07 (1.15) | 2.09 (2.27) | 1.01 (1.07) | 1.37 (1.43) |
| four-way share | 0.84 (0.84) | 1.09 (1.07) | 3.65 (3.06) | 1.18 (0.80) | 0.79 (0.91) |
| grid order ψ4 | 0.77 (0.91) | 0.90 (0.70) | 0.92 (0.79) | 3.50 (2.97) | 1.43 (1.48) |
| dead-end share | 1.23 (1.24) | 1.41 (1.28) | 3.99 (4.25) | 2.00 (2.00) | 2.96 (2.82) |
| segment length | 1.96 (1.88) | 1.15 (1.11) | 1.46 (1.50) | 2.24 (2.22) | 1.39 (1.34) |
| dead-end length | 1.83 (2.01) | 1.58 (1.55) | 2.24 (2.95) | 3.23 (2.99) | 2.28 (2.34) |
| street km per km² | 2.16 (2.11) | 2.56 (2.41) | 3.43 (3.45) | 1.93 (1.79) | 1.20 (1.33) |
| stem angle off 90° | 3.63 (3.41) | 6.77 (5.92) | 6.03 (5.94) | 3.19 (3.01) | 1.92 (1.78) |
| junctions per km² | 5.41 (5.03) | 3.12 (2.59) | 6.68 (6.58) | 4.43 (4.32) | 2.92 (3.03) |

217 of 218 cities were generated; the one refused (gridiron, us_cedar_rapids left out, seed 11)
failed the corridor gate with a junction-free run of 1,032 m, and the report keeps its message. Over
the 60 ratios the geometric mean is 1.83, against 1.78 for `5175fe68`: with two seeds per town the fit
is unchanged, and the gaps of §10.5, as corrected above, remain. The sweep of 5 styles × 5 terrains ×
2 seeds (`fabric_v2/sweep_audit_3b47d067.json`) generated 46 of 50 cities: the two `fabric-mixed` valley
cities lack housing capacity as before, and two are refused by the corridor gate (gridiron lake and
mixed coast, seed 12; runs of 819 and 981 m). In the 46 cities: no face under 520 m² (176 joined), 23
corners under 30° and 2 under 20°, 66 open spurs, 244 blocks left uncut, 53 of 308 calibrated arms not
laid (gridiron 18 of 72) and 19 districts given a family list they draw from.

**The flagship rebuilt.** `fabric-compact`, river, 12 km, seed 11, 100,000 residents, built at `3b47d067`:
identity `375f5552052f8d98`, 728 blocks, 2,454 sections, 2 bridges, nominal radius 2,021 m, 42 zones
on the map. Same pipeline as §10.6 (`fabric_v2/sim_compact_river_s11_3b47d067/`):

| run | persons completed | car offer-to-exit mean / p95 / p99 (s) | wall (s) | peak RSS (MB) |
|---|---|---|---|---|
| baseline | 116,184 of 120,000 (96.82%) | 213 / 410 / 498 | 53 | 155 |
| fixed-time signals | 116,184 | 258 / 507 / 610 | 129 | 156 |
| bridge closed 07:00-10:00 | 116,184 | 434 / 465 / 8,307 | 72 | 156 |

3,816 persons are unreachable in every run (outward legs on the unsupported tree; 2,440 in the
`5175fe68` city). Every car, freight and bus trip offered is completed. A repeat gives equal state
digests (4 of 4), the dense calendar equal receipt sections, and a save at 43,200 s and resume the same
final state (`06b13379…`). No physical gridlock. The wall times include other work that ran on the
machine; all stay far below the 600 s design target, and the 7,200 s / 8 GiB limits (address space
enforced) hold. The spatial replay with zones was rebuilt for this city
(`gui/fabric_compact_spatial_zones_3b47d067.html`, 08:00 frame `fabric_compact_spatial_zones_3b47d067_0800.png`);
the A11 review of §10.7 shows another city and is unchanged.

Tests at `3b47d067`: `cargo test --release -p metroflow-rust --lib` 529 passed, 8 ignored (11 for
`atlas_fabric`, 3 of them new); frontend 41 passed, 3 skipped. Reproduction, besides §10.8:

```
python tools/research/fabric_validate.py FAB2_DIR WORK OUT.json --seeds 11,12 --bin target/release/metroflow-morph-city
python tools/research/fabric_block_diagnosis.py FAB2_DIR WORK/<key> DIAG.json
python tools/research/fabric_validation_figure.py OUT.json FIG.png results/city_morphology_20261207/fabric_v2/validation_holdout.json 5175fe68
```

### 10.10 Second independent review (2026-12-08)

*Corrected in §10.11.*

A second review of the same kind (range `5175fe68..71e859b2`) found no blocker, five important and
nine minor issues. The build `33d716fb` acts on them, and this section corrects §10.9 where it
said more than the files show.

1. **Slabs.** Repair 2 made both pieces of every cut that was not a strip peel-only. A wide
   remainder, typically left where a street was continued, could then no longer lay a row and was
   sliced across its long side. The 92.5% level of block elongation in the held-out cities rose
   (gridiron 4.41 to 5.71, the other families by 0.3-0.5; towns 3.79-4.47). In `33d716fb` both
   pieces keep the row status of their cell, and a planned piece of a cell that is not a row draws
   an elongation and may lay a row; the 92.5% level is 3.95-4.41 again (`fabric_v2/per_seed_ratios.json`).
   The new refine-level test (six square districts of 700 m) is only a sanity bound: no street is
   continued in it, so it does not separate the two builds.
2. **Validation cache.** The key now also hashes `street_fabric.py`, the terrain, the size and the
   population, and a city is reused only when its receipt names the requested terrain, seed,
   population and table.
3. **The main-road rule.** Main roads still stop at √2 times the drawn main-cell area, and a piece
   within the octave of the draw is a main-road cell. Step 2 of the module doc said "by the rule of
   step 4", which since repair 2 describes planned rows, and §10.9, the SSOT entry and the message of
   `3b47d067` said that the √2 stop rule was gone: that holds for blocks only. The rule is now
   written out in step 2 and declared.
4. **Claims of §10.9.**
   - "Repair 2 removes the remainders" had not been measured. A trace of the final refine
     (`fabric_v2/block_finish_trace_33d716fb.json`) finds 99.89-99.96% of blocks finishing as one
     planned block; the rest are cells whose cut failed while holding several planned blocks
     (median 2-6), 0.3-0.7% of block area. Refine nevertheless makes 1.09-1.24 times as many blocks
     as the tile mixture of its districts would give, with a median block 0.81-0.90 of the
     mixture's (the tile-mixture script of `block_size_mechanisms_5175fe68.json`, rerun on the
     held-out cities of `33d716fb`). A likely mechanism, not tested: a row is planned with the count
     whose sum of draws comes closest to its area, so a large draw that overshoots the end of a
     short row is dropped or scaled down more often than a small one.
   - The 77 open spurs of the `5175fe68` sweep were put down to corridor breaks without any record
     per spur. The audit counts every dead end that ends in an open-space block, and a merged face
     takes the land use of the old block that holds its centroid, so a dead end laid into a built
     block can end in an open face too. Their origin is not established; in the final sweep 1,547 of
     1,684 corridor dead ends go into unbuilt land.
   - "The fit is unchanged" holds for the geometric mean of the 60 ratios (1.78, 1.85, 1.83 and 1.85
     for `5175fe68`, `f8b7d6af`, `3b47d067` and `33d716fb`; the geometric means of the two seeds
     alone lie 0.00-0.07 apart), not for every ratio. Shifts larger than the spread between seeds,
     by build (per-seed ratios in brackets):

     | statistic | 5175fe68 | f8b7d6af | 3b47d067 | 33d716fb |
     |---|---|---|---|---|
     | estates main-road cell area | 1.33 (1.22, 1.26) | 1.67 (1.77, 1.61) | 1.65 (1.68, 1.38) | 1.69 (1.56, 1.55) |
     | gridiron grid order ψ4 | 2.97 (2.81, 3.21) | 3.50 (3.41, 3.52) | 3.50 (3.25, 3.36) | 3.41 (3.41, 3.37) |
     | gridiron four-way share | 0.80 (0.86, 0.94) | 0.98 (0.97, 1.03) | 1.18 (1.18, 1.17) | 1.03 (1.04, 1.02) |
     | fine-grain block elongation | 1.01 (0.98, 1.03) | 1.19 (1.33, 1.13) | 1.28 (1.32, 1.23) | 1.36 (1.53, 1.28) |

     The main-cell and ψ4 shifts come with `f8b7d6af`, whose only change to main roads is the
     squaring through the cut point: that fix is not neutral for the main-road web. The four-way
     shift came with repair 2 and went with the fix of the slabs; fine-grain block elongation rose
     with each build.
5. **"Before" numbers.** The "4 before", "463 before" and "11" of §10.9 came from a binary built
   from the working tree just before it was committed as `f8b7d6af`; its validation report records
   the HEAD of that moment, `5175fe68`, with uncommitted changes. A fresh build of `f8b7d6af`
   reproduces the city identities of all 46 sweep cities of that binary. Its reports are now in
   `fabric_v2/validation_holdout_f8b7d6af.json` and `sweep_audit_f8b7d6af.json`, with that note.

Minor findings:

- stem angles: §10.9 quoted the 47.5% level as the median. The medians (`fabric_v2/stem_medians.json`):
  towns 1.1-6.3°; the seed-11 held-out cities of `5175fe68` 10.2-14.8°; at `3b47d067` 10.1-15.4° as
  built, 11.4-15.8° without forks and 8.5-15.6° without bends (mixed: 3 cities). Forks add nothing
  measurable; bends add 1.6-3.1° in four families and none in compact. A gap of 5-10° stays
  unexplained;
- the flagship of `3b47d067`: §10.9 gave the wall times of `/usr/bin/time`; the run summaries say
  52.4, 128.6 and 71.2 s. The save at 43,200 s is set by the raw-side pipeline script; its log
  (`restart.log`) is now kept with each flagship;
- `fabric_block_diagnosis.py` records its inputs and calls the top-10% share an approximation;
  `--stream` refuses `--city` and `--zones` (a test); a test of the count rule of `plan_row`;
  fallbacks that never fired on the compiled table (tiles from another band, the family's
  main-cell areas, a default district use, a uniform tile draw) are counted in the ledger (none in
  the final sweep); family dead-end lengths are counted per dead end laid (5 in the 46 sweep
  cities); the remaining engine numbers are declared in the module doc (at least two arms, walks
  to 1.6 L, the 40 m arm probe, the 7 m mean face width of the engine's admissibility rule, the
  dead-end placement margins, four corridor passes); the validation report records the head
  commit time and the binary's modification time, since its git revision is the HEAD when it runs;
- not changed: `joined_without` allocates for each call (calls are few) and sees the network before
  terrain; sweep generation times include machine load.

**Validation of `33d716fb`** (`fabric_v2/validation_holdout_33d716fb.json`, figure
`fabric_v2/fig_fabric_holdout_validation_r3.png`; `5175fe68` in brackets):

| statistic | compact | fine-grain | estates | gridiron | mixed |
|---|---|---|---|---|---|
| block area | 1.35 (1.34) | 1.16 (1.20) | 2.28 (2.24) | 1.31 (1.24) | 1.37 (1.30) |
| block elongation | 1.21 (1.04) | 1.36 (1.01) | 1.34 (1.45) | 1.98 (1.81) | 1.09 (1.00) |
| main-road cell area | 1.23 (1.20) | 1.23 (1.20) | 1.69 (1.33) | 1.68 (1.49) | 1.63 (1.64) |
| through-street deflection | 1.20 (1.20) | 1.08 (1.15) | 2.15 (2.27) | 1.15 (1.07) | 1.20 (1.43) |
| four-way share | 0.84 (0.84) | 0.96 (1.07) | 3.62 (3.06) | 1.03 (0.80) | 0.95 (0.91) |
| grid order ψ4 | 0.78 (0.91) | 0.96 (0.70) | 0.58 (0.79) | 3.41 (2.97) | 1.43 (1.48) |
| dead-end share | 1.00 (1.24) | 1.43 (1.28) | 4.01 (4.25) | 1.82 (2.00) | 2.99 (2.82) |
| segment length | 2.12 (1.88) | 1.38 (1.11) | 1.83 (1.50) | 2.21 (2.22) | 1.60 (1.34) |
| dead-end length | 2.03 (2.01) | 1.62 (1.55) | 2.69 (2.95) | 3.23 (2.99) | 2.22 (2.34) |
| street km per km² | 2.23 (2.11) | 2.32 (2.41) | 3.24 (3.45) | 1.70 (1.79) | 1.19 (1.33) |
| stem angle off 90° | 3.66 (3.41) | 6.22 (5.92) | 5.84 (5.94) | 3.26 (3.01) | 1.83 (1.78) |
| junctions per km² | 5.69 (5.03) | 3.43 (2.59) | 6.79 (6.58) | 4.59 (4.32) | 3.17 (3.03) |

215 of 218 cities were generated: one was refused by the corridor gate (849 m), two by the snapshot
bound on road groups (large mixed cities). The sweep (`fabric_v2/sweep_audit_33d716fb.json`) generated
46 of 50: the `fabric-mixed` valley cities lack housing capacity, and the mixed coast cities of
seeds 11 and 12 are refused by the corridor gate (860 and 981 m). In the 46 cities: no face under
520 m² (201 joined), 17 corners under 30° and 1 under 20°, 79 open spurs, 336 blocks left uncut, 55
of 308 calibrated arms not laid (gridiron 20 of 80). Block size against the held-out towns
(`fabric_v2/block_size_diagnosis_33d716fb.json`): 1.54-2.61 times the blocks per km², the largest 10%
of blocks 34-39% of block area (towns 42-52%), the median block 0.72-0.89 of the town's and the
97.5% level 0.40-0.57. The block-size gap stays open after two repairs.

**The flagship at `33d716fb`.** `fabric-compact`, river, 12 km, seed 11, 100,000 residents:
identity `50df3ff7c46f2421`, 836 blocks, 2,838 sections, 2 bridges, nominal radius 2,021 m, 45
zones on the map (`fabric_v2/sim_compact_river_s11_33d716fb/`; wall times from the run summaries):

| run | persons completed | car offer-to-exit mean / p95 / p99 (s) | wall (s) | peak RSS (MB) |
|---|---|---|---|---|
| baseline | 116,082 of 119,998 (96.74%) | 214 / 410 / 507 | 47.5 | 162 |
| fixed-time signals | 116,082 | 262 / 504 / 621 | 100.4 | 163 |
| bridge closed 07:00-10:00 | 116,082 | 392 / 461 / 7,145 | 57.9 | 163 |

3,916 persons are unreachable in every run (outward legs on the unsupported tree). Every car,
freight and bus trip offered is completed. A repeat gives equal state digests (4 of 4), the dense
calendar equal receipt sections, and the save at 43,200 s and resume the same final state
(`2e7635ee…`). No physical gridlock; the limits hold with a wide margin. The spatial replay with
zones was rebuilt for this city (`gui/fabric_compact_spatial_zones_33d716fb.html`, 08:00 frame
`fabric_compact_spatial_zones_33d716fb_0800.png`).

Tests at `33d716fb`: lib 530 passed, 8 ignored (12 for `atlas_fabric`); frontend 42 passed, 3 skipped.

### 10.11 Third independent review (2026-12-08)

*Corrected in §10.12.*

A third review (range `71e859b2..138c4fe6`) found no blocker, three important and ten minor
issues. Commit `634673e7` acts on those in the code and in the validation script; this section
corrects §10.10 where it said more than the files show. City identities do not change: the 46
sweep cities of `33d716fb`, the flagship among them, come out the same
(`fabric_v2/sweep_audit_634673e7.json`), and the held-out validation of the estates family gives
the same identities and the same ratios (`fabric_v2/validation_holdout_estates_634673e7.json`). The
results of §10.10 therefore hold for `634673e7`, with the corrections below.

1. **Block elongation got worse, not back.** §10.10 judged the fix of the slabs on the 92.5% level
   alone. Level by level (`fabric_v2/block_elongation_levels.json`), the blocks of `33d716fb` are
   less elongated than the towns' at 16 to 19 of the 20 levels in every family; at the 47.5% level
   they reach 1.68-1.75 where the towns reach 1.77-2.16. The fix brought the 92.5% level near the
   towns' in four families (compact 3.95 against 3.94, fine-grain 4.03 against 3.94, estates 4.00
   against 3.79, gridiron 4.41 against 4.47; mixed 3.99 against 4.39), while the validation ratio of
   block elongation rose from `3b47d067` in four families: compact 1.15 to 1.21, fine-grain 1.28 to
   1.36, gridiron 1.65 to 1.98 and mixed 1.02 to 1.09 (estates 1.38 to 1.34). Against `5175fe68`,
   before the reviews, it is higher in the same four families (1.04, 1.01, 1.81 and 1.01 then; estates
   1.45). The rises came with `f8b7d6af` (the fixes of the first review, the squaring through the
   cut point among them) and with `33d716fb`, for fine-grain also with `3b47d067`; the measurements
   do not say which rule causes them. Block shape is recorded as an open gap of its own.
2. **Refine's excess blocks came back.** Blocks made per block expected from the tile mixture of the
   districts (seed 11, median over the held-out towns; `fabric_v2/block_count_vs_tile_mixture.json`):
   1.05-1.18 at `5175fe68`, 1.12-1.24 at `f8b7d6af`, 1.04-1.13 at `3b47d067` and 1.09-1.24 at
   `33d716fb`. Repair 2 had lowered the excess and the fix of the slabs gave most of it back.
   §10.10 gave 1.09-1.24 without the earlier builds and called the count rule of `plan_row` a likely
   mechanism; no ablation was run, so no mechanism is named here. Two candidates stay open: that
   count rule, and the strip cut, which plans the strip and the rest of its cell afresh and drops
   the cell's other planned blocks (`33d716fb` made it reachable for every planned piece of a cell
   that is not a row). The block-size gap stays open after two repairs.
3. **Undeclared rules and an uncounted fallback.** The module doc said that the planned blocks are
   dealt after every cut; a strip cut plans afresh, and the doc now says so. A main-road cut that
   fails left a district larger than the sqrt 2 rule allows without a count; it is counted now
   (`main_cells_left_uncut`, 0 in the 46 sweep cities). A table with fewer than three lists of tiles
   took the last band without a count; it is refused now (a test). The rules the review found
   undeclared are declared in the module doc: the smallest block (520 m2) and district (12,000 m2),
   the lot bounds (up to 18 ha, at most 200 corners), the network frame 75 m inside the map, the
   centre set by the terrain with its 180 m clearing, the arm rules (the most nearly opposite pair
   first; further arms leaving the nearer arm j / 2 + 1 drawn main-road lengths from the centre;
   straight fallbacks; steps of at least `SHORT` + 1 m; turns back towards the bearing), the
   bounds of a row (at most half its cell deep, only in a cell larger than twice the smallest
   piece), the spacing of dead ends (`TIP` + 1 m) and of corridor breaks. §10.10 and the SSOT said
   that the remaining engine numbers are declared; what holds is that the numbers the reviews found
   are declared.

Minor findings:

- per-seed ratios: the first version of `per_seed_ratios.json` assigned the measured cities to
  seeds by position, which put seed 12 in place of seed 11 where seed 11 failed. Keyed by seed, the
  table of §10.10 changes in three places: `5175fe68` fine-grain block elongation (0.96, 1.03),
  `3b47d067` gridiron grid order (3.325, 3.333) and gridiron four-way share (1.10, 1.17). The
  geometric means of the two seeds lie 0.01-0.08 apart (1.77 and 1.85 at `5175fe68`, 1.82 and 1.83
  at `f8b7d6af`, 1.79 and 1.84 at `3b47d067`, 1.84 and 1.86 at `33d716fb`), not 0.00-0.07. The
  conclusions drawn from the table stand;
- "median": the "median block 0.72-0.89 of the town's" and the "median block 0.81-0.90 of the
  mixture's" of §10.10 are the 47.5% level of block area, a geometric mean over the cities and over
  the towns, as is the "중앙값" of the SSOT entry;
- numbers without a committed source: the tile-mixture figures are now in
  `block_count_vs_tile_mixture.json`. The save time of the restart check (43,200 s) is an argument
  of the raw-side pipeline script (`grown_flagship.sh`) and does not appear in the committed
  `restart.log`, which records the equal final states. "The limits hold with a wide margin": the
  runs took 47.5-100.4 s and at most 164 MiB, under `prlimit --as=8589934592` and a 7,200 s
  `timeout` in the raw-side run scripts, against the design targets stated at the top of this report;
- claims beyond the files: the two snapshot refusals (de_tuebingen and ee_tartu, seed 11) record
  only the bound on road groups, not that the cities are large; "typically left where a street was
  continued" was not traced and is withdrawn; without forks the median stem angle of the
  `3b47d067` cities is higher in all five families, by 0.25-1.35 degrees (4 cities each), so forks
  lower it slightly rather than adding nothing;
- the trace: its share of blocks that finish as one planned block (99.89-99.96%) is close to 100%
  by construction, since `deal` scales each plan to the pieces actually cut; it confirms the code
  path, not that blocks follow their draws, and it traces `33d716fb`, not repair 2. The SSOT's
  "생성 10.1-15.4°" is a number of `3b47d067`;
- `main_cells_from_family_areas` also counted draws for cells that were finished or beyond the
  reach; it now counts the draws that decide a cell (zero on the compiled table either way). Every
  fallback and failure counter is now written to the receipt, zero included;
- `sweep_audit_f8b7d6af.json` gave zero for five counters that the source of `f8b7d6af` does not
  have; they are null now, with a note that `districts_with_family_lists` counted differently there;
- `fabric_validate.py`: a stale city is reported, not replaced (as designed); a measurement without
  its city crashed the run and is now made again with the city (files left without their city are
  renamed `*.orphan`; nothing is deleted); the receipt's identity is compared with the city's; a
  calibration is reused only when it leaves out the held-out town; the numpy and scipy versions are
  in the key and the provenance. These paths were exercised on the estates run: a second run reuses
  every file; a missing city is made again with the same identity and the same measurement; an
  altered receipt and a calibration for another town are refused;
- RSS: the flagship's peak RSS is 162.5, 163.0 and 163.9 MiB (`peak_rss_bytes` of the run
  summaries); §10.10 printed them truncated and labelled MB;
- `f8b7d6af`: `bin_f8b7d6af`, built from `git archive f8b7d6af` in a scratch tree, has the same
  SHA-256 as `bin_a`, which is stronger than the 46 equal identities; the note in
  `sweep_audit_f8b7d6af.json` says so.

Open after three reviews: the block-size gap (1.54-2.61 times the blocks per km2; two repairs made),
the block-shape gap above, the stem angle (5-10 degrees above the towns, unexplained), estates as
the weakest family, and the corridor and snapshot refusals of some mixed cities.

Tests at `634673e7`: lib 530 passed, 8 ignored (12 for `atlas_fabric`); frontend 42 passed, 3 skipped.

### 10.12 Fourth review (2026-12-08)

A fourth review (range `138c4fe6..33402427`) found no blocker and no important issue. Commit
`7a203fc2` acts on its minor findings. City identities stay the same: the 46 sweep cities
(`fabric_v2/sweep_audit_7a203fc2.json`) and the estates held-out validation, regenerated from a new
cache key (`fabric_v2/validation_holdout_estates_7a203fc2.json`), match `33d716fb` exactly.

- §10.11 item 1: the block-elongation ratio of the mixed family at `5175fe68` is 1.00 (1.0047), not
  1.01.
- §10.11, forks: city by city (seeds 11-14, `stem_attribution_3b47d067.json`) the median stem
  angle rises without forks in every estates and every mixed city, but in compact, fine-grain and
  gridiron the paired differences change sign. That forks lower the angle is shown for estates and
  mixed only.
- §10.11, the reuse checks: the exercises on the estates run left no committed record. The checks
  are now tests (`tests/research/test_fabric_validate_reuse_20261208.py`, six tests with the steps
  simulated), and the validation script checks more: a measurement is reused only when it is
  readable and names the identity of the city beside it (otherwise it is renamed `*.orphan` and
  made again), measurements are written to a temporary file and renamed when complete, a receipt
  must also name the style and the size, and an error inside the steps of one town is reported as
  that town's failed step instead of ending the run.
- The SSOT entry of the third review says that the slab fix matched only the 92.5% level; it
  brought that level near the towns' in four families, not in mixed (3.99 against 4.39).
- Module doc: the peel is also the fallback of a row street that cannot be laid, and starts from an
  end chosen at random; a halving cuts a row across, and another cell larger than twice the
  smallest block along its long side; a corridor break may also fall on an inner node of the
  stretch. An arm whose junction distance falls past the end of the arm it leaves, or on an edge
  that is no longer a street, starts at the centre; this is counted now
  (`arms_started_at_the_centre`, 0 in the 46 sweep cities).
- A test drives the main-road counters through `build`: a family without main-cell areas for its
  bands counts its own draws, and main-road cells drawn below the smallest district leave cuts that
  fail and are counted.

Tests at `7a203fc2`: lib 531 passed, 8 ignored (13 for `atlas_fabric`); the six tests of the
validation script pass; frontend 42 passed, 3 skipped.

### 10.13 Block-count ablation and the full held-out validation of `7a203fc2` (2026-12-08)

*Corrected in §10.14.*

Two open items of §10.11 and §10.12 were measured: the identities of the held-out cities at
`7a203fc2`, and the mechanism of refine's excess blocks. The generator did not change. The
ablated rules were built only in scratch copies of the source of `7a203fc2` (HEAD `b012f63b` holds
the same `crates/`), and block size keeps the two repairs it has had.

**Held-out validation of `7a203fc2`** (`fabric_v2/validation_holdout_7a203fc2.json`; all families,
seeds 11 and 12; binary `0f0b053b8076dc9c`, cache key `b22e6fde419e8a04`; under
`prlimit --as=8589934592` and `timeout 7200`). 215 of 218 cities were generated. They have the
identities of the 215 cities of `33d716fb` (`fabric_v2/validation_holdout_33d716fb.json`), the
same three refusals (de_ravensburg seed 12 by the corridor gate at 849 m; de_tuebingen and ee_tartu
seed 11 by the snapshot bound on road groups), and the 450 summary numbers of the two reports agree
exactly. §10.12 had shown equal identities for the sweep and for estates only; for the other four
families they are now measured.

**Ablation.** Four scratch builds of that source (`fabric_v2/ablation/*.diff`; each applies to
`atlas_fabric.rs` of `7a203fc2` and gives the source that was built):

- `trace`: counters only, with no draw added or moved. Its 215 held-out cities have the identities
  of `7a203fc2` and its report the same 450 numbers. For every refined district the receipt
  records the area, the mean block area of the donor tile at its 20 mid-mass levels (μ_q) and of
  the distribution the generator draws from (μ_draw, the exact mean of `draw` with its continued
  ends), and refine's counters: plans made by `plan_row` and their planned blocks, strip re-plans
  and the planned blocks they dropped, and cells whose cut failed.
- `nostrip`: a strip cut deals the cell's planned blocks to the strip (a row) and to the rest, as
  after any other cut, instead of planning both afresh and dropping the plan.
- `count`: `plan_row` takes area / μ_draw blocks, rounded at random so that this ratio is the
  expected count (at least one), instead of the count whose sum of draws comes closest in ratio
  to the area.
- `both`: `nostrip` and `count` together.

The builds made 215, 215, 217 and 217 of the 218 held-out cities; every refusal of the three
ablated builds is by the corridor gate (801-840 m). `tools/research/fabric_block_count_ablation.py`
measures them (`fabric_v2/block_count_ablation_7a203fc2.json`). Its tile-mixture expectation is the
procedure of `block_count_vs_tile_mixture.json` and reproduces that file's seed-11 values for
`33d716fb` (1.141, 1.101, 1.236, 1.093, 1.130). On every district it checks that the trace agrees
with the receipt and that planned blocks are conserved (planned blocks made minus dropped equal the
cells finished, a cell whose cut failed counted with the planned blocks it kept).

Medians over the held-out cities of both seeds (compact / fine-grain / estates / gridiron / mixed;
the two levels of block area are geometric means over the cities, as in §10.10):

| statistic | as built (`trace`) | `nostrip` | `count` | `both` |
|---|---|---|---|---|
| blocks made / tile-mixture expectation | 1.14 / 1.11 / 1.21 / 1.10 / 1.12 | 1.01 / 0.98 / 1.02 / 1.01 / 1.00 | 0.97 / 0.98 / 0.98 / 0.98 / 0.98 | 0.96 / 0.98 / 0.99 / 1.00 / 0.99 |
| planned blocks per plan beyond area / μ_draw (pooled) | 0.78 / 0.76 / 0.86 / 0.57 / 0.76 | 0.70 / 0.50 / 0.75 / 0.51 / 0.65 | 0.03 / 0.03 / 0.03 / 0.02 / 0.03 | 0.00 / 0.00 / 0.00 / 0.01 / -0.01 |
| plans per expected block | 0.40 / 0.36 / 0.50 / 0.43 / 0.41 | 0.030 / 0.022 / 0.044 / 0.045 / 0.031 | 0.38 / 0.33 / 0.46 / 0.41 / 0.38 | 0.031 / 0.022 / 0.044 / 0.044 / 0.031 |
| blocks per km² / held-out town | 1.64 / 1.54 / 2.61 / 1.69 / 1.83 | 1.51 / 1.43 / 2.30 / 1.66 / 1.78 | 1.49 / 1.47 / 2.18 / 1.55 / 1.76 | 1.40 / 1.47 / 2.31 / 1.57 / 1.67 |
| 47.5% level of block area / town | 0.89 / 0.78 / 0.72 / 0.85 / 0.82 | 0.95 / 0.84 / 0.84 / 0.90 / 0.87 | 1.15 / 0.97 / 1.05 / 0.99 / 1.01 | 1.02 / 0.86 / 0.87 / 0.92 / 0.90 |
| 97.5% level of block area / town | 0.45 / 0.57 / 0.40 / 0.56 / 0.45 | 0.50 / 0.64 / 0.45 / 0.63 / 0.51 | 0.48 / 0.56 / 0.41 / 0.56 / 0.44 | 0.53 / 0.62 / 0.45 / 0.61 / 0.50 |

1. **The excess over the tile mixture needs both rules.** As built, the count of `plan_row` gives
   0.57-0.86 planned blocks per plan more than the plan's area over μ_draw, and strip cuts re-plan
   so often (0.17-0.23 strip re-plans per expected block; 0.36-0.50 plans per expected block)
   that the planned blocks left at the end exceed the districts' area over μ_draw by a factor
   1.12-1.21. With the strip cut dealing its plan, the surplus per plan stays (0.50-0.75), but
   plans fall to 0.022-0.045 per expected block and blocks made over the tile mixture to
   0.98-1.02. With the unbiased count, plans stay as frequent, the surplus per plan is 0.02-0.03
   (the floor of one block) and the ratio falls to 0.97-0.98; with both, 0.96-1.00. Paired by
   town and seed against the as-built cities, the ratio falls by a factor 0.84-0.91 (`nostrip`),
   0.82-0.89 (`count`) and 0.82-0.90 (`both`), with bootstrap intervals over towns below 1 in every
   family. Against the drawn means of the tiles the districts drew, the `count` cities lie at
   0.99-1.00; the tile mixture uses the mean of the 20 levels, 1.4-2.3% below the drawn mean
   (μ_draw / μ_q 1.014-1.023).
2. **The density gap to the towns is mostly elsewhere.** With both rules ablated, the cities still
   have 1.40-2.31 times the towns' blocks per km² (as built 1.54-2.61); paired, the ablations lower
   it by a factor 0.82-0.94. The largest blocks stay too small (97.5% level 0.41-0.64 of the
   towns' in the ablated builds, 0.40-0.57 as built). The two rules account for refine's excess
   over the tile mixture of the districts, not for the gap between the cities and the towns; what
   makes the rest was not tested here.
3. **Effects on the validation, for the record.** In the held-out ratios of the ablated builds
   (`validation_ratio` of each build in the JSON, over the cities that build made), junctions per
   km² and street km per km² fall in every family and build (junctions per km² 3.17-6.79 as built,
   2.38-4.78 with `both`; street km per km² 1.19-3.24 as built, 1.17-2.47 with `both`). The
   block-area ratio moves both ways (with `both`: estates 2.28 to 1.66, mixed 1.37 to 0.99,
   fine-grain 1.16 to 1.33), and so does block elongation (compact 1.21 to 1.34, fine-grain 1.36 to
   1.22). Block size has had its two repairs, so neither rule goes into the generator.
4. **Block shape.** By the owner's decision of this round, the block-shape gap (§10.11 item 1)
   counts as a cause separate from block size, with up to two differentiated repairs of its own;
   none was made in this round. The ablated rules move the elongation ratio both ways (item 3) and
   do not single out its cause.

Reproduction (raw side: `scripts/ablation_patch.py`, `ablation_build.sh`, `ablation_all.sh`):

```
git archive 7a203fc2 Cargo.toml Cargo.lock crates | tar -x -C SCRATCH
(cd SCRATCH && patch -p1 < results/city_morphology_20261207/fabric_v2/ablation/VARIANT.diff)
(cd SCRATCH && cargo build --locked --offline --release -p metroflow-rust --bin metroflow-morph-city)
prlimit --as=8589934592 timeout 7200 python tools/research/fabric_validate.py FAB2_DIR WORK_V REPORT_V.json --jobs 8 --bin BIN_V
python tools/research/fabric_block_count_ablation.py FAB2_DIR OUT.json F=REPORT_F.json:WORK_F trace=REPORT_T.json:WORK_T \
    nostrip=... count=... both=... --base trace
```

Tests: the six tests of the ablation tool (`tests/research/test_fabric_block_count_ablation_20261208.py`)
and the six of the validation script pass; the generator and its tests are those of `7a203fc2`.

### 10.14 Independent review of the ablation round (2026-12-08)

*Corrected in §10.15.*

A review of the range `b012f63b..75510586` (read and run only) found no blocker, one important
and six minor issues. It reproduced the identities of §10.13, a rerun of the ablation tool equal
to the committed file, the patches (each applies to `7a203fc2` and gives the built source;
`trace` adds no draw), `mean_draw` against quadrature of a replica of `draw`, and the
tile-mixture procedure. Commit `25b1e25b` acts on the findings in the tool and its tests, and
this section corrects §10.13. The cities of the ablation, the numbers of the §10.13 table and its
conclusions do not change; the rerun of the tool adds keys and leaves every earlier value as it was.

1. **The two yardsticks (important).** A tile summarises its block areas by 10 mid-mass levels, not
   20 as §10.13 said (a family and a town by 20; the tool now records 10 for every tile used).
   Item 1 of §10.13 also put the difference between its two yardsticks, blocks made over the tile
   mixture and over the drawn means of the tiles the districts drew, down to the mean of the levels
   alone. The two differ by three factors, now in the JSON for every city (`yardstick_*`; medians
   over the cities): the tiles drawn against the mixture's expectation over the tiles of a band,
   at the ring areas of the receipt; the area of the mesh cells that refine cuts against those ring
   areas (refine's cells are larger); and the mean of the 10 levels against the drawn mean. For
   `count` they are 0.990-0.999, 1.010-1.020 and 0.978-0.986, together 0.982-0.996; as built,
   0.987-1.008, 1.010-1.020 and 0.977-0.986, together 0.984-1.004. The level mean is largely
   offset by the area, so it does not alone explain why `count` lies at 0.97-0.98 against the
   mixture and at 0.99-1.00 against the drawn means. "1.4-2.3% below the drawn mean" should read:
   the drawn mean lies 1.4-2.3% above the mean of the 10 levels (μ_draw / μ_q 1.014-1.023).
2. **On the drawn means, `nostrip` keeps a little (minor).** Blocks made over the drawn means of
   the tiles drawn are 1.12-1.20 as built, 1.00-1.03 with `nostrip`, 0.99-1.00 with `count` and
   0.99-1.00 with `both`; the planned blocks left at the end over the same means are 1.01-1.03
   with `nostrip`. With the strip cut dealing its plan, the surplus of the count rule still acts
   on the plan of each district, so "needs both rules" holds for most of the excess and `nostrip`
   leaves 0-3%. Paired by town and seed, blocks made over the drawn means fall by a factor
   0.86-0.91 (`nostrip`), 0.83-0.89 (`count`) and 0.83-0.89 (`both`), in every pair.
3. **The gap to the towns (minor).** "Not for the gap between the cities and the towns" (§10.13
   item 2) says too much: the paired factors 0.82-0.94 against as-built gaps of 1.54-2.61 are a
   part of that gap, and most of it lies elsewhere, as the SSOT entry says.
4. **What the pairs share and what they do not (minor).** The ablations change only refine, which
   starts after the districts are laid, so a pair has the same districts and the same tile for its
   first district; the draws part after the first refine, and later districts may draw other
   tiles. The corridor gate depends on the outcome, so the builds refuse different cities (`nostrip`
   us_boulder 11, us_davenport 12, de_ravensburg 12; `count` us_greeley 11; `both`
   de_friedrichshafen 12): the medians of the §10.13 table are over each build's own cities, and
   pairs use the cities both builds made. Against the mixture, 92-100% of the pairs fall.
5. **`count` also changes block sizes (minor).** With the count fixed by the area, the draws of a
   plan are scaled by the area over their sum, which pulls short plans towards equal blocks: the
   paired change of the 47.5% level of block area is 1.16-1.48 with `count` and 1.08-1.20 with
   `both`. The size rows of `count` are not a pure count effect; item 3 of §10.13 uses `both`.
6. **Reproduction (minor).** The second line of the block in §10.13 fails as written (the relative
   path resolves inside SCRATCH). It should read
   `patch -d SCRATCH -p1 < results/city_morphology_20261207/fabric_v2/ablation/VARIANT.diff`.
7. **Limits (minor).** The command of the full validation of `7a203fc2` was run inline; it is now
   kept on the raw side as `scripts/loto_f_all.sh`. The address-space limit of `prlimit` applies to
   each process and every generator run inherits it (eight ran at once); the 7,200 s timeout
   bounds the whole batch.

Minor fixes: a test comment gave 12 planned blocks for 44; `paired()` refuses a ratio that is not
finite and positive (a test); blocks made over the drawn means are paired too, with a bootstrap
generator of their own. The review also suggested a split of the remaining gap to the towns and a
test that needs no build (each town's own tile mixture against its measured block count); neither
was done in this round.

Tests: the eight tests of the ablation tool and the six of the validation script pass.

### 10.15 Second review of the ablation round (2026-12-08)

*Corrected in §10.16.*

A second review (range `75510586..b66509cd`, read and run only) found no blocker, one important
and two minor issues, and four nits. It reran the tool (byte-identical to the committed file),
found every earlier value unchanged by the rerun of §10.14, and checked the numbers of §10.14
against the JSON. Commit `a6af2f08` acts on the findings in the tool and its tests; this section
corrects §10.14. The numbers of the §10.13 table do not change.

1. **The area factor comes from refine's forks (important).** §10.14 item 1 called refine's cells
   larger than the rings of the receipt. Refine is not what makes a district's own cell larger: a
   fork (`Mesh::fork` in `atlas_grow.rs`) moves each new junction into the cell being cut, which
   moves the street the junction sits on, and a junction on a district's boundary gives area to the
   neighbouring district. The first district refined has a cell equal to its ring (median cell /
   ring 1.0000-1.0001); the districts refined later have larger cells (median per city
   1.003-1.012, as built). A district refined later is therefore planned for area that an earlier
   district was planned for too, and the plan-time areas sum to 1.010-1.020 times the rings.
   Against the drawn means of the ring areas (`made_over_ring_draw`), blocks made are 1.128-1.226
   as built, 1.015-1.049 with `nostrip`, 1.000-1.018 with `count` and 1.006-1.015 with `both`; the
   planned blocks left at the end over the same expectation are 1.010-1.019 with `both`. On the
   plan-time areas of §10.14 item 2 the same builds read 1.12-1.20, 1.00-1.03, 0.99-1.00 and
   0.99-1.00. So with both rules removed, blocks made exceed what the ring areas call for by
   0.6-1.5%, and `nostrip` keeps 1.5-4.9%, not 0-3%; no ablation of the fork was run.
2. **Refusals (minor).** §10.14 item 4 put the different refusal sets down to the corridor gate.
   The as-built build (`trace`) also refuses de_tuebingen 11 and ee_tartu 11 by the snapshot bound
   on road groups, and all three ablated builds make both; the sets differ at both gates.
3. **Tiles of paired cities (minor).** Every pair has the same zone layout and the same tile for
   its first refined district; of the later districts, 99.0-99.1% draw another tile (the same tile:
   538 of 53,438 with `nostrip`, 475 of 53,764 with `count`, 505 of 53,849 with `both`). The tool
   records this (`shared_with_base`).

Nits: §10.14 said that the conclusions of §10.13 do not change, but its items 2 and 3 qualify
two of them. The mechanism of §10.14 item 5 (scaled draws pull short plans towards equal blocks)
is read from the code, not measured. The tool's check of the product of the three factors could
only catch a missing number; it now checks that the trace's districts are those the mixture counts
and that every traced tile mean is the mean of a tile of the district's band from its donor town
(both hold in all traced cities). The script that checks the numbers of this report now reads
§10.13 only up to §10.14.

Tests: the eleven tests of the ablation tool and the six of the validation script pass.

### 10.16 Third review of the ablation round (2026-12-08)

A third review (range `b66509cd..da9073d1`, read and run only) found no blocker and no
important issue, three minor issues and four nits. It reran the tool (byte-identical to the
committed file), confirmed that the trace lists the districts in the order refine takes them, and
checked the numbers of §10.15. Commit `f118f372` acts on the findings in the tool and its tests;
this section corrects §10.15. No number of §10.13, §10.14 or §10.15 changes.

1. **Both callers of the fork (minor).** `Mesh::fork` is called by refine's cuts and also by the
   dead ends laid after each district's refine (`dead_ends` in `atlas_fabric.rs`, with
   probability 1), before the next district is planned. A dead end on a district's boundary
   therefore gives area to the neighbour as well; how the moved area divides between the two
   callers was not measured, and an ablation of the fork would have to cover both. A fork moves its
   junction only where the move is at least 1.5 m and the clearance, simplicity and guard tests
   pass: it may move it, not always.
2. **Two yardsticks for `nostrip` (minor).** §10.15 item 1 changed the yardstick rather than
   corrected §10.14 item 2. On the plan-time areas `nostrip` keeps 0-3% (§10.14); on the ring areas
   it keeps 1.5-4.9% where `both` keeps 0.6-1.5%, so what `nostrip` keeps beyond `both` is
   0.9-3.4 points by family (medians).
3. **Where the moved area comes from (nit, now measured).** That a later district is planned for
   area an earlier one was planned for too was read from the code. It holds where plans are dealt
   (`nostrip`, `both`) and for the forks of the dead ends; in `trace` and `count` a strip cut
   re-plans its pieces on their areas after the forks so far. The tool now separates the later
   districts that touch an earlier refined district (a vertex of either ring within 1 m of the
   other ring) from those that do not. As built, the 50,353 that touch one have cell / ring
   medians of 1.004-1.013 and means of 1.013-1.026 by family; the 3,760 that touch none have
   medians and means of 1.0000. Summed over a city without weights, cell / ring is 1.010-1.020
   (medians), the range of the weighted factor of §10.15; with `both`, the planned blocks left at
   the end over the ring areas (1.010-1.019) equal that factor (1.010-1.019).
4. **Medians (nit).** The 0.6-1.5% left with both rules removed is a range of family medians;
   35 of the 217 `both` cities lie below 1.
5. **Tests (minor).** The yardstick test now gives its two districts different cell / ring, the
   sharing test reorders the zones and adds one that the other city lacks, and new tests cover
   rings that touch along part of an edge or at a corner and paired cities of different layouts;
   `sharing()` compares tiles only between cities of the same layout. The remaining nit (the
   label of the weighted factor) is answered by the unweighted ratio in item 3.

Tests: the thirteen tests of the ablation tool and the six of the validation script pass. These
corrections were checked by script against the committed files but not reviewed again.

### 10.17 Density-gap split, fork ablation, and block-shape repair 1 (2026-12-08)

*Corrected in §10.18.*

Three follow-up steps ran on the research branch (`3e683cc4`, `06ab8eea`, `18ff0987`, `f008671f`,
`3c65f9ab`): a build-free split of the remaining block-density gap, a scratch ablation of
`Mesh::fork` on top of `both`, and the first of up to two differentiated repairs for block shape
(`block_elongation`), which was validated in full and withdrawn after failing non-regression checks.
At `3c65f9ab`, `crates/` matches `7a203fc2` byte for byte (`git diff 7a203fc2 -- crates/` is empty).

1. **Build-free split of the remaining block-density gap (`3e683cc4`, `fabric_v2/density_gap_split_7a203fc2.json`,
   `tools/research/fabric_density_gap_split.py`).** Across all 109 family towns (zero missing-tile
   towns), each town's own 1 km tiles already imply more blocks than the town's measured block count
   (ranges are family medians over towns): the 20-level mid-mass mean of block face area lies below
   the true mean face area by `town_tail_over_q20` of 1.053-1.128; weighting a town's own tiles by
   block count over its measured face area gives 1.177-1.299 times the measured block count;
   weighting tiles by mask area over measured face area gives 1.212-1.441 (and by band-use draw
   weights 1.218-1.448); applying that own-tile rate to the town's entire urban mask gives
   1.579-2.793 because block faces cover only 0.531-0.765 of the town urban mask (lowest in estates
   at 0.531, highest in gridiron at 0.765).

   For every held-out city of `trace` (215 cities) and `both` (217 cities), the measured density
   ratio `gen.blocks.per_km2 / town.blocks.per_km2` factors identically (max relative error below
   1e-15) into five multiplicative terms whose family geometric means multiply exactly (splitting
   `measured_over_refined_density` into `footprint_over_refined_density` times
   `raster_over_footprint_density` gives six exact factors). For `both` (family medians 1.403-2.313,
   family geometric means 1.454-2.215):

   | family | cities | blocks/km² median (GM) | own tile / town (GM) | held-out mix / own (GM) | made / mix (GM) | footprint / refined (GM) | raster / footprint (GM) | face share ratio (GM) |
   |---|---|---|---|---|---|---|---|---|
   | compact | 52 | 1.403 (1.464) | 1.416 | 0.895 | 0.970 | 1.080 | 1.051 | 1.049 |
   | fine-grain | 48 | 1.466 (1.472) | 1.301 | 0.973 | 0.980 | 1.069 | 1.058 | 1.049 |
   | estates | 34 | 2.313 (2.215) | 1.457 | 0.998 | 0.988 | 1.044 | 1.081 | 1.366 |
   | gridiron | 48 | 1.566 (1.454) | 1.215 | 0.943 | 0.995 | 1.092 | 1.043 | 1.119 |
   | mixed | 35 | 1.667 (1.670) | 1.330 | 1.100 | 0.988 | 0.909 | 1.112 | 1.143 |

   In `trace` (family medians 1.537-2.607, family geometric means 1.569-2.555), the same factors
   have geometric means of 1.215-1.457 (`own_tile_over_town`), 0.895-1.081 (`heldout_mix_over_own_tile`),
   1.099-1.210 (`made_over_mixture`), 0.904-1.081 (`footprint_over_refined_density`), 1.042-1.109
   (`raster_over_footprint_density`), and 1.012-1.349 (`face_share_ratio`, 1.349 in estates).
   Generated cities fill 0.708-0.848 of their urban mask with block faces in `both` (0.692-0.840 in
   `trace`; family medians) against 0.531-0.765 in the held-out towns. Most of the remaining density
   gap after removing both refine rules therefore already lies in the town tile statistics and in
   the higher face share of the urban mask (especially in estates), not in refine's block count.

2. **`Mesh::fork` diagnostic ablation on top of `both` (`06ab8eea`, `fabric_v2/fork_ablation_7a203fc2.json`,
   scratch patches `fabric_v2/ablation/{both_nofork_refine,both_nofork_dead,both_nofork}.diff`).**
   Three scratch builds on `git archive 7a203fc2` (under `ulimit -v 8388608` and
   `prlimit --as=8589934592`, 7,200 s timeout; no ablated rule is put into the generator) disable
   `Mesh::fork` in `refine` (`mesh.kink = 0.`), in `dead_ends` (probability `0.`), and in both
   callers together. Held-out validation generated 217 of 218 cities for `both_nofork_refine` (1
   corridor refusal: kr_gongju 12 at 1,311 m), 216 for `both_nofork_dead` (2 corridor refusals:
   tn_gabes 12 at 818 m, de_ravensburg 11 at 809 m), and 214 for `both_nofork` (4 corridor refusals:
   jp_uwajima 11 at 1,326 m, us_norman 12 at 937 m, de_friedrichshafen 11 at 1,149 m,
   de_ravensburg 11 at 874 m), against 217 for `both`.

   | metric (family medians across the 5 families, except touching/apart pooled by family) | `both` | `both_nofork_refine` | `both_nofork_dead` | `both_nofork` |
   |---|---|---|---|---|
   | unweighted cell / ring (`area_over_ring`) | 1.0099-1.0205 | 1.0002-1.0028 | 1.0095-1.0186 | 1.0000-1.0000 |
   | later touching districts cell / ring (pooled median) | 1.0035-1.0125 | 1.0000-1.0008 | 1.0034-1.0096 | 1.0000-1.0000 |
   | later apart districts cell / ring (pooled median) | 1.0000-1.0000 | 1.0000-1.0000 | 1.0000-1.0000 | 1.0000-1.0000 |
   | blocks made / ring drawn expectation (`made_over_ring_draw`) | 1.006-1.015 | 0.992-0.999 | 1.006-1.014 | 0.990-0.998 |
   | blocks made / cell drawn expectation (`made_over_actual_draw`) | 0.991-0.997 | 0.992-0.998 | 0.990-0.998 | 0.990-0.998 |

   Paired by `(town, seed)` against `both` (2,000-draw bootstrap over towns, seed 20261210):
   disabling both callers (`both_nofork`) reduces `area_over_ring` by 0.9799-0.9903 (upper 95%
   bootstrap bound at most 0.99062 across all five families) and reduces `made_over_ring_draw` by
   0.980-0.990 (upper 95% bound at most 0.9944 in every family); pooled touching cell / ring
   collapses to 1.0000 (both median and mean across all five families, 50,033 touching districts and
   3,732 apart districts). Disabling `refine`'s forks alone (`both_nofork_refine`) removes most of
   the shift (`area_over_ring` paired ratio 0.9824-0.9904, `made_over_ring_draw` 0.982-0.989),
   leaving 0.28% unweighted cell / ring in estates (1.0028) and 0.02-0.06% in the other four
   families. Disabling `dead_ends`' forks alone (`both_nofork_dead`) moves `area_over_ring` by
   0.99795 in estates (95% CI [0.99710, 0.99928]) and 0.99947-0.99988 elsewhere (`made_over_ring_draw`
   paired ratio 0.998-1.001). This ablation confirms that `Mesh::fork` accounts for the 0.6-1.5%
   ring-area residue of `both`, chiefly through `refine`'s cuts with a smaller dead-end share
   largest in estates.

3. **Block-shape (`block_elongation`) repair 1 of 2 attempted and withdrawn (`18ff0987`, results
   `f008671f`, withdrawal `3c65f9ab`).** Before code changes, `tools/research/fabric_elongation_diagnosis.py`
   verified the `7a203fc2` baseline on the existing validation metrics (`fabric_v2/elongation_repair_18ff0987.json`):
   `block_elongation` ratios of 1.213 (compact), 1.362 (fine-grain), 1.336 (estates), 1.981
   (gridiron), and 1.086 (mixed), 60-ratio geometric mean 1.848 (seed 11: 1.840, seed 12: 1.860),
   below the town medians at 16-19 of the 20 mid-mass levels (47.5% level 1.681-1.745 against towns
   1.772-2.163; true 50% median `0.5*(q[9]+q[10])` 1.719-1.788 against towns 1.823-2.235; 92.5%
   level 3.954-4.407 against towns 3.792-4.472).

   Repair 1 (`18ff0987`, parameter-free, in `atlas_fabric.rs` only; `plan_row`, strip re-planning,
   `deal`, `MIN_BLOCK`, `SNAP`, main-road step 2, v1, and lattice left untouched) drew a block
   elongation on rows as well as non-row cells, compared peeling `plan[0]` alone against peeling a
   two-block pack (`plan[0] + plan[1]`) and splitting it perpendicular to the peel street (or
   splitting a two-block cell directly along `long_dir`) under existing `SNAP` clearance bounds
   (`prefer_two_pack`), and aligned `continue_stem` within pi/4 of the intended cut while skipping
   `continue_stem` when a non-row cell met the strip condition (`will_strip`). The clean post-commit
   binary (`3e49312bcb78e37b`, `uncommitted_changes_to_tracked_files: false`) preserved v1
   (`933845ebbf0d81f3`) and lattice (`2cdae6102bd79c46`) identities byte for byte.

   Full held-out validation (`fabric_v2/validation_holdout_18ff0987.json`, cache key
   `8d9eb4123b278ff7`, figure `fabric_v2/fig_fabric_holdout_validation_r4.png`) generated 217 of 218
   cities (1 corridor refusal: mixed nl_gouda 12 at 804 m), and the 5×5×2 sweep
   (`fabric_v2/sweep_audit_18ff0987.json`) generated 47 of 50 cities (0 small faces, 7 corners under
   30°, 1 under 20° at 10.49° on `fabric-mixed` flat seed 11, 85 open spurs, 269 blocks left uncut;
   0 of 46 identities equal to `7a203fc2`). Comparison against `7a203fc2`
   (`fabric_v2/elongation_repair_18ff0987.json`, `fabric_v2/block_size_diagnosis_18ff0987.json`):

   | family | `block_elongation` ratio (`7a203fc2` → `18ff0987`) | paired log-W1 change [95% town CI] | 47.5% level (town) | 50% median (town) | 92.5% level (town) | `made/mix` median | blocks/km² median |
   |---|---|---|---|---|---|---|---|
   | compact | 1.213 → 1.431 | 1.137 [1.015, 1.184] | 1.700 → 1.687 (1.812) | 1.738 → 1.725 (1.870) | 3.954 → 3.841 (3.942) | 1.137 → 1.129 | 1.641 → 1.577 |
   | fine-grain | 1.362 → 1.538 | 1.033 [0.953, 1.117] | 1.681 → 1.671 (1.818) | 1.719 → 1.710 (1.871) | 4.029 → 3.831 (3.944) | 1.108 → 1.135 | 1.537 → 1.609 |
   | estates | 1.336 → 1.346 | 0.977 [0.881, 1.098] | 1.709 → 1.717 (1.772) | 1.750 → 1.762 (1.823) | 4.004 → 4.025 (3.792) | 1.210 → 1.203 | 2.607 → 2.668 |
   | gridiron | 1.981 → 1.758 | 0.913 [0.867, 0.972] | 1.745 → 1.784 (2.163) | 1.788 → 1.836 (2.235) | 4.407 → 4.323 (4.472) | 1.103 → 1.123 | 1.692 → 1.736 |
   | mixed | 1.086 → 1.311 | 1.021 [0.921, 1.053] | 1.705 → 1.702 (1.844) | 1.742 → 1.741 (1.891) | 3.986 → 3.896 (4.386) | 1.119 → 1.140 | 1.830 → 2.002 |

   Across the 60 validation ratios, the geometric mean rose from 1.848 to 1.896 (seed 11: 1.840 to
   1.879; seed 12: 1.860 to 1.889); in `block_size_diagnosis_18ff0987.json`, blocks per km² were
   1.58-2.67 times the held-out towns (largest 10% share 33.3-39.4% against towns 42.4-52.4%;
   47.5% block-area ratio geometric mean 0.712-0.906; 97.5% level 0.392-0.552). While `18ff0987`
   improved `gridiron` `block_elongation` (1.981 to 1.758, paired log-W1 0.913), it worsened the
   other four families (including a 95% CI above 1 in compact) and increased `made_over_mixture`
   and `blocks_per_km2` in fine-grain and mixed. Algebraically, a two-block pack of equal areas
   doubles peel length and halves width (shifting aspect ratio by a factor of 4), and `18ff0987`
   also skipped `continue_stem` under `will_strip`; these sub-changes inside `18ff0987` were not
   separately ablated, so neither is attributed as the sole cause of the regressions.

   Because `18ff0987` failed the multi-family and density non-regression checks, it was withdrawn
   from `crates/metroflow-rust/src/atlas_fabric.rs` in `3c65f9ab` while retaining all committed
   validation artifacts (`f008671f`) and the diagnosis tool. Rebuilding `target/release/metroflow-morph-city`
   after `3c65f9ab` reproduced the active `fabric-compact` flagship (`50df3ff7c46f2421`), `v1`
   (`933845ebbf0d81f3`), and `lattice` (`2cdae6102bd79c46`) byte for byte. Under rule 8, block shape
   now stands at 1 of 2 repairs used (attempted and withdrawn) with 1 differentiated repair remaining;
   block size remains closed at 2 of 2 repairs used.

Tests at `3c65f9ab`: Rust `--lib` 531 passed, 8 ignored (at `18ff0987`: 532 passed, 8 ignored);
frontend 42 passed, 3 skipped; research pytest 26 passed (5 density-gap split, 14 block-count
ablation, 1 elongation diagnosis, 6 validation reuse). All numbers above are script-checked against
committed JSON files (`check_docs_r10.py` on the raw side).

### 10.18 Independent review of §10.16 and §10.17 (2026-12-08)

An independent read-only review audited both the unreviewed §10.16 (`da9073d1..7573891f`) and all
commits of this round (`7573891f..f926cd64`). It found no blocker, four important findings, six
minor findings, and four nits. It verified that `git diff 7a203fc2 -- crates/` is empty at
`f926cd64`, `origin/main` stays at `01c80b43`, all three `both_nofork*.diff` patches apply cleanly
to `git archive 7a203fc2`, `validation_holdout_18ff0987.json` has clean provenance
(`uncommitted_changes_to_tracked_files: false`, `commit_time <= binary_mtime`), `density_gap_split_7a203fc2.json`,
`elongation_repair_18ff0987.json`, and `block_size_diagnosis_18ff0987.json` reproduce byte for byte,
every number in §10.16 passes on strict section slices before §10.17 (0 banned words), and all
reported numbers in §10.17 and its SSOT entry match the committed JSONs. Commit `bf3d541e` fixes
the unit-test finding; this section corrects and clarifies §10.17. No number of §10.16 or §10.17
changes.

1. **`own_tile_over_town` basis and density-factor definitions (important).** In the 5- and 6-factor
   split of §10.17 item 1 (`fabric_v2/density_gap_split_7a203fc2.json`), `own_tile_over_town` uses
   the **mask-area-weighted face-area basis** (`own_mask_weighted_face_over_measured`:
   $F_h \cdot (\sum_t M_t / \mu_{q,t} / \sum_t M_t) / N_h$, the mask-weighted mean of tile density
   $1/\mu_{q,t}$ applied to town face area $F_h$). By contrast, `own_block_weighted_face_over_measured`
   (1.177-1.299) divides $F_h$ by the block-count-weighted arithmetic mean of $\mu_{q,t}$
   ($F_h / (\sum_t n_t \mu_{q,t} / \sum_t n_t) / N_h$); the ratio between the two is
   `tile_spatial_weighting` (family medians 1.022-1.179). On the alternative band-use draw basis
   (weighting the three equal-area radial bands 1/3 each), `own_band_use_over_town` has family
   geometric means 1.224-1.502 in `both` (compact 1.405, fine-grain 1.343, estates 1.502, gridiron
   1.224, mixed 1.353) and `heldout_mix_over_own_band_use` is 0.902-1.082. The two geometry-vs-raster
   sub-factors are `footprint_over_refined_density` = `(city_blocks / city_block_area) / (made / A_ring)`
   and `raster_over_footprint_density` = `(fab_blocks / fab_face_area) / (city_blocks / city_block_area)`.
2. **Two-block pack oriented ratio vs unoriented elongation (important).** §10.17 item 3 stated that
   a two-block pack of equal areas shifts aspect ratio by a factor of 4. Precisely, for a single peel
   of length $L_1 = A/w$ across chord width $w$, the two-block pack doubles peel length ($L_2 = 2 L_1$)
   and halves split width ($w_2 = w/2$), shifting the **oriented** length-to-width ratio $L/w$ by a
   factor of 4 ($L_2/w_2 = 4 L_1/w$). Unoriented elongation $\max(a,b)/\min(a,b) \ge 1$ shifts by a
   factor of 4 only when $L_1/w \ge 1$, by 1/4 when $L_1/w \le 1/4$, and by an intermediate factor
   (including 1 at $L_1/w = 0.5$) for $1/4 < L_1/w < 1$.
3. **Complete family list for `18ff0987` density regressions (important).** §10.17 item 3 prose (and
   its SSOT entry) named `fine-grain` and `mixed` for rising `made_over_mixture` and `blocks_per_km2`,
   omitting `gridiron` and `estates` even though both appear in the §10.17 table. In
   `elongation_repair_18ff0987.json`, `made_over_mixture` medians rose in three of five families:
   `fine-grain` (1.108 to 1.135; paired ratio 1.017, 95% CI [1.003, 1.032]), `gridiron` (1.103 to
   1.123; paired ratio 1.013, 95% CI [1.000, 1.028]), and `mixed` (1.119 to 1.140; paired ratio
   1.026, 95% CI [0.989, 1.047]). `blocks_per_km2_ratio_median` rose in four families: `fine-grain`
   (1.537 to 1.609; paired 1.047 [1.018, 1.070]), `estates` (2.607 to 2.668; paired 0.988 [0.953,
   1.059]), `gridiron` (1.692 to 1.736; paired 1.004 [0.984, 1.031]), and `mixed` (1.830 to 2.002;
   paired 1.034 [0.981, 1.055]).
4. **Checker coverage (important).** A new raw-side checker `check_docs_r11.py` (leaving
   `check_docs_r9.py` and `check_docs_r10.py` unmodified) verifies strict-sliced §10.16 (including
   banned words and SSOT KO `0-3%`), closes all hardcoded/unanchored/omitted checks flagged in
   `check_docs_r10.py` (failure towns/seeds/lengths against JSON, `small_faces == 0`,
   `identities_against_7a203fc2`, anchored `trace` factor labels, `commit_time <= binary_mtime`,
   all SSOT KO ranges, and reference identity hashes), and checks every number in §10.18 and its
   SSOT entry.

Minor findings and nits recorded or fixed:
- `test_main_adds_ring_draw_and_area_over_ring_paired_without_shifting_earlier_rngs` (`bf3d541e`)
  now uses 2 distinct towns per family across all 5 families and asserts non-degenerate
  `bootstrap_95` intervals bit-identical to standalone `paired()` calls on `default_rng(20261208)`
  and `default_rng(20261209)`;
- phrasing in §10.17 item 2 ("reduces `area_over_ring` by 0.9799-0.9903", "reduces `made_over_ring_draw`
  by 0.980-0.990", "moves `area_over_ring` by 0.99795") denotes multiplicative paired ratios (a
  factor of 0.9799-0.9903, i.e., a 1.0-2.0% reduction, not a 98% reduction);
- for `both_nofork_dead` paired against `both`, `area_over_ring` 95% CIs exclude 1 in `estates`
  ([0.99710, 0.99928]) and `gridiron` ([0.99910, 0.99995]) but straddle 1 in `compact` ([0.99922,
  1.00038]), `fine-grain` ([0.99900, 1.00017]), and `mixed` ([0.99906, 1.00013]), and all five
  `made_over_ring_draw` CIs straddle 1; `both_nofork` lands slightly below 1 on `made_over_ring_draw`
  (0.990-0.998, matching `made_over_actual_draw`) because failed cuts keep multiple planned blocks as
  one, so `Mesh::fork` accounts for the entire +0.6-1.5% positive ring-area residue;
- three minor implementation details of the withdrawn `18ff0987` commit: rows with `plan.len() == 1`
  drew and discarded `elong`; halving fallbacks matched `near` against `0.5 * area` instead of
  `plan[0]`; `prefer_two_pack` measured chord width `w` at the fixed `lo` end at `plan[0].min(0.5 * area)`;
- table headers `blocks/km² median` in §10.17 denote `blocks_per_km2_ratio_median` (ratio to
  held-out towns); `per_seed_validation` in `fabric_elongation_diagnosis.py` inherits the
  insertion-order seed assumption of `review3_analysis.py`; `later_districts_cell_over_ring.touching.mean`
  differs by 1-2 ULP (`2e-16`) between `block_count_ablation_7a203fc2.json` and
  `fork_ablation_7a203fc2.json` while `per_city` is identical.

Tests at `bf3d541e`: research pytest 26 passed (14 block-count ablation, 5 density-gap split, 1
elongation diagnosis, 6 validation reuse); Rust `--lib` 531 passed, 8 ignored; frontend 42 passed,
3 skipped; `check_docs_r9.py`, `check_docs_r10.py`, and `check_docs_r11.py` all pass.

### Q08 S2: transit on a derived bridge network

`metroflow-morph-city feeder-platforms` splits long urban bridge decks along their original 3D centreline in a separately bound native snapshot. Build its manifest with `metroflow-native-city prepare` and use `arterial-feeder` with `metroflow-qim-mm-prepare`. Use the matching manifest, sidecar and checkpoint identity together. The original fabric remains the morphology reference.

On the seed-11 fabric river city, the combined feeder and timetable candidate served all 642 doors within 900 walking seconds. All 30,020 requested transit trips completed; no trips were reassigned. Scheduled runs changed from 540 to 2,160. The mid-bridge stop on `b833-13394` recorded 84 boardings and 85 alightings among completed trips without replanning. These are joint-intervention results, not a platform-only effect. Counts, exposure, replay digests and inputs: `results/q08_release_candidate_20261209/s2_transit_validation.json`.

### 10.19 First production release v1.5.1: density reading, Repair-1 direction, the v2.1 block-area regression and the withdrawn v2.2 correction (2026-12-15)

This section records the release audit of 2026-12-15 and the Q11 work that followed it
(`docs/qim/q11_first_production_release_20261215/`). The production generator stays v2.1
(`atlas_fabric_prod.rs`, Q09-N07). Apart from the test fix of item 6, nothing under `crates/`
differs from `37ef5a76`.

1. **The own-tile density factor describes the generator, not the towns.** The own-tile factor of
   §10.17 item 1 (`own_mask_weighted_face_over_measured`, family geometric means 1.215-1.457) is,
   town by town, the exact product of three choices in how the generator represents a town
   (`density_gap_split_7a203fc2.json`, all 109 towns, largest relative error 3.3e-16): the
   20-level quantile cut of the town's face-area tail (`town_tail_over_q20`, GM 1.058-1.139); the
   further loss when the town is described by its tiles' own 20-level means
   (`q20_over_tile_block_mean`, GM 1.078-1.153); and weighting tiles by mask area rather than by
   blocks (`tile_spatial_weighting`, GM 1.030-1.213, largest in estates). Where §10.17 says the
   remaining gap "already lies in the town tile statistics", read: it lies in the generator's
   representation of those statistics. Each of the three can be changed in the generator.
2. **Repair 1 raised the median elongation in two families only.** In the table of §10.17 item 3
   (`elongation_repair_18ff0987.json`) the generated 50% elongation level sat below the towns in
   all five families. `18ff0987` moved it toward the towns in estates (1.750 to 1.762; towns
   1.823) and gridiron (1.788 to 1.836; towns 2.235), and away from them in compact (1.738 to
   1.725; 1.870), fine-grain (1.719 to 1.710; 1.871) and mixed (1.742 to 1.741; 1.891). In three
   of five families the repair did not act in its intended direction, besides the ratio
   regressions reported there.
3. **Cause of the v2.1 block-area regression.** `fabric_calibrate_prod` (Q09-N07) multiplies every
   donor-tile block-area quantile by a family `effective_area_debias_factor` of 1.94 (gridiron) to
   2.592 (estates) and trims the result with hand-set caps. The density gate is met by moving the
   whole block-area distribution. Held-out `block_face_m2` ratios (family medians; lower is
   closer), v2.0 to v2.1: compact 1.351 to 3.781, fine-grain 1.162 to 2.159, estates 2.280 to
   2.791, gridiron 1.315 to 1.644, mixed 1.367 to 2.537. The paired v2.1/v2.0 area W1 geometric
   ratio [95% town-clustered CI] of Q10 C08/2 is 2.548 [1.871, 3.382] (compact), 1.575
   [1.037, 2.346] (fine-grain), 2.482 [1.579, 3.852] (mixed), 1.250 [0.914, 1.679] (estates) and
   1.227 [0.840, 1.775] (gridiron): a regression in three families, unresolved in two. In return
   the v2.1 density medians are 0.890, 0.908, 1.163, 1.206 and 0.960 (compact, fine-grain,
   estates, gridiron, mixed).
4. **One pre-registered cause correction (v2.2), withdrawn.** As a user-authorised exception to
   rule 8, one correction was pre-registered (`444dddbc`) before any run: expected-count planning
   with a dealt strip (A), the measured tail restored and donor tiles weighted by expected face
   area (B), and the open-land deficit taken from the measured base face share (C), with keep
   criteria K1-K7. Build `377b2746` failed K1 (217 of 218 cities; estates `gb_harlow` seed 12 was
   refused by the frozen check p95 block <= 120,000 m2) and K2 (density medians compact 0.981,
   fine-grain 1.106, estates 1.403, gridiron 1.325, mixed 1.148 against [0.85, 1.25]). K3-K6
   held: 60-ratio geometric mean 1.518 (v2.1 1.631, v2.0 1.848); held-out `block_face_m2` 1.501,
   1.208, 1.527, 1.269 and 0.979 in the same family order; gridiron elongation 1.202; sweep 50 of
   50. K7 was not run. The combined correction overshot density in the two families whose towns
   have the lowest (estates, 0.543) and the highest (gridiron, 0.754) mask face share (GM), so the
   face share alone does not explain the overshoot; A, B and C were not ablated separately, and
   none is named as its sole cause. v2.2 was withdrawn as pre-registered (`99d105ac`; `git diff
   37ef5a76 -- crates/` is empty after the restore). Its records stay in
   `results/q11_first_production_release_20261215/v22_attempt/`. Block size and block shape are
   closed; no second attempt follows.
5. **What v1.5.1 ships.** The v2.1 generator: density medians in [0.85, 1.25], block areas larger
   than the held-out towns (item 3). The v2.0 code is kept byte for byte, and both style
   prefixes stay selectable (`fabric-prod-*` for v2.1, `fabric-*` for v2.0; `atlas_morph.rs`).
   v2.0 is closer in block area (`block_face_m2` 1.162-2.280) but denser (density medians
   1.537-2.607, outside the gate).
6. **Release checks.** After the Q10 V03 promotion of `PLAN.json` to v1.5.1 (`APPROVED`,
   `release_accepted: true`), `crates/metroflow-control/tests/cli.rs` still treated every version
   other than 1.5.0 as unaccepted, so the sealed candidate `523d4a6c` failed its own workspace
   suite. The test now treats the v1.5.x line as self-contained (`962f238f`). With that fix the
   release-profile workspace suite passed 1,332 tests (0 failed, 22 ignored, 193 test binaries)
   and the frontend 44 tests (3 skipped) against the native binary. The product CI workflow
   (`.github/workflows/product-ci.yml`) ends in the job `ci gate` that `main` requires; its runs
   are recorded in the Q11 receipts.
7. **The `v1.5.0` tag.** The annotated tag `v1.5.0` (object `aefd9ffe`, created 2026-12-14 07:59,
   message "Q09 zero-blocker production release") points at `01c80b43`, the 2026-08-24 merge of
   PR #23 on `main`, which holds no Q09 or Q10 file and no `docs/qim/PLAN.json`. The Q09 release
   state is `46287c81` (2026-12-14 07:32; `PLAN.json` = `PLAN_1_5_0.json`, `64da13b0...`). The
   tag is left as it is. A rollback to the Q09 release means `46287c81`, not the tag.
8. **Corrections after the independent review of the release candidate (2026-12-15).**
   (a) Item 2 compared unpaired family medians, and in mixed the two builds hold different city
   sets (33 and 35 cities). The paired (town, seed) changes of the 50% elongation level in the
   same record (`paired_against_base`: median ratio, pairs lower/higher) are compact 0.991
   (36/16), fine-grain 0.995 (31/17), estates 1.002 (15/19), gridiron 1.030 (7/41) and mixed
   0.997 (20/12). Only gridiron shows a clear rise; the statement that `18ff0987` raised the
   level in estates is withdrawn. (b) The held-out `block_face_m2` ratio has no sign: it is
   the median distance between the log block-area quantiles of each generated city and its
   held-out town, over the median distance of the held-out towns from the barycentre of the
   other towns. Items 3 and 5 show that v2.1 is farther from the towns than v2.0 in its
   block-area distribution; they do not show whether its blocks are larger or smaller. The
   phrase "block areas larger than the held-out towns" in item 5, and the same claim in the Q11
   SSOT entry, the README line and the v1.5.1 release notes, is withdrawn; no committed v2.1
   record compares block sizes with a sign. (c) `effective_area_debias_factor` (1.94-2.592) is
   the family geometric mean of per-town factors, each clamped to [0.85, 2.95] (to 3.20 where
   the open deficit is at least 0.20). (d) The identity of item 1 holds by construction (the
   three factors telescope); it shows that the split is exact. That the factors are generator
   choices rests on their definitions, not on the identity. (e) "`crates/` equals `37ef5a76`"
   in the SSOT Q11 entry holds at `99d105ac`; at the release candidate
   `crates/metroflow-control/tests/cli.rs` differs (item 6). (f) The archival `ci.yml` also had
   a job named `ci gate`; it is renamed so that only the product CI reports that check.
