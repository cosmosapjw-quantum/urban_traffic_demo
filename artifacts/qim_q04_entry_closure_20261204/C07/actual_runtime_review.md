# C07 runtime acceptance addendum

Date: 2026-12-04 UTC. RAW denotes `/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204`. This separate note records direct reads of already completed logs, receipts, executable identities and a byte comparison. No test, build, simulation, or scientific calculation was launched by the reviewer. The prior source review remains unchanged at SHA256 `a3457d6f1f91675e02445ef08af20a6a4f33005d55efd0cfd0f70659575f34df`.

## Completed native checks

`build/c07_test1.log` ends with **146 passed, 0 failed, 2 ignored**, exit 0. All three new inventory-adoption tests explicitly show `ok`. The two direct ignores are the retained-data capacity control and the subprocess-only physical-slot helper. `build/c07_actual_capacity1.log` separately records the explicit retained-data control: **1 passed, 0 failed**, no ignored tests in that invocation, 147 filtered out, 7.97s, exit 0. `build/c07_release1.log` records a completed release build and its preserved exit file contains 0.

The actual `C09_impl/capacity_actual_control.json` has SHA256 `9ff15d3fe99a2d6200b7035a400c5e631a15026511a9be6e804c3a49c71549d8`. It binds consumer source `a08253dbe41a6363fe8915ec00adf4f93c76210a621a9478e297fffc7bf2d262`, control source `e326684a7fec00bbcb60401ea07c2fc4576ce1dfd5963ac0adf1c967000ef49d`, and test executable `1160d4943a55cd495729ec111b74a9289e26220444073a8b2957883e65c4d911`; the last hash independently matches the retained `bin_c07_tests/metroflow-qim-luti-tests` file.

The original actual Valley n1 input was accepted. In home 1, the mutant shifted work weight 276.5929618642409 from destination 2 to 10, corresponding to **1.303178378014212 continuous work persons**. The native reconstructed excess became **1.3031783780171882 persons**. Legitimate identities, unchanged nonwork fields, row conservation and support count passed. The consumer rejected the mutant with exactly `actual continuous ledger after_excess_persons`; `hash_only_rejection_used:false` and `later_final_feasibility_predicate_claim:false` are explicit. All six original input hashes were rechecked by the executed control. No mutated input or physical-execution receipt was persisted, and no physical process was launched.

## Actual frontier identity preservation

The executed C07 validator `bin_c07/metroflow-qim-luti` hashes to `a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5`. Its completed diagnostic exit file `frontier_audit_c07_1.exit` contains 0.

A direct `cmp` of `frontier_audit_c07_1/FRONTIER_AUDIT.json` and the preserved C06 `frontier_audit_v2_1/FRONTIER_AUDIT.json` returned exit 0. Both complete files have SHA256 `98dc73325c7a99f6fead28f9be2b15b2efc8121ba6ba6f5dac27199d4e25385e`. Thus the entire component receipt, including the consumed-file inventory and reconstructed frontier result, is byte-identical. The actual continuation remains epoch 15 to 16 with original reserve 30787, consumption 6000 to 7500, and remaining reserve 24787 to 23287.

The saved C07 timing records wall 10.23s, user 10.11s, system 0.63s and maximum RSS 307488 KiB. C06's separate 9:11.27 observation was made under high host I/O pressure. These are two recorded runtime observations; they do not isolate a cache-controlled wall-time effect of the C07 source optimization, and no speedup factor is claimed.

## Acceptance boundary

The source-level concerns reviewed earlier now have native runtime evidence: the genuine serialized overload reaches the intended numerical predicate, and the inventory-adoption change preserves this actual frontier component's complete receipt bytes. **Full Q04 remains incomplete.** Both the capacity report and frontier report retain `scientific_q04_pass:false` and `full_q04_completion:false`; the frontier remains `component_only:true`. This addendum authorizes no broader scientific-completion or publication claim.
