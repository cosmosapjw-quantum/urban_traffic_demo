# C07 proposal: adopt the fresh native prerequisite inventory

Status: unapplied source patch; no repository edit, Git operation, build, test execution, or physical launch was performed. C06 commit `88452a6a732de4aac99a5ec30b5ce04dac9f0f9a` was reported pushed with remote equality by the parent. The working source still hashes to the C06 base below.

| Artifact | SHA256 |
| --- | --- |
| Base `crates/metroflow-rust/src/bin/qim_adaptive_growth/full_completion.rs` | `ddb780797f42ab3941f9fee0199d2f485a9d31cef9d29ec0c88139c8886d91ef` |
| Unchanged prerequisite `full_entry.rs` | `34558d1c0302a5778e9ec2f64c39321bdb2d69885afa8a28018d4a48c6f76a34` |
| `io_inventory_adoption.patch` | `dfab7bd4fcec98fc998b145ad5dceca18efb77bd618d33780307548f9a03a450` |
| `io_inventory_adoption.proposed.rs` | `5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447` |
| Preserved diagnosis `io_diagnosis_c06.md` | `61aa305bc112edb58ba33a8d43c581b7d6cb7840e8cd6c432de08deee46c8bca` |

All proposal artifacts are in `/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/frontier_impl/`. The unified patch has only four hunks and targets only `full_completion.rs`. It was generated against the actual unchanged source, not against an inferred version.

## Caller and trust-boundary inspection

All six original `merge_inventory` calls were inspected against the exact base source:

| Base location | Inventory origin | C07 treatment |
| --- | --- | --- |
| aggregate entry, 2129–2136 | direct result of this process's `full_entry::run` | adopt only after that invocation succeeds |
| frontier diagnostic entry, 2303–2308 | direct result of this process's `full_entry::run` | adopt only after that invocation succeeds |
| final physical component, 1817 | saved receipt read from disk; native validator returns a separate summary | keep strict immediate `merge_inventory` |
| campaign envelope, 2162 | saved `job.json` initial-file map | keep strict immediate `merge_inventory` |
| effects, 2200 | saved effects receipt read from disk | keep strict immediate `merge_inventory` |
| slow restart, 2225 | saved slow receipt read from disk | keep strict immediate `merge_inventory` |

The new private `fresh_entry` child module has one production entry, `run(contract, raw, out, pins)`. That entry directly invokes `full_entry::run`, then adopts only the returned `consumed_files` array. The lower-level adoption function is private to the child module and is unavailable to the outer consumer. A test-only forwarding function exists under `#[cfg(test)]`. There is no external inventory argument or caller-controlled verification Boolean on the production fast path. The direct native consumer performs `inv.verify()` at base `full_entry.rs:1729` before constructing and returning the inventory report.

Adoption resolves exactly the same canonical path representation as the old `pin` path, validates the native SHA256 syntax, and rejects conflicting existing path-to-hash bindings before overwriting anything. It does not reopen file contents. The existing `merge_inventory`, `pin`, `pinned_sha`, `unchanged`, scientific predicates, physical-process census, and consumed-execution join remain unchanged.

## Correctness argument

For the contract's immutable raw-input domain, let the native prerequisite return inventory I of canonical file paths and verified SHA256 values. Its own final `inv.verify()` has just checked every raw file against I. The old merge rereads each file and inserts exactly those same path/hash pairs. The proposed merge inserts I without that immediate duplicate content read, after rejecting any conflict with an earlier pin. Therefore the resulting `Pins` map is identical on unchanged raw files.

Both complete and component-only consumers retain the original full `unchanged(&pins)` sweep before a positive final result. A changed file that persists to that final sweep is still rejected, including a change after component verification but before adoption. Files already used by other components cannot silently acquire a different hash because adoption rejects conflicts. Raw scientific values, consumer predicates, source identities, original/frozen producer binding, process coverage, and every final consumed-file identity remain the same. The final report's new validator/module provenance and evaluation timing are naturally allowed to differ after a source rebuild; raw scientific input bytes are not changed.

As with the existing finite sequence of file-hash checks, this does not claim continuous detection of every transient modification that is restored between observations. The frozen immutable-input assumption and final content check remain explicit. No untrusted saved receipt acquires the private adoption path.

## Focused tests included but not run here

1. `fresh_entry_inventory_matches_strict_merge_and_rejects_canonical_conflict`: strict and adopted inventories must produce the same canonical pins on actual file bytes; a conflicting digest through an alternate `.` path must fail without replacing the prior binding.
2. `fresh_entry_inventory_retains_final_rejection_of_post_verification_mutation`: the retained final consumer accepts unchanged bytes, rejects mutation after adoption, and rejects the same stale verified digest when the change happened before adoption.
3. `external_inventory_keeps_strict_immediate_hash_verification`: a forged digest in an externally supplied inventory is rejected immediately by the unchanged strict merge.

A parse-only check of the RAW proposal ran successfully (exit 0, runtime 0.15s):

```
rustfmt --edition 2021 --config skip_children=true --emit stdout /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/frontier_impl/io_inventory_adoption.proposed.rs > /dev/null
```

This command did not format the repository or proposal in place and is not a Rust type check, build, or executed-test result. Root owns central application and build. The focused consumer tests can be selected with the existing controller target and `full_completion::tests`; no physical day is required for these tests.

## Measured scope and next comparison

The preserved C06 diagnostic completed with exit 0, wall 9:11.27, 2% CPU, maximum RSS 306592 KiB, and 293 fresh entry inventory files; its positive component receipt SHA is `98dc73325c7a99f6fead28f9be2b15b2efc8121ba6ba6f5dac27199d4e25385e`. Live process evidence located the duplicate reread after the fresh prerequisite report already existed. This patch removes one immediate full prerequisite-inventory reread per aggregate/diagnostic invocation. It retains native prerequisite verification, other component rehashes, canonicalization metadata reads, and the final hash sweep.

No speedup estimate or measured C07 improvement is claimed. A centrally built diagnostic on the same frozen source data should compare the raw scientific result and exact consumed-file map to C06 while reporting its own timing/I/O conditions. C06 outputs and all physical campaigns remain preserved.
