# Q12: bit-identical optimisation of the QIM day and of `fabric_city`, and an opt-in CUDA distance transform (2026-12-15)

Branch `research/metroflow-perf-gpu-20261215`, started from the v1.5.1 release candidate `4a44e0ba` and
merged with the corrected candidate `66f9e0a4`.
Scope chosen by the user: the QIM 24 h hot path and the `fabric_city` measurement (raster, distance
transform, components), with an opt-in GPU path that starts from the integer distance transform and
must reproduce the CPU bit for bit. Nothing here changes a simulated or measured number; every change
is accepted only on byte identity. Evidence is in `results/q12_perf_gpu_20261215/`.

## Profiles (before)

The coarse C05 benchmark (`q08_s3_rust_20261212/connected`, frozen manifest `844fa3b7...`, fast arm,
one thread, full day) spent 46.1% of its samples in `qim_step_with_scratch`, 15.3% in the road `sum`
(the correctly rounded expansion sum over cell queues), 5.5% in `qim_no_sink_decision_dt`, and about
3% each in B-tree iteration and the allocator. Its end state digest equals the Q10 C05 digest
(`db5109aa...`). One `fabric_city` call on a 12 km production city spent 34.1% in Phase 2 of the
distance transform, 14.2% in 128-bit division (`__divti3`, `u128_div_rem`) inside that phase, 18.7% in
`extract_components` and 4.0% in Phase 1. The machine carried a load average of 34-39 from other jobs
throughout Q12, so all timings below are under contention.

## Changes

1. **Distance transform (`fabric_eval::exact_edt_sq_2d`).** Phase 1 scans blocks of 64 columns row by
   row, so reads of the raster and writes are contiguous and the inner loop vectorises; Phase 2 copies
   each row of column distances into a per-thread buffer, computes the separators in i64 and reuses its
   stacks. The i64 arithmetic is exact for sides up to 2^20: MathHarness `interval` certifies
   `u^2 + du^2 - v^2 - dv^2` in [-5,497,556,041,729, 5,497,556,041,729] on that domain, far inside
   i64. The previous function is kept, unchanged, as `exact_edt_sq_2d_reference` and serves larger sides.
2. **Road sum (`v1_road::sum`).** For one or two finite summands with a finite IEEE sum, the correctly
   rounded exact sum is the IEEE sum; adding +0.0 reproduces the expansion's +0.0 for a -0.0 result.
   All other inputs take the expansion. A 2,000,000-case random test (any bit pattern, signed zeros,
   subnormals, near ties, overflow) compares both bit for bit.
3. **Opt-in CUDA distance transform.** Cargo feature `gpu-cuda` compiles `src/gpu/edt.cu` with nvcc
   (`build.rs`; `CUDA_HOME`, `METROFLOW_CUDA_ARCH`, default `sm_86` for the RTX 3070), and
   `METROFLOW_EDT_BACKEND=cuda` selects it inside `fabric_city`. The kernel runs the same integer
   algorithm: one thread per column for Phase 1, tiled transposes, and one thread per row for Phase 2
   with the stacks interleaved by row. A CUDA request that cannot be met is an error; there is no
   silent fallback. The CPU path is the default and needs no CUDA.

Build and run the GPU path:

```sh
cargo build --release --locked -p metroflow-rust --features gpu-cuda --bin metroflow-morph-city
METROFLOW_EDT_BACKEND=cuda target/release/metroflow-morph-city fabric-city city.json out.json
```

## Verification

- Unit tests (release): `edt_q12_tests` (new transform equals the reference on random and edge shapes,
  including 1 x 1, 1 x 9, 9 x 1, 63 x 65 and 257 x 191, and on street-like rasters; both equal brute force
  on small grids), `sum_q12_tests` (2,000,000 cases), and with `--features gpu-cuda` `gpu_edt::tests`
  (CUDA equals the reference on 35 grids and the CPU transform on a 6,000 x 6,000 street raster).
  GPU tests ran under `ctxc cycle gpu-on`/`gpu-off`.
- `fabric_city` lane (`tools/perf/autosim_metroflow/adapter.py lane fabric`): 13 city files, run 6 times
  each in the order ABBAAB in a network-less sandbox: the 10 production cities (5 families x seeds 11
  and 12), the v2.0 compact and gridiron cities (seed 11), and the production compact seed-11 city a
  second time (same bytes). All 78 outputs are byte-identical between the release binaries and the
  new ones.
- QIM lane: the coarse benchmark to 28,800 s, ABBAAB; all six day files are identical apart from their
  own wall times, peak RSS and executable hash, and the state digests are equal.
- CUDA lane (both arms unsandboxed, because the sandbox has no GPU devices): the 13 files give
  byte-identical outputs with `METROFLOW_EDT_BACKEND=cuda` and with the CPU transform.

## Timing (sums over the 13 files of per-file medians, ABBAAB, load average about 35)

| lane | A | B | process wall | CPU (user+sys) | `fabric_city` wall |
|---|---|---|---|---|---|
| distance transform | release binary | new CPU transform | 14.69 s -> 12.82 s (-12.7%) | 20.02 s -> 13.79 s (-31.1%) | 14.16 s -> 12.37 s (-12.6%) |
| CUDA transform | new CPU transform | CUDA | 14.08 s -> 16.68 s (+18.5%) | 16.51 s -> 12.56 s (-23.9%) | 13.38 s -> 13.83 s (+3.4%) |

The CUDA path frees CPU time but does not shorten a single `fabric_city` call on this machine: each call
creates a CUDA context and copies 144 MB of distances back per transform. A persistent context with
pinned buffers, returning the thresholded mask instead of the distances, or labelling the components on
the GPU are the next steps; they are not done. The QIM change gave no measurable change in the 8 h lane
(median wall 44.03 s and 48.05 s, CPU 40.20 s and 40.61 s, spread larger than any effect at this load);
the full-day crossover is recorded in `results/q12_perf_gpu_20261215/lane_qim_86400.json` when it ends.

## Harnesses

- **AutoSim** (local Foundry install of SakanaAI/AutoSim 0.1.2, used read-only): `adapter.py native`
  stages a QIM point-queue problem (cumulative departures `D(t) = min(A'(t), D(t-1) + c)`, exact dyadic
  data) and runs AutoSim natively in Numerical mode with three registered schemes. All three reach
  native validation RMSE 0 and are bit-exact against exact rationals on five unseen cases; median time
  per case is 0.668 ms (recurrence), 210 ms (direct min-plus envelope) and 0.093 ms (vectorised prefix
  minimum). AutoSim stops a dataset once it is solved, so each scheme runs as its own native job.
  Nothing is promoted automatically. This result concerns the queue law in AutoSim's Python sandbox;
  it does not by itself speed up the Rust engine.
- **MathHarness**: the interval certificate above for the i64 separator.
- **ETG** (`etg generate --task scicomp`): three candidates from three local models, none verified;
  not used for any change.
- **Literature** (OpenAlex): Meijster, Roerdink and Hesselink (doi:10.1007/0-306-47025-x_36), Maurer, Qi
  and Raghavan 2003 (doi:10.1109/tpami.2003.1177156), Cao et al. 2010, parallel banding on the GPU
  (doi:10.1145/1730804.1730818), Fabbri et al. 2008 survey (doi:10.1145/1322432.1322434), and jump
  flooding (Rong and Tan 2006, doi:10.1145/1111411.1111431), which is approximate and therefore not
  usable here. Felzenszwalb and Huttenlocher's sampled-function transform was not found in OpenAlex.
  The local LDR service was not used.

## Not done

`extract_components` is still sequential: its moment sums are integers below 2^53 for sides up to
2^15, so a parallel reduction would be exact, but the union-find pass and the label order were not
changed. No change was made inside `qim_step_with_scratch` beyond the sum.

## Full-day QIM crossover (added after the run ended)

The coarse benchmark to 86,400 s, release binary (A) against the Q12 binary (B), ABBAAB in the
network-less sandbox (`results/q12_perf_gpu_20261215/lane_qim_86400.json`). All six runs end at the state
digest `db5109aa...` of Q10 C05, and the six day files are identical apart from their timing fields.
Wall and CPU seconds per slot: A 906.7/794.7, B 613.3/585.3, B 756.3/666.7, A 750.2/685.3, A 590.7/557.3,
B 491.2/473.4. Medians: wall 750.2 s against 613.3 s, CPU 685.3 s against 585.3 s. B was faster in two of
the three adjacent A/B pairs and level in the third; the load average moved between about 25 and 43
during the 70 minutes, so the identity is established and the size of the speed-up is not. For scale,
Q10 C05 measured 273 s for the same run on an idle machine.
