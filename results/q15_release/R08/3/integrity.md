# R08 재사용의 동치 조건과 원장·복원 증거 (개정본, R08/2 REOPEN 반영)

## 1. 정리 R08.1 (DAG 위상 순서 무효화)

노드 집합 $V$ (`|V| = 30`), 방향성 비순환 의존 그래프 $G = (V, E)$, 각 활성 시도의 레코드 $e_v = (v, a_v, \text{PASS}, h_v, P_v)$에 대해 임의의 노드 $w \in V$가 변경(`REOPEN` 또는 새 시도)될 때 $w$ 자신과 모든 도달 가능 자손 $\text{desc}(w)$가 위상 순서 귀납으로 무효화되며, $v \notin \{w\} \cup \text{desc}(w)$인 독립 형제의 유효성은 보존된다. □

## 2. 단방향 비순환 결속 경계 (자기 참조 금지)

`candidate.sha256` -> 시험(`C01..C10, V01, V02`) -> 별도 승인(`V03/approval.json`) -> 실제 배포(`P01, P02`) -> 외부 복원(`P03/FINAL_ACK.json`). 자기 자신 해시 또는 승인 파일 해시를 `candidate.sha256`에 넣으면 거부한다.

## 3. 추가 감사 항목 계약 (`CACHE-SUM`, `CACHE-SET`, `ZIP-LINK`, `RUST-LEDGER`)

### 3.1 `CACHE-SUM` — 검증된 원자료 기반 요약 재산출
- 최소 반례(`B03 replay-audit.json`): `index.json`의 `vehicles_completed` `0 -> 999` 변조 시 적중으로 `999` 반환.
- 판정 규칙: 적중 판정 시 저장된 `index.json`의 `summary`는 신뢰하지 않고 **반드시 검증된 원자료(`day.json`, `spatial.json`, `temporal.json`, `view.html`)에서 Rust가 재계산한 요약**(`vehicles_offered`, `vehicles_exited`, `vehicles_completed`, `vehicles_post_exit`, `vehicles_on_road_end`, `vehicles_pending_end`, `vehicle_conservation_residual`, `last_state_sha256`, `physical_gridlock_cycles`, `cycle_guard_holds`)과 정확히 대조한다.

### 3.2 `CACHE-SET` — 요청 기반 독립 필수 집합 `R(req)`
- 최소 반례(`B03 replay-audit.json`): `--save-checkpoint-s 60` 항목에서 `day.json` 파일과 `index.json["artifacts"]["day.json"]` 행 동시 제거 시 적중 성공.
- 판정 규칙: 기대 집합 `R(req)`는 캐시 목록이 아니라 요청 파라미터로부터 독립 결정한다: `{"day.json"}` + (`checkpoint.bin`, `save_receipt.json` if save) + (`spatial.json`, `temporal.json` if city) + (`view.html` if render_html). 누락·추가·중복·경로 이탈·심볼릭 링크·크기/해시 불일치는 모두 거부한다.

### 3.3 `RUST-LEDGER` — 임의 시각 2단계 정수 보존식 (R08/2 REOPEN 정정)
- **정정 사유**: `v1_qim_engine.rs:1859-1878, 2175-2179, 2726-2727` 검증 결과, 도로 이탈(`v.exit`) 시 `state_digests[-1].ledger[k][1]`과 `totals[1]`/`road_totals[1]`이 즉시 증가하고, 하차 후 보행(`v.egress > 0`)이 끝난 `Ev::Arrive`(`v.complete`) 시점에 `vehicles.completed[k]`가 증가한다.
- **최소 반례 (`closure0`, `t = 26400 s`)**:
  - `vehicles.offered = [3005, 0, 502]` (합 `3507` == `totals[0]` == `road_totals[0]`)
  - `state_digests[-1].ledger[k][1]` (`exited`) = `[1291, 0, 489]` (합 `1780` == `totals[1]` == `road_totals[1]`)
  - `vehicles.completed = [1182, 0, 489]` (합 `1671`)
  - `post_exit_in_progress = exited - completed = [109, 0, 0]` (합 `109`)
  - `on_road = 1663`, `pending_entry = 64`
  - 구 식 `offered - (completed + on_road + pending_entry) = 109` (거짓 거부).
- **정확한 보편 정수 보존 정리 (모든 `t >= 0`, 초기 재고 0, checked `u128`)**:
  1. 모드별 `ledger[k][0] == vehicles.offered[k]`, `0 <= vehicles.completed[k] <= ledger[k][1] <= vehicles.offered[k]`.
  2. `totals[0] == road_totals[0] == sum(offered)`, `totals[1] == road_totals[1] == sum(exited)`.
  3. 도로 재고 보존식: $\sum_k \text{offered}_k = \sum_k \text{exited}_k + \text{on\_road} + \text{pending\_entry}$ (`residual == 0`).
  4. 전체 차량 운명 분할: $\text{post\_exit} = \sum_k (\text{exited}_k - \text{completed}_k) \ge 0$, 따라서 $\sum_k \text{offered}_k = \sum_k \text{completed}_k + \text{post\_exit} + \text{on\_road} + \text{pending\_entry}$.
  5. **특수 경우**: `post_exit == 0` (예: `120 s` 무투입 기준선, 배출 완료 지평, `egress == 0` 픽스처)일 때 정확히 `offered == completed + on_road + pending_entry`로 환원된다.
- **경계 규칙**: 스키마·자료형·시간순·보존식·유한성·요약 재집계·승인 판정은 100% Rust CLI(`metroflow qim-ledger`, `metroflow qim-exec-replay`)가 담당하며 Python 없이 동일 판정이 가능하다.

### 3.4 `ZIP-LINK` — Git 트리 `(path, mode, blob)` -> ZIP 동형성
- 최소 반례(`B03 replay-audit.json`, `restore-diff.tsv`): `v1.5.3` 모드 `120000` 링크 6개로 `rc=1`; Q14 ZIP은 NTFS 출처로 일반 파일 `13,855`개 전체가 `0o100777`(타 사용자 쓰기 허용 + 허위 실행 비트 `13,759`개)이며 링크 6개 누락.
- 동형 규칙: Git 객체에서 직접 `100644`(`0o100644<<16`), `100755`(`0o100755<<16`), `120000`(`0o120777<<16`, `ZIP_STORED`, 대상 바이트 무역참조 보존)으로 구성하고 `160000`/절대경로/`..`/탈출 링크를 거부한다. Linux tmpfs(`/dev/shm`) 복원 후 전체 경로·타입·모드·대상 바이트·타 사용자 쓰기 `0`을 대조한다.

## 4. `B03` 및 `R08/2` 근거 대조 (`audit.tsv` 연결)

|항목|관측|판정|원자료|
|---|---|---|---|
|`CACHE-SUM`|`0 -> 999` 변조 시 적중으로 `999` 반환|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`CACHE-SET`|`day.json` + 목록 행 동시 제거 시 `rc=0` 적중|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`ZIP-LINK`|링크 6개로 `rc=1`; Q14 ZIP `0o100777` `13,855`건|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`RUST-LEDGER`|`metroflow_exec.py:398-403` Python 계산 + `closure0` `t=26400s` `109`대 하차 후 보행 반례|REPRODUCED+REFINED|`B03/1/replay-audit.json` (`fec5b55d...`), `R08/2/report.md`|
