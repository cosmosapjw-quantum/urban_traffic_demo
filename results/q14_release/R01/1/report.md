# R01 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `CertifiedTdspGraph` 공개 필드 변이 결함(`B01`)의 근본 원인을 제거하기 위한 불변식 $\mathcal{I}_{\text{graph}}$, 정본 `graph_digest`/`generation`, 원자적 실패 안전 갱신, `ReverseHFree`/`TripRestart` 소유권 모델을 정의·증명했다. 선행: `B01` 1 `PASS`(실행 로그 확보 완료). 변경 시 `R03`, `R09–R10`, `C02`, `C04`, `C09–C10`, `V01–V03`, `P01–P03`에 영향.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `crates/metroflow-control/src/q10_tdsp.rs` 구조 및 `B01` `four_cells` 변이 반례(`Exact 103` vs `62`) 기반 수기 증명.
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: `invariants.md`에 CSR/폐쇄/지연/포락선/FIFO 불변식, IEEE-754 `to_bits()` 포함 정본 `graph_digest`, 생성·조회·실패 안전 `rebuild_from_expost` 귀납 증명, 단일 독자 세대 비혼합 증명, 캐시/재시작 결속을 명시했다. 형식 검증은 `R10`, 구현 및 privacy 컴파일 실패 시험은 `C02`에서 수행한다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: 이론 설계 문서(`results/q14_release/R01/1/invariants.md`).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: `CertifiedTdspGraph` 외에 `ReverseHFree`와 `TripRestart`의 교차 세대·다른 target 오용 경로까지 모두 식별·차단 설계 완료.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: 정적 설계(구현 시 `graph_digest` 계산 1회 비용 및 갱신 시 2세대 피크 메모리는 `R09`에서 평가).
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: 다음 실행 가능 노드는 `R03`(`R02` 완료 후).
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: `B01` 커밋 직후 순차 커밋·푸시 대상.
