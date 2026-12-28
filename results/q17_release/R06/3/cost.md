# R06/3 성능 관측 식별성 및 실측 기반 비용·메모리 상한

## R10 반증 검토 반영 (M1, M4)
1. **`ABBAAB+6P` 슬롯 정의 정본화**: Q16 실측(`C10/4/profile.json`)과 일치하게 격자당 **7개 정식 슬롯** `["0A", "1B", "2B", "3A", "4A", "5B", "6P"]`(여기서 `6P`는 0-기반 6번 인덱스 슬롯에 배치한 `P` 1회 — 두 격자 합계 기본 14회 채택; Q16 실측은 유휴 재시도 포함 총 16회 시도: 14 채택, 2 폐기)을 뜻한다. `RELEASE_KO.md`의 "별도 6P" 표현은 `6P` 슬롯이 `ABBAAB` 동치 비교군(`A==B`)과 분리된 정책 기본값 슬롯임을 의미한다. 슬롯 파서는 `slot[1..2]` 고정 슬라이스 대신 정규 `<digits><arm>` 파서로 일반화해 두 자리 인덱스(`10A` 등)도 안전히 처리한다.
2. **식별성 및 동치 검사 강화**:
   - `state_digests_sha` 길이 4 확인뿐만 아니라 기대 시각 `[28800, 43200, 64800, 86400]`(오차 `<= 1e-6 s`) 정확 일치 필수(`PERF_OBSERVATION_COUNT`, `D07_N01`).
   - `binary_sha256` 64-lowercase-hex(`PERF_BINARY_FORMAT`, `D07_N02`) 및 `A→bin_a`, `B/P→bin_b` 결속(`PERF_BINARY_BINDING`, `D07_N05`).
   - `slot`의 arm 문자 일치(`PERF_SLOT_ARM`, `D07_N03`), 필수 군/슬롯 존재(`PERF_ARM_MISSING`, `D07_N04`).
   - `total_ticks > 0`, `rc == 0`, `idle >= 0.75`, `wall_s < 600`, `RSS < 4 GiB` 재판정(`PERF_IDLE_DECISION`, `D07_N06`) 및 슬롯별 채택 중복 차단.
   - **군 내 결정성**: `0A==3A==4A`, `1B==2B==5B` 및 군 간 `A==B` 전 시각 지문 일치 필수(`PERF_PARITY_MISMATCH`, `D07_N07`).
   - 원시 `attempts.jsonl`의 모든 폐기 시도 보존 필수(`PERF_ATTEMPT_LOSS`, `D07_N08`).
3. **현실화 비용·RAM·디스크 예산 (`budget.tsv`)**:
   - 호스트 메모리 여유 및 실제 프로세스 RSS(`~0.25 GiB`/워커, 상한 `8 GiB`/워커)를 고려해 `C08` 병렬 탐색 `<= 12` 워커의 예상 합산 RSS는 `~3 GiB`(하드 게이트: 가용 RAM 대비 `>= 16 GiB` 여유 확인, 초과 시 워커 수 축소).
   - 시간 추정: `coarse 1.25 s` `2^8=256` 분기(40,500 s) `~25 min` + `F` 배출 `~10 min`, `fine 0.625 s` `2^8=256` 분기 `~50 min` + `F` 배출 `~15 min`, `C09` 해제 민감도 `{40204,40208,40212}` × 극소 해 × 2격자 `~15 min`.
   - 디스크: `q17_work` ext4 관리 HDD 여유 `730 GB` 대비 `C08+C09+C10` 추정 피크 `< 25 GiB`(사전 `git research admit` 실행 필수).
- Lean 범위: `r06_empty_digests_cannot_certify_parity`는 `n=0` 배제 핵심만 증명하며 시각 일치·군 내 결정성·`total_ticks > 0`은 Rust(`C06`)에서 검증한다.
