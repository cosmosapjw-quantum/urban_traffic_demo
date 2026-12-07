# Regime verdicts of stored and audit day receipts

`metroflow-qim-regime RECEIPT` judges a QIM day receipt (schema `metroflow_qim_regime_v1`):
`absorbing_gridlock` when a closed cycle of full links holds at the last digest, or the last
clock hour has vehicles on the road and no admission, transfer or exit; `unfinished` when
vehicles are on the road or waiting at the horizon without that evidence; `cleared` otherwise;
`undetermined` when the receipt predates the fields the rule needs.

- `a11_stored_receipts.jsonl`: the 14 stored full-day receipts of the A11 city comparison
  (A11_L, A11_M; `scientific_report` appendix): all 14 are `absorbing_gridlock`. One further
  stored receipt lacks `stuck_census.physical_gridlock_cycles` and cannot be judged.
- `audit_and_round_receipts.jsonl`: 48 receipts, those of the three audits (`rv_report/`,
  `rv_engine/`), the A11 right-hand receipts (`raw:a11_evidence/`, `undetermined`), and the
  rerun of the previous law with this round's build (`raw:calib/valley_plain.json`, `cleared`,
  120,836 persons completed). Counts: 30 `absorbing_gridlock`, 8 `unfinished`, 7 `cleared`,
  3 `undetermined`.

`raw:` marks the round's working directory, outside the repository; the audit run directories
are the reviewers' scratch paths named in `docs/research/audit_20261207/README.md`.
