# R08 재사용의 동치 조건과 원장·복원 증거

## 1. 정리 R08.1 (DAG 위상 순서 무효화)

노드 집합 $V$ (`|V| = 30`), 방향성 비순환 의존 그래프 $G = (V, E)$, 각 활성 시도의 레코드 $e_v = (v, a_v, \text{PASS}, h_v, P_v)$ (여기서 $P_v$는 각 부모 $u \in \text{pred}(v)$의 활성 시도와 보고서 해시 $(a_u, h_u)$를 고정한 집합)라 하자.
임의의 노드 $w \in V$가 변경(`REOPEN` 또는 새 시도 $a_w' > a_w$ / 새 해시 $h_w' \ne h_w$)될 때:
1. $w$ 자신은 기존 판정 $e_w$가 무효가 된다.
2. 위상 순서 귀납으로, 어떤 노드 $v$의 부모 $u$가 무효화되었으면 $P_v$가 $(a_u, h_u)$를 요구하는 한 $v$ 역시 무효가 된다. 따라서 도달 가능한 모든 자손 $\text{desc}(w)$가 무효화된다.
3. 역으로 $v \notin \{w\} \cup \text{desc}(w)$이면 $v$의 모든 조상은 $w$와 무관하므로 $P_v$가 변하지 않고 독립 형제 노드의 유효성이 보존된다. □

## 2. 단방향 비순환 결속 경계 (자기 참조 금지)

승인·배포 체인은 반드시 단방향이다:
$$\text{후보 내용 (`candidate.sha256`)} \longrightarrow \text{시험 (`C01..C10, V01, V02`)} \longrightarrow \text{별도 승인 (`V03/approval.json`)} \longrightarrow \text{실제 배포 (`P01, P02`)} \longrightarrow \text{외부 복원 (`P03/FINAL_ACK.json`)}.$$
- `candidate.sha256`는 `approval.json`, `V03/report.md`, `FINAL_ACK.json`을 포함하지 않는다.
- `approval.json`은 `candidate.sha256` 및 `C10/V01/V02` 활성 시도 해시를 묶고, `V03/report.md`는 `approval.json` 해시를 참조하며, `FINAL_ACK.json`은 `P03` push SHA와 복원 검증 결과를 보고서 밖 외부에 기록한다.
- **최소 반례**: 체크섬 목록에 자기 자신 해시를 포함하거나, `approval.json` 해시를 `candidate.sha256`에 넣으면 고정점 구성 불가(순환 참조)로 거부한다.

## 3. 추가 감사 항목 계약 (`CACHE-SUM`, `CACHE-SET`, `ZIP-LINK`, `RUST-LEDGER`)

### 3.1 `CACHE-SUM` — 검증된 원자료 기반 요약 재산출
- **최소 반례 (`B03 replay-audit.json`)**: `index.json`의 `summary.rust_simulation.vehicles_completed`만 `0 -> 999`로 변조하고 목록 자체는 건드리지 않았을 때, `v1.5.3` 실행기가 `reused=true`, `vehicles_completed=999`를 반환했다. (또한 임의 요약과 그 요약을 다시 해시한 자체 목록이 둘 다 함께 위조될 수 있다.)
- **판정 규칙**: 캐시 키 $K$는 입력 해시(`manifest`, `mm`, `city`), 모델·`spec`·`seed`·`threads`·`until`·`digest_times`·`save_checkpoint_s`·`replay_bins`·`render_html`, 실행 바이너리 해시, `Cargo.lock`, Git HEAD + 소스 diff 해시, 스키마를 모두 포함한다. 적중 판정 시 저장된 `index.json`의 `summary`는 신뢰하지 않고 **반드시 검증된 원자료(`day.json`, `spatial.json`, `temporal.json`, `view.html`)에서 Rust가 재계산한 요약**과 대조한다(불일치 시 구체적 사유로 거부 또는 격리 재계산).

### 3.2 `CACHE-SET` — 요청 기반 독립 필수 집합 `R(req)`
- **최소 반례 (`B03 replay-audit.json`)**: `--save-checkpoint-s 60` 항목에서 `day.json` 파일과 `index.json["artifacts"]["day.json"]` 행을 동시에 제거했을 때 `rc=0`, `['checkpoint.bin', 'save_receipt.json']`로 적중 성공했다.
- **판정 규칙**: 기대 필수 파일 집합 $R(\text{req})$는 캐시 내부 목록이 아니라 **호출 요청 파라미터로부터 독립 결정**한다:
  - 기본: `{"day.json"}`
  - `save_checkpoint_s != None`: `∪ {"checkpoint.bin", "save_receipt.json"}`
  - `city != None`: `∪ {"spatial.json", "temporal.json"}`
  - `render_html == true`: `∪ {"view.html"}` (단 `city == None`이면 사전 거부)
  저장 목록의 키 집합이 정확히 $R(\text{req})$와 일치해야 하며, 누락·추가·중복·절대경로·`..` 탈출·심볼릭 링크·크기/해시 불일치 중 하나라도 있으면 거부한다.

### 3.3 `RUST-LEDGER` — 정수 보존식과 Rust 경계
- **최소 반례 (`B03 replay-audit.json`)**: 보존된 `tools/metroflow_exec.py:383-411` (`_validate_day_receipt`, 특히 `398-403`행)에서 Python이 `offered`, `completed`, `on_road`, `pending` 합산과 잔차 계산을 수행했다.
- **보존 정리**: 초기 재고가 `0`이고 `offered`가 미진입을 포함하는 현재 계약에서 모든 시점에:
  $$\sum_g \text{offered}_g = \sum_g \text{completed}_g + \text{on\_road} + \text{pending\_entry}, \quad \text{residual} = 0$$
  (모두checked `u64`/`u128` 정수 연산; 음수·분수·`NaN`·`Inf`·배열 누락·잘못된 길이·덧셈 오버플로·중복 ID 즉시 거부). 재개 시 carry-in과 누적 수를 이중 합산하지 않는다.
- **경계 규칙**: 스키마·자료형·시간순·보존식·유한성·요약 재집계·승인 판정은 100% Rust CLI(`metroflow qim-ledger`, `metroflow qim-exec-replay`)가 수행하며 Python 없이도 동일 판정이 가능하다. Python은 입력 전달·표시·프런트엔드 시험만 수행한다.
- **비영(非零) 수요 필수 검증**: `B03` `120 s` 기준선은 `offered = 0`이므로 `C03`/`C09`/`V02`에서 반드시 실제 투입과 완료가 모두 `> 0`인 구간에서도 검증한다.

### 3.4 `ZIP-LINK` — Git 트리 `(path, mode, blob)` -> ZIP 동형성
- **최소 반례 (`B03 replay-audit.json`, `restore-diff.tsv`)**: `v1.5.3`에 Git 모드 `120000` 링크 6개가 존재해 `build_external_audit_bundle.py --allow-dirty`가 `rc=1`로 실패했고, Q14 `latest.zip`은 NTFS 출처 때문에 일반 파일 `13,855`개 전체가 `0o100777`(타 사용자 쓰기 허용 + 허위 실행 비트 `13,759`개)이며 링크 6개가 누락됐다.
- **동형 규칙**: Git 객체(`git ls-tree -r -z <REF>` + `git cat-file`)로부터 아카이브 엔트리를 직접 구성한다:
  - `100644` -> 정규 파일, `external_attr = 0o100644 << 16` (`ZIP_DEFLATED`).
  - `100755` -> 실행 파일, `external_attr = 0o100755 << 16` (`ZIP_DEFLATED`).
  - `120000` -> 심볼릭 링크, `external_attr = 0o120777 << 16` (`ZIP_STORED`), 본문은 링크 대상 바이트 그대로(외부 파일 역참조 복사 절대 금지).
  - `160000`(gitlink), 절대경로, `..` 성분, 중복 경로, 링크 경유 탈출은 모두 거부한다.
  실제 Linux tmpfs(`/dev/shm`) 격리 복원 후 전체 경로·타입·모드·대상 바이트·해시·추가/누락 `0`건과 타 사용자 쓰기 `0`건을 대조한다.

## 4. `B03` 근거 대조 (`audit.tsv` 연결)

|항목|B03 관측|판정|원자료|
|---|---|---|---|
|`CACHE-SUM`|`0 -> 999` 변조 시 적중으로 `999` 반환|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`CACHE-SET`|`day.json` + 목록 행 동시 제거 시 `rc=0` 적중|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`ZIP-LINK`|링크 6개로 `rc=1`; Q14 ZIP `0o100777` `13,855`건|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|
|`RUST-LEDGER`|`metroflow_exec.py:398-403` Python 합산/잔차 확인|REPRODUCED|`B03/1/replay-audit.json` (`fec5b55d...`)|

## 5. 적용 한계와 구현 대응

- Q14 과거 백업(`latest.zip`)은 역사 보존용으로 덮어쓰지 않는다.
- 구현 대응: `C03` (`qim_exec_replay.rs`, `tools/metroflow_exec.py` 프런트엔드화), `C10` (`tools/build_external_audit_bundle.py`, `q15_gate.rs`).
