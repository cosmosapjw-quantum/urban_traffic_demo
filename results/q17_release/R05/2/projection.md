# R05/2 공간·시간 투영, 외부 앵커 전단사 및 원자적 게시 FSM

## R10 반증 검토 반영 (M1, M6)
1. **외부 관측 앵커 전단사 (`OBSERVATION_ANCHOR_*`)**:
   - 외부 앵커 `A = [(t_i, sha_i)]`가 요구되는 검증에서 앵커가 없거나 불완전하면 **`OBSERVATION_ANCHOR_MISSING`**(`D04_N06`)을 해시 비교보다 먼저 반환한다.
   - `A.len() == frames.len() == digests.len()` 및 모든 `i`에 대해 `|A[i].t_s - frame[i].time_s| <= 1e-6` 일치 필수(부분 집합 앵커로 미앵커 시각의 동시 치환 허용 금지!).
   - 프레임 누락·`unobserved_digest_times_s` 비공백 → `FRAME_COVERAGE`(`D04_N05`).
   - `disp_sha != raw_sha` → `FRAME_STATE_MISMATCH`(`D04_N01`).
   - `raw_sha == disp_sha != anchor_sha` → `OBSERVATION_ANCHOR_MISMATCH`(`D04_N02`).
   - 신선 실행(`D04_P01`)에서는 시뮬레이션 프로세스가 직후 반환·검증한 원시 `state_digests`에서 앵커를 도출해 캐시 재읽기와 결속한다.
2. **전용 행 접기 전 원시 셀 보존 & `dense == delta` 비트 동치**: `n + parents.len()` 전 셀의 정수 `mass, pending, entered, exited`, `entered - exited == mass`, 단조성을 접기 전에 검사한다.
3. **`temporal.json` 무조건 검증 (HTML 유무 무관)**: `--city` 경로의 새 실행 및 캐시 적중에서 `schema`, `bins`, `bin_count`, `sample_count`, 지평 정합성(`TEMPORAL_SCHEMA` `D04_N03`, `TEMPORAL_COVERAGE` `D04_N04`)을 필수 검증한다.
4. **2단계 원자 게시 FSM 및 장애 복구 (`M31` 유지)**:
   - 상태: `Staging → PendingHtml → VerifiedEntry`.
   - `M31` 직접 CLI `--render-html`(캐시 미스, `--pending-html`/`--html-file` 없음)은 사전 거부한다.
   - `fsync` 후 `rename` 이전 중단: `staging/` 잔여물은 절대 캐시 적중 경로로 읽히지 않으며 `flock` 획득 후 덮어쓰거나 제거한다. 기존 `VerifiedEntry`는 불변 보존된다.
- Lean 범위: `r05_anchor_defeats_dual_swap` / `r05_dual_swap_counterexample`은 등식 추이성 핵심만 나타내며 길이/시각 정렬·`dense==delta`·장애 주입은 Rust(`C05`)에서 검증한다.
