# MetroFlow Q15 · v1.5.3 독립 감사 후속 계획

2026-12-22 개정판은 v1.5.3의 반례 6건과 미커밋 도구의 동작 결함 6건 및 계산 경계 위반 1건을 다룬다. 교통 정책의 적용 범위와 배포 복구성을 검증하기 위한 실행 지침이다. 대상은 **v1.5.4**다. 아직 후보 승인이나 제품 변경은 없다. 정본은 [PLAN.json](../PLAN.json), [RESEARCH_SSOT_KO.md](../RESEARCH_SSOT_KO.md)와 루트 [AGENTS.md](../../../AGENTS.md)다. 새 실행의 자체 증거를 요구한다.

[로컬 인계문](HANDOFF_KO.md) · [의존성 표](DAG.tsv) · [노드별 연구계획](NODES_KO.md) · [판정 기준](ACCEPTANCE_KO.md) · [추가 감사 계약](REPLAY_AUDIT_KO.md) · [항목별 담당 노드](ISSUES.tsv) · [보고서 양식](REPORT_TEMPLATE.md) · [원본 Rust 반례](q14_review.rs)

## 기준 식별자

|항목|고정값|
|---|---|
|v1.5.3 주석 태그 객체|`c9f4fdc547b71debcb2bc816f98934c6badc46c4`|
|태그 대상과 최초 계획의 부모|`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`|
|v1.5.3 트리|`26e99f478da537906d4002ec7193297e6f8b108d`|
|최초 Q15 계획 commit|`402003ec7bdb7035cf1c7c693a64461daadd16e3`|
|Q14 게시 증거 전용 commit|`4c43bb29f49776b022ca79205ff4661e2ab09c6a`|
|v1.5.3 PLAN.json SHA-256|`d29205d21650dbe771c45129b5a47d249270a30142c68a8a1f3f0445e79776d4`|
|q14_review.rs SHA-256|`347ed88029332b51960b5dae9e99a37f123b95ed109d67d2e9fe8368d267507f`|

과거 [최초 전이](../../../results/q14_release/C05/1/first-transition.json), [서비스](../../../results/q14_release/C08/2/service.tsv), [정책 비교](../../../results/q14_release/C09/1/policy.json), [게시 자료](https://github.com/cosmosapjw-quantum/urban_traffic_demo/tree/4c43bb29f49776b022ca79205ff4661e2ab09c6a/results/q14_release)를 대조한다. 이 계획의 원본 파일은 계획 브랜치에서 고정한다. Q14 게시 자료를 제품 트리에 합치지 않는다.

## 의존성과 반복

```mermaid
flowchart TD
  B00["B00 출발점"] --> B01["B01 경로 반례"]
  B00 --> B02["B02 교착과 서비스"]
  B00 --> B03["B03 공간·재생·복원"]
  B01 --> R01["R01 수치"]
  B01 --> R02["R02 동일성"]
  R01 --> R03["R03 인증"]
  R02 --> R03
  B02 --> R04["R04 봉쇄"] --> R05["R05 대기"] --> R06["R06 재탐색"]
  B03 --> R07["R07 공간 투영"]
  R02 --> R08["R08 재사용과 복구"]
  R07 --> R08
  R03 --> R09["R09 비용"]
  R06 --> R09
  R07 --> R09
  R08 --> R09
  R09 --> R10["R10 사전등록"] --> C01["C01 후보 분리"]
  C01 --> C02["C02 유한 연산"]
  C01 --> C03["C03 Rust 원장·재시작"]
  C02 --> C04["C04 독립 검산"]
  C03 --> C04
  C03 --> C05["C05 사건 추적"] --> C06["C06 서비스"]
  C03 --> C07["C07 공간과 출력"]
  C04 --> C08["C08 정책 검증"]
  C06 --> C08
  C07 --> C08
  C08 --> C09["C09 도시 통합"] --> C10["C10 비용과 승인 검사"]
  C10 --> V01["V01 패키지"] --> V02["V02 적대 감사"] --> V03["V03 승인"]
  V03 --> P01["P01 병합"] --> P02["P02 발행"] --> P03["P03 재설치와 복원"]
```

DAG는 순방향 선행 조건만 나타낸다. 실패는 장부의 새 시도로 처리한다. 4개 기준선, 이론 10개, 구현 10개, 검증 3개, 게시 3개로 모두 30개다. 같은 부모에서 독립적으로 준비된 노드는 병행할 수 있다. 제품 계산 변경은 R10 이후에 한다.

|발견 내용|기본 복귀점|후속 검증|
|---|---|---|
|수치 오인증 / 원 질의나 경로 재생 불일치|R01·R02 가정 또는 C02·C03 구현|C04와 C08 이후|
|교착 귀속·관측 창 누락 / 대기 전가|R04·R05 또는 C05·C06|두 격자, C08 이후|
|마지막 프레임, 원장, 화면 오류|R07 또는 C07|공간 원자료와 C08 이후|
|재탐색 악화·과거 궤적 잘못 재사용|R06 또는 C08·C09|해당 정책 전부와 도시 통합|
|요약·필수 원자료·재개 시각·Python 계산 유입|R07·R08 또는 C03|C04·C05·C07 세 경로와 후속 통합|
|통행표·화면 출력 누락|R07 또는 C07|C08부터 설치본까지|
|번들 링크·모드 손실|R08 또는 C10|V01 복원부터 게시 후 검증까지|
|경계 위반·패키지·승인·복구 오류|가장 이른 원인인 C01·C10·V01 또는 게시 노드|새 후보의 독립 감사와 복원|

1. 각 시도에서 최소 재현과 정상 대조를 남긴다. 실패한 시도와 원인은 수정 전 보존한다. `impact ID`로 무효화 범위를 구하고 상류 원인을 REOPEN한다. 표에 없는 소비자도 실제 파일 의존성이 바뀌면 다시 연다.
2. 작은 수정 뒤 원 반례와 새로운 독립 변이를 실행한다. 기대한 진단으로 거부된 경우만 음성 시험 성공이다. 재통과한 부모의 이전 자손은 자동으로 살아나지 않는다. `status`가 준비한 노드의 증거를 갱신한다.
3. 같은 실패가 반복되면 입력·가정·모델·수치·코드·실행 환경을 분리할 수 있는 새 실험을 먼저 한다. 이유 없이 같은 전체 실험을 반복하거나 기준을 약화하지 않는다. 복구할 수 없는 외부 조건은 BLOCKED로 기록하고 독립 작업은 계속한다.
4. V02에서 열린 결함이 있으면 동일 절차로 돌아간다. V03 직후 제품 트리를 고정한다. P01–P03은 실제 원격 증거가 있어야 닫힌다. 장부 30/30에 최종 외부 복구 검증까지 더해야 완료다.

## Rust 도구

프로젝트 루트에서 다음을 실행한다. `check.rs`는 DAG·노드 제목·과거 12간선 표와 장부의 순서·시도·보고서 해시를 검사한다. 추가 감사 7개 항목의 담당 경로와 해당 PASS 시도의 `audit.tsv` 및 근거 파일 해시도 확인한다. `trace_plan.rs`는 기록된 창의 산술과 길이 조건만 검산한다. 둘 다 제품의 과학적 승인이나 사건의 실제 재생 여부를 결정하지 않는다.

```bash
set -euo pipefail
D=docs/qim/q15_release_20261221
T=$(mktemp -d)
for n in check trace_plan; do
  rustc --edition 2021 -Dwarnings --test "$D/$n.rs" -o "$T/$n.tests"
  "$T/$n.tests"
  rustc --edition 2021 -Dwarnings "$D/$n.rs" -o "$T/$n"
done
"$T/check" check
"$T/check" status
"$T/check" impact C03
"$T/check" required B03
"$T/check" required C07
"$T/trace_plan"
```

빈 장부의 정상 출력은 `recorded=0/30 ready=B00 release_verified_by_tool=false`다. 검사기는 실행 브랜치의 루트에서 호출한다. 장부가 있는 경우 브랜치를 바꾸기 전에 해당 시도의 로그와 원본도 검증한다.

## 이전 버전의 반례 재현

`PLAN_DIR`을 위 계획 폴더의 절대경로, `RED_ROOT`를 v1.5.3의 격리된 원본 경로로 설정한다. 아래 명령은 확인한 원본 경로에서만 실행한다. 기존 작업 위치에 테스트 파일을 덮어쓰지 않는다.

```bash
set -euo pipefail
: "${RED_ROOT:?}" "${PLAN_DIR:?}"
cd "$RED_ROOT"
test "$(git rev-parse HEAD)" = aa040e1f1f1ed56d0d20d559c25b12f7802604a8
test -z "$(git status --porcelain)"
test ! -e crates/metroflow-control/tests/q14_review.rs
cp "$PLAN_DIR/q14_review.rs" crates/metroflow-control/tests/
for mode in debug release; do
  flags=()
  if [ "$mode" = release ]; then flags=(--release); fi
  rc=0
  git research cargo test --locked --offline "${flags[@]}" -p metroflow-control \
    --test q14_review -- --nocapture --test-threads=1 || rc=$?
  printf '%s exit=%s\n' "$mode" "$rc"
done
```

두 프로필의 이전 관측은 각각 종료 101, 1 통과와 6 실패다. 실패명과 출력값이 [판정 기준](ACCEPTANCE_KO.md)에 대응하는지 확인한다. 이 결과는 이전 버전 재현의 근거다. 수정 후에는 새 작업 브랜치에서 전체 회귀를 실행한다.

## 장부와 증거

- `check required ID`가 출력한 항목은 [추가 감사 계약의 검증 기록](REPLAY_AUDIT_KO.md#검증-기록)에 따라 해당 PASS 보고서와 같은 폴더에 `audit.tsv` 및 작은 근거 파일로 남긴다. 보고서에 `Q15-AUDIT` 해시를 넣고 기존 events.tsv 형식을 보존한다. 이전 장부가 있다면 당시 계획 커밋에서 검증해 보존하고, 개정 계약에서 누락된 증거를 옛 시도에 덧붙이지 않는다. 이전 시도의 근거가 개정 기준에 부족하면 별도 기록으로 보존한 뒤 새 계약의 첫 미검증 선행 단계부터 진행한다.
- `results/q15_release/<ID>/<시도>/report.md`의 첫 줄을 `# B00 1 PASS` 형식으로 적고 [보고서 양식](REPORT_TEMPLATE.md)을 채운다. `results/q15_release/events.tsv`에는 헤더 없이 `ID<TAB>시도<TAB>상태<TAB>report.md의 소문자 SHA-256`을 추가한다. 시도는 ID별 1부터 연속이며 상태는 PASS, FAIL, BLOCKED, REOPEN이다. 기존 행과 보고서는 고치지 않는다.
- 보고서마다 활성 부모 ID·시도·해시, 입력·실행물·실제 출력 목록과 해시, 재현 명령 및 종료 상태를 결속한다. 대용량 원자료는 독립 저장소에 보존하고 복원할 수 있는 명세와 해시만 Git에 둔다. 실패와 대조군을 포함한다. 사용자 경로·접근 정보나 원시 개인 자료는 게시하지 않는다.
- 각 노드와 수정 시도마다 검증한 변경만 명시적으로 stage하고 일반 push한다. 로컬 HEAD와 원격 ref가 같은지 다시 읽는다. 현재 커밋 해시는 다음 영수증 또는 외부 ACK에 기록한다. 자기 자신을 포함하는 해시 체인을 만들지 않는다.
- 실행·정규화·측정·통계·승인·자료 검산은 Rust에서 수행한다. Python은 프런트엔드 입출력·화면과 그 시험에만 쓴다. Python 계산 호출, 런타임 대체 경로, Rust 문자열 속 Python 연산도 검사한다. 셸은 Git·빌드·파일 이동·표준 해시·실행 명령에만 사용하고 Lean은 증명에 쓴다.
