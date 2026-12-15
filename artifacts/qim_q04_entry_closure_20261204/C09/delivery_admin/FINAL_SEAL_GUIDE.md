# final_seal.py — reviewed later, executed only after actual C10 restoration

This is an administrative draft, not an executed closeout. It hashes files, reads Git, checks actual native authority artifacts and existing restoration evidence. It never invokes a physical/native scientific backend, builds, creates an archive, restores a tree, or deletes a path. Both seal outputs are exclusive readonly files in:

    /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204

Do not redirect execution logs into sealed RAW. Existing source/RAW/backup helpers must finish first and all writers must be quiescent. The script also requires both physical slots to be free and rejects observed owned native/wrapper processes.

## Prepare

Required prior facts: actual SCIENTIFIC_GATE success, actual native PLAN1.3 admission, exactly20 stage pushes, actual C09/C10 source and raw restores, and complete explicit consumed-input copies. The archive must still contain all four newly restored verification directories.

Root supplies actual SHA256 values; none are manufactured by this draft. The scientific validator is the unchanged frozen C07 binary (SHA a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5). The native PLAN binary is separately recorded by its actual invocation provenance.

    python3 -B /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/final_seal.py prepare \
      --scientific-gate /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/completion_v2/SCIENTIFIC_GATE.json \
      --scientific-sha "$q04_scientific_sha" \
      --scientific-validator /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c07/metroflow-qim-luti \
      --plan-validation /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/C09_plan_admission/final_plan_validation.json \
      --plan-validation-sha "$q04_plan_validation_sha" \
      --plan-provenance /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/C09_plan_admission/final_plan_provenance.json \
      --plan-provenance-sha "$q04_plan_provenance_sha"

The agreed native PLAN provenance fields are:

    executable_path, executable_sha256, argv, exit_code,
    stdout_path, stdout_sha256, plan_path, plan_sha256,
    scientific_gate_sha256

argv must be the actual list [executable_path,"plan","validate","--root",REPO], or its "plan-qim" alias. stdout must be the actual native ACTIVE_CONTRACT_VALIDATED output for1.3.0. plan_path is the authoritative repository docs/qim/PLAN.json. The scientific file copied into the promoted plan must have the exact same supplied scientific SHA.

Optional source_inventory_path/source_inventory_sha256 is checked when provided. Its body is an array of {path,sha256}, a {"files": [...]} object, or a {"files": {path:sha256}} object. Relative source paths are resolved under the exact repository. No status booleans in that inventory are used.

Prepare validates the native receipt's exact contract/producer/C07 implementation identity, component hash map, all native consumed-file hashes and explicit resource execution-file membership. It does not reimplement scientific predicates: root's expected native receipt hash and the actual native plan adapter remain scientific authority.

Prepare independently rechecks:
-20 ordered, newline-terminated stage ledger rows R01..R10,C01..C10, commit==remote for each, unique stage commits, actual live final HEAD/tree/remote and ancestry in the actual restored Git repositories;
-source chain extension of the protected old base/delta, all payload hashes, actual C09/C10 bare source HEAD/trees/advertised refs, the exact92 unique historical object-to-tree mapping reconstructed from the SHA-pinned historical inventory, bundle verification and strict fsck;
-raw base/delta payload/metadata hashes, both actual restored full manifests, final original raw manifest, restored twenty-stage ledger bytes and the exact C09 nineteen-stage prefix;
-full native external input closure through actual copies or captured roots;
-current hashes of the32 prior pinned protected files and continued identities of the four protected original directories.

The exact frozen bootstrap manifest helper is SHA-pinned before importing it. The source/raw helper receipt schemas are the existing prepared helper schemas. No archive payload or restored directory is created by this script.

On success it creates RESTORE_VERIFIED_CLOSEOUT.json with full_q04_completion=false and status RESTORE_VERIFIED_CLEANUP_PENDING. Its stdout prints that file's real hash. It has no dependency on future cleanup/final receipts. If a partial output is left by an external interruption, inspect and preserve it; the script has no overwrite/force option.

## Classification and actual cleanup record

After prepare genuinely succeeds, root may run the existing report-only cleanup_candidates.py. Retain its CLEANUP_CANDIDATES.C10.json outside sealed RAW. Its four candidates must still exist at classification. It authorizes no old-bundle deletion.

Any removals remain explicit root actions outside final_seal.py. The only accepted removal command record is the actual single-target argument list:

    ["rm","-rf","--",EXACT_ALLOWLISTED_RESTORE_DIRECTORY]

The /bin/rm and /usr/bin/rm spellings are also accepted. This guide does not execute those commands. A retained disposition requires no removal command.

Create an actual cleanup-actions receipt outside sealed RAW, after the operations. Its input format is:

    schema: "q04-cleanup-actions-v1"
    prior_seal_sha256: actual preliminary seal SHA
    classification_path: absolute archive/CLEANUP_CANDIDATES.C10.json
    classification_sha256: actual classification SHA
    started_utc, finished_utc: actual timezone-bearing operation timestamps
    actions: exactly four rows, one per allowed restoration directory
      path: exact directory
      action: "removed" or "retained"
      verification_receipt_sha256: the bound SOURCE/RAW phase restoration receipt SHA
      command: actual allowed rm argument list, required only if removed
      exit_code: actual integer0, required only if removed

The four allowed paths are the C09/C10 source/raw restoration destinations already fixed in the backup helpers. A zero-deletion outcome uses four retained rows and is recorded honestly. No fake example success receipt is supplied.

## Finish

Root supplies the actual preliminary and action receipt SHA values:

    python3 -B /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/blocker_diagnosis/closeout_preparation_c08/final_seal.py finish \
      --prior-sha "$q04_restore_seal_sha" \
      --actions /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/CLEANUP_ACTIONS.C10.json \
      --actions-sha "$q04_cleanup_actions_sha"

Finish requires exactly the same sealing script bytes. It rechecks the native authority,20-stage source/remote, required original/archive hashes and current final RAW identity. It verifies the classification/actions, current absence of removed copies and actual validity of retained copies. For a removed copy it relies on the earlier immutable, actually verified restoration evidence, rather than demanding a deleted directory.

It then creates FINAL_CLOSEOUT.json, outside certified RAW/source, with full_q04_completion=true and explicit original v1/Q05/main scope limits. The final file does not contain its own hash and is not retroactively inserted into the archive. A later external checksum/delivery message may bind it.

## Limits and integration state

The implementation is a finite application of the procedure, not a new framework. Its compact emitted receipt layout is documented by the script; the earlier FINAL_CLOSEOUT.proposed.schema.json was a conceptual proposal and is not an executable validator for this draft's output.

Directory preservation scope is explicit: original final RAW is compared completely, final tracked source is clean and matched to the restored Git tree, all native consumed external files and all previously pinned protected archive files are hashed. Additional protected source directory roots are checked for stable identity; this does not assert a complete hash inventory of unrelated dirty worktrees.

This task runs only AST/help checks and parser/action/chain controls. The chain controls load the real SHA-pinned historical inventory and base-chain JSON read-only, then exercise the actual chains() consumer with in-memory transport/stat doubles. Neither prepare nor finish is run, no Git command is exercised by the tests, and no actual success receipt is generated. End-to-end integration must be reviewed and executed by root against the real post-C10 evidence. Missing actual scientific/PLAN/restore data is a deliberate rejection.

## Revision 1 focused integration correction

The preserved revision1/ files contain the original draft and hashes. The actual chains() consumer now reconstructs the complete historical object-to-tree map from the frozen inventory, rejects conflicting inventory trees, rejects duplicate coverage objects, and requires exact mapping equality before any actual restore check. Same-tuple92 duplication and one omitted/replaced object are covered by RED-to-GREEN tests of that consumer; a missing-row control remains rejected. These controls do not create success receipts or exercise Git, archive, restore, prepare, or finish.
