# QIM LUTI continuation, part I

This round reconstructs the published LUTI implementation, repairs a missing transition check in
growth provenance, and tests the two traffic operations on Valley. The work starts at
`f955f994fcfdb7e87f3d3b2cdf94b3736e3d5a7f` (tree `ccd8ad873a28bc22330f3326686af717adde4d62`).
The implementation and regression tests are in `d5bf6361b93a27f0324b571a3f10268a8eabaa33`.
The [verification record](../../artifacts/qim_luti_continuation_20261202/verification.json)
gives input, output and state hashes.

## Reconstruction

The original, uncommitted `qim_luti.rs` and the first committed version are distinct. Starting with
the C6 file, the historical `reverse_luti.py` reversed seven recorded replacement scripts. All seven
intermediate files matched the archived versions. The pre-wiring source is 34,843 bytes with SHA-256
`25a94792230007cd85f9b185f97c25dd99ab59c251e04a109d6725fb4581becc`. The module wiring and
small fixes give the 34,805-byte C1 file, Git blob `8e8238f92f49055454a5c27bc6157a86deeb27e0`.

Starting with the L1 crate in a temporary directory, the recorded patch scripts reproduced all 112
crate files at C1 and all 114 files at each of C2 through C6. In this replay `patch_l5_full.py`
stopped at an engine substitution with three matches. The recorded follow-up `patch_l5_engine.py`
supplied the engine change. The final C1 file comparison covered both scripts. An independent replay
reversed the five committed edits after C1 and reapplied them, obtaining final blob
`6a0298ef9ecd3c429bf4cfe713c224e6091390cd`. Applying all nine Git patches to a temporary index from
`10ed737d`, reconstructing the trees, and retaining the recorded commit metadata reproduced all nine
commit IDs including `f955f994`.

## Growth lineage

The LUTI binary dispatches `init`, `step`, and `perturb` into `qim_luti.rs`. On a step it binds the
completed day's access record to the city, manifest, multimodal input and engine specification.
`prepare_lineage` then checks the sequence of applied growth steps used to prepare the next
multimodal input. The historical single-summary input also passes through this contract.

Deleting step 1's `next_city_identity` and step 2's `city_identity` from the real three-step
`pC3_ah` history reproduced an error in the baseline. Indexing both missing JSON fields produced
equal null values, so prepare emitted a multimodal input for an undocumented transition. Each applied
step now requires two nonempty string identities. Adjacent identities must match. The same broken
history exits with status 1 before writing an output. The original history reproduces the archived
epoch-3 multimodal input byte for byte. A unit test also covers the single-summary format, explicit
nulls, empty IDs, non-string IDs, unequal IDs, and a malformed chain container.

Replaying the C3 arterial-high campaign from epoch 3 to 4 reproduced the state, city snapshot,
transport manifest and multimodal input byte for byte. In the step summary only `timing_s` differed.
Supplying the epoch-2 access record to that epoch-3 step produced the expected demand-identity error.

## L3 weighted sources and L4 detours

| Run | Inputs and comparison | Observation |
|---|---|---|
| L3 restart | Valley weekday, arterial-high, throughput bottleneck, Δt = 5 s, offer-time and weighted source admission. Continuous day versus three independent processes for continuous, save and resume. | The checkpoint at 28,800 s was 21,774,702 bytes. Its SHA-256 matched the continuous digest there. The final digest at 86,400 s and the complete people, vehicle and multimodal report fields also matched. |
| L4 prepare | Valley bridge cells 0 and 1 closed from 25,200 to 43,200 s. Regenerated arterial-high input versus the archived reviewed input. | Input bytes matched. Both affected legs have a legal detour. Neither was interrupted. |
| L4 independent oracle | Route arc tail and head against scheduled stop nodes, internal turns, both adjoining scheduled-leg turns, and closed cells. | Both corrected detours passed. A disconnected single-cell leg failed the endpoint check. A path with valid endpoints and a forbidden internal turn failed the turn check. |

The historical independent script assigned the endpoint check a constant true value and exited
successfully even after reporting a violation. The corrected [detour oracle](../../tools/qim_detour_oracle.py)
returns 0 for a valid input, 1 for a contract violation, and 2 for malformed input. The Rust prepare
regression constructs the two closure windows over the tracked Valley manifest and inspects the two
detours produced by the real path search. Section E of the previous report and the engine comment
now describe the required junction turns. The earlier U-turn routes remain withdrawn.

The targeted release test run passed 42 tests, with 2 ignored and 378 filtered out. The independent
checker regression passed five subcases. These results establish replay for the specified Valley
case. Time-step sensitivity of weighted admission, a measured receiving-capacity bound, and the
closure-window and scheduled-time approximations remain open. This round adds no policy-effect
estimate. Growth calibration and block-level feedback attribution remain open, as in Section M of
the baseline report.

## Reproduction

Use the repository root as the current directory. The Rust tests construct the closure from the
tracked Valley manifest. The replay below also uses the archived input directories from the
published round. Set `O` to a fresh directory so each native command can create its output.

```bash
cargo test --locked --offline --release --features native-cli -p metroflow-rust --lib -- qim transit_plan
cargo build --locked --offline --release --features native-cli -p metroflow-rust \
  --bin metroflow-qim-luti --bin metroflow-qim-run --bin metroflow-qim-mm-prepare --bin metroflow-qim-transit-plan
python3 tests/research/test_qim_detour_oracle.py
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
F=/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests
M=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202/manifests
O=$(mktemp -d)
B=$PWD/target/release
MAT=$PWD/scenarios/v1/release_matrix.json
CL=$M/valley_weekday_s7.bridge_closure.dt5.json
TH=$F/valley_weekday_s7.bottleneck_thru10.dt5.json
S="kinematic-wave;admit=offer;source=weighted;mm=$R/inputs/thru10.arterial-high.mm.json"
native() { env -i PATH=/usr/bin:/bin LC_ALL=C RAYON_NUM_THREADS=1 prlimit --as=8589934592 -- "$@"; }
native "$B/metroflow-qim-run" "$TH" 86400 "$O/continuous.json" 28800,86400 "$S"
native "$B/metroflow-qim-run" --save "$TH" 28800 "$S" "$O/weighted.qim" "$O/save.json"
native "$B/metroflow-qim-run" --resume "$TH" "$O/weighted.qim" 86400 "$S" "$O/resumed.json"
native "$B/metroflow-qim-mm-prepare" "$PWD" "$MAT" valley_weekday_s7 "$CL" arterial-high "$O/mm.json" bus_detour
cmp "$O/mm.json" "$R/l4m2/closure.arterial-high.detour.mm.json"
python3 tools/qim_detour_oracle.py "$CL" "$O/mm.json"
C=$R/luti/pC3_ah
mkdir "$O/step"
cp "$C"/{state_3.json,snapshot_3.json,mm_3.json,manifest_0.dt5.json} "$O/step/"
native "$B/metroflow-qim-luti" step "$PWD" "$MAT" "$O/step" 3 "$C/access_3.json" "$C/day_3.json"
for f in state_4.json snapshot_4.json manifest_4.dt5.json mm_4.json; do cmp "$C/$f" "$O/step/$f" || exit 1; done
```

The original PRD and spec at `0492364` describe delayed accessibility feedback, and the constitution
at `6524500` calls for deterministic replay. The measured outputs here are city transitions,
legal bus paths, and source-state replay. These checks introduce no change in population, transport
law, or the physical period simulated.
