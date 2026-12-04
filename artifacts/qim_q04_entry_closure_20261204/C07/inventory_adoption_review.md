# Independent scoped C07 inventory-adoption review

Date: 2026-12-04. Reviewer: donors_vigil_rkte. Conclusion: no concrete acceptance defect found in this patch under the existing frozen immutable-input domain. This is a source review, not a compiled-test result or a full-Q04 scientific pass.

## Exact identities

| Item | SHA256 |
|---|---|
| C06 full_completion.rs base | ddb780797f42ab3941f9fee0199d2f485a9d31cef9d29ec0c88139c8886d91ef |
| RAW/frontier_impl/io_inventory_adoption.patch | dfab7bd4fcec98fc998b145ad5dceca18efb77bd618d33780307548f9a03a450 |
| RAW/frontier_impl/io_inventory_adoption.proposed.rs | 5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447 |
| Applied full_completion.rs independently read during review | 5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447 |
| Unchanged full_entry.rs | 34558d1c0302a5778e9ec2f64c39321bdb2d69885afa8a28018d4a48c6f76a34 |
| Owner correctness report io_inventory_adoption.md | 2f3c0d68d4924fe475067e2f915d1afd193b87a367a1fe44e6d96cb4e2faa30c |

REPO=/home/cosmosapjw/metroflow_q04_entry_closure_20261204.
RAW=/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204.
Both source files are under REPO/crates/metroflow-rust/src/bin/qim_adaptive_growth/.

## Boundary and closure checks

- The only production route into adoption is private child fresh_entry::run. It calls full_entry::run itself and adopts that returned consumed_files array. It cannot accept a saved inventory or a caller's verification Boolean. The underlying adopt_inventory is child-private; its direct forwarding helper exists only under cfg(test).
- full_entry::run invokes Inventory::verify over all recorded files before constructing the returned report. This remains unchanged. A successful Rust return alone is not treated as a scientific PASS: both aggregate and frontier paths retain entry_prerequisite and its original scientific/source conditions.
- Native Inventory retains supplied path spellings. The new adoption canonicalizes each one exactly as the old pin route did, producing the same canonical string key. It validates a 64-character lowercase hexadecimal hash. Canonical aliases with different digests, and conflicts against earlier pins, fail before replacing a binding. A later conflict can leave earlier insertions in a local map, but the propagated error prevents any positive aggregate/component result.
- Exactly two former merge_inventory calls change: fresh in-process prerequisite results in the complete aggregate and frontier diagnostic. The four external-inventory call sites remain strict: physical saved receipts, campaign envelope initial files, effects and slow restart. Their actual files are still immediately rehashed. No resource-census, consumed-execution join, scientific predicate, producer pin or numerical tolerance is modified.
- Both changed callers retain unchanged(&pins) before returning a positive result. The final aggregate SCIENTIFIC_GATE.json is written only after that successful return; the frontier receipt has the same ordering. Every adopted file therefore remains in the final full content-hash sweep and final consumed-file map.

For unchanged frozen inputs, the verified native inventory supplies exactly the digests that the removed immediate reread would produce. Canonical conflict checks therefore yield the same Pins map, and the unchanged later consumers plus final hash sweep retain the same acceptance decision. A persistent change between native verification and adoption, or after adoption, fails the final sweep.

The optimization removes one intermediate observation. Like the pre-existing finite sequence of hash checks, it does not establish transactional snapshot isolation against arbitrary transient file mutations restored between checks. The correctness report states this qualification and assumes immutable retained inputs; this review does not extend equivalence to an adversarially mutable filesystem.

## Validation status and limit

The proposed tests address strict/adopted canonical equality and conflict, persistent mutation before/after adoption detected by the final consumer, and an external forged digest still rejected immediately. I inspected their source but did not compile or execute them. Central test/runtime evidence must be reported separately.

The applied source was byte-identical to the proposal at final read. I made no production edits, builds, physical launches or Git actions. This review approves the narrow elimination of the redundant immediate reread; it makes no measured speedup, completed-scientific-campaign, or publication/backup claim.
