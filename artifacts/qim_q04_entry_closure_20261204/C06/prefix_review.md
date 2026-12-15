# Independent C06 prefix-diagnostic review

Date: 2026-12-04. Read-only review; no source edits, builds, scientific runs, or Git mutation by this reviewer.

Reviewed current auditor: /home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_q04_audit.rs
SHA256: 9da795b13b5b280bec45a5e7999a0176908b72160ca43058768a532f55e70fc1.

Reference before prefix support: /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/research_repair1/audit_before_prefix.rs
SHA256: d3c9b2870a00b5a6dc88c8bbf67bba1d4657794da0d8b1f09774e222a6da540c.

Observed repository HEAD was 488a97cccedb42629f1ac1c37a09f6ea19e32904. The audited source is a working-tree modification; the file hash above is its precise identity.

## Conclusion

No weakening of the complete audit was found. audit_value still reads the canonical fixed thirteen-job plan and calls inspect_job with None for every job. For None, last_update equals the declared update count; current_index must equal it; resume lineage is rejected; complete trajectory schema, job, envelope, zero starting index, completed and target counts, complete=true, and exact row count are mandatory. Every stored row is still matched to actual checkpoint/receipt hashes and contents. The final observed-memory premise, final source, and trajectory passed field remain mandatory. No prefix flag can be selected through the ordinary four-argument audit CLI.

For Some(k), k must not exceed the declared horizon, resume lineage remains rejected, and epoch_k/checkpoint.json must exist. The same existing loop loads and validates every epoch from zero through k, including index consistency, actual receipt fields, execution/reuse domain, metrics, n0 historical/calibration reconstruction, own-prior linkage, full response/native Rule B/transfer/capacity reconstruction, source stability, and state/snapshot hashes. The diagnostic does not read the changing global trajectory summary or claim later epochs. Its schema is full_q04_native_job_prefix_v1, with prefix_verified=true, full_q04_completion=false, complete_horizon_claim=false, verified_through_update=k and the separately recorded declared horizon. It has no top-level passed=true completion claim.

## Scope-only correction examined

The first prefix implementation at 0c44a088b121fa2b4ca4da7f34768cfb411f7644ba4bfd0197f588721fec6b64 called current_index even for Some(k). This could reject a valid completed prefix while a later disjoint epoch directory was being written. The final reviewed version confines that global scan to None. Prefix mode checks the requested final checkpoint and validates each selected epoch through the unchanged loop. Missing selected epochs and broken selected own-prior links still fail; incomplete later directories neither grant nor invalidate a claim explicitly limited to zero through k. This is a diagnostic-scope correction, not a relaxed complete-horizon criterion.

The only additional non-prefix change in the diff is making capacity_consumer pub(super) for reuse by a native parent consumer; its implementation is unchanged.

## Retained actual evidence read

The five native n0 reports under /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/prefix_audit_v2 correspond to long_valley, long_river, long_coastal, sensitivity_1, and witness_h0a0. Their exit files all contain zero. Every report has one row, verified_through_update=0, n_eff=0, initial latent-memory weight and upper bound equal to one, and both completion claims false. Declared horizons are respectively26,26,26,3,12. These are actual prefix checks, not completed long trajectories. They were read from retained files; this reviewer did not rerun the final scope-only fix or infer a new executable identity from its source.

The earlier alias test log c06_alias_test1.log (SHA256 e731500bb7d2fd4263dbd78c9e320cb7cd17f36773e042c470d9e2c36acaa368) records six passed tests. This does not establish runtime acceptance of every actual envelope: root subsequently found that native suite jobs leave common_reference_epoch null and resolve it internally. The first alias assumed a non-null path; the same assumption was identified in full_verify::witness_inputs. These are rejection-of-valid-input defects outside the prefix diff. Root owns their correction and actual positive controls; this report does not claim their fix was tested.

## Acceptance consequence

The prefix report is useful for early native consumer diagnostics. The final completion consumer must still call the full audit with None and satisfy every independent physical/effect/frontier/restart obligation. A verified prefix cannot substitute for full13-job coverage, an observed26-step memory premise, or Q04 completion.
