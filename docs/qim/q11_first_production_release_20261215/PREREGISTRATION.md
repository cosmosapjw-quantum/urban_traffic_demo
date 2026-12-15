# Q11 pre-registration: one cause correction of the v2.1 block-area regression (2026-12-15)

Written and committed before any validation run of the corrected generator.

## Authority

On 2026-12-15 the user chose, for the first production release (v1.5.1):

1. one cause-correction attempt on the production fabric generator, as an explicit exception to
   rule 8 (block size had used 2 of 2 repairs; block shape 2 of 2 since Q09-N07); if it fails the
   criteria below it is withdrawn and v2.1 stays;
2. a product CI workflow whose final job is named `ci gate` (branch protection unchanged);
3. release work up to a sealed release candidate and an updated PR #42 only (no merge, tag or
   GitHub Release without a new confirmation);
4. the existing `v1.5.0` tag left untouched and its history documented.

## Cause of the regression (measured)

`fabric_calibrate_prod` (Q09-N07) multiplies every donor-tile block-area quantile by a family
factor of 1.94-2.59 and trims the result with more than twenty hand-set caps and thresholds, so the
density gate is met by shifting the whole block-area distribution. Held-out `block_face_m2` ratios
rose in all five families (compact 1.351 -> 3.781; Q10 C08 paired area W1 2.55 [1.87, 3.38]).

The build-free split of 2026-12-08 (`density_gap_split_7a203fc2.json`) and the `both` ablation
(`block_count_ablation_7a203fc2.json`) locate the density excess in three places, which this
attempt corrects with measured quantities instead of the scaling:

- **A. Duplicate planning.** `plan_row` keeps the count whose sum is closest in ratio to the area,
  and strip cuts re-plan the remainder. Replaced by the `both` rules already validated on v2.0:
  the expected count `area / E[draw]` with random rounding, and a strip that deals the cell's
  existing plan to its two pieces.
- **B. Truncated large-block tail and tile weighting.** Tile quantile levels are kept exactly as
  measured. Only the part above the highest measured level (the last half interval, which
  `draw` fills by continuing the end slope) is re-sloped so that the tile's mean block area equals
  its town's measured mean (town face area / town block count) scaled to the tile:
  `face_mean_m2 = tau_h * mean_draw(q_t)`, `tau_h = true_mean_h / (sum_t n_t mean_draw(q_t) /
  sum_t n_t)`, never below `mean_draw(q_t)`. The ramp ends at most at 500,000 m2, the largest face
  the measurement counts as a block (`extract_components`). Donor tiles are drawn with weight
  `landuse share x n_blocks x face_mean_m2` (expected face area of that use in the tile) instead
  of the land-use share alone.
- **C. Non-block share.** The open-land deficit `(0.74 - f_target) / 0.74` uses a constant 0.74 for
  the generator's own face share. Replaced by the face share measured (with `fabric_city`, the
  validation's own measurement) on the same city generated without open land:
  `open_deficit = (f_base - f_target) / f_base`, within the mechanism's existing range [0, 0.34].
  `f_target` is the training-fold family face share already in the table.

The v2.1 scaling, its caps and the family `face_q` scaling are removed. `atlas_fabric.rs`,
`atlas_grow.rs` and the block-shape (slot 2) code are not changed. The calibration fields read
only by the existing calibration-consistency check (`tail_debias_factor`) are kept as they are.

## Evaluation (unchanged harness)

`metroflow-q10-morphology` (C08): 109 towns x seeds 11, 12, flat, 12 km, 100,000 residents,
out-of-fold calibration per held-out town, 50-city `sweep-prod`, leakage injection, and the 24 h
`fabric-prod-compact` flagship with repeat and 43,200 s save/resume parity. Runs under
`ulimit -v 8388608`, `prlimit --as=8589934592` and a 7,200 s timeout per command.

## Keep criteria (all must hold)

| id | criterion |
|---|---|
| K1 | 218 of 218 held-out cities built; small faces 0; corridor violations 0 |
| K2 | every family's median `blocks_per_km2` ratio in [0.85, 1.25] (product requirement) |
| K3 | gridiron `block_elongation` ratio < 1.35 with paired elongation CI upper < 1 vs v2.0; no other family with paired elongation CI lower > 1 (as Q09) |
| K4 | every family's paired block-area W1 ratio vs v2.0 has a 95% CI lower bound <= 1 (no significant regression vs v2.0) |
| K5 | 60-ratio geometric mean below the v2.0 value 1.848 |
| K6 | `sweep-prod` 50 of 50 built, small faces 0, corridor violations 0 |
| K7 | flagship: repeat and restart bit-identical, on-road and pending entries 0 at 86,400 s |

The existing calibration-consistency check (`own_band_use` medians in [0.90, 1.15]) stays in the
C08 gate as before; it is not a fidelity criterion.

If any of K1-K7 fails, the generator and calibration sources are restored byte for byte to
`37ef5a76`, the failure and its receipts are kept, and the release candidate keeps v2.1 with the
block-area regression stated in the release notes. No second attempt is made.

Reported without gating: the 15 held-out ratios against v2.0 and against the committed v2.1
values (`results/q09_production_release_20261213/N07_SHAPE/loto_218_prod.json`), measured face
shares, tail slopes, ramps that reached the 500,000 m2 bound, and block counts.
