# R08 3 PASS

## 판정

- 질문과 범위: `R08/2 REOPEN`(`closure0` `t=26400 s` 하차 후 보행 `109`대 반례)을 반영해 임의 시각 `t >= 0`에서 성립하는 정확한 2단계 정수 보존식(`offered == exited + on_road + pending_entry`, `completed[k] <= exited[k] <= offered[k]`, `post_exit = sum(exited - completed)`)과 `CACHE-SUM`/`CACHE-SET`/`ZIP-LINK`/`RUST-LEDGER` 계약을 개정했다.
- 핵심 결과: 배출 완료(`post_exit == 0`) 시 기존 식과 동일하게 환원되며, 중반 활성 구간에서도 거짓 잔차가 발생하지 않는다. `CACHE-SUM` 검증 항목에 `vehicles_exited`와 `vehicles_post_exit`를 추가했다.
- 다음 준비 노드: `R09`.

Q15-AUDIT 0123f614f5c61fd73bc8767003e2783810fdb5e01ed2069e477c574d60edf105

## 재현

- 산출물: `results/q15_release/R08/3/integrity.md` (`900126da82e2d6b6d584ca15e250d0a3fd088219513cfedbb0d35dcadbe78766`), `results/q15_release/R08/3/audit.tsv` (`0123f614f5c61fd73bc8767003e2783810fdb5e01ed2069e477c574d60edf105`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R02|1|17e08da7187f88feb43c3c8b9680b3c498d458c146e0e4adb1e31d75c1a4b5ab|identity.md 88c15646524e98083a14e2a2e5298fc43c553ef3fad5d970543f40afa390c71f|
|R07|1|04a2cd9f2f114555c9a4321712ed2a2f2522f946dd112815c1207b71a04f4448|projection.md 8ce35294f7d875d7f78f035f34a79b086538a54c7c63c6a99d458669d86fa546|
