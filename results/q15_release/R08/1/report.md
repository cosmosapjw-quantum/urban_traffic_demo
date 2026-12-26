# R08 1 PASS

## 판정

- 질문과 범위: DAG 위상 순서 무효화, 단방향 비순환 승인 체인(자기 참조 금지), 추가 감사 항목 `CACHE-SUM`, `CACHE-SET`, `ZIP-LINK`, `RUST-LEDGER`의 재사용 동치·정수 보존식·Git 트리 ZIP 동형성을 증명·고정했다.
- 핵심 결과: 정리 R08.1(노드 변경 시 자신과 모든 자손 무효, 독립 형제 유지), 요청 기반 독립 필수 집합 $R(\text{req})$, 검증된 원자료 기반 요약 재산출, 정수 보존식 `offered = completed + on_road + pending_entry`(Rust 전용), Git 모드 `100644/100755/120000` `ZIP_STORED` 동형성.
- 반례 대조(`B03`): `CACHE-SUM` (`999`), `CACHE-SET` (`day.json` 제거 적중), `ZIP-LINK` (링크 6개 `rc=1`, Q14 ZIP `0o100777` `13855`건), `RUST-LEDGER` (`metroflow_exec.py:398-403`).
- 한계: Q14 역사 백업은 덮어쓰지 않고 보존. 다음 준비 노드: `R09`.

Q15-AUDIT af177b39050b9bfbe7aaa50c0ef956a8841cccf25e601073888f800d881151b1

## 재현

- 산출물:
  - `results/q15_release/R08/1/integrity.md` (SHA-256 `167f28b57af0532ddc4f85951764a252ab591a014750fb68a78061cb2b7a5f9a`)
  - `results/q15_release/R08/1/audit.tsv` (SHA-256 `af177b39050b9bfbe7aaa50c0ef956a8841cccf25e601073888f800d881151b1`)
- 구현 대응: `C03`(`qim_exec_replay.rs`, `metroflow_exec.py`), `C10`(`build_external_audit_bundle.py`, `q15_gate.rs`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R02|1|17e08da7187f88feb43c3c8b9680b3c498d458c146e0e4adb1e31d75c1a4b5ab|identity.md 88c15646524e98083a14e2a2e5298fc43c553ef3fad5d970543f40afa390c71f|
|R07|1|04a2cd9f2f114555c9a4321712ed2a2f2522f946dd112815c1207b71a04f4448|projection.md 8ce35294f7d875d7f78f035f34a79b086538a54c7c63c6a99d458669d86fa546|
