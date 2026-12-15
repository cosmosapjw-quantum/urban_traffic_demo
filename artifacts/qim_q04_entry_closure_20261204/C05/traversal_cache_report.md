# Exact traversal memoization: implementation and verification handoff

## Scope and status

Implemented only `crates/metroflow-rust/src/v1_qim_road.rs` and its new private child `v1_qim_traversal_cache.rs`. No engine, routing, wire format, model parameter, law identity, controller, frozen executable, or campaign artifact was changed. Source is frozen for the root-owned central build. At this handoff, native tests and actual city parity have **not yet been executed** for this patch; no speedup is claimed.

Source SHA256 at handoff:

- `v1_qim_road.rs`: `932eabd92de70ab0f15de0200c2ef60e4526cca7654fbfa467c793971d634494`
- `v1_qim_traversal_cache.rs`: `e14f7972e06329f280ee20b571354e07ca93eec686ebebcdfe95d57d7aab12e8`

The helper was parsed/formatted by `rustfmt --edition 2021`. No build, benchmark, full-city run, Git mutation, or process-control action was launched by this agent.

## Source-level equivalence argument

The only production call-site change wraps `V1Road::qim_traversal`'s original `m.passage(distance)`. Construction of `m` is unchanged, including `v0.max(0.)` and the original `qim_free_speed` target. On a cache miss, exactly that original expression executes.

`Motion::passage`, `Motion::sample`, and `characteristic` in `v1_road.rs` read precisely these six physical inputs:

| Key word | Original value |
| --- | --- |
| 0 | cell distance `self.groups[i][0]` |
| 1 | normalized initial speed `m.v0` |
| 2 | effective target speed `m.target` |
| 3 | relaxation time `m.tau` |
| 4 | acceleration bound `m.accel` |
| 5 | braking bound `m.brake` |

Other `Motion` members (`dx`, `speed`, latent/initial/hazard maps) are not read by that solver. Neither road/cell IDs nor rounded speeds enter the key. The key is all six `f64::to_bits` words; the table checks the complete key after hashing. Consequently a hash collision causes replacement or an original-solver miss, never reuse under a different input. A successful result is stored as `u64` and returned with `f64::from_bits`, retaining signed zero, infinities and all finite bits. Errors are evaluated afresh and never stored.

The cache is thread-local execution storage, outside both immutable road registries and all modeled state. Preview clones and refreshes copy no cache table; discarded previews may warm it but cannot change any future solver value. Restoring a checkpoint can encounter a cold or warm table and obtains the same successful solver bits. No iteration order, arithmetic reduction, service deadline, event tie, counter, checkpoint cursor, serialized member, or observer callback is changed. The equivalence assumes the same original solver implementation and ordinary floating environment of the existing native run; this patch does not introduce a new numerical approximation.

## Storage bound and fallback

One direct-mapped table has 4096 slots. On the native target each entry has six 64-bit key words, one result word and an occupied flag, at most 64 bytes including padding. Retained entry backing is therefore at most 262144 bytes per calling thread, plus constant Vec/RefCell/TLS bookkeeping and allocator overhead. Under the campaign's one engine worker contract this is one table. This is a backing-storage bound, not a whole-process RSS claim.

The table never grows after initialization. Arbitrarily many distinct initial speeds or geometries replace existing slots. It does not maintain an unbounded secondary map. `try_reserve_exact` allocation failure permanently disables that thread's table. Unexpected excess logical Vec capacity is released and also disables the table. A temporarily unavailable RefCell borrow or unavailable TLS uses the original solver. The solver runs outside every cache borrow, so nested access cannot deadlock. No locks, synchronization-dependent event order, or repeated table clone is introduced.

## Native tests submitted for the central build

All tests match the filter `traversal_cache`:

1. `traversal_cache_native_solver_bits_cold_warm_and_adversarial_inputs`: original native solver versus repeated cached calls, accelerating/steady/braking cases, finite stopping and infinite passage, zero/signed-zero inputs, small/large scales, and a one-bit perturbation of each input. It also counts misses for repeated complete keys.
2. `traversal_cache_full_key_collision_replacement_and_fixed_memory`: deterministic hash collision with full-key rejection, each of six key words, replacement after many distinct initial speeds, exact fixed slot/capacity bound, and disabled-table behavior.
3. `traversal_cache_preserves_result_signs_and_does_not_cache_errors`: exact +0/-0/+infinity result bits and repeated original native error evaluation.
4. `traversal_cache_busy_table_uses_original_solver_without_publishing`: intentional borrow conflict evaluates the native solver and publishes no partial cache entry; subsequent normal use becomes warm.
5. `traversal_cache_native_cold_thread_and_disabled_control_match`: cache-disabled, cold, warm, and a fresh thread return the same native solver bits.
6. `traversal_cache_road_state_events_discarded_preview_and_cold_clone_parity`: mixed car/truck three-cell causal anchors fixture, with every modeled state and ordered observer-event trace compared against a cache-disabled control. Controls include discarded previews, a warm table, and retained modeled state with a cache cleared midway. Each state passes the original road consistency check and all 12 offered atoms drain.

Central command:

```sh
CARGO_TARGET_DIR=/home/cosmosapjw/metroflow_q04_native_economy_target_20261204 CARGO_BUILD_JOBS=2 cargo test --manifest-path /home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/Cargo.toml --lib traversal_cache -- --nocapture
```

Existing anchors/event-clock/checkpoint regression tests remain applicable. The new road fixture tests cold-cache continuity, not a full binary checkpoint serialization cycle by itself. Root will schedule actual frozen-input Valley parity against the preserved old engine, including scientific outputs and restart/snapshot fields under the existing acceptance rules, before admitting this executable to the campaign.

## Observed performance envelope and priority

The root-reported fresh Valley 86400s baseline took 350.59s. Its day artifact reports boundary_visits=330061, preview_steps=330061, prefix_replays=109772, and zero_settlements=660122. These imply approximately 1099955 road-step calls across settlements, previews and committed prefix replays. The preview workspace already records one deep clone, 330060 refreshes, zero evictions, and about 1.41MB retained backing. A claim that this patch fixes repeated whole-state deep clones would be false.

The original `qim_traversal` call is reached for incoming atoms on both preview and committed paths. `Motion::passage` performs a bracket search followed by exactly 100 bisection iterations, each sampling the characteristic with exponential arithmetic. Current physical inputs often recur (source initial speed, zero after waiting, or predecessor free speed); complete-bit reuse is therefore an actionable candidate. Actual hit rate and wall-time effect have not been measured here. The direct map can suffer collisions or low reuse; its worst behavior is the unchanged solver plus bounded lookup overhead.

Other observed work includes repeated per-step scratch Vec creation, repeated immutable road admissibility scans, and two zero-time settlements per boundary. Those require separate proof and measurements; no such change is included. Existing preview storage reuse is already effective. Completing the current Q04 campaign remains the priority over larger architectural refactors.
