# C09 frontend delta: independent final review

Status: reviewed; no remaining concrete issue found in this bounded presentation/I/O change. No reviewer reruns, builds, source edits or physical launches were performed for this review.

Final source identities:

- frontend/src/metroflow_frontend/__init__.py: 2b60b3e0726d3d8dc03bdc2ede81e9208dcd597748de1f5f1fb5d9bcb5106577.
- frontend/tests/test_frontend.py: e74e984db670d552f33e473cf29c1932d9a894c68737a0d85965105d3d3ef662.
- frontend/README.md: 37a11d3fca96cfbfa79d6efd2df317b7be602993def12f07246793489b3870d9.

I inspected the exact diffs against the retained C09_frontend/*.before files, then the final four-field addition. The frontend now selects native scientific_q04_pass, publication_and_backup_pending, full_q04_completion and native_scientific_consumer verbatim. It preserves absence and false values without deriving a combined verdict. Large consumed-file inventories remain outside the default view. The four actual C07 provenance fields original_producer_sha256, producer_lock_sha256, compiled_completion_module_sha256 and completion_inputs_sha256 are also copied verbatim, retaining the original-producer/later-validator distinction.

The new object_pairs_hook rejects duplicate decoded keys in every object, including nested gates, before presenting a receipt. It adds serialization validation only. No scientific calculation, fitting, acceptance inequality or Python fallback was added. Native subprocess forwarding is unchanged. README command arguments agree with the actual full-q04-audit and full-q04-completion interfaces and keep PLAN 1.3 admission distinct from publication/restore closeout and Q05.

I independently read retained RED red1.log (SHA 5e2dd6e369649e53642868b2fec72359e5f31ccf252519d0dfe4870f8751943c): the old view omitted scientific_q04_pass and accepted both top-level and nested duplicate-key examples. The final green2.log (SHA 8caf89dc7cd1774e198f5bd532c605295fa4ee49ddfe9a93475b86e8b5c95740) records 26 passed, 0 failed, 0 skipped, including actual C03/C04 native control-chain forwarding without a physical day. green2.exit SHA 9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa records 0. The same view fixture now checks all four provenance hashes exactly as supplied.

The earlier C09_frontend/VERIFICATION.json SHA 1844dd4cd764ea4264fe6a44d9599d57aa092ad4d0b631ffa0c1c1af016d728c retains the first-stage source identities and green1 evidence. It is historical evidence for that stage; the final source and green2 identities are recorded above. A future actual positive full C07 receipt, frontend readback and native PLAN 1.3 admission remain dependent on the complete scientific campaign and are not claimed by these fixtures or this review.
