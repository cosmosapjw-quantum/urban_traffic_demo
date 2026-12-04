# Causal departure-only routing implementation

Status: IMPLEMENTATION_VERIFIED_SCOPED. This is the R04 clock implementation and its scoped native verification, not full-Q04 campaign completion.

## Source and ownership

The authorized pre-implementation base was 0b7076e9a2a57f5e67bc54a7512c53d0cd05d27b. Root advanced the shared Git head during coding; the head observed after the final test batch was 13d232e77512ee37be015d4e7ffef1d79d4317ea. This agent changed only the two assigned production files and wrote this routing_impl evidence directory. Root owns all commits, pushes and full-city builds/runs.

- v1_qim_engine.rs SHA256 c65967b398811271eee23733338db5624e65cf184105f89615c5182a113720c1
- v1_qim_route.rs SHA256 ccf0886aceaad26d609e343a98b998ea5a6532c12f3187ea825c5ef00ae625cd
- implementation.patch SHA256 219bed3d2b926adb53fceeb118a8c38e85f2d4b19d549b2a773e64567a6b75ae

## Implemented behavior

The parser and internal attach guard admit dynamic routing with event clocks only for anchors plus enroute=off. Existing valid canonical specifications, model identities, and wire fields are unchanged.

The newly admitted mode includes stored route-refresh, OD, and multimodal access times in the positive-interval boundary minimum. At every boundary it refreshes from the committed left state, samples due OD/access, settles road outputs, closes the same-time heap and chooses each Offer route, then settles offers. The outer endpoint is left unprocessed. Crossing observations are still accumulated only through accept_road_output, and no route state is mutated in a discarded preview.

Refresh/OD/access clocks use strict represented ownership. A future epsilon cannot execute them early. A skipped or nonprogressing refresh is an explicit error. Existing slab/observer-only tolerance and catch-up behavior remain unchanged. The new mode also samples the queue ready prefix without a future epsilon.

The QIMROUT2 payload already stores the full modeled routing clock, costs, accumulated observations, dynamic paths, trip records and counters. No wire fields were added. New-domain restart reconstructs OD and access cursors from requested times strictly before the unprocessed checkpoint time. Existing domains retain their prior cursor semantics. Invalid retained refresh phase or nonfinite cost observations are rejected in the new domain.

The public helper qim_spec_binding(manifest, law) uses the real typed configuration parser and load_mm identity/manifest verification. It returns manifest_static_identity, city_identity, model_identity and run_spec without constructing a city engine. Root owns its existing-module reexports.

## Actual RED and GREEN evidence

The initial RED build succeeded and all five initial regressions failed behaviorally on the old production implementation: parser rejection, refresh postponement, epsilon-early refresh, missing physical OD observations, and the wrong freight-observation EMA. The RED executable used a private fixture to exercise clock behavior independently of the public parser rejection; root separately preserves old executable CLI rejection.

The first implementation passed seven tests, including the actual multimodal access consumer. Two final regressions added legacy-tolerance preservation and corrupted retained-clock rejection. The final native test batch passed all nine new tests plus fourteen existing dependency tests: anchors 3, event clock 7, preview 1, router 3. Total distinct final scoped passes: 23. No test is ignored in these filters. git diff --check passed for both assigned files.

The fixtures cover nonaligned h=7.3 seconds at reporting steps 5, 2.5 and 1.25 seconds; a pre-refresh car using the actual legal parallel crossing; a tied Offer using refreshed costs; freight routes unchanged; zero en-route switches; strict future OD/access times; Clone/Reuse/Parallel preview storage; discarded previews contributing no observations; exact same-grid checkpoint continuation at and between refresh times; OD/access future suffix reconstruction; and rejection of mutated clock/nonfinite observation bytes with a valid checkpoint control.

The exact command for each run, exit code, source/test executable identities and log paths are in receipt.json. Default akm-research features were used, CARGO_BUILD_JOBS=2, RAYON_NUM_THREADS=1, and the root-approved CARGO_TARGET_DIR. The .time files describe the cargo/test process, not full-city runtime.

## Remaining validation and limits

No full-city run was performed here. Real new-law refinement/repeat/restart and the matched infrastructure-by-response campaign remain root-owned work. The historical enroute-on crossing witness does not validate departure-only outcomes. Fixture routing-state equality across grids is conditional evidence, not a universal road-solver equality theorem; full-city science retains the frozen tolerances. OD/access history before a checkpoint is not regenerated; only the future diagnostic suffix is restored.

Checkpoint input-corruption tests are not labeled source-mutation kills. Root's independent C08 mutation/audit remains separate. No change was made to road, snapshot, heap, donor repositories, acceptance thresholds or release state.
