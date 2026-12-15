# Q04 C09/C10 incremental backup and independent restore plan

Status: **PLAN ONLY. No new archive, restore, deletion, build, simulation, or Git mutation was performed by this task.** The final C09/C10 commits and Q04 scientific verdict are not yet available. Script parsing and shell syntax checks are recorded separately; they are not evidence that a new backup restores successfully.

## Decision and evidence boundaries

The currently eligible **existing source-bundle deletion set is empty**. The earlier consolidation already removed 47 regular bundles and 6 aliases. All 13 remaining source payloads are required: two canonical native-economy source bundles, the K15 exact-byte dictionary base, and its ten dependent deltas. A new source increment cannot replace its base. Semantic Git object coverage cannot replace a dictionary base needed to reconstruct historical bundle bytes.

`classification.json` records exact paths, sizes, classes, metadata hashes, protected dependencies, and the prior deletion inventory. Small metadata/helper hashes were read back during this task. Large payload hashes below are the hashes recorded in the previously verified chain; **this task did not rehash those large payloads**. The future capture scripts rehash every required payload before accepting a new chain.

The old restore proofs are existing evidence, not a new test performed here. `SOURCE_C10_RESTORATION_RECEIPT.json` and `SOURCE_C10_COVERAGE.json` describe a fresh bare repository, no alternates, `git fsck --full --strict` exit 0, and coverage of 92 distinct historical objects/trees from 54 old inventory entries (1,078 advertised ref occurrences). `RAW_FINAL_VERIFY.json` records an independent base+delta restore of 2,245 paths (1,687 files, 547 directories, 11 links), 90,522,851 logical file bytes. That RAW archive covers native-economy RAW and its consumed inputs; **it does not cover nodewait RAW or this new entry-closure RAW**.

## Immutable existing archive

Base directory: `/home/cosmosapjw/research_backups/metroflow_q04_native_economy_20261204`.

| Required payload | Bytes | Recorded SHA-256 |
|---|---:|---|
| `source.C09.allrefs.bundle` | 747549927 | `948a18a5f9ad91ec2bb85e3ae60d95c3ddf4efb792071d93c0796e8e8e444ec7` |
| `source.C10.increment.bundle` | 54535 | `ded499083c2164f9a4188a48f63b9ee912f3aa9d8a134ddace64b902f9dbfbad` |
| `raw.C09.blobs.tar.zst` | 14542842 | `c950496c7ff078c13176b610dd5ee0f3bd014b2fda4d23e7c6dd05a8e7ca6a12` |
| `raw.C10.delta.blobs.tar.zst` | 38918 | `a8d5318e2ecc1fd91225b2dbda248f771d5fae176f30deb0bc1a664c7276f022` |

Retain all old manifests, inventory, dependency declarations, closure records, restoration receipts, and helpers. Identity anchors:

- `SOURCE_BUNDLE_CHAIN.json`: `8824e718a182638661cea0361bcf75333dd3ed1caa4c00701e85a4e9ad74b760`.
- `source_bundle_candidates.json`: `8e3bf4a247b3872a0736804fe0dd569441bd4a1bf016ad0409d16a593bf9f1d8`.
- `SOURCE_C10_RESTORATION_RECEIPT.json`: `75da274e919e8e1cfaf66d2f1458037edf52c1a7f5e798b6a069798a303a4786`.
- `SOURCE_C10_COVERAGE.json`: `8ce9800eeef0430454439d6d91a2f95f2d4e58cab0ce982fca6c86aefc6736f9`.
- `RAW_FINAL_MANIFEST.json`: `8ca02c146a29768ae9ff164d1a9839ceddc00a5584469005f0601f01e4ecadfa`.
- `RAW_FINAL_VERIFY.json`: `d5da51c16048458267e1f04acbefa17b9f0af0d11b5916acfa6c59da127d21bc`.
- `PROTECTED_DICTIONARY.json`: `ecc41a412d63fcb2dbaa4ca3297e0a9742d625d38a93a3af7bd1939c829d5c4d`.

The old source head is `1494306f41ff97a7d9a724789f0cb6aeb5807722`, tree `2dc404511d0df288c5d07a3f79de6952376a19fe`. The K15 protected base is `/home/cosmosapjw/research_backups/metroflow_akm3_k15_terminal_synthesis_20261130/metroflow.bundle` (630609418 bytes, SHA-256 `3fe55149f3c04022151abe7a94825eaf34915ad3efdc520b8916dbd2322d40fb`). Its ten exact dependent paths and digests are in `classification.json` and the existing `PROTECTED_DICTIONARY.json` / `DELTA_DEPENDENCIES.json`. Preserve them even though the canonical Git content chain also contains historical commits.

`restore_prior_chain.sh NEW_DESTINATION` delegates a future source-only restoration to the old pinned archive helper. Do not invoke the old raw finalizer against the protected archive: it writes new logs and receipts there, is bound to the old RAW root, and has already verified that chain. If a later second old-RAW restore is wanted, use a new owned verification package containing the exact required old manifests/helpers/base+delta payloads and fresh output paths; retain the canonical package unchanged. Repeating that old test is not a prerequisite for the new independent restore.

## New scope and exact input closure

Proposed new archive: `/home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204` (not created by this planning task).

Capture these complete roots without exclusions:

1. `/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204`.
2. `/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204`.
3. New owned copies at `/home/cosmosapjw/metroflow_q04_entry_closure_consumed_inputs_20261204`.

The first two trees contain unique positive, negative, interrupted, and implementation evidence. Preserve v1's failed strict rebound and quota-deadzone observations, v2's prospective contract and road change, every per-epoch/checkpoint/access/fate ledger, same-input reruns and grid/restart results, binary copies and producer locks, mutation results, stdout/stderr, exit/resource/PID/start/argv receipts, reviews, and all raw planning notes. Do not select only successful campaigns. No worktree, donor RAW, build directory, or previous archive is a deletion candidate in this plan.

`closure_inputs.json` has **389 unique seed file records**. It combines the native entry consumer's 293 pinned inputs, the three historical city source locks, exchange/frontier and gridrank locks, original road manifests, frozen v1/v2 contracts and road inputs, and C03/C04/final-C05 producer pins. At capture it also recursively consumes the supplied final native receipt's absolute `path`+`sha256` records, `initial_files` and `consumed_files` path-to-SHA maps, and the resource census `physical_execution_files` path-to-record map (using each record's `sha256`). The 389 seeds are a starting inventory, not a closed final inventory; the final `SCIENTIFIC_GATE.json` must be supplied so its complete native `consumed_files` closure is collected. Add additional final native inventories with `--extra-ledger` before raw capture when their file lists are not nested in that receipt. `run_phase.sh` forwards every additional positional JSON path after the final receipt as an extra ledger; pass the matching final `resource_audit.json` there to inspect its `physical_execution_files` map explicitly. The scientific consumer also merges each of those physical execution files into the final gate's `consumed_files` map. Missing files and conflicting or changed authoritative hashes are failures; do not replace them with a new expected hash.

The tree currently has ten absolute launcher symlinks. Preserve their exact target strings and modes in RAW. Eight targets are covered by pinned `bin_c03`/`bin_c04` files inside complete RAW; two launchers point to the same external `/home/cosmosapjw/metroflow_q04_entry_control_target_20261204/release/metroflow`. That one external referent has no historical expected SHA in the seed: copy and label its currently observed bytes, **without asserting it is an earlier executable**. The actual pinned physical `metroflow-qim-run` and controller binaries and their original receipts are retained separately. Absolute links in a restored inspection tree may point at the original location; the verifier uses `lstat`/`readlink`, never executes or follows them, and external input copies are explicitly mapped by original path.

File identity for new RAW means relative path, type, regular file bytes/size/mode, and symlink target/size/mode. It does not claim timestamp, owner/group, ACL, xattr, sparse-allocation, inode, or hardlink-topology identity. Git source identity separately means actual commits/trees/refs and reachable objects restored without alternates; it is not a claim that the encoding of every previously deleted historical bundle was preserved.

## Preparation and C09 execution (root only, after gates)

First finish the scientific/physical consumers and record their honest result. Quiesce physical children, all RAW writers, and concurrent Git mutations; stop editing the plan itself. Check free space for the current complete RAW, explicit copies, two source restores and two raw restores; current live stat totals are only a planning snapshot and cannot establish final capacity. Reserve the new archive and consumed-copy paths exclusively. Source must be clean on `research/q04-entry-closure-20261204`, and the supplied exact C09 HEAD must equal both local HEAD and the pushed remote ref. Do not edit or clean the shared dirty main worktree.

Run the prepared shell driver with actual values (tokens in angle brackets are mandatory substitutions, not known hashes):

```bash
bash /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/run_phase.sh C09 <EXACT_PUSHED_C09_COMMIT> <FINAL_NATIVE_RECEIPT_JSON>
```

Its future actions are explicit:

- `source_chain.py` creates the new owned archive, copies all plan/bootstrap helpers and their hashes outside the RAW payload for recovery, and captures only a new Git increment beyond tips available in the existing two canonical bundles. It checks unchanged refs and pushed HEAD before/after capture.
- It actually restores the old two bundles plus the new C09 increment into `/home/cosmosapjw/metroflow_q04_entry_closure_c09_source_restore_20261204`, verifies current ref objects and trees, checks the current commit/tree, performs full strict fsck, and reruns the pinned 92-object historical coverage helper. The existing original repo is not consulted during this restore.
- `copy_consumed_inputs.py` verifies authoritative seed/final hashes and copies external regular files to the separate consumed root. Original trees and original links remain unchanged. It retains earlier copies instead of overwriting changed bytes.
- `raw_chain.py` captures a GNU-tar incremental **base** with zstd restricted to one worker, records a complete independent per-path SHA manifest, and requires the live tree's full identity to be unchanged across packing. Unlike the old raw helper, this newly proposed transport permits the observed absolute links as opaque data.
- It actually extracts into `/home/cosmosapjw/metroflow_q04_entry_closure_c09_raw_restore_20261204`, verifies every path/type/hash/size/mode/link, and writes `RAW_C09_RESTORE.json` outside RAW. The restore does not read original RAW files. Capture then rechecks the original tree to detect concurrent writes.

This administrative transport is new and only syntax-checked during planning. Its complete native-file restoration is the required future acceptance test. Failed or partial outputs remain owned evidence; scripts refuse existing outputs and never overwrite an earlier attempt or delete its partial files. Root must inspect a failure and choose a documented new attempt rather than erase its evidence.

## C10 execution and final seal

After actual C09 source/raw restoration passes, document the C09 receipt identities in the final C10 source stage, commit and push it, and finish all final RAW state/push/verdict records. Then quiesce writers again and run:

```bash
bash /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/run_phase.sh C10 <EXACT_PUSHED_C10_COMMIT> <FINAL_NATIVE_RECEIPT_JSON>
```

C10 adds `source.entry_C10.increment.bundle`; source restoration uses **all four** source layers, including the two existing canonical bundles. The consumed-input map is refreshed with unchanged authoritative expectations. Raw capture copies the C09 GNU incremental snapshot and produces `raw.C10.tar.zst`; the C09 base and snapshot remain unchanged. C10 restoration extracts the base and delta into a **new empty** `/home/cosmosapjw/metroflow_q04_entry_closure_c10_raw_restore_20261204` and verifies it against the complete final manifest. The C10 source restore is likewise a new `/home/cosmosapjw/metroflow_q04_entry_closure_c10_source_restore_20261204`.

Required retained outputs include `SOURCE_CHAIN.C09.json`, `SOURCE_CHAIN.C10.json`, both new source increments, actual source restore and historical-coverage receipts, both `RAW_CHAIN` files, both manifests, raw base+delta archives, both `.snar` snapshots, actual raw restore receipts, `BOOTSTRAP.json` and its complete `bootstrap/` files, owner marker, and all capture/restore logs. These are in the new archive, not appended to either frozen RAW root.

After C10 capture, write a final closeout **outside the sealed RAW and source worktree**, for example `NEW/FINAL_CLOSEOUT.json`, recording the pushed C10 commit/tree/ref, source/raw chain and payload hashes, manifests, consumed map, and actual restore receipt hashes. State the scientific verdict separately from backup success. This avoids a self-referential archive manifest. Any subsequent change to source or captured RAW needs a further explicitly versioned increment; it is not covered by the sealed C10 proof.

## Recovery and conditional cleanup

The new archive carries its own helper bootstrap, so recovery does not require the original RAW scripts. Future independent recovery, with fresh destination names, is:

```bash
python3 -B /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/bootstrap/source_chain.py restore /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/SOURCE_CHAIN.C10.json /home/cosmosapjw/metroflow_q04_entry_closure_recovery_source_restore_20261204
python3 -B /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/bootstrap/raw_chain.py restore /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/RAW_CHAIN.C10.json /home/cosmosapjw/metroflow_q04_entry_closure_recovery_raw_restore_20261204
```

These commands retain the archive's absolute protected-chain locators and require its old canonical dependencies. They restore into new directories on this host; they are not a promise of relocation-independent execution. Preserve old and new packages together when transferring them elsewhere.

Only after the actual C10 receipts, final closeout, and all archive hashes are verified may root run `cleanup_candidates.py`. That helper **reports and never deletes**. Its existing-bundle deletion list stays empty. Its only potential deletion paths are exactly the four newly created C09/C10 source/raw verification restore directories named above, each bound to a retained successful receipt. They are redundant working copies, not archive layers. Reject symlink substitutions and unexpected paths. Additional manual recovery directories are not automatically candidates.

No existing source bundle, dictionary base/delta, old raw base/delta, new raw base/delta, new source increment, original RAW, unique negative result, donor source, or worktree becomes deletable merely because a backup command exited successfully. Temporary cleanup is optional and must follow evidence inspection; no removal is part of these scripts.
