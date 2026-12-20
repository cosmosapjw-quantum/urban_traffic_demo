# MetroFlow Q14 · v1.5.3 수렴 및 배포 계획

2026-12-20 KST. 이 브랜치는 **실행 전 계획**이다. v1.5.2의 과학적 수용 기록, main, 태그, 제품 승인 상태를 변경하지 않는다. 목표는 두 경로 API의 오류를 해결하고 실제 혼용차로의 진행성과 24시간 공간 관측을 복원한 뒤 원격 배포본을 새 위치에서 다시 검증하는 것이다.

- [바로 실행할 인계문](HANDOFF_KO.md) · [30개 노드의 연구 질문·구현·반증 기준](NODES_KO.md)
- [선행 관계](DAG.tsv) · [Rust 검사기](check.rs) · [실패 재현 시험](metroflow_q13_audit.rs) · [교착 순환](cycle.tsv)
- 정본은 저장소의 [PLAN.json](../PLAN.json)과 [RESEARCH_SSOT_KO.md](../RESEARCH_SSOT_KO.md)다. 이 계획은 후속 연구의 작업 순서이며 PLAN의 승격은 V03에서 실제 증거로 처리한다.

## 기준과 새 수용 조건

| 항목 | v1.5.2 관측 | v1.5.3에서 필요한 증거 |
|---|---|---|
| 그래프 갱신 | 공개 closures를 비우면 62초 경로가 있어도 Exact 103초 | 컴파일 객체 직접 변경 불가, 공식 갱신은 Exact 62초, 교차 세대 검사 |
| 폐쇄 경계 | 하나의 경로에 기존 60초, 정본 160초 | 두 공개 경로와 독립 계산의 비용 비트 일치, 160초. 원래 54초 반례도 보존 |
| 혼용 폐쇄 | 교착 11,102대, 진입 대기 16,927대, 대중교통 4,813/30,020 | 동일 공급·수요의 실제 혼용차로에서 양 격자 모두 확정 교착 0, 배출·대기·서비스·기아 검증 |
| 종료 관측 | 95개, 최종 digest에 셀 없음 | 연속 실행 두 화면마다 96개, 마지막 86,400초의 실제 상태, 독립 재구성 및 UI 검증 |
| 복원 | 이전 ZIP만으로는 docs/v1/PLAN.json 누락 | 복구에 필요한 Git 객체·자료를 명시하고 격리 복원 후 승인 재현 |

### 기준 식별자

- [공식 v1.5.2](https://github.com/cosmosapjw-quantum/urban_traffic_demo/releases/tag/v1.5.2) 배포 커밋 `811cdae3f2084e044aea8110673efd529a2d2de2`, 트리 `ac0cb38658e8dcfb572ec09b43ec7c9783de51b2`. Q13의 `13999708868fa20f42657e2198fa912834e9a4ac`도 같은 트리다.
- [P01·P02 증거 커밋](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/0ba376ae77c6e5958e31b689af9c9013567cd660)은 별도 브랜치다. `results/q13_route_certification` 아래 C06/1 정책, C08/1 성능, C09/1 행렬·결합·원자료 해시, V01/3·V02/3·V03/1을 우선 확인한다.
- 12월 20일 독립 감사에서 기존 51건 통과와 추가 2건 실패를 확인했다. 동봉한 원본 시험 SHA-256은 `fd244b289ca72d18fa085926acc53618de1f444b30403580b29d063152df04cb`다. 도시의 저장 경로 801,164건에서는 두 API 비용이 같았다. 변경한 그래프의 반례를 기존 도시 실험 실패로 확대하지 않는다.

## 실행 관계

`DAG.tsv`가 개별 선행 관계의 정본이다. 아래는 묶음별 개요다. 반증과 수정은 시도 번호를 늘려 처리하며 그래프에 되돌아가는 간선을 추가하지 않는다.

```mermaid
flowchart TD
 B[B00 기준선] --> A[B01 경로]
 B --> L[B02 교착]
 B --> F[B03 관측]
 A --> RA[R01~R03 인증]
 L --> RL[R04~R06 진행성]
 F --> RF[R07~R08 공간]
 RA --> T[R09~R10 계약]
 RL --> T
 RF --> T
 T --> D[C01 버전 분리]
 D --> G[C02 그래프]
 D --> O[C03 폐쇄]
 G --> X[C04 경로 검산]
 O --> X
 D --> M[C05~C06 혼용차로]
 D --> S[C07 종료 관측]
 M --> K[C08 반증 실험]
 S --> K
 X --> J[C09~C10 제품 통합]
 K --> J
 J --> V[V01~V03 감사]
 V --> P[P01~P03 배포와 복구]
```

## 교착 원자료의 읽는 법

작업 위치에서 `W=/mnt/extdrive/metroflow_q13_route_certification_20261215/work/C09/1`을 확인한다. 이동된 경우 같은 해시의 자료를 사용한다. 다음 명령은 저장된 JSON의 해당 열을 추출한다. 순환의 길이·방향·불충분한 공간 여부는 Rust 검사기가 확인한다.

```bash
set -euo pipefail
D=docs/qim/q14_release_20261220
W=/mnt/extdrive/metroflow_q13_route_certification_20261215/work/C09/1
R=$PWD/results/q13_route_certification/C09/1
(cd "$W" && grep -E 'mixed_closure/(coarse|fine)/day[.]locks[.]json$' "$R/raw.sha256" | sha256sum --strict -c -)
for grid in coarse fine; do
    f="$W/matrix/service/runs/mixed_closure/$grid/day.locks.json"
    jq -r '.cycles[0].edges[] | [.from,.to,.required_m,.available_integer_m,.target_return_queue_empty] | @tsv' "$f" | cmp - <(tail -n +2 "$D/cycle.tsv")
    jq '[.samples[133],.samples[134],.samples[-1]]' "$f"
done
```

두 실행 모두 마지막 폐쇄 종료는 36,000초, 첫 양성 표본은 40,500초다. 40,200초의 미검출은 그 시점의 진행성 보장이 아니다. 가용 공간 10m에는 12m 차량이 들어가지 못한다. 길이 조건과 반환 대기열만 담은 이 표로 영구 교착이나 원인을 증명하지 않는다. C05에서 실제 시계와 선두 갱신을 재생해야 한다.

## 공통 판정과 실행 예산

1. 계산, 입력 정규화, 스케줄링, 물리 전진, 통계, 독립 경로·원장 검산과 판정은 Rust다. Python은 입력 UI·시각화·표시·프런트엔드 시험에 한정한다. 셸은 빌드·Git·파일 이동·로그와 검증 명령 호출에만 사용한다. Lean은 형식 증명에 한정한다. 진단용 Python 계산을 Rust 시험 문자열 안에 숨기지 않는다.
2. 역사적 v1.5.2는 소스와 원본 바이너리를 묶어 검증한다. 이전 `q10_gate.rs`·`metroflow-q10-city-traffic.rs`·`metroflow-q13-release-gate.rs`가 혼용 실패와 95프레임을 요구한다. `artifacts/q13_route_certification/candidate.sha256`도 수정할 파일을 고정한다. 기존 증거를 재기록하면 안 된다. 신규 실제 경로에서 교착과 누락을 성공 조건으로 요구하지 않는지 호출자까지 검사한다.
3. 동결 QIM-KW 행렬은 River weekday 17, Coastal weekend 41, Valley weekday 7이다. 모집단 100,000, 86,400초, 5초 기준 각 3회 독립 프로세스, 실행별 wall ≤7,200초, 최대 RSS·주소공간 각각 ≤8 GiB. 28,800초 새 프로세스 재시작, 10/5/2.5초 격자, River·Valley 8시간, Coastal 개정 12시간을 유지한다. 평균 허용오차 max(1초, 미세 격자 평균의 2%), 누적 완료곡선 최대차는 기준 당일 차량 수요의 2%다. 최초 Coastal 8시간 실패는 역사적 기록으로 보존한다.
4. 교통 격자 서비스, 제품 결합과 위 3도시 수용 시험은 각각 별도다. 폐쇄 2격자·5조건의 성공 기준은 R06·C08을 따른다. 30,020명 분모의 정수 판정은 완료 × 1,000 ≥ 985 × 분모, stranded × 1,000 ≤ 5 × 분모로 시행한다. 명시적 신규 혼용 목표이며 과거 ACK로 대체하지 않는다. 진입 보류 각 건에 사유와 해결 시점을 남기고 물리적으로 가능한 차례를 무기한 넘기는 사례를 찾는다. 종료 잔여는 이동 중·대기·교착으로 구분한다. 원래 물리 종료 시점 통계와 분리한 배출 진단에는 공급·차량·승객과 기존 대기 요청을 보존한다.
5. Q13 성능 전용 ABBAAB와 최종 6P는 양 격자에서 같은 모델과 입력, 유휴비율 ≥0.75의 유효 표본으로 분석한다. 후보 슬롯 wall <600초 및 RSS <4 GiB 기준과 제품의 7,200초·8 GiB를 혼동하지 않는다. 물리 개입 전후 속도와 동일 물리에서의 구현 가속을 따로 보고한다.
6. 독립 반복과 재시작은 상태 해시·통행 표·보존 잔차·전용행 격리·서비스 분모를 비교한다. 변경된 물리에는 새로운 참조값을 둔다. 시간·자원 한도를 넘으면 미완료로 기록한다. 종료 검열된 실제 완료 비용의 상한은 +∞다. 외향 28,613·첨두 8,433은 과거 코호트 기준이며 재계산 때 ID 정렬·분모·출발지와 목적지 변경을 확인한다. 통행 쌍을 독립 인구수로 세지 않는다.

## 재개·반증·증거 기록

저장소 루트에서 실행한다. 소스를 편집하면 다시 컴파일한다.

```bash
D=docs/qim/q14_release_20261220
U=$(mktemp -d)
rustc --edition 2021 -Dwarnings --test "$D/check.rs" -o "$U/tests"
"$U/tests"
rustc --edition 2021 -Dwarnings "$D/check.rs" -o "$U/q14"
"$U/q14" check
"$U/q14" status
"$U/q14" impact C06
```

- 검사기는 계획 구조, 12개 간선의 연결·길이 부족, 순차적인 시도 번호, 보고서 해시, 선행 PASS와 재개 범위를 확인한다. 계획만 있는 브랜치에서는 `recorded=0/30 ready=B00`이 정상이다. 실제 시험·Git 게시·과학적 타당성·배포 성공은 이 프로그램이 인증하지 않는다.
- 실행 브랜치에서 `results/q14_release/<ID>/<시도 번호>/report.md`를 생성한다. 첫 줄은 `# B00 1 PASS` 형식이고 본문은 [양식](REPORT_TEMPLATE.md)을 사용한다. `results/q14_release/events.tsv`에 헤더 없이 `ID<TAB>시도번호<TAB>상태<TAB>보고서 SHA-256`을 한 줄씩 추가한다. 같은 ID는 1부터 연속 증가한다. 중복 기록과 과거 보고서 편집을 금지한다. 상태는 PASS·FAIL·BLOCKED·REOPEN 중 하나다. PASS는 노드 고유 조건과 필수 검사가 모두 충족될 때만 사용한다.
- 예시 명령은 실측 보고서를 완성한 뒤 한 번만 실행한다. 각 시도의 근거 파일을 함께 커밋한다. 예기치 않게 중단됐으면 마지막 커밋과 작업 중인 파일·원격 SHA를 먼저 대조한다.

```bash
R=results/q14_release
id=B00
attempt=1
state=PASS
report="$R/$id/$attempt/report.md"
test "$(head -1 "$report")" = "# $id $attempt $state" || exit 1
digest=$(sha256sum "$report" | cut -d' ' -f1) || exit 1
printf '%s\t%s\t%s\t%s\n' "$id" "$attempt" "$state" "$digest" >> "$R/events.tsv"
"$U/q14" status || exit 1
```

- 한 명이 통합 브랜치에서 events.tsv를 순차 기록한다. 병렬 검토자는 상충하지 않는 파일만 맡는다. 각 보고서는 **시험 대상**의 커밋과 변경분 또는 입력 파일의 SHA-256을 담는다. 보고서를 담은 커밋은 생성 후 push하고 SHA와 원격 일치 결과를 다음 보고서 또는 별도의 게시 로그에 남긴다. 자신의 커밋 SHA를 파일 안에서 참조하는 순환을 만들지 않는다. 증거 파일에는 비밀값·개인 경로·대용량 빌드 산출물을 넣지 않는다.
- 시작과 재개 때 보고서에 결속된 명령·파일·도구·상위 증거·현재 코드의 적용성을 재검증한다. 검사기는 변경된 제품 파일을 자동 탐지하지 않는다. 인과적으로 무효화된 최초 노드에 REOPEN을 추가한다. 노드를 다시 기록하면 이전 성공과 모든 후손이 해제된다. 새 PASS로 후손이 자동 복구되지 않는다. `impact`의 결과에 정적·동적 소비자를 추가한다. 예를 들어 C06 재개 시 C08·C09·C10·V01–V03·P01–P03을 다시 확인한다. C04와 C07은 독립성이 유지될 때만 재사용한다.
- FAIL·BLOCKED도 선행이 충족되면 ready에 재표시된다. 마지막 상태·실제 의존 자원을 읽고 실행 가능한 노드를 고른다. 같은 원인으로 무한 재시도하지 않는다. 실패를 축소해 검사를 추가하고 원인을 수정한 다음 단위→영향 범위→통합→독립 감사를 반복한다. 같은 실패가 재발하면 가설과 수정 방법을 변경한다. 유일한 외부 권한·자료가 없거나 물리적 불가능성이 입증되면 독립 작업을 소진한 뒤 필요한 결정과 최소 증거를 남긴다. 매 노드 종료로 세션을 끊지 않는다.

## 배포와 복원

`V03` 이전에는 후보 상태다. 실제 제품 검증기는 과거 입력과 구별되는 Q14 승인·원시 증거를 검증해야 한다. C10까지의 검증 대상 파일 및 입력의 내용 해시를 고정하고 V01·V02 결과와 V03 승인 파일을 외부 릴리스 매니페스트에도 결속한다. 승인 파일이 자기 자신이나 아직 생성되지 않은 게시 SHA를 요구하지 않게 한다. 최종 제품 트리의 재검사 로그와 P01–P03은 별도 게시 브랜치로 분리한다.

- `.github/workflows/product-ci.yml`의 PR·main 실제 실행과 필수 `ci gate`를 확인한다. 연구 브랜치에 push만 해서는 CI 성공이 아니다. 깨끗한 소스에서 `git research cargo test --release --workspace --locked --offline --no-fail-fast`, `git research cargo test --release --locked --offline -p metroflow-rust --features native-cli --lib atlas_fabric_prod`, 기존 Lean 3개 및 신규 정리·axiom 검사, Python 3.12 프런트엔드 시험을 실행한다. 캐시 미충족은 lock을 보존해 준비한다.
- 승인된 범위에서만 병합·정식 발행한다. 보호 규칙이나 미승인 권한을 우회하지 않는다. P01부터 실제 배포 대상 SHA를 기반으로 `research/metroflow-q14-publication-evidence`에서 기록한다. 병합 승인 대기 등으로 main에 기록할 수 없는 경우 별도 증거 브랜치에 시도 기록을 먼저 보존하고 승인된 최종 트리에 대한 부모 관계를 기록한다. 이후 새로 시작할 때 이 브랜치의 events와 실제 릴리스 상태도 확인한다.
- 배포 산출물은 Linux x86_64 CLI 묶음, Python frontend 및 Rust 확장·예제 묶음, `installed.sha256`, `Q14_RELEASE_MANIFEST.json`, `RELEASE_NOTES_v1.5.3_KO.md`, `SHA256SUMS`다. 최상위 체크섬은 자기 자신을 제외한 5개를 포함한다. 각 목록의 중복·경로 누락·추가 파일을 검사한다. 태그 소스와 최종 커밋을 독립 비교한다.
- 설치 검증은 빈 HOME·새 venv·캐시 비활성·기존 PATH/모듈 배제 상태에서 시행한다. v1.5.3 바이너리로 `metroflow plan validate --root "$SOURCE"` 및 새 `metroflow-q14-release-gate --root "$SOURCE" --require-approved`를 실행한다. 이 두 번째 명령은 구현 목표다. 소스에서 회귀시험을 실행하고 패키지의 예제·시계·96프레임과 배포된 CLI가 실제로 연결되는지 검증한다.
- 백업은 현재 저장공간 지침을 우선한다. 작은 노드 증거·커밋·원격 확인과 갱신한 백업 목록을 매 단계 남긴다. 독립 백업 대상은 가능하면 Debian을 사용한다. 복원에 필요한 실제 소스 트리·증거·잠금 파일·원자료와 위치·해시를 보존하고, Git 의존 복구면 정확한 객체를 확보할 방법과 실제 시험을 남긴다. 부분 ZIP을 독립 복원본으로 표시하지 않는다. 복원 전에 유일한 자료나 이전 검증본을 지우지 않는다.
- 최종 `RELEASED_VERIFIED`는 대상 태그·CI·정식 공개·자산·격리 재설치·복구·원격 게시가 모두 입증된 상태다. RC만 확보되면 `RC_VERIFIED`, 발행 후 검증이 남으면 `RELEASED_UNVERIFIED`로 표시한다. 각 단계의 BLOCKED 사유는 별도로 유지한다.
