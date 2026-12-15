# Actual native alias domain controls

Date: 2026-12-04. All four predeclared controls completed with the expected native outcomes. No concrete defect was found. This is a bounded identity/domain integration check; it makes no numerical-boundary or full-Q04 completion claim.

Validator: /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c07/metroflow-qim-luti
SHA256: a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5.
Every invocation used full-q04-verify audit and the original bin_c05. The source inspected was full_verify.rs SHA256 27b242cb60c98aa417afde59b366505de28c8ecdb4e82ab47259d01dbda61fca and full_verify_alias.rs SHA256 1cd71c59a4d3d8588735a8077c894de1394b1a9536e9ce3257d2e404a1ce3810.

| Actual control | Wrapper PID | Exit | Native result | Wall |
|---|---:|---:|---|---:|
| Original valid H0A1 final12 alias | 3332049 | 0 | Full raw alias recomputation and exact saved receipt equality accepted | 5.41 s |
| Reference replaced by actual valid H1A0 final12 leaf | 3338564 | 1 | alias reference must be a positive leaf H0A0 final physical receipt | 0.01 s |
| Reference replaced by actual valid H0A1 alias | 3339550 | 1 | alias reference must be a positive leaf H0A0 final physical receipt | 0.01 s |
| Target replaced by actual H0A1 epoch11 | 3341293 | 1 | epoch/job/source contract binding | 0.37 s |

The first two negative inputs carry the correct current SHA and actual schema of their replacement reference. They therefore exercise the real reference arm/leaf-domain predicate, not stale-digest rejection. The epoch11 input uses its actual checkpoint SHA and index11; its other pre-index binding fields match the accepted subject, and the same native bind_epoch requires12.

The H1A0 wrong reference is the newly completed genuine physical leaf, SHA256 9e1a3466e8386d3b29904c2c7d3601d62c1d33eb7ce746a340cf52637e1da48f. Its original physical verifier passed both repeated-day comparisons, both refinement pairs and restart before these controls began.

The three mutants are distinct ordinary JSON files beside the preserved original H0A1 alias:
c09_wrong_reference_h1a0.json, c09_recursive_alias_reference.json, c09_target_epoch11.json.
No original was overwritten. All JSON numeric tokens, including u64 process timestamps, were preserved losslessly. Reversing only the declared field edits reproduced the exact original serialization. Scientific/domain acceptance was evaluated only by the native Rust consumer.

SUMMARY.json retains the exact argv, actual GNU-time command, wrapper PIDs, exits, native errors, output/mutant hashes, log hashes, and every protected original hash before and after. All originals remained byte-identical, including H0/H1 leaves, the original alias, actual epoch11 checkpoint, validator binary and inspected consumer source.

Control outputs and adjacent controller stdout/stderr/time/exit logs are under this directory. No .execution.json or .rusage fixture was created and no new physical process was launched by these four audits. The expected validator failures are domain controls, not failed engine attempts.

The planned one positive plus three negative controls are complete. No additional matrix or rerun was performed.
