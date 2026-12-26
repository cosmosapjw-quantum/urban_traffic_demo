# C05 2 PASS

- 선행: `C03 3 PASS`(`0cd591665ca34fef2a397b183275365c439484e4dc6b9fbb280ceccf089ffded`).
- 재검증: `metroflow-qim-run` 바이너리 무변경(`c8696ba0d86bcf49db0bee471100b0d4851f403de5e7dab391845461d2000c0a`) 및 재빌드된 `metroflow qim-ledger`로 `cf_causal_coarse.json`(`until=40500`, `rc=0`) 보존 잔차 `0`을 재확인했다.
- 보존 근거: `coverage.tsv`(`a6ad7aec87a32611c0d652a70685e24530df7781b03c1db63598e934d5743b07`), `transition.json`(`f4a7d72dadd099d925f391e90740bb31fd48c3c9b4eaf5fa43bcffe042f4b370`). Q14 단일 사건 `26923` 최초성 주장 철회 및 12,422건 복원 결과는 변경 없이 유지된다.
