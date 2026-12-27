# R06 1 PASS

## 질문
성능 비교에서 빈 관측·잘못된 실행기·실험군 누락을 어떻게 차단하고 비용 상한을 정하는가?

## 결과
- `cost.md` 및 `budget.tsv`에 D07 8종 거부 조건(`PERF_OBSERVATION_COUNT`..`PERF_ATTEMPT_LOSS`), 8열 `/proc/stat` 유휴율, `C08` 12워커·`C10` `<600 s`/`<4 GiB` 예산을 확정.
- Lean `r06_empty_digests_cannot_certify_parity` 확인.

Q17-PARENTS B02@1@00e07881481cf1250717f338162128aba7e8fb6d55f75001c6cef66482ca79ba
Q17-AUDIT 376ca448dacfc685950ccb2f1229131bb9fe3d4b1eb44bd368dbf0d07f1f32a4
Q17-FILES 9d5f4efbc139940103a788eda1c17fd58efe9a7ffdfb9dae5ec091831abd86f6
