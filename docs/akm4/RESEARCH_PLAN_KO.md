# MetroFlow AKM 4.0.0 연구계획
## 원동기 복원, 결합 물리법칙, 서비스 지원, 지연 도시 피드백

작성일: 2026-11-30 (Asia/Seoul).
상태: **PROPOSED_PLAN — 계획 작성 완료, 연구 실행 미착수**.
기준 코드: 1a562195882c1c1d988cd655896d983ce0552df2.
이전 과학 epoch: AKM3 K15, d72921f6380597f0d11995f0e5a0a934553e49ab.
대상 독자: MetroFlow 연구자·구현자. 모드: 이론 연구 설계 + 기술 계획.

현재 요청은 다음 연구계획의 작성이다. 이 문서와 PLAN.proposed.json을 검토 가능한 제안으로 저장한다. 현재 AKM3의 종료 상태, AGENTS.md, native scheduler, 원본 V1 수용계약과 실행코드는 변경하지 않는다. 새 연구의 실행 요청이 들어오면 이 계획의 채택 identity를 고정하고 Rust scheduler에 이관한다. 계획 작성·원전 조사·독립 검토는 신규 정리 증명이나 AKM4 R/C 실행 완료로 계산하지 않는다.

## 1. 복원할 목표와 출처

### 1.1 처음의 제품 직관과 이후의 과학적 정초

최초 PRD와 2026-10-24 공리 초안은 서로 연결되지만 같은 문서는 아니다.

| 계보 | 원문에서 확인한 목표 | AKM4의 반영 |
|---|---|---|
| 최초 PRD/spec, 049236458fdb5a7e327b0e494ab5f5cc3ad25b61 | 100k 주민, 도시 생성–교통–접근성–도시발전, persistent citizen, 병목·우회·유발수요, 시간대 패턴, replay | 하나의 연결 도시에서 실제 통행 결과가 다음 활동·입지·수요에 돌아오는 실행 |
| 최초 Traffic Dynamics Design | point-queue/LTM을 시작점으로 하는 mesoscopic bulk, destination/path/behavior commodity, finite sending/receiving/storage | 기존 rank/queue 기반을 조건이 분명한 통합 참조로 재사용 |
| 최초 Routing and Learning Design | generalized cost, K 경로, path-size 보정, 사건 조건부 reroute, refractory, EMA부터 시작 | 실제 passage와 유한 정보에 기초한 비용·선택; 중복 경로 및 stale information 시험 |
| Constitution, 65245008af2387a8ce56e72d54a198394de3eee2 | immutable state, SI 단위, multirate, cache 규약, deterministic replay | 공통 native 상태, 지연 순서와 cache identity, 재개를 실제 동역학에서 검증 |
| AXIOMATIC_FOUNDATIONS_KO.md v0.1, 2026-10-24 | A1–A7: 연속 운동, 유형·목적, 유한 정보, 분포·모멘트, gap/leader 상관, potential의 의미 분리, 상하향 인과 | 허용 모형의 조건과 closure의 가정을 분리하고 같은 생성법칙으로 수송·도달·비용 연결 |

초기 JAX 친화성이나 Python 구현은 역사적 선택이다. 현재 사용자 지시인 **Rust backend–Python frontend**가 새 실행의 기준이다. 최초 PRD의 full public-transit assignment 제외도 보존한다. 제한된 노선·시간표·보행·환승과 실제 carrier를 다루되 보편적 대중교통 최적할당 문제를 추가하지 않는다.

### 1.2 AKM4의 중심 질문

> 같은 주민·도로·수요의 identity와 사람/차량/화물 장부를 유지하면서, 자기구동·상호작용·유한 정보가 만든 실제 통행이 병목과 우회를 바꾸고, 그 접근성 변화가 지연된 입지·활동·미래 수요를 통해 다시 교통에 돌아오는가? 이 연결을 계산하는 mesoscopic 상태와 압축은 어떤 조건에서 정당하며 100k 연결 도시에서 얼마의 오차와 비용을 갖는가?

원동기 복원의 관측 대상은 다음과 같다.

- 지형·교량·IC·간선과 용도 배치가 만드는 합법 경로 및 병목.
- 속도·gap/order·차종·finite response가 만드는 flux, 정체, spillback, 도달시간.
- 실제 통행 경험과 유한 정보에 따른 경로 선택의 이득과 손실.
- 같은 주민의 출발–활동–귀환 및 실제 버스·화물 운반 관계.
- 우회로의 고정 수요 효과와 지연 수요 피드백 효과.
- 단일 연결 100k 도시의 하루, 다음 slow update와 실제 후속 교통.

우회로의 효과 부호는 실험 결과로 결정한다. 초기 완화와 이후 일부 유발수요는 설명할 표적 현상이며 모든 조건에 강제할 정리가 아니다. 외부 인구 유입만 늘려 induced demand를 만들거나, 결과를 보고 성장 threshold를 맞추지 않는다.

## 2. AKM3에서 가져올 근거와 남은 blocker

아래는 현재 원문·코드·영수증을 확인한 사실이다. 세 도시 연구 하루는 서로 다른 scenario-days이며 300k 단일 도시가 아니다.

| ID | 현재 근거와 정확한 범위 | AKM4의 해결 방향 |
|---|---|---|
| B1 동일 생성법칙의 단절 | K01 고정 순서 링에서 조건부 상관 개선. K02 개방망은 특정 full-storage/gap/readiness 결합에서 흡수 정체. K03 local velocity carry는 유효하지만 mandatory-stop 모형은 900s까지 merge 미완료 | 내부 운동, 열린 경계, 공급, 실제 readiness를 같은 law로 연결. K03 유한 미완료를 영구 deadlock으로 재분류하지 않음 |
| B2 kinetic–rank 접합 | K04 aligned first-order 공급, K05 owner spans, K07 carrier에 scoped 근거. continuous actual velocity/gap과 전체 network law의 동치는 미확립 | 실제 소비 연산자의 exact quotient 또는 명시적 closure error; 일반 pair hierarchy 폐쇄를 필요조건으로 추가하지 않음 |
| B3 서비스/수단 지원 | source 340000 person-leg equivalents 중 203072.98119 완료, 136927.01881 unsupported. 지원분의 완료율100%, 전체59.7273474%. bus+noncar가 unsupported의99.1321794% | 수단 미구현, 합법 접근 부재, 시간표/좌석/귀환 부족을 분해하고 실제 지원 경로 추가 |
| B4 도시 피드백 미통합 | K08의 7/9-link, 6→10명 실험에 finite information·실제 우회·지연 성장. K11–13 full-day에는 이 정책이 연결되지 않음. K08 routed checkpoint 미수행, PS=1 경로만 실험 | 실제 도시에서 dynamic route, 비자명한 path overlap, 관측·성장·다음 수요를 한 실행에 결합하고 재개 |
| B5 원본 V03 상태 증폭 | 원본25750→25760s 실패. logical limit94448066, candidate95601045, excess1152979. 기존 상태79793302. byte trace 초과0, peak RSS4017897472B | 원본 소비 의미를 유지하는 structural row reduction; 동일 cap에서 유효 구간과 장기 비용 검증 |
| B6 통합 수치·제품 검증 | weighted 연구3개 하루 완료. 원본 V03 24h0/9, 8h refinement0/3. 연속 kinetic city·다중수단·routing·LUTI 동시 해상도 검증 없음 | 통합 연구 검증과 원본 제품 수용을 각자의 identity로 완료 |
| B7 실행 기반의 적용 범위 | Rust two-speed 이식12cases/6477steps/85664fields, max abs4.54747e-13. Python보다 해당 loop 약100배 빠름. 원본 V03와 다른 law | native infrastructure 재사용; two-speed를 연속 kinetic law로 승격하거나 도시 전체 속도 향상으로 환산하지 않음 |

B3의 원 source 세부값:

| 수단 | source | completed | unsupported |
|---|---:|---:|---:|
| car | 204000 | 202811.71908 | 1188.28092 |
| bus | 85000 | 261.26211 | 84738.73789 |
| noncar | 51000 | 0 | 51000 |

원본 registry는 OD와 독립적인 24개 단방향 synthetic 운행이다. 그 공급 부족은 모두 구현 결함으로 분류할 수 없다. 새 배차·귀환·fleet 재사용은 별도 서비스 모형 identity를 갖는다. noncar는 원 calendar에서 occupancy 없는 집계 mode이며, C02에는 합법 지상 경로 길이/1.4m/s+access/egress의 합성 보행 선례가 있다. Rust K09에도 별도 authored Walk 연산이 있으므로 이를 재사용할 수 있다. 일반 도로 자동차 경로의 합법성을 보행 경로의 합법성으로 자동 간주하지 않는다.

## 3. 선택할 연구 구조

### 3.1 세 경로의 독립 진행과 공통 도시 실험

1. **물리 경로 P:** 실제 연속속도·gap/order·열린 경계·교차로 공급·first passage의 접합.
2. **도시 경로 S:** 원 source 전체의 지원 원인 분류, 한정 bus/noncar/freight, finite-information routing, lagged LUTI.
3. **원본 표현 경로 X:** 원본 V03의 exact ordered representation과 소비 경로 수선.

P와 S는 기존 owner·carrier·routing 인터페이스를 공유한다. S는 K04/K07 first-order law를 **명시된 통합 참조**로 먼저 이용할 수 있다. P가 채택되면 동일 도시 시나리오의 동일 consumer에 연결하여 다시 검증한다. X의 실패는 독립적인 P/S 작업을 차단하지 않는다. X의 성공도 P의 과학적 의무를 대체하지 않는다.

최종 판단에는 세 축을 따로 기록한다.

- **KINETIC_FOUNDATION:** 선택된 생성법칙과 열린 경계·상관·속도·도달의 실제 연결.
- **COUPLED_CITY:** 실제 source–service–routing–accessibility–growth–future demand의 실행.
- **ORIGINAL_V03:** 기존 수용계약의 원본 실행과 자원·정밀화·재개.

P가 미해결이면 first-order 통합 성과를 보존하고 KINETIC_FOUNDATION을 partial/unresolved로 둔다. scoped 판별 완료와 후보 채택을 구별하기 위해 각 단위에 candidate_selected, selected_model_id, remaining_obligations를 기록한다.

~~~mermaid
flowchart TD
  A["원동기·입력·관측 계약"] --> P["연속 운동과 열린 경계"]
  A --> S["수단·서비스·인과 피드백"]
  A --> X["원본 상태 표현 수선"]
  P --> I["동일 법칙의 통합 도시"]
  S --> I
  I --> E["우회·지연 수요 대조"]
  E --> V["100k·24h·재개·정밀화"]
  X --> O["원본 V03 실행"]
  V --> D["세 축의 독립 판정"]
  O --> D
~~~

### 3.2 후보 선택

주후보는 **양의 marked kinetic 상태 + 제한된 order 조건부 상태 + 실제 경계 flux**다. 차종·owner·경로·birth·실제속도·목적/정보 상태를 필요한 전이에 보존한다. gap 생성은 실제 선두관계와 열린 경계에서 정하며 link storage 여유를 모든 물리 gap의 합으로 강제하지 않는다.

대안은 주후보의 판별 실패 원인이 확인될 때 한 개의 명시적 조건부/유한기억 축약으로 제한한다. 임의의 새 solver family를 자동 추가하지 않는다. 기존 K04 first-order와 Rust two-speed는 고정된 참조모형이다. 둘 중 하나를 사용한다고 주후보의 연속속도 성과를 대신 인정하지 않는다.

원래 수요·관측량·정확도 변경 없이 진행 가능한 구현 수정은 계속 수행한다. 물리 가정이나 지원 인구를 바꾸는 선택은 새 model/scenario identity와 변경 이유를 먼저 기록한다. 동일 결함을 고치는 구현 반복과 새로운 과학 후보 시도를 구별한다.


## 4. 수학적 정초: 실제로 증명할 의무

이 절의 신규 명제는 **prospective / unresolved**다. 이미 확보한 K01/K03/K04/K05/K15 정리는 가정이 같은 부분에 재사용한다. 아래 목표를 계획에 썼다는 사실은 증명의 근거가 아니다.

### T1. 하나의 생성법칙과 양의 marked 상태

물리 링크 e의 좌표 s[m], 실제속도 v[m/s], 차종 c, 목적/owner/route/birth mark m, 행동·정보 상태 chi를 둔다. 양의 측도 f_e(t,s,v,chi,m)와 필요한 leader-gap 조건부분포 G를 사용한다. 고정한 정보·환경 아래 후보 생성자는

\[
{\cal L}\varphi
 =v\,\partial_s\varphi
 +a_c(v,h,w,\chi,E)\,\partial_v\varphi
 +{\cal Q}_{\chi}\varphi
\]

이며, 해당 forward law와 경계 유입·유출로 수송한다. 내부 제어의 jump와 실제속도 jump를 구별한다. 유한가속 모형에서는 v가 절대연속이고, 수치 cell 경계에서 v를 재초기화하지 않는다.

R3/R4에서 구체적으로 고정할 항목은 bounded acceleration law, braking bounds, desired speed와 actual speed, 초기 admissible set, leader renewal, 정보지연, lane/turn legality, 출구 경계조건이다. 단위는 veh, person, kg, m, s를 구분한다. 차량의 운동량·에너지 보존을 강제하지 않는다.

증명 목표는 선택한 연산자 아래 비음성·class/owner 질량·속도 허용영역 및 명시된 전방 불변집합이다. headway H=h-h0-T_h v를 택하면 조건 H'≥-gamma H와 실제 제동가능구간의 교집합을 확인한다. 지연 정보에서는 현재 h,w를 아는 것으로 바꾸지 않고 알려진 acceleration bounds로 reachable interval을 구성한다. 허용 제어구간이 빈 입력은 정확한 infeasible 상태로 남긴다.

G의 진화가 higher order 상태에 의존한다는 기존 반례를 반영한다. finite context/quadrature는 추가 closure이며 모든 pair law의 정확한 폐쇄라고 부르지 않는다. 작은 ordered reference와 실제 입출차가 바꾸는 조건부 상태를 비교한다.

### T2. 물리 경계와 계산 분할의 일관성

물리 정지선·신호·합류와 numerical partition을 구분한다. 동일 도로에 cell을 추가했을 때 추가 stop, 차량 공급 gate, 속도 reset이 생기지 않는 조건을 유도한다.

- 실제 거리 적분과 first passage에서 readiness를 만든다.
- 같은 작용을 속도와 별도의 mobility clock에 중복 반영하지 않는다.
- source, internal transfer, bus/freight가 같은 downstream 공간과 node capacity를 공유한다.
- pre-state proposal → 공통 제약하 할당 → 한 번의 commit으로 동일 물량의 중복 사용을 막는다.
- velocity carry, gap/leader renewal, source marks가 junction에서 함께 갱신된다.
- exact subdivision identity가 성립하는 조건과 단지 consistent refinement인 조건을 나눈다.

K03의 검증된 local characteristic는 재사용하되 모든 수치 링크 말단을 물리 정차점으로 만드는 gate는 주후보에서 제거한다. K04 triangular law는 별도 first-order 기준이며, finite velocity law와의 연결은 유도 또는 오차로 제시한다.

### T3. 조건부 진행성과 정체의 구분

주장할 명제는 모든 도로망의 배출이 아니다. 유한 초기/유입 수요, sink에 이르는 유한 비순환 경로, 유한 dwell, 정해진 시간창마다 양의 sink service, starvation을 배제하는 node allocation을 가정한다.

첫 보조정리는 **하류 공간과 합법 service가 생겼을 때 상류 운동상태가 실제 경계에 도달 가능한 상태로 전환되는 조건**이다. readiness가 이미 존재한다고 가정하여 K02의 문제를 건너뛰지 않는다. 다음으로 유한 traversing/service/fairness 시간 상계가 주어진 경로에서 downstream부터 귀납하여 배출시간 상계를 구성한다.

닫힌 포화 고리, 영구 폐쇄, 부족한 fleet/좌석, 물리적 비가용 상태는 해당 정리의 가정 밖이다. 실행은 (i) 모델 흡수 상태, (ii) 수치 비진행, (iii) 물리/서비스 불가능, (iv) horizon 안의 미완료로 분류한다. 공급 service curve의 하한은 계산으로 확인한 범위 또는 증명한 가정에서만 사용한다.

### T4. exact 압축과 제어된 근사의 분리

기존 K15의 기준을 재사용한다. 상태 사상 q, 원 전이 T, 압축 전이 Tbar와 관측 O에 대해

\[
qT=\bar Tq,\qquad O=\bar Oq
\]

가 필요한 실제 소비 연산에서 성립해야 exact representation이다. 연산자별로 성립한 관계가 같은 상태공간에서 합성되는지도 확인한다. source, partial service, merge, reroute, parent release, ledger, checkpoint가 증명 영역에 들어간다.

원본 V03의 1차 연구는 immutable source + ordered range/cursor + 제한된 partial remainder로 매 service마다 같은 source를 재전개하는 원인을 줄이는 것이다. 이미 존재하는 SharedKeys/DictionaryKeys·streaming·SoA를 새 아이디어처럼 다시 구현하지 않는다. 실수 산술의 비례 병합과 binary64의 원 reduction/multiplication 순서를 따로 판정한다. 출생 moment만 같아도 향후 선택·FIFO·대기시간이 달라질 수 있다.

정확한 축약이 성립하지 않는 주후보에는 선택한 metric d와 local consistency defect delta_n을 정의하고, 실제 안정성 조건 아래

\[
E_{n+1}\le e^{L\Delta t}E_n+\delta_n
\]

형태의 유한시간 오차를 목표로 한다. 이 추정은 증명된 정칙성·event branch 영역에서 적용하며, tie 또는 불연속 event 전환은 별도의 jump defect나 경우 분할로 처리한다. L과 delta_n은 선언만으로 확보되지 않는다. bound가 target horizon에서 쓸 수 없으면 local result로 보존하고 더 날카로운 구조 또는 명시적 수치 근거를 사용한다. 질량·owner 보존과 속도·도달 오차는 별도로 관리한다.

### T5. 정체·검열을 포함한 관측량

각 수단 m에 대해 source person-leg 질량 D_m를 고정하고

\[
F_m^{(H)}(t)=D_m^{-1}\sum_i w_i\,{\bf1}\{\widetilde T_i^{(H)}\le t\},
\qquad 0\le t\le H
\]

를 누적 완료의 subdistribution으로 정의한다. i는 중복 없는 person-leg 의무, w_i≥0는 사람 가중치이며 D_m은 해당 수단 가중치의 합이다. 각 arm/epoch의 source를 고정한다. 관측 도착시간은 horizon H까지 완료된 경우 actual arrival이고, 그때까지 미완료·미지원인 경우 기록상 무한대로 둔다. 이는 검열 표현이며 실제 미래의 영구 미도착을 단정하지 않는다. 다음 epoch에 내생 수요가 달라지면 절대 source와 분모도 함께 보고한다. 물리 차량·vehicle-equivalent·cargo flux는 각각 별도 단위로 계상한다. D_m=0이면 undefined를 명시한다. 미출발·대기·운행·미지원이 있는 상태에서 완료한 표본의 평균만으로 개선을 주장하지 않는다.

누적 flux, queue/storage, 속도분포·분산, owner별 actual arrival, 활동/귀환 완료, source 대비 residual을 함께 측정한다. 도달시간 차이는 같은 owner-support의 실제 완료를 비교하고 unmatched/censored 질량을 별도 보고한다. W1은 질량 및 정의역이 맞을 때만 사용한다.

도달시간 오차를 위치오차/최소속도로 변환하는 추정은 양의 transversal speed 조건에서만 적용한다. 정체에서 v_min을 임의로 넣지 않는다. 위치오차 envelope가 있으면 이동된 출구의 통과량으로 누적 완료의 상·하한을 구성한다. last-rank carrier passage와 개별 사람 elapsed time, route-additive cost의 관계도 별도 증명/관측한다.

### T6. 서비스·owner·실제 도착의 보존적 결합

K15의 D=S+U, S=C+A+P+F partition을 재사용한다. 새로 필요한 작업은 U의 원인별 분해와 실제 서비스 연산이다.

- noncar: 기존 합성 보행 prior 1.4m/s를 사용하는 별도 closure; mode별 합법 ground/access 경로, 통행시간, 실제 귀환 parent를 구현한다. 속도 보정이나 bike 혼합을 암묵적으로 추가하지 않는다.
- bus: 원본 fixed registry와 별도 공급 개선안의 fleet, timetable, seats, stops, return/transfer를 분리한다. passenger와 physical bus가 같은 장부 단위가 아니다.
- freight: kg·carrier·depot·delivery와 차량 footprint를 분리하고 실제 도착 때만 전달한다.
- intermodal handoff와 child leg release는 actual parent arrival + dwell 이후에만 발생한다.

time-expanded cut은 공급 불가능성의 조건부 상계로, timetable은 조건부 가능성 증거로, 실제 carrier completion은 동역학 결과로 구별한다. 필요한 fleet/운행 수의 하한을 먼저 구하고 고정 공급에서 가능한 coverage와 추가 공급의 효과를 각각 측정한다. 전 수요100% 완료를 임의의 새 성공조건으로 넣지 않는다.

서비스 목표는 선언한 모든 mode의 실행 의미와 보존된 분류를 갖추는 것이다. model-unsupported와 실제 capacity/timetable/path infeasible을 분리하고, 모델 미구현 때문에 남는 수요를 줄인다. 물리적으로 불가능한 사람을 완료 처리하지 않는다.

### T7. 유한 정보와 지연 피드백의 합성

수신 정보의 support를 d_info≤R, t_obs+latency+d_info/c_info≤t_decision으로 제한하고, route policy가 해당 정보와 정적 prior·내부 기억에만 의존하도록 구성한다. 기계적 potential, 행동 비용, expected remaining time의 단위를 분리한다. 실제 passage에 포함된 queue/signal delay를 다시 더하지 않는다.

동일한 허용 정보와 random stream을 공유하고 T 이후 사건만 다른 두 실행은 T 이전의 행동·관측이 동일하다는 nonanticipativity를 연산 순서에 대한 귀납으로 증명한다. 미래 사건을 바꾸는 paired 실행은 구현 판별에 사용한다.

성장 update는 앞선 observation stamp를 한 번만 소비한다. 주민·pending stock·활동 capacity를 보존하고 다음 실제 calendar와 연결한다. cache key는 graph, route policy, 관측 버전, physical model identity를 포함한다. 비자명한 path overlap과 부분 span의 합법 route 변경을 다룬다.

첫 통합 범위의 topology 변화는 admission close → in-flight drain → 실제 graph commit의 수명주기로 제한한다. 운행 중 도로를 삭제해 질량을 옮기지 않는다. drain이 안 되면 예약 변경과 원 상태를 보존한다. arbitrary instantaneous in-flight remeshing은 이번 기본 과제가 아니다.

## 5. 이론 연구 R1–R10

이론 단계가 필요한 식·가정·검증 계약을 먼저 정하고 이후 C1–C10으로 넘긴다. 독립 P/S/X 유도는 R4–R7 안에서 병렬 검토할 수 있다. 일곱 의무마다 별도의 20단계를 추가하지 않는다. 유지된 전제의 기존 증명은 재사용하고 변경 부분만 도출한다.

| 단계 | 표준 역할 | AKM4의 실질 산출물 | 완료 또는 인계 조건 |
|---|---|---|---|
| R1 | 연구 위치·계약 | 최초 PRD와 A1–A7의 구분, Q1–Q5, 세 판정 축, 원본/new source identity | 복원할 현상과 각 blocker의 범위가 구체적임 |
| R2 | 근거·재사용 | K01–K15, Rust recovery, 원전의 식–코드–관측 대응 | 기존 성과/반례/누락을 중복 유도 없이 사용할 수 있음 |
| R3 | 주장·전제 정렬 | s,v,G,owner,정보·service·성장 상태; 단위·IC·BC·지연·정규화 | exact law, closure, reference, 미해결 명제가 구분됨 |
| R4 | 가설·표현 탐색 | P 주후보의 최소 열린 링크 구성; X ordered source 표현; S service law | 원래 반례를 구별하는 실제 식/작은 구성과 후보 선택 이유 |
| R5 | 구성적 유도 | T1–T7 중 선택 영역의 보존·경계·진행성·오차·인과성 증명 | 비자명한 전이와 가정이 닫힌 주장만 derived |
| R6 | 독립 검증 | 별도 연구자가 source와 명제를 받아 핵심 증명/반례 검토; 필요한 CAS | 오류 교정, 주장별 유효범위, 실제 남은 lemma |
| R7 | 판별 검증 | Rust 소규모 ordered reference, full-upstream/empty-downstream, split/unsplit, service cut, 정보 동일성 사례 | 실제 계산으로 후보 차이를 구별; 수치 검산과 일반 증명을 분리 |
| R8 | 결과 판정 | primary model 채택/미채택, exact/approximate 분리, 미해결 연결 | candidate_selected와 실제 선택 identity, 실패별 다음 최소 행동 |
| R9 | 정식 결과·코딩 연결 | frozen numerical contract, tolerance·input·관측·실험 matrix, 비용 항목 | C 단계가 식·데이터·실패 유형을 구현할 수 있음 |
| R10 | 종료·재개 | 증명/계산·재사용 기록, 단계 commit/push, 다음 실제 구현점 | 필수 미해결 주장을 완료로 바꾸지 않고 독립 구현 범위를 명시 |

R1/R2의 현재 계획 조사는 후속 실행 시 재사용할 수 있다. 이 문서 작성만으로 해당 실행 단계를 complete로 미리 표시하지 않는다. 일반 안전성·보편적 kinetic limit·경험 보정은 이번 유한 모형의 필수 증명으로 확장하지 않는다.

## 6. 코딩 연구 C1–C10

모든 새 물리, 입력 준비, schedule, routing, growth, 통계·계측 및 scientific CLI는 Rust가 소유한다. Python은 frontend의 표시·serialization·명령 전달만 담당한다. 새로운 Python oracle 또는 Python scientific orchestration을 추가하지 않고 기존 frozen parity 증거를 재사용한다. 독립 검산은 Rust reference나 적절한 CAS로 수행한다.

| 단계 | 표준 역할 | 실제 구현·실험 | 완료 조건 |
|---|---|---|---|
| C1 | 목표·baseline | 채택 계획·baseline 고정, 기존 native CLI/consumer inventory, AKM4 native plan 지원 | model/scenario 경계와 no-fallback, 원본 pins 유지 |
| C2 | 식–데이터–코드 | common State/Flux/Passage/Owner/Observation 계약; 기존 module adapter | 실제 호출 경로에서 동일 식이 소비됨 |
| C3 | 수치 설계 | positive quadrature, event/space split, node allocation, error budget, transactional state | 새 cell gate·중복 mobility·새 장부 손실 없음 |
| C4 | 실행 DAG·자원 | P/S/X의 파일 소유권 분리, 작은 반례 우선, native profiling·bounded workspace | 독립 작업과 합류 지점, 실제 CPU/RAM 및 wall/accounting 기준 고정 |
| C5 | 구현 | P 연속 운동+open node, S walk/bus/cargo+route/LUTI, X exact source consumer를 범위별 완성 | feature별 typed 지원 상태, 모델 변경 identity, 호출 가능한 standalone Rust |
| C6 | 구현 검증 | K02/K03 반례, owner/partial span/좌석/caches, active route+growth 재개, 오류 rollback | 변경된 의존성의 행동·상태 검증; 코드와 같은 식을 복사한 시험만으로 검증하지 않음 |
| C7 | 과학 검증 | 동일 generator 수송/도달, small connected full loop, nonanticipativity와 2×2 우회 대조 | 통합 소비 증거, 모든 source/residual, physics/closure 오류 판정 |
| C8 | 수치·재현성 | 1k→10k→30k→100k 동일 결합법칙, active-hour/24h refinement, scalar/SIMD/threads 비용 | §7 matrix와 §8 오차·자원 기준, 실제 새 model 비교 |
| C9 | 독립 검토 | 원자료를 이용한 중요한 알고리즘·coupling·수용 차이 검토, 독립 seed/city | 전체 state 또는 위험 연산의 독립 확인; 통계 요약 재합산만으로 대체하지 않음 |
| C10 | 판정·인계 | 세 판정 축별 결과, native 실행 패키지, stage별 push, incremental backup/restore | 채택·미해결·실패 분리, 최종 원본/연구 상태, 자동 재시작 없음 |

X의 원본 재실행은 구조 변경의 근거가 있을 때만 시행한다. P/S 구현은 X의 성공을 기다리지 않는다. P가 미채택이면 S의 first-order 통합 근거를 남기되 연속 kinetic full-city 달성을 표시하지 않는다.


## 7. 판별 실험과 확장 순서

### 7.1 유한 실험 matrix

| ID | 입력·개입 | 필요한 관측과 판별 | 실행 위치 |
|---|---|---|---|
| E0 재사용 | AKM3 정리, K02/K03 실패, native recovery frozen 결과 | 유지된 identity/가정의 근거 재사용. 변경된 consumer만 회귀 | R2/C1 |
| E1 물리 접합 | 자유 단일 링크, full-upstream/empty-downstream, red→green, merge, diverge, 폐쇄 후 재개 | mass/storage, 실제 v와 gap, first passage, conditional progress, split/unsplit 차이 | R7/C6/C7 |
| E2 지원·공급 | 세 원 source의 car/bus/noncar/freight; original registry와 하나의 portable 개선 규칙 | mode별 model-unsupported/path/schedule/capacity/parent 이유, cut 상계, 실제 carrier·귀환 | R7/C5/C7 |
| E3 통합 직관 | 같은 초기 주민·수요·지형, bypass 유무 × lagged demand feedback 유무 | fixed-demand 교통 효과, 미래 발생 수요·완료·미완료, 접근성·입지·총 통행비용 | C7 |
| E4 정보·경로 | E3 중 판별력이 있는 한 상황의 wide/narrow/stale 정보; overlapping alternatives | 정보 동일성, PS≠1 반응, 합법 suffix, 정책 이득/손실, partial-span 불변량 | C6/C7 |
| E5 연결 규모 | 같은 law·규칙으로1k→10k→30k→100k, 하나의 연결 네트워크 | 모든 source 장부, 활성 수송·service·route/growth 비용, peak workspace | C8 |
| E6 하루·후속일 | 선정 100k 도시의 실제0→86400s; 두 slow update와 그 뒤 traffic epoch | 병목/우회, 실제 귀환, 다음 수요가 실제 traffic를 변화시키는지, replay | C8 |
| E7 독립 도시·시간대 | Valley에서 동결한 규칙을 River/Coastal에 적용. 동일 geometry의 weekday/weekend pair 별도 | holdout 성능/지원/오차, geometry와 day-type의 혼동 방지 | C8/C9 |
| E8 원본 수선 | 원본25750 checkpoint와 원 수요/cap. 증명된 구조 변경을 소비 | 기존 실패 구간, 지속되는 활성 구간, 새 실패의 실제 원인, 같은 물리/장부 | X/C6–C8 |
| E9 원본 수용 | 원본 matrix3×3 실제24h, 3개8h 정밀화, 실제 fresh process 재개 | docs/v1/PLAN.json 및 release_matrix의 전체 기준 | X 이후 별도 수용 범위 |

E1은 각 물리 primitive에 대해 시간 해상도3수준을 사용하고, 미세 시간격자에서 공간/속도/조건부 상태 해상도를 한 축씩 분리해 비교한다. 모든 축의 전 조합을 도시 크기로 실행하지 않는다. ring/triple-order·class-mark 반례는 기존 fixture를 연결한다.

E3은 먼저1k 연결 도시에서 4개 arm을 실행한다. 두 slow update를 거친 뒤의 실제 traffic까지 포함하려면 기본적으로 day0, day1, day2의 세 교통 epoch가 필요하다. slow update의 물리 시간척도는 모형으로 고정하고 계산을 위해 임의로 가속하지 않는다. 더 긴 입지 지연이 선택되면 그 지연에 맞는 epoch 수를 R9에 기록한다.

100k에서는 동결된4-arm 대조를 목표로 한다. 해당 모형에서 효과가 없는 경우에도 동일 조건의 결과를 유지한다. 신호·수요·성장계수를 결과에 맞춰 변경해 양의 효과를 만들지 않는다. 대형 runs의 순서는 작은 discriminating case → 활성 peak window → 한24h → 후속 epoch → 다른 도시다.

원본 출발 calendar의 time-window와 factorized OD를 보존한다. 대표 출발시각으로의 투영이 필요하면 그 오차를 별도 연구 identity와 E1/E5 시간관측에 포함한다. source census가 같다는 이유만으로 동일 입력 시간법칙이라고 하지 않는다.

### 7.2 우회로–미래 수요 실험의 비교

Y(b,g)를 해당 사전 고정 관측량이라 하자. b는 bypass 유무, g는 지연 피드백 유무다.

\[
\Delta_{\rm fixed}=Y(1,0)-Y(0,0),
\qquad
\Delta_{\rm feedback}=[Y(1,1)-Y(0,1)]-\Delta_{\rm fixed}.
\]

이는 synthetic model 안의 개입 비교다. Y는 총 person travel time, source 대비 누적 완료, unmet, bottleneck queue, 다음 요청 trips, 접근성/stock 등을 각각 사용한다. 완료한 사람의 평균만 개선되고 더 많은 사람이 미완료인 경우를 함께 드러낸다.

초기 master population/주거·일자리·service capacity, stochastic stream, 외생 수요를 paired arm에서 공유한다. 물리적으로 허용되는 내생 변화만 그 이후 갈라지게 한다. 새 외부 유입은 따로 계상하여 induced-demand와 섞지 않는다. 실제 empirical causal effect로 확대하지 않는다.

### 7.3 현재는 고정하지 않는 값과 고정하는 시점

law 선택에 의존하는 dt, velocity/context bins, braking parameters, 정보 반경·latency, reroute refractory, 성장 time scale과 fleet 공급은 R3–R4에서 원문/기존 가정/식으로 선택하고 R9에서 동결한다. 이번 문서는 그 값이 이미 검증됐다고 주장하지 않는다.

R9에서는 실제 case 수, 각 horizon, 메모리/스레드, 실행당·누적 비용 예산까지 동결한다. 계획의 기본 행을 결과에 따라 무제한 확장하지 않는다.

원본 제품 기준은 변경하지 않는다. 새 연구용 제안 오차는 다음과 같이 사전 고정하여 사용한다.

- 기존 integer owner/seat/cargo partition은 exact; binary64 보존 검사는 해당 baseline의 기존 허용오차를 그대로 계승한다.
- 새 approximate law의 **수치 해상도 비교 목표**: 전체 person-leg source를 분모로 하는 누적 완료 차이 sup_t|F_coarse−F_fine|≤10^-3. 누적 flux 차이 목표도10^-3이며 person, physical vehicle, vehicle-equivalent, kg별로 같은 단위의 고정 source에 정규화한다. source가0인 경우의 절대오차 또는 적용 제외 규칙은 R9에서 고정한다.
- 같은 완료 owner의 통행시간 차이는 p95≤max(1s, reference p95 통행시간의1%)를 제안한다. unmatched/censored 질량을 함께 보고하므로 이 조건만으로 통과하지 않는다.
- 속도 평균·표준편차와 queue-length 등 다른 관측의 단위별 tolerance는 R9에서 실제 범위·reference에 맞춰 별도로 동결한다. dimensionless 분모의 zero/vacuum 규칙을 명시한다.
- numerical resolution discrepancy와 독립 ordered-reference에 대한 closure error는 별도 열로 기록한다. 위 수치는 새로운 연구의 수치 목표이며 원본 제품 tolerance의 대체가 아니다.
- closure 개선은 사전 고정 held-out 판별량에서 adjacent-resolution discrepancy를 넘는 효과와 불변량을 함께 요구한다. 기존 반례를 실패한 채 aggregate 지표만 맞추면 핵심 결손은 남는다.

목표가 미달이면 해당 의존성을 수정하고 동일한 기준으로 재검증한다. 기준을 바꿔야 할 과학적 이유가 생기면 원 실패를 보존하고 버전·이유·영향을 기록한다. 기준 변경을 이전 기준의 성공으로 표현하지 않는다.

## 8. Rust 구조와 자원 설계

### 8.1 소유권과 재사용

기존 코드에서 먼저 재사용할 영역:

- metroflow-rust: kinetic/causal/causal_routing/lagged_growth, v1_calendar/v1_journey/v1_road/v1_stage/v1_history, native city/access/geometry.
- metroflow-headless: active_kinetic, pair/gap/marked transport, AKM3 finite_volume/owner spans/dynamic_carriers/routed/connected_scale, two_speed.
- metroflow-control: standalone dispatch, manifest, plan, native registry.
- frontend: receipt 표시, 입력·실행 요청, 오류·미완료 표시. 물리나 scientific statistics를 계산하지 않는다.

정확한 module/path 및 API는 C2의 현재 소스 조사에서 확정한다. 이 계획은 구현되지 않은 공통 trait나 CLI를 현재 기능처럼 제공하지 않는다. 기존 native module을 실제 호출하는 adapter를 우선한다.

native receipt에는 source/code/model/scenario/service identity, 실제 소비 kernel, population/owner/footprint 단위, numerical parameters, observed execution과 미지원 이유가 들어간다. frontend는 ready/running/completed/blocked/error 상태와 completed/active/pending/unreleased/unsupported를 Rust 출력 그대로 표시한다. 결과가 없으면 빈 화면에서 새 물리값을 만들지 않는다. subprocess 부재·실패는 오류로 반환한다.

### 8.2 비용과 병렬화

- SoA, CSR, 공유 immutable route/geometry, dense index, arena·workspace 재사용, sparse active frontier를 실제 hot path에 적용한다.
- 전체 source를 자르지 않고 streaming calendar/owner activation으로 실행한다. inactive source를 버리는 downsampling은 경량화에 포함하지 않는다.
- new kernel의 scalar baseline을 먼저 고정하고 SIMD lane 사용량·same-state/오차·allocator를 측정한다. 루프 형태만으로 벡터화를 주장하지 않는다.
- Rayon은 독립 read/proposal에 사용하고 shared capacity·FIFO·owner commit은 결정적인 병합 규칙을 사용한다. thread별 reduction 순서가 달라지면 exact parity와 numerical equivalence를 구분한다.
- independent experiment batch와 한 도시 내부 병렬화는 서로 다른 결과다. 기존 two-speed에서 intra-run parallel이 불리했던 근거를 반영해 cached scalar를 기본 출발점으로 둔다.
- source/retained state/workspace/checkpoint가 동시에 존재하는 peak를 계상한다. hot loop zero-allocation은 실측 목표이며 전 실행의 무할당 주장과 구별한다.
- 무한 유입·정체에서 영구 O(1) history를 약속하지 않는다. 미래 소비에 필요한 이력의 충분성/보존 조건을 먼저 유도하고 살아 있는 의무와 필요한 event history에 대한 비용을 제시한다.

### 8.3 측정 계약

동일 model·geometry·demand·seed·horizon·관측·achieved error를 고정한다. 실제 host/build/ISA/thread, wall 및 CPU, RSS, AS, accounting, allocations, retained/peak rows, tick p50/p95, route p99, checkpoint encode/decode·I/O를 기록한다.

부하 있는 성능 주장은 최소3회 반복의 중앙값과 범위를 쓴다. 전체 wall에는 준비·입력·결과·checkpoint 비용을 포함하고 solver-only 값은 별도 열에 둔다. 모든 physics case를 비용상3회 반복할 필요는 없으며 성능 주장을 지탱하는 고정 workload만 반복한다.

연결100k의24h 목표는 wall≤7200s, peak RSS≤8GiB이다. 원본은 AS≤8GiB, internal accounting6GiB도 유지한다. 연구 후보도 같은 외부 한계를 목표로 삼고 내부 계상 의미가 다르면 명시한다. 복수 day는 각 day의 budget과 총 누적 비용을 함께 보고한다. 12배 simulation/wall 비율은 목표 비율이며 benchmark 예측이 아니다.

## 9. 원본 V03 수선의 명확한 경계

기존 v1_road.rs는 set_phase_storage_budget에서 bytes/size_of::<Part>()로 logical row quota를 만들고 check_state_codec에서 압축 packet의 decoded logical parts도 센다. 이미 DictionaryKeys/SharedKeys와 streaming 검증이 있다. 2026-11-30 frontier의 byte trace가 cap 안이라는 사실만으로 quota를 완화해 안전하다고 결론내리지 않는다.

1차 경로는 기존 cap 아래서 실제 소비되는 순서·owner·route·birth·partial-service 의미를 유지하는 구조 감소다. 기존 병합 census와의 차이, 적용 가능한 domain, 불가능한 예를 명시한다. 같은 raw 데이터 복제를 다른 buffer로 옮기는 것은 해소가 아니다.

기존 K15의 no-cap-raising와 사용자 물리·자원 기준을 기본으로 유지한다. representation-aware accounting이 필요하다는 결과가 나온다면 이는 **별도의 수학적·정책 제안**이다. 실제 shared backing, 동시 scratch, validation/recovery, allocator overhead의 상계를 먼저 제시하고 원 cap의 규범/구현 역할을 확인한다. 이번 계획 또는 구현 편의만으로 해당 변경을 자동 적용하지 않는다. 적용 전 필요한 선택은 그 구체적 결과와 함께 제시한다.

검증 단계는 원 checkpoint 복구 → 실패 전이의 동일 physics 비교 → 지속 활성 구간에서 상태/작업량 성장 측정 → 의미 있는 더 긴 구간 → 원본 하루다. 한 tick 전진, quota 이름 변경, 다른 surrogate의 완주를 원본 blocker 해결로 표시하지 않는다.

원본 exact 표현에서 원하는 감소를 얻지 못하면 그 유한 결과를 보존한다. 다른 law의 제어된 근사 연구는 P/S 경로에서 자기 identity로 계속한다. 보편적 불가능성 주장은 정확한 양화·완결 증명·비자명성·장애 기작·과학적 귀결·원전 대조·독립 검토가 있을 때만 채택한다.

## 10. 완료 기준과 종료 규칙

| 판정 축 | 완료에 필요한 근거 | 미달 시의 정확한 결과 |
|---|---|---|
| 원동기·기초 | 원문 출처와 A1–A7/Q1–Q5 대응; 선택 law와 closure의 가정/증명/한계 | 새로운 초안 또는 부분 정초 |
| KINETIC_FOUNDATION | 선택된 공통 law가 열린 링크·junction·velocity/gap·first passage에 실제 사용되고 반례 및 정밀화 계약 충족 | scoped local law 또는 unresolved bridge |
| COUPLED_CITY | 같은 연결100k city identity에서 수단별 실제 service, causal route, 지연 update, 후속 수요 traffic, checkpoint/replay; source/residual 모두 보존 | 기능·규모별 partial, first-order 참조 통합의 별도 성과 |
| 서비스 지원 | car/bus/noncar/freight의 선언 law, 실제 admissible 경로의 양의 수송, owner 보존, 모든 unsupported 원인의 분류 | capacity/timetable/path 불가능과 model-unsupported를 나눠 보존 |
| 자원·수치 | 같은 오차의 전체 wall/RSS/AS/accounting, 활성시간 및 하루 정밀화, 독립 holdout | 해당 workload의 구현/수치/자원 blocker |
| ORIGINAL_V03 | 원 release matrix3×3 actual24h, 3개8h 비교와 원 tolerance·장부·replay·자원 전체 충족 | 기존0/9,0/3부터 실제 완료분만 갱신 |
| 배포·저장 | native Rust 소유, frontend-only, stage commit/push 확인, 복구 가능한 compact backup | 저장/환경 blocker를 과학 판정과 별도 기록 |

세 과학·제품 판정 축을 하나의 완료 백분율로 합치지 않는다. 새 연구 후보의 제품 채택, full workspace CI/main merge/release는 해당 근거를 준비한 뒤 별도의 구체적 결정으로 다룬다. 계획만으로 release를 승인하지 않는다.

실행 시 단계별 실질 산출물을 commit하고 push 후 remote ref를 확인한다. 병렬 작업의 공유 계획·게시만 직렬화한다. 기존 complete 증거를 재감사하는 반복을 만들지 않고 실제 변경 의존성에 주검증과 위험에 필요한 독립 검토를 적용한다.

같은 실패를 같은 코드로 반복하지 않는다. 새로운 진단·수정·판별량이 생긴 경우 수정과 실행을 이어간다. 사전 선언한 주후보와 구별되는 대안의 결과를 닫은 뒤 새 후보를 이름만 바꿔 자동 추가하지 않는다. 실패한 경로의 종료가 독립 P/S/X 경로의 종료를 뜻하지 않는다. 끝에는 실제 해결·부분 해결·남은 최소 의무를 기록하고 자동 AKM5를 열지 않는다.

백업은 이전 검증된 base를 참조하는 incremental bundle와 최소 입력/증거/manifest를 우선한다. 복원 가능성과 checksum을 확인한 뒤 **같은 내용의 독립 중복본만** 정리한다. 현재 incremental의 base, 유일한 실패 입력·checkpoint, 원문 증거는 삭제하지 않는다. 날짜가 오래됐다는 이유로 base를 삭제하지 않는다.

## 11. 최초 착수와 권고 순서

다음 연구 실행의 첫 구체적 작업은 R1/R2의 유지된 근거를 재사용한 뒤 R3/R4에서 **K02 실패의 full-upstream/empty-downstream 최소 상태를 열린 경계 law로 다시 구성하는 것**이다. 동시에 S 경로에서는 noncar의 실제 support 경로와 bus return/timetable cut을 같은 원 source에서 설계하고, X 경로에서는 기존 source consumer의 반복 전개에 대해 exact structural reduction 조건을 조사한다.

첫 검토 산출물은 문서 수가 아니라 다음 세 가지다.

1. 하류가 열렸을 때 실제속도·경계 readiness가 어떻게 생기는지 보여 주는 구성과 명제.
2. unsupported 질량을 실제로 줄일 수 있는 mode/service 연산과 불가능성 증거의 구분.
3. 원본 row 증폭의 특정 생성·소비 경로를 줄이는 exact 구성 또는 적용 불가의 구체적 반례.

그 뒤 작은 동일 법칙의 통합 도시와 우회2×2 실험을 실행하고, 검증된 연결을 큰 도시로 확장한다. 최초 목적이 성능과 상호작용 설명을 함께 요구하므로, 빠른 고정경로 full-day만으로 종료하지 않는다.

## 12. 근거·문헌·계획 작성 검토

### 프로젝트 원전

- [최초 PRD](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/PRD.md), blob f8cc371410ca0e24b0947cda3d6772787efddc7a.
- [최초 spec](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/specs/001-metroflow/spec.md), blob 626b78acad7cafe1f3eadb8166bffb98550e0172.
- 같은 commit의 docs/TRAFFIC_DYNAMICS_DESIGN.md, docs/ROUTING_AND_LEARNING_DESIGN.md, docs/CITY_GENERATION_DESIGN.md.
- [Constitution](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/65245008af2387a8ce56e72d54a198394de3eee2/memory/constitution.md), blob 7c78e214c9558bcb1023854e55025f1c554aadee.
- [AXIOMATIC_FOUNDATIONS_KO.md](https://chatgpt.com/library?file_id=libfile_9f7479b0bb0481919cdc47f1a33c9a0f&account_id=personal): 2026-10-24 v0.1, 29038B metadata, 282 lines를 이번 계획에서 직접 읽음. 원문의 초기 이론 초안 지위를 유지한다.
- docs/akm/RESEARCH_SSOT_KO.md, docs/akm2/RESEARCH_SSOT_KO.md, docs/akm3/RESEARCH_SSOT_KO.md 및 K01–K15 report.
- [K15 종합](../akm3/K15_TERMINAL_SYNTHESIS_20261130_KO.md), [K14 원본 실패](../akm3/K14_PRODUCT_CONTRACT_20261130_KO.md), [K08 feedback 범위](../akm3/K08_PASSAGE_LUTI_20261129_KO.md).
- [Rust 복구](../research/RUST_BACKEND_RECOVERY_20261130_KO.md), artifacts/rust_backend_recovery_20261130/DISPOSITION.json.
- docs/v1/PLAN.json v1.1.55; scenarios/v1/release_matrix.json.
- noncar/service: docs/v1/d01/IMPLEMENTATION_KO.md, docs/v1/c02/DAY_SCENARIOS_KO.md, docs/v1/V03_HANDOFF_KO.md, crates/metroflow-rust/src/v1_engine.rs, crates/metroflow-headless/src/akm3/dynamic_carriers/connected_scale.rs. 역사적 src/metroflow/v1/demand.py, scenarios.py, release_inventory.py는 의미 조사용으로만 읽음.
- 원본 표현: crates/metroflow-rust/src/v1_road.rs의 set_phase_storage_budget, check_state_codec, exact_merge_census, SharedKeys/DictionaryKeys.

### 필요한 범위의 1차 문헌

검색/확인일2026-11-30. 아래 문헌은 설계 기준이며 MetroFlow의 증명을 대신하지 않는다.

1. Chiarello, Piccoli, Tosin, [A statistical mechanics approach to macroscopic limits of car-following traffic dynamics](https://arxiv.org/abs/2106.15863), IJNLM137,103806(2021), DOI10.1016/j.ijnonlinmec.2021.103806. FTL/OV의 상대 시간척도에 따라 다른 거시 law가 유도되는 특정 kinetic 구성. 본 프로젝트의 owner·junction closure는 별도 의무다. 이번에는 abstract와 저자/게재정보를 직접 확인했다.
2. Jin, [Continuous formulations and analytical properties of the link transmission model](https://arxiv.org/abs/1405.7080), DOI10.1016/j.trb.2014.12.006. triangular FD·누적경계·invariant junction law의 연결과 non-invariant junction의 문제를 다룬다. 일반 continuous-velocity kinetic law의 동치 근거로 쓰지 않는다. 이번에는 abstract 및 주장의 범위를 직접 확인했다.
3. Yperman et al., [The Multi-Commodity Link Transmission Model for Dynamic Network Loading](https://www.mech.kuleuven.be/cib/verkeer/dwn/pub/P2006A.pdf). first-order kinematic wave·route commodity·경계 누적량의 참조. 논문의 단순 node/고정 route 가정과 현 모형의 차이를 R2에서 적용 식별로 기록한다. 이번에는 원문 서론·모형 정의를 확인했다.

### 작성 시 확인과 미실행

계획 작성에서 현재 HEAD/branch/원문/pins를 확인하고 독립적인 세 검토를 수행했다: 최초 동기·범위, 코드와 blocker 원인, 이론 접합·명제 설계. 지적을 반영해 초기 PRD와 후대 kinetic 요구를 구분했고, full-transit 최적할당 확대를 제외했으며, K03 유한 미완료와 K02 흡수 정체를 분리했다. 계획에 관한 검토이며 신규 정리의 독립 증명 검증이 아니다.

새 simulation, 신규 theorem 검산, physics 수정, full CI, native scheduler 변경, 원본 release 실행은 NOT_RUN이다. 구현·과학 PASS를 이 계획에서 새로 선언하지 않는다.

보호된 기준 파일 SHA-256:

| 파일 | SHA-256 |
|---|---|
| docs/v1/PLAN.json | 80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313 |
| scenarios/v1/release_matrix.json | 1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a |
| docs/akm3/PLAN.json | 6005c5902d29a1faac37e0d62e232ffd0e8971240c0fd364ae063652bc5ceab3 |
| docs/akm3/RESEARCH_SSOT_KO.md | 562bfb93fd4e2900b7825c9ae808ddb768ac72630c754b3792b614d3ce60d32d |

본 요청의 완료물은 이 연구계획과 기계 판독용 제안이다. 실행 authority는 명시적 연구 착수 시 이관한다. 현재 native plan 명령은 AKM3를 읽으므로 이 제안을 자동 실행하거나 검증한 것으로 보고하지 않는다.
