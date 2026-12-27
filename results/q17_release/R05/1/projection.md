# R05 공간·시간 투영과 일괄 게시 조건

1. **외부 관측 앵커 결속(Lean `r05_anchor_defeats_dual_swap`, `r05_dual_swap_counterexample`)**:
   - `day.json`의 `state_digests[i].sha256`와 `spatial.json`의 `frames[i].state_sha256`만 비교하면 양쪽을 동시에 `0^64`로 치환해 재봉인한 `D04_N02`를 통과시킨다.
   - 독립 외부 관측 앵커 집합 `A = {(t_i, sha_i)}`가 주어질 때 모든 `i`에 대해 `raw_sha == disp_sha == anchor_sha`를 강제한다(`OBSERVATION_ANCHOR_MISMATCH`). 앵커가 요구됐으나 누락되면 `OBSERVATION_ANCHOR_MISSING`(`D04_N06`).
   - 단일 불일치(표시 해시만 변경)는 `FRAME_STATE_MISMATCH`(`D04_N01`), 마지막 `86400 s` 등 프레임 누락은 `FRAME_COVERAGE`(`D04_N05`).
2. **전용 행 접기 전 원시 셀 보존**: `n + parents.len()` 모든 원시 셀에 대해 정수 `mass, pending, entered, exited`, `entered - exited == mass`, 프레임 간 단조성을 접기 전에 검사해 두 셀 상쇄 오차를 차단한다. `dense`와 `delta` 복원 결과의 비트 동치를 유지한다.
3. **`temporal.json` 무조건 검증(HTML 유무 무관)**: `--city` 실행 및 캐시 적중에서 `temporal.json` 스키마(`schema`, `bins`, `bin_count`, `sample_count`, `time_s` 비공백)를 검사하고(`TEMPORAL_SCHEMA`, `D04_N03`), 모든 관측 구간/표본 수가 누락 없이 `day.json` 지평과 일치함을 검증한다(`TEMPORAL_COVERAGE`, `D04_N04`).
4. **원자적 2단계 게시 유한 상태기계**: `Staging → PendingHtml → VerifiedEntry` (`flock` + `fsync` + `rename`). 게시 중 중단·실패·위조 HTML은 `PendingHtml`에 격리되며 기존 `VerifiedEntry`를 절대 덮어쓰거나 부분 노출하지 않는다.
