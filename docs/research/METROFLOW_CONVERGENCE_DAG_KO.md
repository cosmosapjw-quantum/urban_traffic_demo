# 도시 교통과 도시발전 모형의 수렴 연구계획

**첫 실험은 서비스 기준 시각과 사건 분할을 분리하는 것이다.** 고정 경로에서 인과적 진입을 유지하고 구간 시계, 사건 시계, 서비스 잔량의 기준 시각까지 유지하는 사건 시계를 비교한다. 기존 두 시계의 중간 조건 `clock=events`가 빠져 있다. 이어서 0.3125초 격자를 추가한다. 승객의 미완료 원인 분석은 시계 비교와 독립적으로 시작할 수 있다.

이 문서는 후속 실험을 위한 유한 계획이다. [주 계획 1.4.0](../qim/PLAN.json), [연구 정본](../qim/RESEARCH_SSOT_KO.md), [기존 후보 설계](../qim/q08_readiness_design_20261209/04_execution_dag_tdd_and_verification_contract.json)의 상태나 선행조건을 변경하지 않는다. [기계 판독용 노드와 의존성](../../results/q08_event_cost_20261212/convergence.json)은 아래 과제와 같은 내용을 담는다. 출발점은 `4d1aa4faa05908d3c9b355952f2829554db585da`이며 [이번 계산비용 연구](Q08_EVENT_COST_KO.md)의 실측은 해당 결과 파일에서 읽는다. 아래 노드의 실행 횟수는 **계획 상한**이다.

## 지금 확정된 범위

| 관측 범위 | 확인한 값 | 다음에 구분할 것 |
|---|---|---|
| [네 격자 실험](Q08_TRAFFIC_PHYSICS_KO.md) | 10, 5, 2.5, 1.25초의 인접 비교 15쌍 중 13쌍 통과. 대표도시의 8시간 10→5, 5→2.5초 실패 | 뒤의 미세 격자 결과로 이 두 실패를 대체하지 않는다. |
| [폐쇄 실험](Q08_QUEUE_DYNAMICS_KO.md) | 인구 100,000명, 방향별 도로 5,432개, `s65-197` 양방향 [07시, 10시) 폐쇄. 고정 경로·인과적 진입·서비스 기준 시각 유지 시 1.25초와 0.625초에서 승용차 57,226건, 화물차 448건, 버스 구간 6,210건 완료 | 288개 5분 재고, 24개 누적 이탈량, 세 평균은 동일하다. 격자 간 직렬화 상태와 개별 궤적의 일치는 별도 문제다. |
| [저장 길이 개입](../../results/q08_queue_research_20261212/storage/storage_trials.json) | 기존 고정 정책의 0.625초에서 1233번 또는 1281번 한 방향에 각각 1 m를 더해도 교착이 지속됐다. | 현재 막힌 한 이동을 허용하는 조건과 하루 전체 교착 예방의 차이를 찾는다. |
| [승객 장부](../../results/q08_queue_research_20261212/comparison.json) | 같은 폐쇄의 사건 기준 시계에서 30,020건 중 26,718건 완료, 접근 불가 2,440건, 남은 여정 소진 862건 | 이전 기본망의 867건과 구분한다. [지선 실험](../../results/q08_release_candidate_20261209/s2_transit_validation.json)의 30,020건 완주는 교량 정류장·지선·증편을 함께 바꾼 결과다. |
| [외부 자료 검증](../../results/q08_release_candidate_20261209/p3_verification.json) | 과거 자료 294개 검사 기록이 있다. 이와 별개로 Q04 원자료를 찾지 못한 환경에서는 전체 계획 검증이 실패한다. | 합성 실험의 재현성, 실측 타당성, 배포 가능성을 각각 평가한다. |

주 계획의 최초 수용 `FAILED`, 개정 범위 `VERIFIED_SCOPED`, `release_accepted=false`와 과거 exact 모형의 하루 0/9, 미세화 0/3을 유지한다. 위 13/15는 별도 네 격자 시험이다. [미결정 항목](../qim/q08_readiness_design_20261209/01_blocker_taxonomy_and_governance_gates.json)은 도시 형상(UGD-1), 교통물리 검증 범위(UGD-2), Q04 보관본 및 계획 이식(UGD-3), 배포 판정(UGD-4)이다. 어느 선택도 이 문서가 대행하지 않는다.

## 의존 관계

```mermaid
flowchart TD
  BASE["BASE · 기준 재현"] --> CLOCK["CLOCK · 시계 분리"]
  BASE --> TRIP["TRIP · 승객 원인"]
  BASE --> PERF["PERF · 반복 계측"]
  BASE --> PORT["PORT · 도시 입력"]
  BASE --> ARCHIVE["ARCHIVE · 원자료"]
  CLOCK --> GRID3["GRID3 · 세 격자"]
  CLOCK --> LOCK["LOCK · 교착 분기"]
  GRID3 --> ROUTE["ROUTE · 정보와 우회"]
  GRID3 --> SERVICE["SERVICE · 지선과 시간표"]
  TRIP --> SERVICE
  SERVICE --> LUTI["LUTI · 지연 개발"]
  ROUTE --> LUTI
  ROUTE --> VALIDATE["VALIDATE · 네 격자와 관측"]
  LOCK --> VALIDATE
  VALIDATE --> PROOF["PROOF · 정리 검증"]
  PROOF --> SHAPE["SHAPE · 도시 형태"]
  PORT --> SHAPE
  ARCHIVE --> PACKAGE["PACKAGE · 독립 재현"]
  SHAPE --> PACKAGE
  PERF --> PACKAGE
  PACKAGE --> SYNTH["SYNTH · 판정"]
  LUTI --> SYNTH
```

화살표는 선행 결과가 쓰이는 방향이다. P0부터 처리하며 독립 가지는 동시 실행할 수 있다. PLANNED는 제안된 실험, BLOCKED는 명시된 외부 입력이나 범위 결정이 필요한 작업이다. 선행 결과가 음성이어도 원인 분석과 최종 종합에는 그대로 사용한다. 수치가 성립해야 의미가 있는 후속 계산은 중단 사유를 기록한다. 미정과 미실행을 0 또는 통과로 변환하지 않는다. 아래의 `outputs`에 대응하는 파일은 새 작업 디렉터리의 노드별 하위 경로에 작성할 **예정 산출물**이다. 전제·반례와 실패 입력을 새 결과보다 먼저 보존한다.

## 모든 수송 실험에 적용하는 판정

- 단일 수송 실행은 86,400초까지 전진한다. 짧은 시험은 종료 시각을 명시한다. 프로세스당 7,200초, RSS와 주소 공간 각각 8 GiB가 상한이다. 설계 목표 600초·4 GiB는 별도다. 비교군별로 한 스레드를 기본으로 쓰며 다른 수는 재현성 대조에만 쓴다. 동시 실행 전 남은 RAM과 실행 중인 프로세스를 확인한다.
- 같은 입력과 같은 격자의 구현 대조는 28,800, 43,200, 64,800, 86,400초의 상태 해시, 관측과 장부를 비교한다. 시계·경로·서비스·격자가 다르면 시간별 누적 이탈, 완료 수와 미완료 사유, 평균, 재고, 교착 판정을 각각 기록한다. 같은 모델에서 계산 경로만 다를 때의 불일치는 구현 오류 후보로 취급한다.
- 격자 비교에는 `qim_acceptance::refinement`를 사용한다. 완료 승용차의 외출·귀가별 출발 예정에서 도착까지, 진입 요청에서 도로 이탈까지의 세 평균은 $|\mu_h-\mu_{h/2}|\le\max(1\,\mathrm{s},0.02\mu_{h/2})$를 만족해야 한다. 외출 평균은 필수이고, 나머지는 양쪽 표본이 모두 없을 때만 해당 없음으로 둔다. 각 평균에 완료 수도 붙인다.
- $S_h(k)$를 정시 $k$까지의 누적 최종 이탈 대수라 하면 $\max_k |S_h(k)-S_{h/2}(k)|/D_0\le 0.02$가 동시에 필요하다. 기존 간선 폐쇄의 동일 수요·공급 조건은 $D_0=63{,}884$를 유지한다. 기존 네 격자 시험은 해당 도시 5초의 하루 차량 요청량을 쓴다. 증편·인구 변경은 별도 입력이므로 각 실험 안에서 기준 격자의 분모를 고정하고, 실험 간에는 원시 분자와 분모를 함께 보고한다.
- 작업량 식에서 $V$는 경계 방문, $R$은 접두 재계산, $Z$는 둘째 정산 생략, $D$는 직접 전진, $N$은 실제 도로 구간 계산, $C$는 복사 횟수다. 재개 시에는 같은 구간의 차분끼리 대조한다.
- 연속시간 해에 대한 오차 차수나 평형의 존재를 세 격자만으로 추정하지 않는다. 동일한 순서로 인한 상쇄도 가능하다. 상태가 갈리는 최초 시각과 대기열, 완료 표본의 구성 변화, 자정 잔류 대수를 함께 검사한다.
- 계산·표본 준비·병렬 배치·계측·통계는 Rust로 수행한다. Python은 명령 전달과 화면 표시에 사용한다. 원인 구분은 입력 누락, 구현 불일치, 수치 민감성, 모형의 실제 교착, 자원 초과, 외부 결정 대기 순으로 증거를 붙인다. 여러 원인이 있으면 함께 기록한다.

## 기준 재현과 누락된 시계 대조군

다음은 저장소 최상위에서 시작하는 예시다. Rust 의존성이 캐시에 있어야 한다. `work`는 새 디렉터리이며 `events`는 엔진이 이미 인식하는 시계 설정이다. 이 명령은 중간 조건의 거친 격자 한 건을 실행한다. 전체 비교 기록 발급에는 아래 CLOCK의 실행기 확장이 필요하다.

```bash
set -euo pipefail
d="$PWD/results/q08_queue_research_20261212"
work=$(mktemp -d)
mkdir "$work/input"
(cd "$d" && sha256sum -c SHA256SUMS)
tar --zstd -xf "$d/replay-inputs.tar.zst" -C "$work/input"
(cd "$work/input" && sha256sum -c "$d/replay-inputs.sha256")
cargo test --offline --locked -p metroflow-control --test q08_event_baseline
cargo build --offline --locked --release -p metroflow-rust --bin metroflow-qim-run
src="$work/input/connected"
spec='kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=events'
unset METROFLOW_QIM_EVENT_FAST
METROFLOW_QIM_QUEUE_CERT="$work/events.locks.json" \
timeout --kill-after=5s 7200 prlimit --as=8589934592 -- \
  target/release/metroflow-qim-run --threads=1 \
  "$src/closure0.manifest.sparse.json" 86400 "$work/events.json" \
  28800,43200,64800,86400 "$spec;mm=$src/closure0.mm.json"
printf '%s\n' "$work"
```

## 노드별 연구계획

### BASE · 하루 재현과 입력 고정

**P0 · PLANNED · 선행 없음**

**같은 입력으로 이전 기준 상태와 최적화 결과를 다시 만들 수 있는가?** 압축 원본과 해제된 파일의 SHA-256을 모두 고정한다. 두 격자에서 정산 생략을 끈 실행과 켠 실행의 물리 장부를 대조한다. 기준 파일이 없을 때도 새 기준 실행을 먼저 기록한다.

위 기준 시험 후 metroflow-queue-run BINS INPUT OUT anchors를 서로 다른 새 경로에서 실행한다. 기준은 METROFLOW_QIM_EVENT_FAST를 해제하고 후보에만 1로 지정한다. 새로 계산한 두 anchors 하위 디렉터리는 metroflow-event-compare OLD_ANCHORS NEW_ANCHORS --fresh-control로 비교한다. 과거 원본 영수증을 대조군으로 쓸 때만 마지막 옵션을 뺀다.

- **입력과 구현** [PLAN.json](../../docs/qim/PLAN.json), [RESEARCH_SSOT_KO.md](../../docs/qim/RESEARCH_SSOT_KO.md), [replay-inputs.tar.zst](../../results/q08_queue_research_20261212/replay-inputs.tar.zst), [replay-inputs.sha256](../../results/q08_queue_research_20261212/replay-inputs.sha256), [comparison.json](../../results/q08_queue_research_20261212/comparison.json), [q08_event_baseline.rs](../../crates/metroflow-control/tests/q08_event_baseline.rs), [Q08_EVENT_COST_KO.md](../../docs/research/Q08_EVENT_COST_KO.md)
- **산출물** `BASE/identity.json`, `BASE/parity.json`
- **비용** 두 격자 × 두 구현 경로, 전일 최대 4회. 동일 바이너리와 입력의 검증된 기록은 재사용한다.
- **판정** 격자마다 네 시각의 기준 해시, 288개 재고, 모든 장부가 같고 N=3V+R−Z, C=V−D가 성립한다.
- **반증·실패** 최초 불일치 시각에서 구현 차이와 자료 누락을 분리한다. 빠른 경로를 끈 기준만 독립 대조에 쓴다.
- **종료** 기준 자체가 다르면 해당 입력의 파생 실행을 중단한다. 새로 계산한 결과를 역사적 기준에 덮어쓰지 않는다.

### CLOCK · 사건 분할과 서비스 시각을 분리

**P0 · PLANNED · 선행 BASE**

**교착이 사라지는 최초의 변화는 시간 구간의 분할인가, 서비스 잔량을 계산하는 기준 시각의 유지인가?** 같은 source=causal 조건에서 slab→events 차이와 events→anchors 차이를 차례로 구한다. 후자는 사건 분할 조건부 효과다. 서비스 기준만 고정한 구간 시계가 없으므로 두 요인의 상호작용은 식별되지 않는다.

Rust 실행기와 보고서 양쪽에 events 조건과 정규화된 실행식 검사를 추가한다. 1.25초와 0.625초에서 세 시계를 시험하고 각 조건의 최초 거절·대기·교착과 종료 재고를 기록한다. 생략 경로는 끈다.

- **입력과 구현** [v1_qim_engine.rs](../../crates/metroflow-rust/src/v1_qim_engine.rs), [v1_qim_road.rs](../../crates/metroflow-rust/src/v1_qim_road.rs), [metroflow-queue-run.rs](../../crates/metroflow-control/src/bin/metroflow-queue-run.rs), [metroflow-queue-report.rs](../../crates/metroflow-control/src/bin/metroflow-queue-report.rs), [comparison.json](../../results/q08_queue_research_20261212/comparison.json)
- **산출물** `CLOCK/clock_pairs.json`, `CLOCK/first_divergence.json`
- **비용** 세 시계 × 두 격자, 전일 최대 6회. 원자료를 재사용할 수 있으면 events 2회부터 시작한다.
- **판정** 세 조건 모두 보존되고 기존 양 끝 조건이 재현된다. events만으로도 양쪽 격자에서 도로와 진입 대기가 사라지고 평균·곡선 기준을 만족하면 이 사례의 분할 충분성을 지지한다.
- **반증·실패** events만 실패하고 anchors가 성공하면 기준 시각의 조건부 효과를 기록한다. 둘 다 실패하면 시각 설명을 보류한다.
- **종료** 한 조건이라도 실행법이 다르거나 장부가 깨지면 효과 귀속을 중단한다. 반례는 LOCK으로 보낸다.

### GRID3 · 폐쇄 간선의 세 번째 격자

**P0 · PLANNED · 선행 CLOCK**

**기존의 두 미세 격자 일치가 한 번 더 간격을 줄여도 지속되는가?** 목표 조건은 고정 경로·인과적 진입·anchors로 미리 정한다. 1.25, 0.625, 0.3125초에서 인접 두 쌍을 검사한다. 같은 분모의 전체 이탈과 동일 개체 외출 비용을 따로 비교한다.

Rust 입력 파생기에 0.3125초를 추가한다. step_s와 필수 식별자만 바꿔 보조 자료를 재결속하고 OD, 시간표, 도로, 폐쇄 창의 불변성을 검사한 뒤 실행한다.

- **입력과 구현** [metroflow-connected-control.rs](../../crates/metroflow-control/src/bin/metroflow-connected-control.rs), [probe.rs](../../crates/metroflow-control/src/qim_grid_run/probe.rs), [qim_acceptance.rs](../../crates/metroflow-control/src/qim_acceptance.rs), [anchors-fine.json](../../results/q08_queue_research_20261212/anchors-fine.json)
- **산출물** `GRID3/grid3.json`, `GRID3/matched_outward.csv`
- **비용** 추가 전일 1회. 276,480개 외부 구간에 내부 사건 수를 별도 합산한다.
- **판정** 두 인접 비교 모두 평균과 곡선 기준을 만족하고 63,884대 완료, 종료 재고 0, 보존 위반 0이다. 개별 외출 비용의 차이 분위수는 별도 보고한다.
- **반증·실패** 격자에 따라 갇힌 차량이 생기거나 평균·곡선이 벗어나면 수치 민감성으로 남긴다. 자원 한도 초과는 미판정이다.
- **종료** 세 격자 뒤 종료한다. 추가 격자로 실패를 덮지 않는다. 실패 시 이 조건을 LUTI의 검증된 기반으로 사용하지 않는다.

### LOCK · 최초 교착 분기와 지속 조건

**P0 · PLANNED · 선행 CLOCK**

**저장 길이를 늘려도 교착이 남은 원인을 첫 유출 거절에서 찾을 수 있는가?** 같은 차량의 준비·공간 반환·신호·경쟁·부채 시각 및 공간 부족량을 연결한다. 한 시점에 모든 다음 도로가 막힌 순환과, 미래 공간 반환이나 경로 변경까지 배제한 영구 교착을 구분한다.

Rust 관측기에 최초 차이가 난 이동과 직전 상태를 남기는 유한 버퍼를 추가한다. 기존 고정 정책의 0.625초 대조군과 1233번 및 1281번의 단독 +1 m 입력을 재현해 CLOCK의 사건 순서와 대조한다.

- **입력과 구현** [v1_queue_lock.rs](../../crates/metroflow-rust/src/v1_queue_lock.rs), [v1_qim_road.rs](../../crates/metroflow-rust/src/v1_qim_road.rs), [storage_trials.json](../../results/q08_queue_research_20261212/storage/storage_trials.json), [base-fine.json](../../results/q08_queue_research_20261212/base-fine.json)
- **산출물** `LOCK/blocked_moves.csv`, `LOCK/witness.json`
- **비용** 전일 3회. 각 관측 시 연결 성분 탐색은 차량의 다음 도로가 고정된 그래프에서 정점 수와 간선 수의 합에 선형이다.
- **판정** 기존 관측기의 재고와 일치하고, 선두 이동이 막히는 모든 간선과 예상 공간 반환량을 독립 계산으로 재현한다. 영구성은 자발적인 해소 경로가 없을 때만 인정한다.
- **반증·실패** 우회, 잠재적 빈 공간, 미해결 공동 유입원이 발견되면 일시 정체로만 기록한다. 최초 분기가 관측 전이면 시각 구간으로 보고한다.
- **종료** 원인 추적 뒤 같은 두 저장 길이 개입은 반복하지 않는다. 단조성 가정으로 전역 최적 저장량을 탐색하지 않는다.

### TRIP · 접근 불가와 나머지 여정 소진

**P0 · PLANNED · 선행 BASE**

**접근하지 못한 2,440건과 중도에 더 갈 수 없게 된 862건이 어떤 정류장과 시각에 대응하는가?** 요청별로 하나의 종료 상태를 부여한다. 도보망 시간은 초 단위 walk[3]과 기존 f32 순서를 사용한다. 탑승 거절은 여럿 발생할 수 있으므로 요청 단위의 최초 거절·마지막 운행·재탐색 실패를 별도 열로 둔다.

metroflow qim-converge diagnose-mm CITY MM RECEIPT --manifest MANIFEST로 도보 900초 조건을 대조한다. Rust에 양방향 요청 식별자와 종료 원인 추적을 추가해 두 격자를 결합한다.

- **입력과 구현** [v1_qim_mm.rs](../../crates/metroflow-rust/src/v1_qim_mm.rs), [qim_converge.rs](../../crates/metroflow-control/src/qim_converge.rs), [s2_transit_validation.json](../../results/q08_release_candidate_20261209/s2_transit_validation.json), [inputs.tar.zst](../../results/q08_release_candidate_20261209/s3/inputs.tar.zst), [comparison.json](../../results/q08_queue_research_20261212/comparison.json)
- **산출물** `TRIP/trip_causes.csv`, `TRIP/transit_balance.json`
- **비용** 격자당 전일 최대 1회. 여정별 누적 상태와 정류장별 집계만 유지한다.
- **판정** 30,020=26,718+2,440+862를 두 격자에서 각각 복원한다. 접근 불가는 외출 1,220건과 대응 귀가 1,220건이다. 미완료에 포함되는 중단 승객을 다시 더하지 않는다.
- **반증·실패** 식별 불가능한 요청은 별도 보존한다. 862건을 전부 정원 부족으로 분류하지 않는다.
- **종료** 보존 잔차 또는 과거 기준망의 867건과 혼입이 있으면 증편 효과의 추정을 중단한다.

### PERF · 실행비용과 재시작의 독립 대조

**P1 · PLANNED · 선행 BASE**

**연산 횟수와 복사 감소가 실제 실행시간·메모리 감소로 이어지고 재시작을 보존하는가?** 기준과 빠른 경로를 같은 빌드로 세 번씩 AB·BA·AB 순서로 교차한다. 벽시계, CPU, 최고 RSS, 복사 바이트, V·R·D·Z를 각각 기록한다. 독립 프로세스 처리량과 단일 실행 지연을 구분한다.

단일 실행을 격리하고 두 격자에 같은 배치 순서를 적용한다. 각 격자에서 43,200초 저장 후 새 프로세스에서 이어서 실행한다. 재개 시 활성화된 경로를 명시하고 구간별 작업량을 따로 기록한다.

- **입력과 구현** [Q08_EVENT_COST_KO.md](../../docs/research/Q08_EVENT_COST_KO.md), [v1_qim_snapshot.rs](../../crates/metroflow-rust/src/v1_qim_snapshot.rs), [metroflow-qim-run.rs](../../crates/metroflow-rust/src/bin/metroflow-qim-run.rs), [p2_fixed_route_clock_parity.json](../../results/q08_release_candidate_20261209/p2_fixed_route_clock_parity.json)
- **산출물** `PERF/timing.csv`, `PERF/resume.json`
- **비용** 최대 전일 12회와 반일 4회. 초기 두 실행의 자원·동치 점검 후 나머지를 실행한다.
- **판정** 같은 격자의 관측과 재개 상태가 일치하고 모든 상한을 지킨다. 각 격자에서 세 대응쌍의 시간 차 중앙값이 감소할 때만 그 조건의 단축을 보고한다.
- **반증·실패** 재개 불일치면 적용을 중단하고 직렬화 경계를 조사한다. 시간 차가 뒤집히면 모든 원시값과 부하를 남기고 일반적 가속 주장을 보류한다.
- **종료** 세 쌍으로 종료한다. 600초 설계 목표 미달은 별도 표시한다. 한도는 늘리지 않는다.

### PORT · 남은 원시 도시 자료 계산의 이관

**P1 · PLANNED · 선행 BASE**

**도시 입력 추출부터 도시별 교차 검증까지 Python 과학 계산 없이 재현 가능한가?** 활성 진입점에서 원시 추출·토지 이용 분류·교차 검증 소비자를 추적한다. 보존용 코드는 실행하지 않는다. 정수 키와 거부 목록은 정확 비교하고 부동소수점 통계는 기존 필드별 허용오차를 고정한다.

필요한 기능만 Rust로 옮긴다. 캐시 재사용과 신규 산출에서 같은 식별자를 검사한다. 자료가 있으면 외부 목록의 SHA를 검증하고 1·4 작업자 결과를 도시·시드 키로 결합한다.

- **입력과 구현** [osm_extract.py](../../tools/research/osm_extract.py), [osm_landuse.py](../../tools/research/osm_landuse.py), [metroflow-fabric-report.rs](../../crates/metroflow-rust/src/bin/metroflow-fabric-report.rs), [external_corpus_manifest.json](../../results/q08_release_candidate_20261209/external_corpus_manifest.json), [p3_verification.json](../../results/q08_release_candidate_20261209/p3_verification.json)
- **산출물** `PORT/backend_inventory.json`, `PORT/fold_parity.json`
- **비용** 과거 외부 파일 294개를 순차 해시한다. 최대 109개 도시 × 2개 시드. 최대 동시 작업자 4개에 필요한 메모리를 먼저 측정한다.
- **판정** 누락·중복 시드와 손상된 산출을 거부하고 같은 입력의 정수 장부와 작업자별 결과가 일치한다. 제외 도시가 해당 보정 집합에 없다.
- **반증·실패** 외부 자료가 없으면 인공 최소 사례의 결과만 남긴다. 원자료 결과 재현은 미검증으로 표시한다.
- **종료** 재현에 실패하면 생성기 수정으로 오차를 상쇄하지 않는다. OSM 원시 지오메트리와 개인 경로를 공개하지 않는다.

### ROUTE · 제한된 정보로 선택하는 동적 우회

**P1 · PLANNED · 선행 GRID3**

**미세 격자에서 정보의 갱신과 제한된 재탐색이 차량의 미완료 및 통행 비용을 줄이는가?** 초기 고정 경로와 출발 시 변경, 주행 중 변경을 구분한다. 운행 중 두 조건을 대조할 때 같은 적응 모형과 관측 지연을 쓴다. 외출 28,613대의 공통 집합에서 출발 r, 도착 T에 대해 min(T,86400)−r을 비교하고 미완료 수를 함께 공개한다. 원래 해당 간선을 지나는 피크 8,433대도 따로 본다.

Rust 실행기에 anchors와 routing=dynamic, adaptive=finite의 적법한 enroute=off/on 대조를 추가한다. 갱신 주기·이득 문턱·정보 지연·시드를 실행 전에 동일하게 고정한다. 동적 경로에서는 고정 경로 전용 생략을 끈다.

- **입력과 구현** [v1_qim_engine.rs](../../crates/metroflow-rust/src/v1_qim_engine.rs), [v1_qim_adaptive_route.rs](../../crates/metroflow-rust/src/v1_qim_adaptive_route.rs), [p2_adaptive_flagship_clock_parity.json](../../results/q08_release_candidate_20261209/p2_adaptive_flagship_clock_parity.json), [connected_design.json](../../results/q08_release_candidate_20261209/s3/connected_design.json)
- **산출물** `ROUTE/route_costs.csv`, `ROUTE/route_grid.json`
- **비용** 동적 조건 2개 × 세 격자, 전일 6회. GRID3의 고정 경로를 공통 기준으로 쓴다.
- **판정** 적법한 경로와 인과적 정보만 사용하며 두 인접 격자 판정이 각각 성립한다. 비용 감소는 같은 집단의 양쪽 미세 격자에서 방향이 같고 미완료가 늘지 않을 때만 지지한다.
- **반증·실패** 교착, 미완료 증가, 선택 집단에 따른 효과 역전이면 비용 우위 주장을 제한한다. 개인별 최적 반응에 대한 후회는 별도로 식별해야 한다.
- **종료** GRID3가 실패하면 정책 추천을 중단한다. 기존 gain300 경로를 anchors의 주행 중 변경에 그대로 대입하지 않는다.

### SERVICE · 정류장·지선과 증편의 효과 분리

**P1 · PLANNED · 선행 TRIP, GRID3**

**같은 폐쇄에서 물리적 접근성 개선과 증편이 각각 어느 승객의 실패를 줄이는가?** 원래 교통망과 정류장·지선이 추가된 망에서 각각 두 배차 수준을 준비한다. 총 운행 횟수만 같아도 정류장별 공급이 달라지므로 운행거리·좌석·운행 구간을 함께 기록한다. 구성이 불가능하면 가능한 조건부 대조만 남긴다.

Rust로 도로 분할 전후의 폐쇄 구간과 수요·출입구 대응을 검증한다. 독립적으로 정의할 수 있는 공급 조건에 한해 540회와 2,160회 운행의 시간표를 고정한다. 1.25초와 0.625초에서 전일 실행한다.

- **입력과 구현** [s2_transit_validation.json](../../results/q08_release_candidate_20261209/s2_transit_validation.json), [inputs.tar.zst](../../results/q08_release_candidate_20261209/s3/inputs.tar.zst), [v1_qim_live_transfer.rs](../../crates/metroflow-rust/src/v1_qim_live_transfer.rs), [v1_qim_mm.rs](../../crates/metroflow-rust/src/v1_qim_mm.rs), [02_track_t1_scientific_and_morphology_design.json](../../docs/qim/q08_readiness_design_20261209/02_track_t1_scientific_and_morphology_design.json)
- **산출물** `SERVICE/service_arms.json`, `SERVICE/paired_passengers.csv`
- **비용** 최대 4조건 × 2격자와 선택 조건의 격자별 반복 2회, 전일 10회 이내.
- **판정** 후보에서 연결 영역의 접근 불가 0, 전체 완료율 98.5% 이상, 중단 비율 0.5% 이하, 요청 장부 잔차 0, 반복 일치 및 격자 기준 충족을 각각 확인한다.
- **반증·실패** 분할 전후 동일 통행의 대응이나 동일 배차 설정이 불가능하면 정류장 단독 효과를 주장하지 않는다. 공급 증가로 생긴 도로 혼잡도 포함한다.
- **종료** 공통 수요·폐쇄 입력을 만들 수 없거나 TRIP의 불일치가 남으면 원인별 증편 비교를 중단한다. 강제 수단 변경은 금지한다.

### LUTI · 교통 오차가 다음 시기 도시의 주거·고용 배치에 미치는 영향

**P2 · PLANNED · 선행 ROUTE, SERVICE**

**수송 시간의 작은 차이가 지연된 개발·입주 결정과 다음 시기 수요에 증폭되는가?** 시기 n의 도시 X에서 달력을 생성하고 하루가 끝난 뒤 모든 요청의 접근성을 계산한다. 이 관측으로만 다음 시기의 배치를 정한다. 공통 X에서 평가한 접근성 차이와 각자 진화한 X의 차이를 분리한다. 순위 점수 오차가 각각 ε 이하이면 기준 격차가 2ε보다 큰 두 점수의 순서는 삼각부등식으로 보존된다.

metroflow-qim-luti init 및 step의 기존 5초 입력 전제를 점검하고 새 Rust 실험 어댑터로 두 미세 격자를 명시한다. 고정 배차와 관측 기반 배차을 나누고 동일 외생 유입·7일 시기·주거 한도에서 세 번 갱신한다. 시기 1에서 도시의 인구·주거 상태도 저장한 뒤 복원한다.

- **입력과 구현** [qim_luti.rs](../../crates/metroflow-rust/src/qim_luti.rs), [metroflow-qim-luti.rs](../../crates/metroflow-rust/src/bin/metroflow-qim-luti.rs), [v1_qim_mm.rs](../../crates/metroflow-rust/src/v1_qim_mm.rs), [QIM_LUTI_FEEDBACK_20261202.md](../../docs/research/QIM_LUTI_FEEDBACK_20261202.md)
- **산출물** `LUTI/epoch_ledger.csv`, `LUTI/rank_margin.json`
- **비용** 두 정책 × 두 격자 × 세 시기, 전일 12회. 도로 공급은 사전 고정하며, 시기별 공통 상태 대조와 재개를 각각 한 번씩 포함해 최대 36회.
- **판정** 직전 완료일만 소비한다. 도시 내 거주자와 입주 대기 합의 증분은 외생 유입량이며 재개 시 다음 시기의 상태가 일치한다. 순위 보증은 오차 상계가 입증된 쌍에 한정한다.
- **반증·실패** 열린 요청을 누락하거나 미래 상태를 참조하면 무효다. 관측한 두 격자의 차이만 있으면 격자 간 민감도로 보고한다.
- **종료** 교통 조건을 고정하지 못하면 해당 정책을 제외한다. 순위 역전이 나타나면 최초 사례와 다음 수요를 기록하고 세 시기에서 끝낸다. 장기 평형으로 확대하지 않는다.

### VALIDATE · 공식 검증 범위와 네 격자 재시험

**P0 · BLOCKED · 선행 ROUTE, LOCK**

**변경된 시간 처리법이 원래의 실패 두 쌍까지 설명하며, 거시 물리와 우회 관측을 재현하는가?** UGD-2에서 선택된 범위에 맞춰 세 동결 도시와 대표도시를 비교한다. River·Valley·대표도시는 8시, Coastal은 12시와 24시로 고정한다. 5분 평균 도로 재고와 도로를 다 빠져나간 길이의 합을 300초로 나눈 생산량을 사용한다. 진행 중인 거리의 경계항은 관측 오차로 남긴다.

기존 metroflow-grid baseline과 metroflow qim-converge physics-audit의 대조를 보존한다. Rust에 별도 후보 실행식과 정책별 관측을 연결한다. 교량 b833-13394 폐쇄와 간선 s65-197 폐쇄를 분리한다. 승인된 경우에만 공개 관측의 읽기 전용 비교를 덧붙인다.

- **입력과 구현** [02_track_t1_scientific_and_morphology_design.json](../../docs/qim/q08_readiness_design_20261209/02_track_t1_scientific_and_morphology_design.json), [physics_audit.json](../../results/q08_release_candidate_20261209/s3/physics_audit.json), [README.md](../../results/q08_release_candidate_20261209/s3/README.md), [qim_physics_audit.rs](../../crates/metroflow-control/src/qim_physics_audit.rs), [qim_grid.rs](../../crates/metroflow-control/src/qim_grid.rs)
- **산출물** `VALIDATE/matrix15.json`, `VALIDATE/regimes.json`
- **비용** 한 후보당 네 도시 × 네 간격 × 최대 두 종료 시각으로 최대 32회, 별도 폐쇄 대조 4회. 필요한 5초 전일 분모를 포함한다.
- **판정** 후보의 15쌍 전체 충족, FIFO·음수 재고·보존 위반 0을 검사한다. 이력 고리의 방향과 동적 후회 감소는 독립 판정하며 식별되지 않은 후회는 미확인으로 둔다.
- **반증·실패** 불일치한 개별 쌍, 도로 길이 대비 자유 전파 거리, 완료 표본 수와 원인을 보존한다. 합성 도시 재현과 실제 교통 예측 타당성을 분리한다.
- **종료** UGD-2 결정 전에는 공식 검증과 외부 자료 대조를 시작하지 않는다. 기존 13/15를 유지하며 실패한 후보의 허용오차를 넓히지 않는다.

### PROOF · 보존·인과성·비용 상계의 검증 범위

**P1 · PLANNED · 선행 VALIDATE**

**어떤 불변량이 모든 유효 입력에서 성립하며 어떤 성질은 선택한 관측에서만 재현되는가?** Q06의 정정된 R01–R09와 이번 정산 생략·직접 전진을 분리한다. 비이진 시간 간격, 경계 등호, 같은 준비 시각, 정지 신호와 폐쇄, 미래 제안, 경쟁 합류를 생성한다. 실수 산술의 증명과 부동소수점 구현의 동치를 구별한다.

Rust 속성 시험과 반례 축소기를 추가한다. 기존 S4가 요구하는 다섯 핵심 명제는 별도 형식 증명 대상으로 기록하고 실제 증명물 검사가 끝날 때까지 미검증으로 둔다. 수송·수치 계산은 Rust에서만 한다.

- **입력과 구현** [q06_convergence_20261208](../../docs/qim/q06_convergence_20261208), [q06_theory_checks.rs](../../crates/metroflow-rust/tests/q06_theory_checks.rs), [Q08_EVENT_COST_KO.md](../../docs/research/Q08_EVENT_COST_KO.md), [02_track_t1_scientific_and_morphology_design.json](../../docs/qim/q08_readiness_design_20261209/02_track_t1_scientific_and_morphology_design.json)
- **산출물** `PROOF/property_results.json`, `PROOF/counterexamples.json`, `PROOF/proof_scope.md`
- **비용** 기존 아홉 묶음당 1,000개 이상, 새 두 명제에도 각 1,000개를 고정 시드로 실행한다. 도시 전일 계산은 없다.
- **판정** 유효한 사례에서 위반 0, 전제 위반 사례는 우회 또는 거부한다. S4의 형식 증명은 가정과 정정 사항이 반영된 다섯 명제의 독립 검사와 미증명 단계 0건이 추가로 필요하다.
- **반증·실패** 반례의 최소 상태와 깨진 가정을 제출한다. 무작위 시험의 성공을 일반 정리의 증명으로 쓰지 않는다.
- **종료** 최초 반례를 고정하고 해당 명제의 확대 적용을 중단한다. 도시 시간 격자 실패를 증명 시험으로 대체하지 않는다.

### SHAPE · 도시 형상 편향과 교차 검증

**P2 · BLOCKED · 선행 PORT, PROOF**

**생성한 블록 밀도와 세장비의 차이가 노출량·접근성 비교에 미치는 영향을 분리할 수 있는가?** 109개 도시 각각을 보정에서 제외해 두 시드로 검증한다. 도시별 중앙값을 먼저 계산하고 가족별 분포와 거절 개수를 기록한다. 보정 통계나 난수열 선택에 제외 도시를 사용하지 않는다.

UGD-1의 승인된 선택지에 한해 Rust 생성기와 검증 도구로 처리한다. 기존 v2 블록 수 변경은 소진됐으며 세장비 수정은 남은 한 번만 허용한다. 변경 전후 공통 도시를 짝지어 비교한다.

- **입력과 구현** [02_track_t1_scientific_and_morphology_design.json](../../docs/qim/q08_readiness_design_20261209/02_track_t1_scientific_and_morphology_design.json), [density_gap_split_7a203fc2.json](../../results/city_morphology_20261207/fabric_v2/density_gap_split_7a203fc2.json), [elongation_repair_18ff0987.json](../../results/city_morphology_20261207/fabric_v2/elongation_repair_18ff0987.json), [atlas_fabric.rs](../../crates/metroflow-rust/src/atlas_fabric.rs)
- **산출물** `SHAPE/folds.json`, `SHAPE/shape_decision.md`
- **비용** 최대 218개 도시·시드 조합과 5×5×2 생성 시험. 거절도 분모에 남긴다.
- **판정** 기존 S1의 가족별 거리 신뢰구간, 면적당 블록 수와 혼합 대비 비율 비회귀, 작은 면 0 및 선택지별 밀도 기준을 모두 확인한다.
- **반증·실패** 선택 도시에서만 개선되면 전 가족 개선을 기각한다. 공통 표본과 탈락 편향을 함께 공개한다.
- **종료** UGD-1 전에는 생성기를 수정하지 않는다. 승인된 시도 한도를 소진하면 실패를 보존하고 종료한다.

### ARCHIVE · Q04 외부 입력과 독립 복원

**P1 · BLOCKED · 선행 BASE**

**기존 과학 판정이 어느 외부 원자료에 의존하며 새 환경에서 같은 검증을 재현할 수 있는가?** 저장소 내부 확인과 전체 원자료 확인의 종료 코드를 분리한다. Q04가 소비한 파일 목록의 원 식별자와 복원된 바이트를 비교한다.

metroflow plan validate-repo --root . 및 metroflow plan validate --root .의 표준 오류와 상태를 저장한다. UGD-3 결정 뒤 원본 복원이나 별도 버전의 이식 가능한 설계를 따른다.

- **입력과 구현** [03_track_t2_production_and_release_design.json](../../docs/qim/q08_readiness_design_20261209/03_track_t2_production_and_release_design.json), [q04_gate.rs](../../crates/metroflow-control/src/q04_gate.rs), [SCIENTIFIC_GATE.json](../../artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json)
- **산출물** `ARCHIVE/validation.log`, `ARCHIVE/missing_inputs.json`
- **비용** 기존 Q04 소비 목록 3,636개 파일의 총 바이트 수에 선형인 해시 검사. 새 도시 실행은 없다.
- **판정** 원자료 검증에 필요한 실제 바이트가 확인되고 지정 버전의 전체 검사와 내부 검사가 모두 성공한다.
- **반증·실패** C03_binary_receipt.json 등의 부재는 복원 문제다. 과거 과학 판단을 바꾸거나 새 원자료를 만들어 채우지 않는다.
- **종료** 자료가 없으면 누락 경로와 기존 식별자를 기록하고 종료한다. UGD-3 선택 전 계획 승격을 하지 않는다.

### PACKAGE · 독립 환경 재현과 프론트엔드

**P2 · BLOCKED · 선행 ARCHIVE, SHAPE, PERF**

**연구 결과를 깨끗한 환경에서 계산·재시작·표시할 수 있는가?** 기존 P3 증거와 새 실행을 분리한다. Rust CLI 출력과 화면에서 보이는 동일 시각의 차량·승객·도로 재고 및 누락 상태를 연결한다. 화면은 관측값을 다시 계산하지 않는다.

선행 설계의 조건이 충족되어 UGD-4가 정해진 뒤 별도 환경에 잠금 빌드와 프론트엔드를 설치한다. 수용 후보의 반복·재개 시험과 표시·내보내기 경계 회귀를 수행한다.

- **입력과 구현** [03_track_t2_production_and_release_design.json](../../docs/qim/q08_readiness_design_20261209/03_track_t2_production_and_release_design.json), [p3_verification.json](../../results/q08_release_candidate_20261209/p3_verification.json), [metroflow_frontend](../../frontend/src/metroflow_frontend), [PLAN.json](../../docs/qim/PLAN.json)
- **산출물** `PACKAGE/reproduction.json`, `PACKAGE/display_review.md`
- **비용** 동결 세 도시별 하루 3회와 별도 격자·재개 시험은 계획의 실행 행렬을 따른다. 화면은 사례별 288개 표본이다.
- **판정** 물리 계산의 Python 의존성이 없고 반복·미세화·재시작이 모두 일치 또는 허용 기준을 충족한다. 지도 경계나 자막 잘림과 누락 표본이 없다.
- **반증·실패** 실행과 화면의 최초 불일치 프레임, 환경, 재현 명령을 남긴다. 설치 성공만으로 과학 수용을 선언하지 않는다.
- **종료** 필수 선행 실험이나 외부 승인이 없으면 배포 판단을 보류한다. main 병합·태그·릴리스는 수행하지 않는다.

### SYNTH · 한정 결론과 미해결 문제의 분리

**P0 · PLANNED · 선행 PACKAGE, LUTI**

**어느 도시·정책·시간 간격과 자원 범위에서 독립적인 설명과 재현이 가능한가?** 각 노드의 긍정·음성·미판정 결과를 입력, 계산 경로, 상태 동치, 격자 안정성, 승객 접근성, 경험적 타당성, 배포 가능성으로 나눈다. 미완료 상태를 포함한 수송 장부를 가장 먼저 제시한다.

Rust로 결과 목록과 원자료 식별자를 읽어 누락된 주장과 반례를 표로 집계한다. 차단된 노드도 이유를 적어 종합하며 뒤로 향하는 재실행 의존성을 만들지 않는다.

- **입력과 구현** [PLAN.json](../../docs/qim/PLAN.json), [RESEARCH_SSOT_KO.md](../../docs/qim/RESEARCH_SSOT_KO.md), [comparison.json](../../results/q08_queue_research_20261212/comparison.json), [physics_audit.json](../../results/q08_release_candidate_20261209/s3/physics_audit.json)
- **산출물** `SYNTH/claims.json`, `SYNTH/synthesis_ko.md`
- **비용** 노드와 결과 파일 개수 및 검증 대상 바이트 수에 선형이다. 새 하루 실행은 없다.
- **판정** 모든 주장이 해당 원시 결과나 증명으로 추적되고 미검증 항목과 실패가 분명히 표시된다. 자료가 없는 가지는 차단 상태로 종합할 수 있다.
- **반증·실패** 불충분한 근거는 결론에서 제외하고 다음에 필요한 최소 자료를 기록한다.
- **종료** 종합 문서와 결과 목록을 한 번 발행하고 종료한다. 후보 수용·새 연구 주기·배포를 자동으로 시작하지 않는다.
