# R06 측정량·비용·표본 채택의 선결정

- **정의와 단위**:
  - 경과 시간 (`s`, 단조 시계 `std::time::Instant`): 슬롯 외부 wall 시간과 `day.json` 내부 계산 시간을 별도 기록.
  - 메모리 (`B`, 정수 `u64`): `peak_rss_bytes` 및 `prlimit --as=8589934592`.
  - Linux `/proc/stat` CPU 유휴율 (`[0, 1]`): 커널 문서상 `user`(col 0)와 `nice`(col 1)에 `guest`(col 8) 및 `guest_nice`(col 9)가 **이미 합산**되어 있으므로 이중 계상을 피하기 위해:
    $$\Delta\text{total} = \sum_{k=0}^{7} (c_k^{(1)} - c_k^{(0)}),\quad \Delta\text{idle} = (c_3^{(1)} - c_3^{(0)}) + (c_4^{(1)} - c_4^{(0)}),\quad u_{\text{idle}} = \frac{\Delta\text{idle}}{\Delta\text{total}}$$
- **정리 R06.1 (가드 및 표본 채택 규칙)**:
  - `c_k^(1) < c_k^(0)`(카운터 역행), 열 개수 `< 8`, 또는 `Δtotal == 0`이면 `Err`로 거부(0 나누기 `max(1, ...)` 은폐 금지).
  - 정숙 호스트 사전 대기: 연속 2회 × 5초 구간 모두 `u_idle >= 0.77`.
  - 표본 채택: 슬롯 실행 구간 `u_idle >= 0.75` (엄격 경계: `0.749999` 폐기, `0.750000` 채택, `0.750001` 채택). 폐기 표본과 사유 전수 보존.
- **스케줄 및 통계량**:
  - `ABBAAB + 6P` 직렬 1스레드(`RAYON_NUM_THREADS=1`, `METROFLOW_QIM_EVENT_FAST=1`), `A=v1.5.4(;cycle_guard=off)`, `B=후보(;cycle_guard=off)`, `P=후보(기본 causal)`.
  - 3개 표본 중앙값은 정렬 원소 `s[1]`. 비율 `B/A`, `P/A`. `A` 내부·`B` 내부·`A vs B` `state_digests` 비트 완전 일치 필수. 불일치 시 비교 불가(`Err`).
  - 캐시 적중 검증 시간(`hit_verify_s`)은 시뮬레이션 가속과 절대 혼동하지 않고 별도 분리 기록.
- **구현 전 Q15 계측법과의 차이**: `run_c10_profile.py`(`4e890f59...`) 75행 `sum(vals)`는 `guest`/`guest_nice`가 0인 호스트에서는 동일하나 `guest > 0`이면 분모가 부풀어 유휴율을 과소평가한다(`u_idle_bug = idle / (total + guest) < idle / total`).
- **복잡도**: CPU 샘플링 $O(1)$, 중앙값·비율 $O(1)$ (`7` 슬롯/격자).
- **구현 대응·유효 범위**: 신규 순수 Rust `crates/metroflow-control/src/q16_perf.rs` + `bin/metroflow-q16-perf.rs` (`python` 미설치 환경 실행 가능).
