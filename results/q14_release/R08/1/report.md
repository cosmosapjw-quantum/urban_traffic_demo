# R08 1 PASS

- 질문과 적용 범위, 선행 ID·시도·보고서 SHA-256, 변경 시 무효화할 소비자: `R07`의 96개 시계 프레임에 대한 5열 공간 원장, 버스 전용행 접기 보존식, 가중 속도 투영, 무손실 delta 복원, 속도/해시 단독 변조 탐지, 정당한 정지 프레임 수용 규칙을 확정했다. 선행: `R07` 1 `PASS`. 변경 시 `R09–R10`, `C07–C10`, `V01–V03`, `P01–P03`에 영향.
- 실제 시험 대상 커밋·트리, 미커밋 차이의 내용 해시, 시나리오·run_spec·seed·도구·입력 식별자: `crates/metroflow-control/src/qim_spatial.rs`, `crates/metroflow-control/src/bin/metroflow-q10-product-integration.rs`, `crates/metroflow-control/tests/q10_product_integration.rs`(인라인 Python 장부 연산 제거 대상).
- 정의·단위·가정·명제와 증명 또는 최소 반례, 검산과 구현 검증 구분: `projection.md`에 접기 보존식(`e' - o' = m'`), 가중/빈 셀 속도 식, `m/s` 단위, 5열+`state_sha256` 순수 Rust 감사 규칙, 속도/해시 변조 거부 vs 정지 프레임 허용 구별을 명시했다.
- 재현 명령·작업 디렉터리·환경·종료코드·로그 경로 및 해시: 이론 설계 문서(`results/q14_release/R08/1/projection.md`).
- 기대한 기준과 관측값, 실패·미결·검열·제외 내역, 대조군과 독립 검사: 기존 `audit_frames`가 4열만 비교하던 허점과 `q10_product_integration.rs` 내 인라인 Python 장부 검산을 제거하도록 `C07` 계약을 고정했다.
- 실행 시간·최대 RSS·주소공간·스레드·출력량과 보존 잔차: 정적 분석(구현 시 프레임당 $O(n + b)$).
- 영향 범위·변경 사유·수리 결과·남은 한계·다음 실행 가능한 노드: `R03`, `R06`, `R08`이 모두 준비됨 → 다음 노드는 `R09`.
- 원격 직전 커밋 검증과 백업 위치·파일 목록·해시·복원 결과: `R07` 커밋 직후 순차 커밋·푸시 대상.
