# R04 입력 신원과 개별 여정의 복원 가능성

## 스냅샷 격리와 TOCTOU 방지
1. 캐시 키는 `manifest`, `mm`, `city`(선택), 바이너리, 옵션의 SHA-256에 결속된다.
2. 실행 전 입력 파일 바이트를 스테이징 사본에 고정(immutable snapshot)하고 `sha_pre`를 계산한다.
3. 시뮬레이션은 고정 스냅샷만 읽고, 사후 봉인 직전에 원본 경로의 바이트 해시 `sha_post`를 재검산한다. `sha_pre != sha_post`이면 `INPUT_CHANGED`로 거부하고 캐시 게시를 차단한다(`D05_N07`).
4. 미결 또는 불일치 시 안전 재계산(`reused=false`)하며 외부에 손상된 바이트를 반출하지 않는다.

## 정적 열 복원 및 삼치(Tri-state) 진입 시각 대수
- `manifest` + `mm` 캘린더 정수화로부터 결정론적 정적 행 `(id, mode, leg, orig_tag, first_cell, last_cell, release)`을 복원해 `trip_table.csv`의 `leg` 변조(`0→9`, `LEG_MISMATCH`)와 헤더만 남은 축약(`TRIP_ROW_COUNT`)을 검출한다.
- `entered` 열은 삼치로 정의한다:
  - `UnsupportedNaN`: `routing=fixed` 등 진입 관측기를 활성화하지 않는 계약(`D05_P02`, 합법).
  - `PendingNaN`: 관측기가 활성이라도 시뮬레이션 종료 전 아직 미진입한 차량(`offered`가 `NaN`이거나 진입 전).
  - `ObservedFinite`: `routing=dynamic`에서 진입/이탈/완료된 차량은 유한 값이며 `0 <= entered`, `release <= offered <= entered <= exit <= complete`를 만족한다(Lean `r04_trip_event_chain`). 음수는 `ENTERED_NEGATIVE`, 순서 위반은 `TRIP_EVENT_ORDER`, 활성 완료 차량의 `NaN`은 `TRIP_EVENT_MISSING`, 원시 사건 값과 불일치는 `TRIP_EVENT_MISMATCH`.
