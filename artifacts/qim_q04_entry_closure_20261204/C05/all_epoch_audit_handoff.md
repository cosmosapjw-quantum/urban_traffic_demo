# Full-Q04 actual-input audit repair

Status: source implementation and Rust syntax-format validation completed. Native compile/tests and real campaign audit have not been executed by this agent. Root owns those gates. Independent read-only review is pending.

## Actual consumers repaired

- The complete slow-response JSON is recomputed from actual prior access and checkpoint Params; both response.json and epoch receipt must equal it, including update-applied flags, missing-data behavior, rates and requested growth.
- Every adaptive witness actual manifest/MM is reconstructed by native transfer plus current response metadata and resealed, then compared in full. Quota fields are no longer hidden by the fixed-choice projection.
- Any witness physical-day reuse must be an exact latent fixed point with zero growth, and actual transfer must reconstruct an unchanged manifest. Full source/state/snapshot/Params/law/grid/binary/observer identity, copied trips hashes and original execution chain remain required. Fresh response/masks/checkpoint are independently checked. Copied old MM is retained; reuse is not a new physical verification process. The prospective v2 receipt names are used.
- Growth recomputes native Rule-B step, prepare_lineage and transfer from actual prior sources, constructs the entire response sidecar, reseals and compares the actual proposal manifest/MM in full. Native joint-update argv/binary/resource receipts, actual factor certificate, policy and unchanged sidecar supply are bound.
- Balanced update IDs, proposal hashes, declared policy, work-only scope and complete output sidecar are checked against consumed Source. A separate continuous-input ledger reconstructs every column, row residual, before/after overload and actual L1 movement, proving actual L1 = 2*initial excess within the frozen absolute tolerance. No realized integer work<=J condition is imposed.
- Frozen historical provenance must contain exactly the mandatory 15 files. n0 population distribution, snapshot, retained state, initial manifest/MM, explicit road patch, response initialization and common-anchor rule are reconstructed.
- Each uncached physical output binds exact measured native argv/observer configuration/PID/time and resource caps.

## Native tests added

Fourteen tests exercise the same consumer helpers: complete response-field mutations, mandatory provenance subset, each witness quota mutation despite unchanged fixed_choices, resealed response/supply alterations, latent dead-zone reuse rejection, externally specified two-home/two-destination continuous ledger, feasible nonminimal L1 output, hidden overload, changed proposal/physics and stale output/resealed MM. The independent fixture has P=200, D=S=100, two 100-person homes, stocks 50/50; prior rows 75/25 give columns75/25 and overload25; defaults yield columns50/50 and L1=50. A feasible 1/99 plus99/1 alternative has L1=98 and must fail.

## Explicit limits and integration

The private joint choice revision algorithm is not rerun as a new process: its pinned original producer receipt is bound, and its native pure structural/product-measure certificate is recomputed. The audit independently reconstructs allocation/preparation/transfer and actual balanced input; it does not claim an independent implementation of every choice update.

Root subsequently requested prospective v2 producer binding. The obsolete C03 controller pin is removed. The engine is pinned to 4f75bcf24ac8ce40366b31de65fee3f26dda9411d68a1b73c5bcd0a38e95b0ad. The original producer LUTI SHA is an explicit API/CLI input, required to match original bin bytes and every campaign envelope; the aggregate consumer independently pins that input to frozen C05 inventory. Validator self-hash is reported only, never used as the producer authority. V1 negative evidence remains separate. No shared module, active controller, engine, contract or campaign raw output was edited. Only owned audit source and this owned RAW handoff directory were written.


## Independent review repairs and final handoff

The independent reviewer found a concrete provenance bypass: a Long/Witness n0 with arbitrary reuse.json could skip its required actual process receipt. The final source requires exactly one direct-process or reuse receipt, mandates fresh Long/Witness n0, authenticates reused Sensitivity n0, and requires fresh growth-update processes. It rejects simultaneous direct and cached records so execution_ref cannot silently prefer unvalidated logs.

Receipt schema/job/index/native epoch/passed fields and actual derived summaries now must agree with recomputed state. Full Reference path/source identity is preserved across transitions, preventing substitution of a different source with coincident numerical anchor values. Same-consumer mutation tests cover these cases.

Final handoff source SHA256: d3c9b2870a00b5a6dc88c8bbf67bba1d4657794da0d8b1f09774e222a6da540c. Ownership returned to root for compile/test/integration; no further edits by this agent. Fourteen owned tests are implemented but not executed by this agent. Rustfmt with edition2021 and skip_children=true completed successfully.

Read-only API: `audit_value(campaign: &Path, original_bins: &Path, producer_sha: &str) -> R<Value>`. Root adds the sibling-facing full_q04 wrapper. CLI: `full-q04-audit CAMPAIGN ORIGINAL_BIN_DIR PRODUCER_LUTI_SHA NEW_REPORT_JSON`.
