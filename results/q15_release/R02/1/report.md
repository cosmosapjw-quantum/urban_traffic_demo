# R02 1 PASS

## 판정

- 질문과 범위: 여행 질의 재시작 토큰(`TripRestart`)과 시뮬레이션 체크포인트 재시작(`QIMSTAT4/5`)의 불변 정체성 튜플, 공개 `ExPostGraph::replay_path`의 순열 불변성과 인덱싱 전 검증 순서를 정의·증명했다.
- 핵심 결과: 정리 R02.1(비공개 원본 + SHA-256 `query_seal` 기반 재시작 동등성, `pub interrupted` 유지로 컴파일 거부 우회 방지), 정리 R02.2(`succ[u]` 순열 불변성 및 8단계 선행 검증 순서).
- 반례: 도메인 변조(`103→61 s`), 무정렬 `succ[0]=[2,1]` 거부, 범위 밖 `start=2` panic, 체크포인트 재개 시 carry-in 누적 통계 이중 계상.
- 한계: 외부 저장 토큰 전체를 해시까지 재작성한 경우 호출자의 원본 요청 튜플 대조가 필요. 다음 준비 노드: `R03`.

## 재현

- 산출물: `results/q15_release/R02/1/identity.md` (SHA-256 `88c15646524e98083a14e2a2e5298fc43c553ef3fad5d970543f40afa390c71f`)
- 구현 대응: `C03`(`q10_tdsp.rs`, `q10_theory.rs`, `v1_qim_engine.rs`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|B01|1|dc66d26ccf8e2650a58e38174b6d9faa19a8b4ae2c4c59c80e9c01af61925a9b|red-api.json a9174543acdbf37c8c58c0c6f0067962db1bea9caf3dba672b425f30646c86aa|
