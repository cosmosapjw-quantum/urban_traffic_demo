# Independent audits of 2026-12-07

Three reviewers, started with separate briefs and no access to each other's work, audited the state at commit
`51d03e51` before any change of this round was made. They read and ran; none of them edited the repository.

| file | scope | state of the text |
|---|---|---|
| `AUDIT_A_report.md` | `docs/research/metroflow_scientific_report.md` against the stored A01-A12 evidence; ten audit runs | as written by the reviewer |
| `AUDIT_B_engine.md` | adaptive routing engine (A01-A12): regime, invariance, causality, ledgers, restart, cost, tests; sixteen audit runs | as written by the reviewer |
| `AUDIT_C_city.md` | city inputs, demand and supply realism, generator limits, acceptance criteria | assembled from the reviewer's draft pieces; the reviewer process ended on a service error before it wrote the file, so the pieces are joined in order and not edited. Seven engine runs listed in its section 2.5 were unfinished and stay marked so |

The reviewers' scratch paths (`/tmp/rv_report`, `/tmp/rv_engine`, `/tmp/rv_city`) are on the machine that ran them and are
not part of the repository; a copy is kept with the round's evidence backup. The receipts of the audit runs were
re-read in this round with `metroflow-qim-regime` (`results/city_morphology_20261207/regime/`).

The response to the findings is the appendix of `docs/research/metroflow_scientific_report.md` (corrections) and
`docs/research/CITY_MORPHOLOGY_20261207.md` (what was changed and what stays open).
