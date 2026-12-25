# B03 1 PASS

## 판정

- 질문과 범위: 격리된 `v1.5.3` (`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`) 릴리스 바이너리와 보존된 2026-12-22 미커밋 도구 사본에서 공간 프레임 감사 반례 2건(단독 변이 포함 7사례), Q14 백업 `bundle` vs `latest.zip` 복원 차이, 추가 감사 항목 7건(`CACHE-SUM`, `CACHE-SET`, `RESTART-TIME`, `TRIP-CSV`, `HTML`, `ZIP-LINK`, `RUST-LEDGER`)을 정상 대조와 함께 재현했다.
- 공간 프레임 감사(`red-frame.json`, `profile=release`): 정상 대조 `ok`(`rc=0`) 및 명시적 불일치 `wrong`(`rc=1`)만 계약에 부합했고, `raw_sha_removed_only`, `raw_sha_removed_and_display_forged`, `max_atoms_888_only`, `nonempty_links_888_only`, `both_summary_888` 5개 단독/복합 변이 모두 `rc=0`으로 잘못 수용됐다.
- 백업 복원 차이(`restore-diff.tsv`, `/usr/bin/unzip -q` + `ZipInfo.external_attr >> 16`): `bundle_total_entries=13861`, `zip_total_entries=13856`, `missing_in_zip_symlinks=6`(Git 모드 `120000` 링크 6개), `missing_in_zip_other=0`, `extra_in_zip=1`(`SHA256SUMS.json`, `attr=0o600`), `regular_byte_mismatch=0`, `type_mismatch=0`, `mode_mismatch_unzip_stat=13855`, `world_writable_regular_in_zip_attr=13855`(`0o100777`), `world_writable_regular_in_zip_unzip_stat=13855`, `exec_100755_bundle=96` vs `exec_regular_in_zip_attr=13855`(`exec_regular_in_zip_unzip_stat=13855`, `spurious_exec_on_100644=13759`).
- 추가 감사 7건(`replay-audit.json`, `closure0` `120 s` `threads=1`, 종료 SHA-256 `1244ddee453a6acc01d440234e847e4776c1a6890a4dcf9b22fa23864387c803`, 차량 투입 `0`):
  - `CACHE-SUM`: `index.json`의 `summary.rust_simulation.vehicles_completed`를 `0 -> 999`로 변조 시 적중(`reused=true`)으로 `999` 반환.
  - `CACHE-SET`: `--save-checkpoint-s 60` 항목에서 `day.json` 파일과 `index.json`의 `day.json` 행을 동시에 제거해도 `rc=0`, `reused=true`, `['checkpoint.bin', 'save_receipt.json']` 반환.
  - `RESTART-TIME`: `--digest-times 30,90,120` 직접 실행은 `[30.0, 90.0, 120.0]`, `--save-checkpoint-s 60` 재개는 `[120.0]`(중간 `30, 90` 누락), 경계 시험 `60,120` 역시 `[120.0]`. 종료 해시는 동일했다.
  - `TRIP-CSV`: 무출력 캐시 적중 시 새 `METROFLOW_QIM_TRIP_TABLE` 파일 미생성(`exists=False`); `--isolated` 새 실행은 `2643252` 바이트(`e00b00c5209e1ac96c9750a00ee9f330319a236fd4fd673b1c1b7df95dd812c5`) 생성.
  - `HTML`: `--city` 없이 `--render-html` 요청 시 `rc=0`, `['day.json']`만 반환하고 HTML 미생성.
  - `ZIP-LINK`: 격리된 `v1.5.3` 복제본에서 보존된 `build_external_audit_bundle.py --output-dir $B03_OUT --allow-dirty` 실행 시 모드 `120000` 링크 6개 때문에 `rc=1` 실패(`tracked symlinks, gitlinks, and non-regular files are not supported by audit packaging`).
  - `RUST-LEDGER`: 보존된 `tools/metroflow_exec.py`(`f4693f0f...`) `_validate_day_receipt`(383–411행, 특히 398–403행)에서 Python이 `offered`, `completed`, `on_road`, `pending` 합산과 보존 잔차 판정을 수행한다.
- 한계: 120초 기준선은 차량 투입이 `0`이므로 활성 수요(투입·완료 > 0) 비교는 `R08`/`C03`/`C09`/`V02`에서 별도 검증한다. 기존 `v1.5.3` 백업 및 사용자 캐시는 건드리지 않았다.

Q15-AUDIT f3fc1931dbedd6662d26c5656f4e78a4b9edbd2648a54bf8d962c0a42b149f75

## 재현

- 산출물:
  - `results/q15_release/B03/1/red-frame.json` (SHA-256 `71c995c4d9f5759648a146db7df7d1a650972f1ee9fb892ee2428f34d4d66e9a`)
  - `results/q15_release/B03/1/restore-diff.tsv` (SHA-256 `da2ffa8c0a5c86f591e332383a9c001b5199652c9575fd734faf2aff80c7a51b`)
  - `results/q15_release/B03/1/replay-audit.json` (SHA-256 `fec5b55d3d026eba00aff7ff3716393fc0043874a5f365acdd8eb5576572fe3b`)
  - `results/q15_release/B03/1/audit.tsv` (SHA-256 `f3fc1931dbedd6662d26c5656f4e78a4b9edbd2648a54bf8d962c0a42b149f75`)
- 보존된 도구 해시: `metroflow_exec.py` `f4693f0f990b247ba125074fa4466be68587d6d2753273c48f248c531b8d80c8`, `build_external_audit_bundle.py` `dceb87a3b0c9e1528130e251bc5810fc6e3826cbd0e0a4623ee0bdfae023a043`, `test_artifact_dedup_runner.py` `8033ec5ff3a1edb55bb1bfea51da24407acbc327e58aa1836bde4b8715b9fd4a`.
- 모든 실험은 격리된 임시 경로(`$TMP/mf-q15-b03-audit`)에서 수행했고 종료 후 정리했다.

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|B00|1|d341ac4465949f4216c3818bd20689025ec77a0016f14d2d741483aac659fa31|baseline.json (B00 1 PASS)|
