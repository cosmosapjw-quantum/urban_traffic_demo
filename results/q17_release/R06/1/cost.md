# R06 성능 관측의 식별성 및 계산 비용 상한

## 식별성 규약 (`ABBAAB+6P`, 1스레드, 유휴 ≥ 0.75)
1. **비공백 상태 관측(Lean `r06_empty_digests_cannot_certify_parity`)**: 채택된 각 `A`/`B` 시도는 `state_digests_sha` 길이가 정확히 기대 관측 수(4)여야 한다(`PERF_OBSERVATION_COUNT`, `D07_N01`). 공집합은 동치를 인증할 수 없다.
2. **실행기 신원**: 모든 시도의 `binary_sha256`은 소문자 64-hex(`PERF_BINARY_FORMAT`, `D07_N02`)이며, `A`는 `bin_a_sha256`, `B`/`P`는 `bin_b_sha256`과 일치해야 한다(`PERF_BINARY_BINDING`, `D07_N05`).
3. **슬롯-실험군 전단사 및 필수군**: `slot[1..2] == arm`(`PERF_SLOT_ARM`, `D07_N03`); 전체 일정은 `{0A,1B,2B,3A,4A,5B,6P}`, 부분 일정에서도 비교를 위해 `A`·`B` 모두 필수(`PERF_ARM_MISSING`, `D07_N04`).
4. **채택 재판정·동치·폐기 이력**: `decide_sample_accept` 결과와 저장된 `accepted` 불일치 시 `PERF_IDLE_DECISION`(`D07_N06`). `A != B` 상태 지문에서 `a_eq_b_state_parity=true` 주장은 `PERF_PARITY_MISMATCH`(`D07_N07`). 재개 시 원시 `attempts.jsonl`의 폐기 시도가 요약에서 누락되면 `PERF_ATTEMPT_LOSS`(`D07_N08`).
5. **유휴율 중복 계상 제거**: Linux `/proc/stat` `cpu` 행은 `cols[0..8]`만 합산(`guest`, `guest_nice` 제외).

## 파일럿 비용 상한 및 자원 계획
- CPU: 24논리 코어 중 `C08` 병렬 탐색은 최대 `12`개 1스레드 워커(`--threads 1`, 메모리 폭증 방지).
- 디스크: `q17_work` ext4 관리 HDD 여유 `685 GiB` 사용, NVMe `/` 여유 `>= 200 GB` 유지.
- `C08` 예상: `2^8 = 256` 분기 × `~60 s` ÷ `12` 워커 ≈ `~21 min/grid` (40,500s 구간 + `F` 86,400/108,000s 배출).
- `C10` 예산: 후보 슬롯당 `wall < 600 s`, `RSS < 4 GiB`; 초과 시 중단·재개 및 퇴행 기록.
