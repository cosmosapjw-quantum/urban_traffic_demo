# 문헌·연구 하네스와 Q17의 연동

## 소유권과 실행 순서

제품의 과학적 기준은 [PLAN](../PLAN.json), [연구 정본](../RESEARCH_SSOT_KO.md) 및 이번 요청에 따른 Q17이다. 계산·계측·검증·통과 판정은 Rust 전용이다. Python 제품 코드는 표시·UI 시험만 담당한다. 외부 cosmo-wiki·cosmo_lab·REIN은 이미 설치된 서비스의 **문헌 조회와 연구 장부 인터페이스**로만 이용한다. 외부 프로그램의 내부 언어가 달라도 제품, 빌드 의존성, 수치 경로, 시험 오라클에는 넣지 않는다. 원본 시뮬레이션·도시 입력·미공개 보고서를 서비스에 전송하지 않는다.

매 노드는 ① 로컬 정본·활성 부모 대조 ② 문헌 기반 예측·반례 선정 ③ 분리된 구현과 검토 ④ 증거·교정 이력 보존 ⑤ 회복 가능한 게시의 순서다. 장부와 새 결과의 관계를 아래와 같이 유지한다.

- **읽기** — 계획 시점에 `cosmo-lab portfolio status`, `list`, `project p32`와 `cosmo-lab science project p32`를 확인했다. MetroFlow는 p32, 독립 보조 실험은 SCOPED, release는 HOLD였다. 이 실험의 범위는 단일 점유·우회 출구가 있는 고리다. 과거 같은 B00 등의 이름, 사이트의 지시문·자동 상태를 Q17 실행으로 가져오지 않는다.
- **활용** — p32의 반례를 B03·R07·C07·V02의 필수 음성 대조로 넣고, 새로운 차이를 발견하면 REIN에 예측·반증 관측·채택 여부를 기록한다. `foundry.rs`는 외부 결과를 정답으로 쓰지 않고 8셀 256개·7셀 128개를 Rust로 직접 열거해, 반복 방출과 모든 닫힌 집합의 합집합을 비교한다. 별도 4셀 64가지에서는 출구·연결을 닫아 A를 가두는 포함 극소 조합과 크기 최소 조합을 구별한다. 실제 합류 우선권·파동·차체·고정 회전과 같다고 가정할 수 없다.
- **반환** — 각 시도마다 검토 가능한 요약 `context.json`을 작성하고 원격 커밋 이후 로컬 외부 보관소에 `project_id, native_id, attempt, commit, issue, parent_roots, evidence_sha256, falsified, next, limitations, sync_state`를 포함한 발행 대기 기록을 둔다. native_id에는 `metroflow/q17/R08`처럼 세대를 넣는다. 기존 인증된 프로젝트 전용 수신 경로와 권한이 확인된 경우에만 해당 형식으로 등록하고, 동일 지문과 수신 영수증을 재조회한 경우에만 ACK로 표시한다. 기존 읽기 전용 인터페이스에는 쓰지 않는다. 수신 경로가 없으면 `PENDING_NO_WRITER`로 보존하고 다음 노드에서 같은 키로 대조한다. 사이트 전체 ingest·다른 과제의 타이머·포트폴리오 실행으로 우회하지 않는다.
- **경계** — 포트폴리오 갱신, 실험 완료, 독립 채택, MetroFlow 발행 권한은 각각 다른 상태다. 외부 보조 실험의 HOLD는 유지한다. 실제 Q17 증거·권한에 걸린 HOLD는 해소 전까지 그 산출물의 승인을 막는다. 동기화 장애는 영향 없는 계산을 막지 않는다. 최종 보고서에 미전달을 표시한다.

## 노드별 조회

[context.sh](context.sh)는 서비스 전송·파일 분리 전용이다. 저장소 밖에 새 경로를 지정한다. 실행 전에 해당 경로와 설치된 CLI를 확인한다.

```bash
set -euo pipefail
D=docs/qim/q17_release_20261228
NODE=R08
private=$(mktemp -d)
bash "$D/context.sh" "$NODE" "$private/survey"
(cd "$private/survey" && sha256sum -c transport.sha256)
```

1. [QUERIES.tsv](QUERIES.tsv)의 노드별 기본·반증 검색어를 각각 `wiki_search`와 `wiki_context_pack`에 넣는다. `cosmo-wiki-mcp`에서 `wiki_status` 지문과 문서 수를 읽는다. 기본 검색은 BM25, k=8이다. 원본 경로와 내부 내용은 비공개로 보존한다. 모델 추론·임베딩 예열을 시작하지 않는다.
2. 세 portfolio 응답의 stale, science_health.stale·reasons·source_verified, snapshot·ledger.head·science_health.run과 p32의 record_sha256를 대조한다. 서비스가 바뀌면 status와 list에서 ID를 다시 식별한다. 동시 갱신 불일치 시 한 번 더 동일 시점 자료를 얻고, 계속 다르면 현재 결과로 승계하지 않는다. 조회 성공은 독립 채택이 아니다. `cosmo-lab handoff p32`는 확인한 인터페이스에 없는 호출이다.
3. 각 조회를 출처 계보별로 중복 제거하고 해당 노드의 핵심 가정을 바꿀 수 있는 문헌과 반례를 우선 읽는다. 검색어가 빈약하면 동의어·저자·인용 문헌·반대 조건으로 재검색하고 `cosmo-lab papers search "검색어"`와 원전에서 보완한다. 문헌 미발견을 반증으로 취급하지 않는다. 실험 묶음이 바뀌거나 같은 실패가 반복되면 추가 검색어를 남긴다.
4. `context.json`에는 node, attempt, source_snapshot, freshness, scope, wiki_queries, source_ids, locator, claim, counterclaim, test_changed, result, adoption, rein_generation, sync_state를 둔다. 공개할 수 없는 값은 자료를 복원할 수 있는 비공개 대응표의 식별자로 대체한다. 영향 없음·관측 실패·기각도 기록한다. 빈 요약을 자동 생성하지 않는다.

## REIN 2.5.0 출력별 상태 관리

별도의 `metroflow_q17_v156` 장부를 사용한다. 워크스테이션에서 확인한 인터페이스는 `$HOME/.local/share/rein/2.5.0/scripts/rein.py`다. 전역 설치 폴더나 새 버전을 추정하지 말고 시점별로 설치 버전·계약을 확인한다. 아래 명령은 외부 장부의 입력 형식만 시험한다. 자체 Rust 검사기 `Q`는 [README](README.md)에서 만든다.

```bash
rein="$HOME/.local/share/rein/2.5.0/scripts/rein.py"
"$Q" rein > "$private/start.json"
python3 -I -B "$rein" < "$private/start.json" > "$private/dry.json"
jq -e '.ok and .simulation and (.persisted==false) and (.state.ready==["B00"]) and ((.state.graph|length)==30)' "$private/dry.json"
```

- **신규와 재개** — 외부 장부의 `op=resume`, `project=metroflow_q17_v156`으로 조회한다. no such ledger를 정확히 확인한 경우에만 `start.json`의 events[0]을 `op=add, project=metroflow_q17_v156, expect=0, event=…`로 한 번 기록한다. 기존 head·rev·intent·출력·DAG SHA가 다르면 무조건 새로 만들지 말고 계보를 점검한다. 모든 추가는 직전 rev를 expect에 넣는다. 성공 후 resume으로 대조한다. 현재 노드가 Q17과 REIN에서 모두 ready이고 관련 보류가 없는지 확인한다.
- **실행** — 각 주요 가설에 hypothesis의 prediction·falsifier·experiment를 채운다. `begin(output,run,author)`로 실제 실행을 예약한다. 생성한 결과의 고정 지문으로 `complete(output,run,artifact)`를 기록한다. 이때 상태는 candidate다. 다른 검토자가 별도 실행으로 확인한 경우에만 `validation(output,run,artifact,reviewer,check_run,evidence,verdict,scope)`를 기록한다. scope는 처음 등록한 제목과 정확히 같아야 한다. 별도 결과·실행 ID를 재사용하지 않는다. 한 사람이 이름을 바꿔 독립성을 꾸미지 않는다.
- **순환 방지** — REIN에 기록하는 artifact는 사전 작성한 노드 결과 묶음의 해시다. 현재 validation이나 Git 커밋을 자신의 입력으로 넣지 않는다. 검토 증거는 그 결과 묶음 밖에 둔다. 종합 보고서에는 이전 head와 해시를 넣고, Git 및 REIN의 최종 대응은 외부 영수증에 기록한다. 후보가 refuted·inconclusive이면 retry, 실행 중 중단은 cancel, 기존 통과의 원자료 변경은 artifact_delta를 사용해 자손을 재검토한다. Q17의 REOPEN과 이유를 맞춘다.
- **어디서 질문할지** — 연구 목적·합법 개입의 물리적 의미·허용 정책 범위 자체가 갈리고 증거로 선택할 수 없을 때만 HIC를 쓴다. 수치·입력·권한·구현 오류는 먼저 직접 고친다. 연구자의 실제 결정만 human_insight에 쓴다. 일반 노드는 자동 진행한다. 같은 실패에 같은 지시를 되풀이하지 말고 구별되는 관측 또는 구현 변경을 남긴다.
- **복구** — REIN 서비스·계약 장애 시 장부에 미반영된 이벤트와 선행 지문을 별도 저장한다. Q17 원증거와 보류 상태를 보존하며 무관한 작업을 진행한다. 재개 전 이미 적용된 이벤트와 비교한다. 어댑터를 임의로 업그레이드하거나 기존 과제 장부를 교체하지 않는다.
