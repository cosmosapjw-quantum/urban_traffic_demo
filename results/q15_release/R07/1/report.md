# R07 1 PASS

## 판정

- 질문과 범위: 96프레임(`900..=86400 s`) 공간 투영·전용행 단일 접기·dense/delta 귀납 동치와 추가 감사 항목 `RESTART-TIME`, `TRIP-CSV`, `HTML`의 관측 시계 분할·외부 출력 계약을 증명·고정했다.
- 핵심 결과: 정리 R07.1(dense/delta 비트 동치 복원), 정리 R07.2(체크포인트 서로소 분할 $T = (T \cap (0,c]) \sqcup (T \cap (c,H])$ 및 경계 이중 계상 금지), 출력 경로와 내용 정체성 분리, `--render-html => --city` 사전 검사.
- 반례 대조(`B03`): `RESTART-TIME` (`[30,90,120] -> [120]`), `TRIP-CSV` (적중 시 미생성 vs `2643252 B`), `HTML` (`rc=0`, `['day.json']`).
- 한계: 288프레임 상한 및 구형 95프레임 별도 격리. 다음 준비 노드: `R08`.

Q15-AUDIT cbb392d8121da4d65c74d7921e27ad7ba07036e30dc80003d3649aecd633307c

## 재현

- 산출물:
  - `results/q15_release/R07/1/projection.md` (SHA-256 `8ce35294f7d875d7f78f035f34a79b086538a54c7c63c6a99d458669d86fa546`)
  - `results/q15_release/R07/1/audit.tsv` (SHA-256 `cbb392d8121da4d65c74d7921e27ad7ba07036e30dc80003d3649aecd633307c`)
- 구현 대응: `C03`(`RESTART-TIME`), `C07`(`qim_frame_audit.rs`, `TRIP-CSV`, `HTML`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|B03|1|f72f644263d9ce6874bad1af663c108004e8abd5fdc1533f8e74ef90d2ca5487|replay-audit.json fec5b55d3d026eba00aff7ff3716393fc0043874a5f365acdd8eb5576572fe3b|
