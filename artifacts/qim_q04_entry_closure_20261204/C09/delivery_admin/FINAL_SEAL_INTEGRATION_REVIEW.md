# Final-seal integration review

Status: static producer/consumer comparison completed; one concrete coverage-consumer gap repaired and checked. This is not an actual backup, restore, closeout, or Q04 scientific verdict.

## Scope and method

Compared the actual owned final_seal.py to backup_plan/source_chain.py, raw_chain.py, run_phase.sh, manifest.py, copy_consumed_inputs.py and cleanup_candidates.py, plus the frozen historical verify_source_coverage.py and source inventory. Read files and computed their SHA256 identities. No backup helper was run or changed. No Git command, native executable, archive operation, restore, deletion, prepare, or finish was executed.

The original draft and its guide/tests/checks are preserved byte-for-byte in blocker_diagnosis/closeout_preparation_c08/revision1/. Root specifically authorized the single historical-coverage consumer correction after its static finding was reported.

## Producer/consumer compatibility

| Surface | Actual producer | Seal consumer and result |
|---|---|---|
| Archive owner | source_chain.py capture writes OWNER.json with q04-entry-backup-owner-v1, repo, base, branch | chains() requires exactly these identity values. Compatible. |
| Bootstrap | source_chain.py bootstrap writes q04-backup-bootstrap-v1 with file/sha256 rows for twelve helper/plan files; both phase chains bind its hash | bootstrap() rehashes every supplied row and chain binding, then requires the exact pinned manifest.py before importing its manifest function. Compatible. The consumer does not assert that all descriptive bootstrap fields are scientific authority. |
| Source chains | SOURCE_CHAIN.C09.json/C10.json use q04-source-chain-v1, phase, current ref/commit/tree, current_refs, historical_inventory_sha256, base_chain_path/sha256, bootstrap_manifest_sha256 and absolute bundle path/sha256 rows | All expected names and absolute/relative domains match. The immutable old chain really has two bundles, so required total lengths 3/4 and prefix equality match the producer. |
| Source restore | SOURCE_C09_RESTORE.json/C10, q04-source-restore-v1, SOURCE_CHAIN_ACTUALLY_RESTORED, source_chain_sha256, current, destination, original_source_read_during_restore=false, fsck_full_strict_exit=0, alternates=false, current_ref_count, historical_objects=92, historical_coverage_sha256, required_chain_payload_bytes_verified=true | Field names, allowed destinations and hash linkages match. Actual verification reads the existing restored Git tree/objects and checks stage ancestry; it does not invoke restoration. |
| Historical coverage | SOURCE_C09_HISTORICAL_COVERAGE.json/C10 from old verify_source_coverage.py: schema=1, status OLD_ADVERTISED_SOURCE_COVERAGE_VERIFIED, inventory_sha256, restored_repository/head, 92 unique object/tree rows, fsck/alternates metadata | Names match. The original consumer checked count and supplied tuples but did not compare the complete fixed inventory. This concrete gap is repaired below. |
| Raw phase order | run_phase.sh sets Q04_BACKUP_PHASE, captures/restores source, captures or refreshes consumed inputs, then captures/restores raw | Seal expects this completed order. Source C09 binds the nineteen-stage prefix; C10 binds all twenty. The expected raw roots match all three producer ROOTS in the same chain order. |
| Raw chains | RAW_CHAIN.C09.json/C10, q04-raw-incremental-chain-v1, archives file/sha256/bytes, snapshot_file/sha256, final_manifest/sha256, source_chain_file/sha256, source_restore_sha256 | C09 one archive and C10 two archives, unchanged first layer, per-phase source linkages and metadata names match. |
| Raw restore | RAW_C09_RESTORE.json/C10, q04-raw-restore-v1, RAW_BASE_DELTA_ACTUALLY_RESTORED, phase, chain/manifest/source hashes, destination, original_raw_read_during_restore=false, symlinks_followed_during_verification=false, identity/excluded_identity/files/logical_bytes | All consumed fields match producer spelling and meanings. No timestamps/uid/gid/ACL/xattr/hardlink topology promise is added. |
| Raw manifest | manifest.py returns q04-exact-raw-layout-v1, sorted roots, deterministic entries with relative path/mode/kind and file size/SHA or symlink target/size, and summary fields | Seal uses the exact SHA-pinned producer manifest function for restored/live equality, so root ordering and identity domains agree. Absolute original symlinks remain opaque in this manifest. |
| Consumed-file copies | copy_consumed_inputs.py starts with 389 planned rows, recursively reads path/SHA records plus initial_files, consumed_files and physical_execution_files, then writes INPUTS.C09.json/C10 with original_path, resolved_path, sha256, expected_sha256, and covered_by_complete_raw_root or copy_relative_path | external_closure() uses these exact names, validates referents and captured payload hashes and independently covers every native consumed path. The writer's two covered raw roots are a subset of the consumer's three final roots. Copy-root OWNER and descriptive authority/mode/size/plan_sha256 fields are retained by the full raw manifest; they are not substituted for direct native consumed-file closure. |
| Cleanup classification | cleanup_candidates.py emits q04-conditional-cleanup-plan-v1, REPORT_ONLY_NO_DELETION, empty existing_source_bundle_deletions/deletions_performed, four owned_temporary_restore_candidates with path/class/receipt/receipt_sha256/exists, and protected_new_source_chain/raw_chain | finish() expects the same fields, exact four destinations and receipt hashes. It requires exists=true from the pre-cleanup classification, then accepts actual absence only for a later root-recorded removed disposition backed by the preliminary seal. |

No producer field/path/phase mismatch that would reject its normal completed output was found in this pass. All four exact restoration destinations and their SOURCE/RAW phase receipt basenames match. The guide correctly keeps command logs and seals outside the sealed RAW roots.

## Concrete repair and focused evidence

Original final_seal.py SHA256: 8690c8da7638eba2add47181420200c58410da3622e3abb6b949f7fb8ab71ef1.

The original chains()/verify_restore() trusted a coverage table with 92 rows and validated each supplied object/tree. It did not derive the complete expected set from the immutable historical inventory. Thus a table of the same valid tuple repeated 92 times, or one omitted historical object replaced with another valid-looking object, was not rejected at this metadata consumer. The actual historical producer already emitted the correct full set; this was a consumer gap, not a finding of corrupt actual restoration evidence.

The corrected actual chains() path now SHA-loads the historical inventory, reconstructs object-to-tree mapping from every advertised head, rejects inconsistent trees for one object, requires the frozen 92-object domain, rejects duplicate coverage objects and requires whole-map equality before later actual Git verification. No backup helper, scientific predicate, process resource rule, or acceptance threshold changed.

The tests call the actual chains() consumer. They read the real fixed inventory and base-chain bytes and check their known SHA256 values; transport hashing and nonexistent archive stat calls are replaced by memory doubles. They are semantic consumer tests, not backup/restore integration tests or proof of a physical restoration.

- Original consumer: 11 tests ran, exit 1, exactly three targeted failures: same tuple repeated 92 times, one historical object omitted/replaced at unchanged length, conflicting historical inventory tree. The correct 92-object mapping and the already-rejected 91-row case passed.
- Corrected consumer: 11 tests ran, exit 0, all passed. The same mutation tests were unchanged between RED and GREEN.
- AST parsing of the seal and tests, plus CLI --help, passed.
- Preserved RED log: closeout_preparation_c08/revision1/RED_CHECKS.json. Current GREEN record: closeout_preparation_c08/final_seal_checks.json and revision1/GREEN_CHECKS.json.

## Storage observation and finite operational conclusion

One read-only metadata snapshot at 2026-12-04T15:06:15Z measured 64,723,329,024 available bytes (60.2783 GiB). The prior 14:20 snapshot was 76,302,524,416 bytes (71.0623 GiB): a 10.7840 GiB reduction. These are live filesystem observations, not a transactional accounting of other writers.

Owned closure RAW allocated regular-file bytes were 3,398,643,712 (3.1652 GiB), up 424,329,216 bytes (0.3952 GiB) from the prior observation. Nodewait RAW was 915,304,448 bytes and the protected old archive 765,054,976 bytes. The new archive and consumed-copy root did not yet exist. A finite scan found no target directory within the isolated owned repository; shared/outside build targets were not scanned. Therefore the remaining free-space decrease is not attributed to a specific external project or build.

The previous conservative additional-peak budget remains 56,466,792,626 bytes (52.5888 GiB), including two full-size-equivalent archives and all four source/raw restore copies kept together. Applied without credit for newly generated RAW, it leaves 8,256,536,398 bytes (7.6895 GiB), compared with 18.4735 GiB before. Crediting the observed RAW growth already paid leaves about 8.0847 GiB; using the lower 7.6895 GiB cushion is simpler and conservative. This is an estimate, not an upper bound on arbitrary future repairs or unrelated storage consumption.

No immediate storage blocker was observed. Keep the serialized source→input-copy→raw C09, then C10 schedule and retain all four independently verified restores until the preliminary seal. Recheck free space and actual root sizes once quiescent immediately before backup/restore. No original deletion/compression, foreign-project cleanup, or weakened preservation rule is proposed.

## Closure of this review

This single static integration review and its one authorized focused repair are complete. No additional metadata review loop is recommended here. The remaining integration task is root's actual post-C10 execution against real scientific, PLAN, publication and restoration evidence. Missing or partial real evidence must remain a rejection; this review does not claim Q04 completion.

## Exact source identities

Review written: 2026-12-04T15:12:09.459589+00:00.

| File | SHA256 |
|---|---|
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/source_chain.py | 822c03db15b67d39f86a3f746961be91b216c44f23ec24acd72735cbd6eeba40 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/raw_chain.py | 33617c26c42706a51ac71fa80b6abee8598720b8c2a50561245005f6b5077d5f |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/run_phase.sh | 99e58f1d0b5169d9b8a02e005373ae07ec025b2962631532d73702a40565bc51 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/manifest.py | 6d69d40ef2a40b0b6652feec2cae92ccf6feb8aa727882048463fd7f4ef698fc |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/copy_consumed_inputs.py | d72bdbe83045841e7d143a5dea06bd924d207a47a95218767bd3672f542d4c3a |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/cleanup_candidates.py | b65879c767cca8443f257226261c9a28d784ec496af39de8260ae2c629f4964e |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/closure_inputs.json | b5b0a81f4918537658972e151599d6ddb9dcc877a2743f4014320559c21eeaed |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/backup_plan/classification.json | 801c07efcbe33151f6c78be690fceca06b64b0738328fef71757e6be30a2ffa0 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/final_seal.py | bc46ffdd1dc5ba309d5fd75bf14105c5c0dbd0211fa6d23c1ae1e89d9d696435 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/FINAL_SEAL_GUIDE.md | 5529243b7bf859b1de5adebf8e4b736f3bf9304d0234261f1fcc5657ac7da484 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/test_final_seal.py | 0b1e4023a4e215937d5aa5f193ac4e9a9205a1af9d3ec472138d400fef173f29 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/final_seal_checks.json | 8d7ea69865b38c43e7884521731f5eab6f2f0ecd90e48ea1f61b640ac61ab071 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/revision1/SOURCE_SHA256.json | 84f70bd325673db714f6a128b7c65115175ef3bd21b59dd98069d059c4c20f10 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/revision1/RED_CHECKS.json | 962057e460c070c372ba26e2af5423c28558e45544e55de9abc7ed976a8b635d |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/revision1/GREEN_CHECKS.json | 8d7ea69865b38c43e7884521731f5eab6f2f0ecd90e48ea1f61b640ac61ab071 |
| /home/cosmosapjw/research_backups/metroflow_q04_native_economy_20261204/verify_source_coverage.py | 5a76ca2073fe23c34a3082dcbdf63ac54c64dc008489424dd0da97e39771e53d |
| /home/cosmosapjw/research_backups/metroflow_q04_native_economy_20261204/SOURCE_BUNDLE_CHAIN.json | 8824e718a182638661cea0361bcf75333dd3ed1caa4c00701e85a4e9ad74b760 |
| /home/cosmosapjw/research_backups/metroflow_q04_native_economy_20261204/source_bundle_candidates.json | 8e3bf4a247b3872a0736804fe0dd569441bd4a1bf016ad0409d16a593bf9f1d8 |
| /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/C09_review/FINAL_SEAL_STORAGE_SNAPSHOT.json | 46878a263d5fe7c971a7110091985467590ab1302e2591d0b60bf489b1628818 |
