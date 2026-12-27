# R04/2 입력 스냅샷 격리와 삼치 `entered` 여정 대수

## R10 반증 검토 반영 (M1, M6)
1. **TOCTOU 스냅샷 격리**: 실행 전 `(manifest, mm, city?)` 바이트를 스테이징 사본에 고정(`sha_pre`), 시뮬레이션은 사본만 읽고 봉인 직전 원본 해시 `sha_post`를 대조한다. `sha_pre != sha_post → INPUT_CHANGED`(`D05_N07`).
2. **정적 열 결정론적 복원**: `(manifest, mm)` 캘린더 정수화로부터 `(id, mode, leg, orig_tag, first_cell, last_cell, release)` 전 열을 복원해 `car`, `freight`, `bus` 및 다중 leg의 불일치를 `LEG_MISMATCH`(`D05_N02`), 헤더·공백·열수(18)·순차 ID 위반·행 수 불일치(수요 0 포함)를 `TRIP_ROW_COUNT`(`D05_N05`)로 거부한다.
3. **닫힌 삼치(Tri-state) `entered` 술어 (`v1_qim_route.rs:669,1441`)**:
   - `src_enter_active := routing_enabled` (즉, `run_spec`에 `routing=`가 `none`/`off`가 아닌 값으로 활성 또는 `route` 상태가 존재).
   - `UnsupportedNaN`: `!src_enter_active`일 때만 `NaN` 합법(`D05_P02`).
   - `PendingNaN`: `src_enter_active`이면서 차량이 아직 첫 셀에 미진입(`exit`도 `NaN`)인 경우에만 `NaN` 합법.
   - `ObservedFinite`: `entered`가 유한(단 `Inf`, `-Inf`, `-0.0` 거부)이면 `entered >= 0`(`< 0 → ENTERED_NEGATIVE`, `D05_N01`), `release <= entered <= exit <= complete` (`admit=offer` 시 `offered <= entered`; `admit=birth`는 `release <= entered`와 `release <= offered` 허용).
   - `src_enter_active`이고 `exit`가 유한(또는 관측 완료 차량)인데 `entered == NaN`이면 `TRIP_EVENT_MISSING`(`D05_N04`).
   - 순서가 맞아도 원시 사건 시각과 불일치하면 `TRIP_EVENT_MISMATCH`(`D05_N06`).
   - `offered`, `exit`, `complete` 역시 유한성(`Inf`/`-0.0` 거부)·단조성·미완 `NaN` 일관성을 동일 검증한다.
- Lean 범위: `r04_trip_event_chain`은 유한 `Nat` 구간 단조성만 증명하며 `NaN`/음수/삼치 분기는 Rust(`C04`)에서 검증한다.
