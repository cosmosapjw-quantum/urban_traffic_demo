# Q07 Stage U06 — Independent Adversarial Re-Audit Remediation & Closeout

**Scope**: Branch `research/city-generator-v2-20261207` (post-`db68fdcd` remediation of Round-1 independent re-audit findings: `0 BLOCKER`, `3 MAJOR`, `3 MINOR`, `5 NIT`). All fresh measurements committed in `results/q06_convergence_20261208/u06_verified_ablation_and_readiness.json` using final release binaries compiled from this revision (`q07_qim_run` SHA-256 `d33103167a95...`, `Cargo.lock` SHA-256 `d7ee04ca3f77...`, `rustc 1.99.0 (b940084d7 2026-09-28)`). Historical `u04_verified_ablation_and_readiness.json` and `q07_u04/` remain untouched.

## 1. Round-1 Re-Audit Remediation Summary
- **`MAJOR-1` (`P2#9`, complete `ABLATE_C08` & unconfounded `Exp B`)**: Added `V1Road::qim_step_ablated` (`ablate_inner = true`) so `METROFLOW_QIM_ABLATE_C08=1` disables cross-step `QimStepScratch` reuse, signal-edge caching, empty-`windows`/empty-`queue`/empty-`holes` short-circuits, and the `!bulk` idle `Motion`-struct skip (with `std::hint::black_box(&motions)`), and updated the unit-test `QimEngine` fixture to honor `ablate_c08()` (`qim_resume_state` already honored it via `QimEngine::new` since U02). Upgraded `Exp B` to **8 interleaved arms × `N=5`** including `pre_c06` and leave-one-out `c06_c08_t1` (`ABLATE_C07=1`).
- **`MAJOR-2` (`P0#3`/`P1#8`, shallow-clone CI)**: Added `fetch-depth: 0` to `.github/workflows/akm3-native.yml` and pinned Rule 8 SHA-256 verification of `atlas_fabric.rs` (`82513ff8393b8037...`) and `atlas_grow.rs` (`caa5b64695ce1d96...`) directly from disk in `tools/research/q06_check_docs.py` (with optional `git diff 7a203fc2` when full git history is present), verified by a non-git temp-tree test.
- **`MAJOR-3` + `NIT-2` (`P2#11`, `diagnose-mm` schema & `f32` parity)**: Fixed `attribute_manifest_bus_legs` in `crates/metroflow-control/src/qim_converge.rs` to read `calendar.destination_choice` (`Vec<(u32, u32, Vec<(u32, f64)>)>`, fail-closed matching `v1_calendar.rs:24–72`) instead of `calendar.choice`, switched walk Dijkstra to `f32` weights/distances matching `v1_qim_mm.rs:291, 306`, and added a `destination_choice` regression test in `q06_converge_cli.rs`.
- **`MINOR-1` + `NIT-5` (`P1#4`, strict budget accounting & thread routing)**: Initialized `used_bytes = min_map_bytes` in `V1RoutingGraph::solve_pairs_k1_compact_budgeted`, dynamically capped parallel chunk size by available potential headroom, charged `router.precomputed_bytes` against `byte_budget` throughout the leg loop until cleared/shrunk, and routed non-QIM `build_native_input` through `ParallelPolicy::run` with `parallel.threads()`.
- **`MINOR-2` (`P1#5`, explicit `--threads 1` precedence)**: Updated `crates/metroflow-control/src/main.rs` so explicit `--threads N` (including `--threads 1` / `--threads 01`) always forwards `--threads=N` to `metroflow-qim-run`, overriding `METROFLOW_THREADS`/`RAYON_NUM_THREADS` while preserving default positional CLI parity (`cli.rs` regression-tested).
- **`MINOR-3` + `NIT-1` + `NIT-4`**: Added append-only inline pointers to `C06.md`, `C07.md`, `R01.md`, `R03.md`, `R04.md`, `R05.md`, and `U05_READINESS_UPGRADE.md`; updated ignored flagship tests to compare true `--threads=1` vs `--threads=4` CLI runs (`q06_routing_opt_parity.rs`) and test `solve_pairs_k1_compact_budgeted` (`q06_registry_speed_parity.rs`); cleaned env vars on save/resume subprocess tests; expanded `q06_check_docs.py` coverage.

## 2. Fresh `U06` Campaign Results (`u06_verified_ablation_and_readiness.json`)
All 24h and 4h simulations ran sequentially under `timeout 7200 prlimit --as=8589934592` with 100% bit-identical `state_digests`.

### 2.1 Same-Session `N=5` Interleaved 24h Flagships (`Exp A`, 40/40 bit-identical)
Note: `fabric_compact_river_s11` Exp A rounds `r0–r2` experienced transient host background contention (`pre_c06` median CPU `94%`, reflected honestly in `min–max`), whereas `composite_river_s11` and `Exp B` ran at `99%` median single-thread CPU.

| Flagship | Arm | Wall median (min–max) | Registry median | Sim median | Peak RSS median | CPU | `threads` | Wall / Reg / Sim speedup |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `fabric_compact_river_s11` (`0ba19b5a...`) | `pre_c06` | `61.151 s` (`50.328–141.539 s`) | `9.076 s` | `50.964 s` | `164,507,648` B | `94%` | `1` | `1.00× / 1.00× / 1.00×` |
| `fabric_compact_river_s11` | `q07_threads_1` (default) | `36.286 s` (`30.324–54.462 s`) | `1.398 s` | `33.836 s` | `161,808,384` B | `99%` | `1` | `1.69× / 6.49× / 1.51×` |
| `fabric_compact_river_s11` | `q07_threads_8` | `38.162 s` (`29.324–58.205 s`) | `0.963 s` | `35.921 s` | `165,752,832` B | `101%` | `8` | `1.60× / 9.43× / 1.42×` |
| `fabric_compact_river_s11` | `q07_threads_24` | `32.988 s` (`29.701–76.814 s`) | `0.892 s` | `30.928 s` | `173,203,456` B | `103%` | `24` | `1.85× / 10.17× / 1.65×` |
| `composite_river_s11` (`549bca83...`) | `pre_c06` | `92.444 s` (`86.006–96.136 s`) | `50.108 s` | `37.656 s` | `1,790,078,976` B | `99%` | `1` | `1.00× / 1.00× / 1.00×` |
| `composite_river_s11` | `q07_threads_1` (default) | `37.631 s` (`35.789–41.366 s`) | `7.585 s` | `26.026 s` | `1,772,048,384` B | `99%` | `1` | `2.46× / 6.61× / 1.45×` |
| `composite_river_s11` | `q07_threads_8` | `34.475 s` (`33.238–37.940 s`) | `5.368 s` | `25.224 s` | `1,792,503,808` B | `108%` | `8` | `2.68× / 9.34× / 1.49×` |
| `composite_river_s11` | `q07_threads_24` | `34.593 s` (`33.088–38.206 s`) | `5.241 s` | `25.452 s` | `1,799,000,064` B | `114%` | `24` | `2.67× / 9.56× / 1.48×` |

### 2.2 Complete 8-Arm `N=5` Interleaved Ablation (`Exp B`, `fabric_compact_river_s11` 24h, 40/40 bit-identical)

| Arm | Ablation flags | Wall median (min–max) | Registry median | Sim median | Peak RSS median | CPU |
|---|---|---:|---:|---:|---:|---:|
| `pre_c06` | none (`pre_c06` bin) | `45.780 s` (`44.612–70.703 s`) | `8.095 s` | `36.921 s` | `165,400,576` B | `99%` |
| `all_ablated_t1` | `C06,C07,C08` | `47.284 s` (`45.067–67.375 s`) | `8.104 s` | `38.421 s` | `165,335,040` B | `99%` |
| `c06_only_t1` | `C07,C08` | `40.238 s` (`38.660–61.184 s`) | `1.108 s` | `38.383 s` | `161,902,592` B | `99%` |
| `c06_only_t24` | `C07,C08` (`24t`) | `40.674 s` (`37.841–56.580 s`) | `0.459 s` | `39.461 s` | `173,858,816` B | `102%` |
| `c06_c07_t1` | `C08` | `40.226 s` (`38.475–60.662 s`) | `1.080 s` | `38.358 s` | `161,693,696` B | `99%` |
| `c06_c08_t1` | `C07` | `26.960 s` (`26.192–45.613 s`) | `1.079 s` | `25.122 s` | `161,439,744` B | `99%` |
| `full_q07_t1` | none (`1t`) | `28.198 s` (`26.960–42.127 s`) | `1.039 s` | `26.413 s` | `161,865,728` B | `99%` |
| `full_q07_t24` | none (`24t`) | `26.757 s` (`26.037–41.169 s`) | `0.454 s` | `25.545 s` | `173,670,400` B | `103%` |

- **Ablation completeness**: `unablated_residual_wall_vs_pre_c06_s = -1.504 s` (`sim = -1.500 s`): zero unablated speedup remains (`all_ablated_t1` is slightly slower than `pre_c06` due to the explicit `black_box(&motions)` guard).
- **Unconfounded mechanism attribution**:
  - **`C06` single-thread destination-grouped potential reuse**: saves **`6.996 s`** on registry (`8.104 s -> 1.108 s`), with **`0.038 s`** cross-phase simulation shift (zero confounding). Adding 24 Rayon threads (`c06_only_t24`) saves **`0.648 s`** more on registry (`1.108 s -> 0.459 s`).
  - **`C08` road-step optimizations (`!bulk` `Motion` skip + persistent SoA `QimStepScratch` + empty-cell short-circuits)**: leave-one-out saves **`11.946 s`** on simulation (`38.358 s -> 26.413 s`).
  - **`C07` dynamic-routing / observer optimizations**: on uncongested baseline `fabric_compact_river_s11` (zero closures, no active `od_origins`/`mm_access_due` observers), cumulative delta is `0.025 s` and leave-one-out delta is `-1.290 s` (noise-dominated `~0 s`), retracting the confounded `U04`/`U05` `+4.285 s` claim. (`C07`'s `QimSearchScratch` and zero-alloc slice gate target active closure/re-routing and parallel observer workloads, verified in `q06_routing_opt_parity.rs`.)
  - **Additivity check**: `C06 (6.996 s) + C08 (11.946 s) = 18.942 s`, accounting for `99.2%` of the measured **`19.086 s`** single-thread wall saving vs `all_ablated_t1` (**`17.582 s`** vs `pre_c06`); 24-thread parallelism adds **`1.441 s`** overall (`28.198 s -> 26.757 s`).

### 2.3 Signalized, Multi-Law, `fabric-city`, and `diagnose-mm` (`Exp C–E`)
- **24h signalized flagship (`Exp C1`, `192` non-null links, `69,120` sub-steps)**: `pre_c06 = 88.941 s`, `q07_threads_1 = 67.810 s` (RSS `194,420,736` B < pre `195,022,848` B), `q07_threads_8 = 70.045 s`, 43,200 s save `36.503 s` + resume `37.014 s` — all match historical SHA-256 `1cd9068f1e38ba912ee180bbcf9531bc227ded9d27b5cf82dc73349378321065` bit-for-bit.
- **4h peak multi-law flagship (`Exp C2`, `14,400 s`, `pre_c06` vs `t1` vs `t8`, 100% bit-identical)**:
  - `spatial-queue`: `13.396 s` -> `4.850 s` / `4.350 s` (`6cf4b137fffe`)
  - `point-queue`: `13.227 s` -> `4.653 s` / `4.255 s` (`6eb89bff2f26`)
  - `kinematic-wave;source=weighted`: `14.307 s` -> `5.290 s` / `4.759 s` (`b0d0adfe9b6c`)
  - `v03-bulk`: `16.760 s` -> `8.557 s` / `7.984 s` (`e40000254a9e`)
- **`fabric-city` (`Exp D`, `N=5` medians)**: Rust release CLI `0.272 s` (`0.265–0.283 s`) vs cold Python CLI `1.377 s` (`5.06×`, includes `0.287 s` `numpy`/`scipy` import) vs warm in-process Python+SciPy `1.054 s` (`3.88×`); tolerance-based parity (`3.64e-12` on `face_q`, `2.75e-14` on `face_elong_q`, within `1e-6`/`1e-4`).
- **`diagnose-mm --manifest` (`Exp E`, with `destination_choice` + `f32` Dijkstra)**: `60 / 642` (`9.3%`) unreachable doors (`909.43 s` min, `1,079.72 s` median, `1,262.15 s` p90, `1,398.70 s` max) map 100% exactly to `1,220` outward + `1,220` paired return = `2,440` `no_stop_within_access` of `30,020` bus trips.

## 3. Hard-Rule & Readiness Boundaries
- `docs/qim/PLAN.json` (`acceptance_status: "FAILED"`, `release_accepted: false`), `origin/main` (`01c80b43`), and Rule 8 generator files (`atlas_fabric.rs`, `atlas_grow.rs` vs `7a203fc2`) remain untouched.
- Scientific model calibration (density `1.40–2.31×`, synthetic traffic, `89.0%` transit completion) and production release readiness remain intentionally open outside this engineering upgrade.
- **Final verification & Round-2 independent re-audit**: `0` compiler warnings (default & `python-extension`), `cargo test --workspace` `1,122` passed / `0` failed (`120` suites), `4 / 4` external flagship `--ignored` parity tests passed (`--threads=1` vs `--threads=4` CLI + `solve_pairs_k1_compact_budgeted`), `frontend/tests` `42` OK (`3` skipped), `pytest tests/research` `36` passed (`0` collection errors), `ci_test_partition` `333` files verified, `q06_check_docs.py` `364` assertions + `check_docs_r9..r13.py` all passed, `metroflow plan validate-repo` passed while `plan validate` stayed fail-closed. Round-2 independent read-only re-audit verdict: **`PASS`** (`0 BLOCKER, 0 MAJOR, 0 MINOR`; all `P0#1`–`P2#12` `CLOSED` or `CLOSED_WITH_BOUNDARY`, `0 OPEN`).
