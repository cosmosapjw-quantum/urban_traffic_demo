# MetroFlow QIM: three-city growth, controlled block interventions and native accounting

Research basis: `4c3e3b6fc38ac263d0475589626a2b1a762da3b1`. The original PRD asks for an explanatory connection between city growth, traffic and access. We changed the location of residents, held the transport policy fixed, rebuilt travel calendars and ran complete 86,400-second multimodal days. The original exact V03 acceptance matrix has its separate solver and remaining 25,760-second Valley frontier. QIM results below apply to the kinematic-wave research model, fixed roads, fixed arterial-high transit, offer-time admission and 5-second steps.

## What changed in the three cities

Each case starts with 100,000 residents, offers 1,000 additional residents at each of five decisions and houses all 5,000. Valley and River use weekday seeds 7 and 17. Coastal uses weekend seed 41. Each day counts all requested outward persons, assigning a completed trip of duration T seconds the score exp(−T/1200 s) and a zero to other fates. Higher means indicate easier access. These are deterministic contrasts for these particular cases.

| City | Change under B, epoch 5 minus 0 | Change under C3 | C3 within-origin | C3 request-share composition | Residents differently placed, B vs C3 |
|---|---:|---:|---:|---:|---:|
| Valley | −0.001221 | +0.000569 | −0.001654 | +0.002223 | 4,070 / 5,000 |
| River | −0.000510 | +0.002139 | −0.000908 | +0.003047 | 4,143 / 5,000 |
| Coastal | +0.000111 | +0.003697 | +0.000760 | +0.002936 | 4,046 / 5,000 |

In Valley and River under C3, an origin's accessibility fell on average under the symmetric weights while residents' requests shifted toward more accessible origins. The latter change outweighed the former. All three endpoint contrasts have zero support turnover. Resident-weighted legacy summaries and request-weighted scores answer different questions. The two rules differ in their model of how people choose new housing. Choosing one on the basis of its best reported accessibility here would confound model choice with evidence about behavior.

## Controlled local effects

The new `fixed-placement-v1` option places only the specified applicants and respects housing vacancy, eligibility and residential access. Applicants who receive no housing remain pending outside the city. The first two blocks by baseline vacancy among eligible Valley homes, 64 and 146, each have room for 100 people. We held all non-target stocks, capacity, service, roads, seed and 200 offered immigrant residents fixed. In four arms, neither, one or both sites receive 100 residents. Their housed populations are 100,000, 100,100, 100,100 and 100,200. Calendar regeneration remains part of the effect.

Adding 100 people at block 64 changes its own mean by +0.007913 with no assignment to 146 and by −0.002177 with the assignment to 146. Adding 100 at 146 changes its own mean by −0.002693 with 64 off and +0.004679 with 64 on. The city-wide interaction is +0.001881. These comparisons measure a site-level conditional response under the given assignments. They cannot isolate congestion from changes in the generated trip mix or identify a response for a fixed individual. The R5 proof explains why the earlier diagonal comparison lacked these effects. The four-arm outcomes, denominators and independent exact-rational check are in [the factorial evidence](../../artifacts/qim_luti_growth_pairs_20261202/C10_growth_factorial.md).

## Transport clocks and what survives a replay

For a mass m, release b, offer o, processing step start t and first entry e, valid times obey b ≤ o ≤ max(t,o) ≤ e. The earlier offer-admission model recorded m[max(t,o)−b] as inherited time. The new opt-in `wait_clock=offer` records m(o−b) there and m[max(t,o)−o] as source wait on insertion; the existing admission code charges the remaining wait up to entry. These three durations telescope to e−b. The charge also applies to vehicles still pending at the horizon. Mass and subsequent road updates follow the same order. The run identity and checkpoint mode bit distinguish the two accounting conventions. A raw offer earlier than release is now rejected even when clamping it to the pass start would obscure that error.

On Valley B epoch 3, legacy bus source wait totalled 129.309555 vehicle-seconds, compared with 22,350.660137 measured from the offer. Summing entry minus offer from the independently exported 16,200 bus legs recovers the latter. All 74,266 vehicle rows match byte-for-byte between clock choices. People and vehicles, freight, minute series and cell state observations match. Restart at 28,800 seconds reproduced the final state of the continuous run and rejected a checkpoint under the other clock. This fixes the interpretation of the bus source-wait ledger when the new clock is requested. Boarding and alighting dependencies inside one pass remain on their existing schedule.

## Native computation and limits

Eight existing Python analysis entry points now forward calculation to standalone Rust processes: feedback control, policy comparison, epoch summaries, resource reporting, admission/time-grid analysis, source-wait analysis, transit tables and accessibility adapter comparison. The package's Python code handles launch, serialization and presentation. Historical Python oracles and reconstruction recipes remain available as references. New native comparisons validate city/manifest bindings, canonical digests, common score scales, group degeneracy, and pending housing. Unobserved origins have undefined means. Stranded persons are a subset of unfinished persons. The native audit now obtains the day type from the bound manifest when present, and applies the intrinsic ledger independently when calendar evidence is unavailable.

Independent archives cover 44 campaigns, 260 days and 216 transitions. Six prior C3 campaigns gave identical formatted regression results. Three warm launch-inclusive median times were 5.61 s in the Python reference, 0.19 s in Rust with one worker and 0.10 s with four. The policy report processes integer placement differences in packed SIMD lanes on the measured target. Independent campaigns run in parallel; days within one trajectory remain serial. These are improvements in analysis and throughput measured on this machine. The six initial campaigns used 187–519 s elapsed per trajectory, with peak RSS 3.135 GiB (River). The original 600 s / 4 GiB targets apply to this QIM workload. Resource timings on the shared host are in the receipts.

The optional per-car-trip cluster calculation raises the working standard error by 7.27% at the median Valley block in the measured day. It accounts for shared car occupancy. Dependence among other modes and across a network still prevents interpreting this quantity as a sampling error for deterministic days. See [the C9 measurement](../../artifacts/qim_luti_growth_pairs_20261202/C9_CAR_CLUSTERS.md).

## Publication and reproduction

The ten theory commits precede all ten coding commits. [R1–R10 proofs](QIM_LUTI_GROWTH_PAIRS_THEORY.md) give the required conditions, sparse-support bounds, interference obstruction, regression conditioning, telescoping identity and join cost. [City inputs and reproduction](../../artifacts/qim_luti_growth_pairs_20261202/EXPERIMENT.md), [computed contrasts](../../artifacts/qim_luti_growth_pairs_20261202/RESULTS.md) and the stage-specific comparison scripts record the measurements. `campaign.sh` runs one trajectory, `replay_matrix.sh` compares six trajectories between builds, `factorial.sh` runs the four exogenous interventions, and `offer_clock.sh` exercises the accounting change and fresh-process restart. A standalone release build needs `metroflow-rust` native binaries; Python analysis scripts launch the selected Rust executable. The frontend can forward the named QIM operations through the native control CLI.

Growth calibration against observations, endogenous mode and demand response, the three transfer conventions requiring an in-pass scheduler, and original V03 full-day acceptance remain open. Treatment allocation outside the two directly manipulated sites has no site-specific causal estimate here. The original exact checkpoint, release process and E9 decision retain their separate criteria.

The published R1–R10 tips in order were `524ee2d0`, `578bc1fe`, `18bf233d`, `67e42e73`, `bea8ee6c`, `fd094dcd`, `c26b8484`, `3eb781ba`, `4dc6fc4b` and `31edcbbd`. C1–C9 were `adaa2da4`, `41c613e6`, `ffd40971`, `a968f1da`, `6982dba9`, `2c8c512e`, `1bfc2085`, `0f852ecd` and `e4c44b3d`. C10 contains this integrated report, executable identities and validation receipts. On the final build the scoped Rust QIM suite passed 49 tests with two ignored; the selected analysis binaries passed seven unit tests and the Rust control crate passed 26. The Python frontend passed 18 tests. Its normal native-dispatch entry also reproduced the four-arm result from the native binary.

With the repository root as the working directory and the four-arm experiment already run, this executes the same calculation through the installed architecture:

```sh
PYTHONPATH=frontend/src python3 -m metroflow.v1 --bin-dir "$PWD/target/release" native qim-access-audit \
  factorial 64 146 "$FOUR_ARMS/neither/access_1.json" "$FOUR_ARMS/only_a/access_1.json" \
  "$FOUR_ARMS/only_b/access_1.json" "$FOUR_ARMS/both/access_1.json"
```

The integrated release runner (SHA-256 `573223371d10814f2879f5777ad1a9726b108efd1a723edd3518a3a1fbe52077`) regenerated all 36 days. Across both builds, all 180 access/state/snapshot/manifest/multimodal files and 108 physical checkpoint hashes matched. It also reproduced the four intervention access files, the car-cluster results, the trip-based bus ledger, and the fresh-process restart. [Final validation and resources](../../artifacts/qim_luti_growth_pairs_20261202/C10_verification.json) include process measurements. Final replay day wall time ranged from 13.34 to 421.80 seconds, upper-middle wall time 61.81 seconds and upper-middle CPU time 38.31 seconds. River peaked at 3.135 GiB RSS. The two full River trajectories took 769.7 and 769.9 elapsed seconds during shared-host memory pressure. The 600-second day target was met for every individual process; whole-campaign elapsed time can exceed it. Replay treats worker count as a memory-budget decision and defaults to at most two live city processes. During this run a launcher edit caused a shell parse error after its comparisons; the final verify-only path reran every identity, file and physical comparison successfully on the completed outputs.
