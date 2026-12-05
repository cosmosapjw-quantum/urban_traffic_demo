# MetroFlow: RKTE 기반 내부상태·주행 중 적응 경로 선택 연구계획

작성일: 2026-12-05, Asia/Seoul. 계획 버전: 1.0.0.

**상태: 제안된 유한 연구계획. 실행 활성화 전.** 이 문서는 사용자가 요청한 새 연구 구상과 원리·공리의 실제 비판적 재검증을 담는다. 새 물리 모형의 구현·도시 실험 완료를 뜻하지 않는다. 고정 DAG는 `PLAN.proposed.json`의 A01–A12이며, 과학적 근거와 출처 identity는 `SOURCES.json`, 이번에 수행한 재검증은 `CRITICAL_REVALIDATION_KO.md`에 둔다. 기존 `docs/qim/PLAN.json` 1.4.0과 Q05 결과는 변경하지 않는다.

**목표:** 차량별 내부상태가 인과적으로 시간진화하고, 그 상태에 따른 합법적인 주행 중 경로 선택이 도시의 실제 흐름을 바꾸며, 바뀐 도시장이 다시 차량의 관측·내부상태·행동을 바꾸는 유한비용 Rust 시뮬레이터를 개발한다. 미시 운동법칙 → kinetic/mesoscopic 상태 → 통과시간·경로비용 → 도시 피드백의 연결에는 명시적인 정확성 또는 근사오차 조건을 부여한다.

**구조:** Q05의 차량 atom·경로·도로 저장량·물리적 사건시계를 재사용한다. RKTE의 positive preparation/test pairing, causal generator, predictive reduction을 차량·도로에 적용한다. 작은 연속속도 물리 참조계와 도시 규모 사건 모형 사이의 대응을 먼저 결정한 뒤 구현한다.

**기술 경계:** 과학적 계산·입력 준비·스케줄링·계측·실험 제어는 Rust. Python은 기존 frontend·직렬화·시각화·배포 도구에 한정한다. RKTE 응용의 Python 계산을 생산 경로에 import하지 않는다.

## 1. 이번 조사에서 확정한 연구 위치

### 1.1 원래 목표는 무엇이었나

저장소 최초 설계 `049236458fdb5a7e327b0e494ab5f5cc3ad25b61`은 2026-03-26 KST에 persistent citizen, mesoscopic 교통, generalized-cost routing, 조건부 재탐색, 접근성 및 지연 도시발전을 함께 제시했다. `ROUTING_AND_LEARNING_DESIGN.md`에는 active-matter closure라는 표현과 density, queue, pressure, alignment EMA, urgency, preference, noise가 실제로 있다. 당시 문서는 목표 구조다. 그 문서만으로 연속 kinetic 모형의 구현을 주장하지 않는다. [H01–H02]

2026-10-24의 active-meso 구현은 이산 활동도와 양의 통행시간 비용을 도입했다. 같은 날의 공리 연구는 그 두 상태 폐쇄식을 원래 공리와 구별하고, 연속 위치·속도, 차종·목적, 유한 정보, 양의 분포, gap 상관, potential의 의미 구분, 상하향 결합을 정식화했다. 원 공리 원문은 `AXIOMATIC_FOUNDATIONS_KO.md v0.1`이며 이번에 전체 282줄을 재열람했다. 예전의 원문 미발견 기록은 후속 AKM2 복구 및 이번 재열람으로 해소되었다. [H03–H05]

이후 KCMB/AKM의 국소 생성자–모멘트 연결, AKM2의 조건부 gap/통과시간, AKM3의 도시 계산 및 실패 증거, AKM4의 목표 분리가 이어졌다. 특히 birth–velocity의 주변분포만으로 선택된 flux를 결정할 수 없다는 반례는 새로운 내부상태 압축에서도 직접 재사용한다. [H06–H10]

현재 기준은 QIM-KW와 Q05다. `a3a27ade61db0355a592771ead61b6c636231515`에서 로컬·origin HEAD가 같고 작업트리가 clean임을 확인했다. Q05는 이산 QIM 모델의 통합 관측·재시작·미디어 패키지를 한정 검증한 상태이며, 일반적인 연속속도 kinetic limit 또는 전체 release 수용을 뜻하지 않는다. [H11–H12]

### 1.2 지금 코드에 이미 있는 것

- `QimAtom`의 안정된 `id`, 경로 tag, offset, birth, enter, ready target과 도로의 FIFO·footprint·backward-hole 상태.
- Rust의 `route_after_step`: 새 링크에 들어간 차량의 지나온 prefix를 보존하고 이후 suffix를 바꾸는 루틴.
- 출발시 경로 선택, 정보 refresh, 절대·상대 gain, switch cap, cooldown, 합법 회전, 같은 목적지, 경로 registry.
- 물리적 anchor clock, 완전한 canonical state/restart, Q05의 실제 route probe와 관측 데이터.

현재 anchor/event-clock 설정은 en-route 경로를 명시적으로 거절한다. 따라서 필요한 것은 기존 함수의 단순 활성화가 아니라 사건시각·가용 정보·기존 downstream claim·차량/경로 owner·checkpoint의 일관된 결합이다. 현재의 전역 sampled queue 정보 역시 원 공리 A3의 차량별 공간적 정보 제한과 동일하지 않다. [H12]

### 1.3 재검증이 바꾼 우선순위

이번에 실제로 확인한 두 연결 문제를 A03의 필수 과제로 올린다.

1. **통과시간과 출구속도의 불일치.** 링크 안의 finite-response 통과시간과 달리, 다음 링크에는 실제 characteristic의 출구속도 대신 자유속도 또는 0을 넘긴다. 두 링크로 나눈 것만으로 같은 연속 운동법칙의 통과시간이 달라지는 정확한 반례가 있다.
2. **비용 의미의 불일치.** routing의 `L/v` 기준과 physical finite-response 통과시간은 다르다. 가속에 든 시간이 queue delay에 섞일 수 있고, ballistic proxy의 경로 순위와 characteristic의 순위도 다를 수 있다.

이것은 수 보존 실패나 Q05 실행 실패로 재분류하지 않는다. QIM의 선언된 사건 폐쇄식과 더 강한 연속 운동·same-generator 비용 주장의 차이다. 반례·수식·코드 위치·교정 범위는 재검증 문서에 제시한다.

## 2. 선택한 연구 경로와 완료 범위

### 2.1 선택

**기존 QIM carrier에 내부상태를 붙이고, 작은 물리 참조계와의 검증된 대응을 통해 확장한다.** 전 도시의 고차원 `(s,v,정보,활동도,gap)` 격자를 먼저 만들지 않는다. 기존 atom은 차량 정체성과 통과·점유 사건을 보존하고, 독립 배열은 필요한 내부상태를 보존한다. 이 선택은 이번 계획의 제안이며, 사용자에게 이미 선택받은 설계로 표시하지 않는다.

비교한 경로는 다음과 같다.

| 경로 | 얻는 것 | 결정 |
|---|---|---|
| 기존 `enroute=on`만 활성화 | 기존 suffix 탐색 재사용 | anchor/information/claim의 현재 부적합성이 남으므로 연구 목표를 충족하지 못한다. |
| 처음부터 전 도시 full phase-space/전 차량 pair solver | 높은 표현력의 참조 가능성 | 상태·상관 차원의 곱과 검증 범위가 크게 늘어난다. 이번 생산 경로로 선택하지 않는다. |
| marked QIM + 작은 kinetic 참조 + 관측량별 대응 | 실행 가능한 도시, 실제 내부상태, 확인 가능한 물리 연결 | **선택한 경로.** 대응이 실패하면 범위를 명시하고 그 결과에서 종료한다. |

### 2.2 최종 결과는 세 축으로 판정한다

1. **ADAPTIVE_CITY:** 실제 시간에 진화하는 내부상태, 가용 정보, 합법 en-route 선택, 양방향 도시 흐름, 재시작을 구현한다.
2. **MATERIAL_KINETIC_BRIDGE:** 명시한 연속 운동/내부 제어 참조계와 생산 사건 모형 사이에서 선택한 관측량의 정확성 또는 통제된 오차를 입증한다.
3. **EXECUTION_COST:** 고정 수요·정확도·모형 아래서 계산 및 메모리 예산을 지킨다.

첫 축의 성공만으로 둘째 축을 완료 처리하지 않는다. 둘째 축이 국소 참조계에서만 닫히면 그 한정 결과와 도시 투영의 열린 의무를 함께 남긴다. 목표 범위를 줄여 놓고 원래 목표를 달성했다고 보고하지 않는다. 이 DAG는 그 경우에도 유한한 연구 판정에서 종료하며 새 노드를 자동 생성하지 않는다.

## 3. 공리계: 유지할 원리와 추가할 명세

공리는 허용 모형 계열을 정하는 modelling commitments다. 반응률·선호·충돌 kernel·교정 계수까지 유일하게 도출하지 않는다. RKTE도 carrier·preparation·허용 operation·물리 source/readout·causal domain을 먼저 지정하도록 요구한다. [K01]

| 원 공리 | 유지할 내용 | 새 계획에서 구체화할 내용 |
|---|---|---|
| A1 연속 운동 | 도로 위 `(s,v)`, 단위, 합법 경계, 유한 가속도 가정 | finite characteristic의 출구속도·통과시간 전달과 stop-line 경계층/사건 근사를 분리한다. |
| A2 유형·목적 | 차종, 목적, 허용 경로와 물리 한계 | 초기 생산 재탐색은 car 여정에 적용; bus의 정류장 순서와 freight tour는 보존한다. |
| A3 유한 정보 | source/release/decision 시각과 유한 causal support | 실제로 받은 관측, 정적 지도, 사전 공지 일정, 개인 기억을 구별한다. |
| A4 양의 분포 | empirical measure·positive preparation·정의된 관측 | 활동도, 실제 속도, 통행시간, queue와 물리적 차량수의 의미를 고정한다. |
| A5 상관 | leader/gap 및 필요한 joint state를 소거하지 않는다 | 국소 참조의 상관이 도시 축약에 미치는 잔차·반례를 검사한다. |
| A6 potential 구분 | mechanical potential, 행동비용, value function | 줄(J), 초(s), 가속도(m/s²), 무차원 activation을 혼용하지 않는다. |
| A7 상하향 결합 | 동일 물리 원인의 이중계산 없이 causal feedback | 실제 deposit→관측→내부 진화→정책→실제 흐름의 폐회로와 개입 실험을 정의한다. |

추가 명세는 유한 결정 빈도, 정보/경로 owner, 상태를 충분히 포함한 restart, receiver별 reduction, 자원 소모 실패의 의미다. 이들은 추가 자연법칙이 아니라 실행 가능한 모형의 계약이다.

## 4. RKTE에서 차용할 수학적 구조

### 4.1 상태와 검사함수

이론 참조계의 차량/운전자 여정 상태를

\[
z_i=(e_i,s_i,v_i,c_i,d_i,\xi_i),\qquad
\xi_i=(a_i,\chi_i,b_i,\sigma_i)
\]

로 둔다. `c`는 차종·물리 class, `d`는 목적/여정 단계, `a∈[0,1]`는 activation, `chi`는 필요한 기억, `b`는 가용 정보의 명시적 축약, `sigma`는 물리 참조계의 제어 mode다. 생산 모델에 이 네 내부 좌표를 모두 별도 배열로 넣는다는 뜻은 아니다. A06에서 실제 future tests가 구별하는 정보만 남긴다. 현재 `QimAtom.id`는 vehicle-trip identity다. 이번 생산 범위의 기억은 여정 안에서 유지하며, trip 시작의 초기화 규칙을 둔다. 여정 사이 영속 운전자 기억은 현재 id가 이미 제공하는 기능으로 간주하지 않는다.

고전적 차량 상태공간의 양의 measure `F`와 검사함수 `phi`의 pairing을

\[
\langle\phi,F\rangle=\int\phi(z)\,F(dz)
\]

로 정의한다. 차량 atom의 counting empirical measure `F=sum_i delta_(z_i)`는 이 구조의 한 실현이다. 차량수는 단위 test의 pairing이며, person journey·freight quantity·PCU와 별도 장부를 갖는다. RKTE의 일반적인 positive-functional 표기에서는 외부 좌표 `x=(e,s,v,c,d)`와 내부 test `phi_x(xi)`를 나누어 `integral F_x(phi_x) dmu(x)`로 쓸 수 있다. 두 표현의 carrier와 정규화를 명시하며, 내부 좌표를 measure와 functional에 중복 계수하지 않는다. 관측 projection의 조건부 평균·vacuum 처리도 명시한다.

내부상태에는 어떤 intervention으로 준비할 수 있는지, 무엇이 그 상태를 읽고 변환하는지, 어떤 미래 교통 관측량이 이를 구별하는지가 함께 따라야 한다. 출력에 영향을 주지 않는 spectator state는 제거한다. [K01]

### 4.2 하나의 생성법칙

정칙 구간과 명시한 junction/route transfer에 대해

\[
\frac{d}{dt}\langle\phi,F\rangle
=\langle v\partial_s\phi+\mathcal A[F,G,\mathcal E]\partial_v\phi
  +g_\xi\cdot\nabla_\xi\phi,F\rangle
 +\mathcal C[F,G;\phi]+\mathcal J[F;\phi]+\mathcal S[\phi].
\]

`G`는 필요한 leader/gap 또는 joint law다. 이 식을 `f` 하나만의 닫힌 PDE라고 주장하지 않는다. 실제 유한 carrier 계의 empirical weak balance와, one-particle 또는 moment closure는 서로 다른 주장이다. 수송·행동·source에 적용하는 시간은 모두 시뮬레이션 물리시간 seconds다. 우주론의 2 Gyr나 comoving 단위를 복사하지 않는다.

### 4.3 활동도: 정보 반응과 물질적 구동의 구분

첫 후보는 실제 사용 가능한 입력 `u_i(t)∈[0,1]`에 대해

\[
\tau_{a,c}\dot a_i=u_i-a_i,\qquad \tau_{a,c}>0
\]

이다. active cosmology의 실제 `live_pm.py`도 이 종류의 내부상태를 시간진화시킨다. [K02–K03]

교통 입력의 구체적 첫 후보는

\[
r_i=\left[\frac{\widehat T_i-T^{\rm ref}_i}
 {\max(T^{\rm ref}_i,t_*)}\right]_+,
\qquad u_i=\frac{r_i}{r_*+r_i},
\]

이다. `T_hat`는 가용 정보 아래의 현재 suffix 예상시간, `T_ref`는 명시한 자유 통과 참조, `t_*>0`는 seconds 단위의 정규화 기준, `r_*>0`는 무차원이다. 목적지에 이미 도착한 차량은 별도 흡수 상태로 처리한다. 이 반응식은 **제안된 행동·제어 가설**이며 A1–A7에서 유일하게 도출한 법칙이 아니다.

활동도가 재탐색 gain 문턱/검토 강도를 바꾸는 것은 적응적 행동 실현이다. 활동도가 실제 가속·견인력까지 바꾸는 물질적 active model을 주장하려면 다음 국소 참조를 별도로 연결한다.

\[
\dot s=v,\qquad \dot v=(U\sigma-v)/\tau_v,
\quad 0\xrightarrow{\alpha}1,\quad1\xrightarrow{\nu}0.
\]

국소 동결 계수에서 `(E sigma,E v,E sigma v,E v²)`의 정확한 폐쇄는 기존 KCMB/공리 연구에서 재사용한다. 실제 finite acceleration clipping·leader feedback·`alpha(a)`를 도입하면 그 test 공간의 불변성을 다시 검사한다. 기존 네 모멘트가 계속 exact라는 가정은 하지 않는다.

기계적 해석에서는 `m U sigma/tau_v`를 공급된 구동력, `m v/tau_v`를 저항력으로 분리할 수 있다. 구동 power `m U sigma v/tau_v`와 소산 `m v²/tau_v`의 실제 ledger를 둔다. 유한 연료 `E`를 붙여 구동을 제한하면 생성자가 바뀌므로 원래 국소 moment closure의 범위를 다시 적는다. route cost를 에너지로 간주하지 않는다. [H04,H06; 재검증 R06]

### 4.4 정확한 내부 update와 lazy 평가

가용 입력이 `[t_n,t_{n+1})`에서 상수일 때

\[
a_{n+1}=u_n+(a_n-u_n)e^{-\Delta t/\tau_a}
\]

는 정확하고 `[0,1]`을 보존한다. `expm1`을 이용해 작은 `Delta t/tau`의 소거 오차를 줄인다. 정보 도착, link entry, route commit, 목적지 흡수 등 **held driver를 바꾸는 모든 사건**에서 구간을 분리한다. 사건 직전까지 이전 driver로 `a(t^-)`를 전진하고, 정해진 순서로 사건을 반영한 뒤 새 `u(t^+)`를 저장한다. 양의 tau에서 activity 자체를 순간 jump시키지 않는다. 마지막 입력 하나를 전체 과거 구간에 소급 적용하는 lazy update는 허용하지 않는다.

같은 입력의 여러 구간은 affine map `a↦r a+b`를 합성할 수 있다. profile·tau·입력 history가 실제로 같을 때만 공유한다. `tau=0`은 연속 ODE 계산을 생략하고 현재 가용 driver를 즉시 읽는 **별도 명시적 limit mode**다. 미래에야 알려지는 `u_(n+1)`를 현재 의사결정에 선사용하지 않는다.

## 5. 정보·경로·도시장의 결합

### 5.1 관측과 실제 상태

물리 상태 `X(t)`에서 실제 density/flow/queue/experienced passage를 `M(t)=P(X(t))`로 계산한다. 차량이 쓰는 것은 별도의 채널

\[
Y_i(t)=\mathcal O_i\{M(s),s\le t\}
\]

이다. 채널은 source time, release time, spatial support, age, static prior와 관측되지 않은 비용을 구별한다. 사전에 발표된 폐쇄 일정은 알려진 외생 입력으로 허용하며 미래의 실제 혼잡 상태와 구별한다.

같은 가용 정보·내부상태·정적 제약·난수 key에 대해 같은 결정 법칙을 적용한다. 인과원뿔 밖 변화와 미공개 report를 바꾼 두 세계는 정보가 도착하기 전까지 같은 결정을 해야 한다. 내부 활성화와 도시 field의 동시 갱신은 정해진 한쪽 trace/사건 순서로 평가하고, 정의되지 않은 same-tick 대수적 순환을 만들지 않는다.

생산 후보는 shared observation snapshot과 차량별 handle/작은 기억이다. 전체 링크 비용 배열을 차량마다 복사하지 않는다. 공유할 수 있는 key에는 실제 정보 집합·버전·차종·정적 제약이 들어간다. 서로 다른 belief를 편의상 한 cohort로 합치는 것은 A06의 오차 증거가 있어야 한다.

### 5.2 경로 선택 알고리즘의 첫 후보

1. 실제 link-entry 사건의 물리시각에서 내부상태를 그 시각까지 전진시킨다.
2. 현재 링크와 이미 수행한 prefix를 고정한다. 실제 다음 turn/footprint service를 소급 변경하지 않는다.
3. 모든 검토 시도에 적용되는 next-review clock과 남은 평가 budget을 검사한다.
4. 현재 suffix와 **하나의 합법 대안**을 첫 후보 집합으로 삼는다. 기본 `K=2`는 이번 제안의 유한 후보 정책이며 원 공리가 아니다.
5. 대안 탐색은 명시한 frozen-belief surrogate에 대한 shortest path다. finite-response/대기시간의 forward 재평가는 같은 정의의 predictor로 두 suffix 모두에 적용한다. 내부상태 의존 미래 비용의 전역 최적해를 주장하지 않는다.
6. 첫 결정 문턱 후보는 `gain >= max(g_abs,g_rel*T_old)*(1+kappa*(1-a))`, `kappa>=0`이다. `g_abs`는 s, 나머지 계수는 무차원이다. 초기 비교에서는 기존 `g_abs=60s,g_rel=0.15,max_switch=2`를 보존하고 `kappa`와 `tau_a`만 사전 지정한 작은 격자에서 비교한다.
7. 선택이 받아들여지면 route handle, vehicle registry, 현재 atom의 suffix/offset 관계를 하나의 commit으로 갱신한다. 실패·거절·동일 경로·no-path도 평가 횟수와 cooldown에 기록한다.

현재 코드의 물리 node 재방문 금지는 정책 제약이지 일반적인 turn-state shortest path 정리가 아니다. 회전 제한 때문에 물리 node를 다시 방문해야 하는 합법 경로가 있을 수 있다. A05에서 turn-state와 방문 제약의 의미를 명시하고, no-path 결과도 `no_admissible_suffix_under_policy`와 실제 물리적 단절을 구별한다. [L04]

실제 도로 입구/출구가 막혔을 때는 기존 receiving supply와 hold 상태가 이동을 제약한다. 탐색 실패 시 기존 경로가 아직 합법이면 유지하고, 합법 경로가 없으면 상태와 수요를 보존한 hold를 반환한다. 미래 정보를 조회하거나 차량을 삭제하지 않는다.

### 5.3 양방향 feedback의 실질적 정의

\[
X\longrightarrow(\rho,q,\text{passage})
\longrightarrow\text{causal messages}
\longrightarrow(a,b,\text{policy})
\longrightarrow\text{accepted physical turns}\longrightarrow X'.
\]

위 화살표 각각을 실제 로그/상태 transition으로 확인한다. 링크 색이나 비용 배열만 바뀌고 실제 점유·유량이 바뀌지 않으면 bottom-up 효과를 구현한 것으로 처리하지 않는다. 도시 신호·통행 제한·지형·기존 접근성/지연 LUTI는 별도 외생/내생 owner를 갖는다. 동일 차량 상호작용을 explicit pair force와 mean-field force에 중복 추가하지 않는다.

같은 OD 실험에서는 land-use·수요 재생성을 고정한다. 기존 느린 도시 피드백과의 연결은 별도의 **두 epoch 유한 연결 검사**로 수행한다. 바뀐 수요가 포함된 실험을 같은-OD routing 효과로 해석하지 않는다.

## 6. 먼저 확정할 정리와 비용 계약

### T1. 활동도 domain 보존과 contraction — derived

`tau>0`, `a0∈[0,1]`, measurable `0<=u<=1`이면 적분 해의 두 비음수 weight 합이 1이므로 `0<=a(t)<=1`. 같은 입력에 대한 차이는 `exp(-t/tau)`로 감소한다. 동결 입력 update와 affine 합성도 이 범위에서 정확하다. Lipschitz driver에서만 상수 입력 한 스텝 오차 `<= L_u[h-tau(1-exp(-h/tau))] <= L_u h²/(2tau)`를 사용한다. report jump에는 구간을 분리한다.

### T2. 단위 test와 junction 보존 — 조건부 derived

유한차원·시간독립 내부 generator `Q`와 `t>=0`에 대해, 열벡터 convention에서 비대각 원소가 비음수이고 열합이 0이면 `exp(tQ)`는 양의 질량보존 연산자다. 시간의존 rates에는 실제 propagator 또는 piecewise-constant composition을 사용한다. Junction 선택 kernel은 합법 출구와 hold를 합쳐 1이 되도록 한다. 실제 승인된 이동은 한 container에서 한 번 빼고 다른 container에 한 번 넣으므로

`N(t)=N(0)+N_admitted(t)-N_exited(t)`.

이 명제는 gap safety, deadlock 해소 또는 모든 수요 완료를 함께 증명하지 않는다. 그것들은 별도 관측·의무로 남긴다.

### T3. 예측 축약의 정확성 — RKTE 재사용, 적용은 A06

retained map `M_t`와 실제 evolution `X_t`에 대해

\[
M_t(F)=M_t(G)\Rightarrow
\partial_tM_t(F)+DM_t(F)X_t(F)
=\partial_tM_t(G)+DM_t(G)X_t(G)
\]

및 모든 허용 junction/route/context transfer `K`에서 `M^-(F)=M^-(G) => M^+(KF)=M^+(KG)`를 요구한다. State-dependent event의 enabling condition, 발생시각·선택도 retained state/history를 통해 factorize해야 한다. reduced IVP의 유일성, 유한 event 수와 terminal readout factorization 아래 interval/event 귀납으로 동일 projected history를 얻는다. 확률 모형은 projected jump kernel·hazard의 일치와 uniqueness in law를 필요로 한다. 독립 난수로 뽑은 두 표본경로의 동일성을 주장하지 않으며, pathwise equality에는 공통 외생 무작위화까지 포함한다. 고정 계수의 국소 exact closure만으로 도시 전체 또는 topology 변경 후의 exact closure를 주장하지 않는다. 유한차원·낮은 비용은 이 정리에서 자동으로 나오지 않는다. [K01]

정확한 조건이 실패하면 어떤 joint information/memory를 잃었는지 반례로 특정한다. 근사로 유지할 때는 receiver와 시간 범위에 맞는 defect bound를 붙인다. routing guard 근처에서는 작은 residual이 작은 경로 결과를 보장하지 않으므로 guard margin 또는 사건별 민감도 조건을 함께 검사한다.

### T4. 실패를 포함한 검토 횟수와 탐색비용 — derived

모든 평가 시도가 최소 간격 `Delta_review>0` 뒤로 next-review 시각을 이동시키고 trip별 평가 cap `B_eval`을 가지면

\[
R_i(T)\le\min\{B_{\rm eval},1+\lfloor T_i/\Delta_{\rm review}\rfloor\},
\quad S_i\le\min\{B_{\rm switch},R_i\}.
\]

successful switch만 세는 cap은 이 상계를 주지 않는다. turn-expanded graph의 정점/간선을 `V',E'`라 하면, 동결된 정적 비음수 surrogate에 대한 현재 `BinaryHeap` 중복 삽입 방식의 보수적 query 비용은 `O((V'+E') log(2+V'+E'))`다. Closure-window 조회 및 시간의존 edge 평가 비용은 별도로 더한다. 적절한 indexed decrease-key binary heap에서는 `O((V'+E') log V')`를 쓸 수 있다. 시간의존 FIFO query는 arrival function의 단조성과 충분한 label state를 따로 명세한다.

추가 adaptive 비용은 query 비용의 평가별 합에 `sum_r sum_{p in P_r} |p| C_passage`, 내부상태/history 전진, 관측·snapshot 처리, 경로 materialization·registry 비용을 더한다. 전체 실행비용에는 기존 도로 사건과 최초 출발 경로 준비도 추가한다. `C_passage`는 A03의 실제 한 링크 forward propagation 비용이다. 공유/cache가 실제로 성립하는 항만 줄인다. 실제 시간 예측에는 settled labels, relaxations, heap ops, cache misses, route bytes를 계측한다.

wall timeout과 결정적 work cap을 구별한다. 전자는 실행 중단/보존을, 후자는 명시한 bounded-rational policy의 결과를 뜻한다. 둘을 같은 no-path로 합치지 않는다.

### T5. 비용 근사와 결정 안정성 — 조건부 derived

고정된 동일한 허용 path 집합에서 모든 경로의 비용 오차가 `epsilon_P` 이하라면, 근사비용의 최적 경로는 원 비용에서 `2 epsilon_P` 이하의 regret를 갖는다. 증명은 선택 경로와 원 최적 경로 각각의 오차를 삼각부등식으로 더한다. 이는 **그 frozen query**의 결과다.

실제 guard를 `G=T_old-T_new-B(T_old)H(a)`, `B(T)=max(g_abs,g_rel*T)`, `H(a)=1+kappa*(1-a)`로 둔다. `a,a_tilde∈[0,1]`와 비용·activity 오차 상계 `epsilon_o,epsilon_n,epsilon_a`에 대해

\[
|G-\widetilde G|\le[1+(1+\kappa)g_{\rm rel}]\epsilon_o
 +\epsilon_n+\kappa B(\widetilde T_{\rm old})\epsilon_a.
\]

원래 guard margin이 이 전체 상계보다 클 때 같은 결정을 보장한다. 문턱 자체를 정확히 고정했을 때만 두 비용 오차의 합으로 줄어든다. margin이 없으면 상태·비용의 임의로 작은 변화가 경로를 바꿀 수 있다. 이를 전체 도시 travel-time의 균일 오차 정리로 확대하지 않는다.

### T6. 정보의 비예견성·완전한 restart — 조건부 derived

정책을 실제 release된 정보가 생성한 filtration에 적합하게 정의하면, 같은 가용 입력에 같은 정책/난수 key를 적용한 결정은 같다. 같은 미래를 재현하려면 `a,last_update,held_driver,belief handle,source/release queue,next_review,remaining budgets,route registry,physical claims,RNG key/counter,pending proposal와 입력 epoch,동시각 stable ordering,model/config identity`를 모두 보존한다. observer를 켜는 것과 이 transition state를 추가하는 것은 별도 변화다.

## 7. 고정 DAG — 정확히 12개 노드

```mermaid
flowchart TD
  A01["A01 원전·공리·관측 계약"] --> A02["A02 물리 내부상태 생성자"]
  A01 --> A04["A04 인과 정보·기억"]
  A02 --> A03["A03 속도·통과시간 연결"]
  A03 --> A05["A05 경로 사건·도시 피드백"]
  A04 --> A05
  A02 --> A06["A06 축약·오차·비용 정리"]
  A03 --> A06
  A04 --> A06
  A05 --> A06
  A06 --> A07["A07 Rust 상태·재시작"]
  A07 --> A08["A08 주행 중 적응 결합"]
  A08 --> A09["A09 검증된 최적화"]
  A08 --> A10["A10 반례·안정성·수렴"]
  A09 --> A11["A11 도시 비교 실험"]
  A10 --> A11
  A11 --> A12["A12 terminal 결과 종합·종료"]
```

각 노드는 하나의 연구 결과를 소유한다. 그림은 통상적인 실행 순서를 표시한다. A12는 성공만 기다리는 gate가 아니라 A01–A11의 완료·제한·반증·blocked **terminal status를 모으는 마지막 join**이다. 선행 claim 실패는 blocked 상태로 후속에 전파하며 A12 종료를 막지 않는다. R1–R10/C1–C10은 필요한 내부 절차로 매핑하며 노드의 10배 또는 20배 하위 DAG를 만들지 않는다. 문헌 조회·검산·review·commit·backup은 각 노드의 작업이며 별도 연구 노드가 아니다. A01의 원전 조사와 비판적 재검증은 이번에 수행했지만, 아래 연구/구현 노드들의 실행을 완료한 것으로 표시하지 않는다.

### A01. 원전·공리·carrier/개입/관측 계약

**선행:** 없음. **질문:** 원래 목표 중 무엇이 공리·직접 유도·조건부 closure·실행 모델인가?

**작업:** H01–H12와 K01–K06의 authority/identity를 고정한다. A1–A7 각각에 generator, units, 허용 intervention, 실제 receiver를 연결한다. Q05의 동결 비교 입력, car/bus/freight 적용 범위, 새로운 모델 identity와 비활성 기존 경로를 고정한다. 재검증 문서의 R01–R10을 이 노드의 근거로 사용한다.

**산출물:** 본 계획, source register, 공리별 compatibility 표와 세 축의 완료 정의. 코드의 현재 존재와 실제 검증 범위를 분리한 interface map.

**수용:** 부재했던 원전은 실제 Library identity로 확인; 모든 물리적 claim이 원전/유도/코드/실행 중 하나로 연결; Q05와 새 모델의 acceptance 혼용이 없음.

**반례/종료:** RKTE minimal information을 finite-cost theorem으로 해석하거나 `a`를 energy/velocity와 동일시하면 그 claim을 교정한다. 사료 부재는 해당 lineage 주장만 unresolved로 남긴다.

**비용/구현 경계:** 문서·read-only source만. 현재 연구 상태 조사 결과는 이번에 확보했다. active PLAN·runtime·historical evidence는 변경하지 않는다.

### A02. 물질적 내부상태 생성자와 안전한 국소 참조

**선행:** A01. **질문:** 어떤 내부상태가 실제 제어와 운동을 매개하며, 그 법칙이 positivity·유한 가속·안전·구동 장부와 양립하는가?

**입력:** 기존 PDMP/KCMB local generator, 원 A1/A2/A5, RKTE positive preparation. 후보 활동도 ODE와 class별 물리 파라미터.

**작업:** 동결 계수 local moment closure와 정상분포를 재사용하고, clipping·`alpha(a)`·leader feedback를 한 번에 섞지 않고 각각 어떤 test를 추가로 요구하는지 계산한다. `m dv/dt=F_drive-F_drag-F_brake-mg dh/ds`와 fuel/외부 source 장부를 정의한다. 작은 한 도로/두 차량 참조에서 reachable history tube에 대한 안전집합의 전방 불변성을 검토한다. 최종 정지거리 차이만으로 transient collision safety를 판정하지 않는다.

**산출물:** generator·IC/BC·parameter regime, 단위 및 source balance, 재사용 가능한 positive internal update, 국소 physical reference. 신규 파일 후보 `crates/metroflow-rust/src/v1_qim_internal_reference.rs`; 기존 `v1_kcmb.rs`와 `characteristic`를 재사용한다.

**수용/시험:** constant driver의 analytic relaxation, alpha/nu=0 경계, vacuum, speed bounds, finite-start memory, matched physical state/different internal preparation, actual acceleration/energy receiver. `tau_a=0` limit과 positive tau를 혼동하지 않는다. 안전 admissible interval이 비면 `NONVIABLE_INPUT`과 실제 조건을 반환한다.

**비용/종료:** 원시 참조는 최대 64 차량, 4 링크, 1200 physical s의 고정 검사군이다. 작은 참조를 전체 도시 pair engine으로 확대하지 않는다. 일반적인 인간 행동/모든 traffic state의 first-principles 유도는 주장 범위에 넣지 않는다.

### A03. 같은 characteristic의 출구속도·통과시간·비용

**선행:** A02. **질문:** 현재 QIM의 free-motion/stop-line 사건 근사를 어떤 수준에서 물리 참조와 연결할 수 있는가?

**작업:** 이번 재검증의 segmentation·free-exit velocity·ballistic rank 반례를 고정 regression으로 만든다. 자유 구간은 `Passage { elapsed_s, exit_speed_m_s }`를 함께 계산하고 연속 구간을 이어 붙인다. queue boundary의 감속·정지·재출발을 resolved layer 또는 명시된 boundary approximation으로 정한다. `wait>2s`에 의한 speed reset을 물리 법칙으로 해석하지 않는다. 실현된 free traversal과 제약 대기를 서로 겹치지 않게 측정하고 routing predictor의 기준을 맞춘다.

**접점:** 기존 `v1_qim_road.rs::qim_traversal`, `characteristic`, receiving target, `v1_qim_route.rs::free_time/route_after_step`, `v1_prepare_city.rs`의 route costs. 현재 함수명은 관측된 것이며 `Passage` 반환형은 제안이다.

**수용:** 무정차 동일 도로의 인위적 link 분할에 대한 continuation test; v0=0/v0=U; 아주 짧은 링크; 실제 braking bound; 0/2s 부근 대기; FIFO carry; 단위. 새 active longitudinal law를 켤 경우 해당 참조와 finite first passage의 오차 범위를 보고한다.

**반례/종료:** queue boundary를 해상하지 못하면 continuous-velocity claim을 road interior/free traversal로 한정하고 그 boundary defect를 보존한다. material bridge 축 전체를 PASS로 승격하지 않는다.

**비용:** 원래 6-input exact cache를 확장할 때 exit-speed identity도 보존한다. 새 파라미터를 binning하는 최적화는 A06/A09 전에는 하지 않는다. per-link `O(1)` propagation을 목표로 하되 실제 cold/hot 비용을 측정한다.

### A04. 차량별 가용 정보·활동도·기억

**선행:** A01. **질문:** 전역 truth를 oracle로 쓰지 않고 각 차량의 내부상태를 진화시킬 수 있는가?

**작업:** observation kernel의 source time, delivery latency, 공간 support, prior, 공지된 일정, history forgetting rule을 명세한다. 실제 정보 도착을 기준으로 piecewise-constant exact activity update를 수행한다. 내부상태가 받은 정보와 실제 비용의 차이를 별도로 저장한다. 같은 source/latency/profile의 snapshot만 공유한다.

**제안 interface:** `ObservationRef { profile_id, epoch, source_time_s, release_time_s }`, `InternalStateView`, `advance_internal_to(id,t)`, `apply_observation(id,obs)`. 신규 책임 파일 후보 `v1_qim_information.rs`, `v1_qim_internal.rs`.

**수용/시험:** 미래 report 변조, 공간 support 밖 사고, 미공개 report, stale update, out-of-order delivery, NaN/음의 시각, duplicate message, 도착 후 차량, fixed driver/입력 jump. causal-driver availability가 같은 두 세계의 pre-release 행동은 exact equality.

**비용:** per-vehicle full-network 비용 벡터를 금지하고 shared sparse snapshot+작은 개인 상태를 우선한다. observation 양과 지연 queue 길이는 source contract의 유한 값으로 계산한다. 관측 범위/기억을 예산 통과를 위해 사후 축소하지 않는다.

**종료:** finite belief가 posterior의 충분통계라는 증명이 없으면 명시된 인지 축약으로 유지한다. 그것을 정보 인과성의 실패와 혼동하지 않는다.

### A05. 합법 suffix·사건 순서·도시 양방향 결합

**선행:** A03,A04. **질문:** 활동도·belief가 실제 차량의 이후 운동과 도시 흐름을 바꾸면서 과거 상태를 소급 변경하지 않는가?

**작업:** 기존 link-entry `route_after_step`를 기준으로 physical-entry/정보-release/내부-update/route-proposal/commit의 순서를 정한다. 전체 macro-step의 끝에서 얻은 미래 관측을 앞선 `e.end` 결정에 사용하지 않는다. 기존 CFL 아래 한 step의 이동 범위 및 이미 잡힌 claim을 분석하여 필요한 최소 사건 경계를 선택한다. 실제 turn-state legality와 방문 정책을 분리한다.

**산출물:** `RouteDecisionContext`와 `RouteProposal { vehicle_id, event_time, old_handle, new_handle, expected_gain_s, info_ref, reason }`, 성공·거절·hold의 결정표, self-consistent city source/readout map.

**수용/시험:** 동일 timestamp, current link 고정, 이미 예약한 downstream footprint, merge 포화, 경로 소멸, 고립 OD, bus/freight route 보호, goal absorption, 사회적 평균장과 직접 상호작용 중복 금지. 한 차량의 실제 turn 변화가 다른 차량의 이후 메시지와 결정에 도달하는 두 단계 개입을 보인다.

**비용/종료:** K=2 첫 후보; 추가 후보는 이 노드의 고정 비교 안에서만 평가하고 노드를 늘리지 않는다. no-path는 물리 단절/정책 제한/미관측/작업 budget exhaustion을 분리한다. global DUE 또는 모든 운전자의 time-dependent 최적성을 요구하지 않는다.

### A06. 관측량별 축약·사건 오차·유한 실행비용

**선행:** A02,A03,A04,A05. **질문:** 어떤 정보를 실제로 압축할 수 있고, 그 판단이 미래 경로/통과시간 및 계산비용에 어떤 보장을 주는가?

**작업:** unit count, route/arrival, internal response, actual passage, source/controller readout를 seed tests로 둔다. 같은 retained fibre의 derivatives와 transfer를 비교한다. birth–velocity/gap·mean-activity/context-change 반례를 재사용한다. 정확한 finite test closure가 없으면 receiver defect와 guard margin을 계산한다. failed search를 포함한 T4와 route registry memory bound를 증명한다.

**산출물:** 하나의 `ProjectionContract`—정확한 검사함수, 조건부 근사, 허용 파라미터/시간/경계, observer별 tolerance, invalidation 조건. 물리 reference→QIM 대응이 성립하는 범위를 여기서 결정한다.

**수용:** 순간 모멘트 일치만으로 미래일치를 선언하지 않음; topology/context 변경의 test invariance, event enabling/time/selection 및 projected jump law의 factorization을 확인; coupling을 끄는 baseline reduction; 오래된 history의 생략 오차 또는 완전한 상태 보존. guard 근처는 분리된 event comparison으로 검증한다.

**비용:** `N_active`, `V'`, `E'`, 평가 횟수, message 수, unique route bytes의 함수로 시간·메모리식을 제시한다. 평균 차수, cache hit 또는 sparse support를 관측 없이 상수로 취급하지 않는다.

**종료:** `EXACT_FOR_TESTS`, `CONTROLLED_APPROXIMATION`, `ROUTING_ONLY_PROJECTION`, `UNRESOLVED_BRIDGE` 중 하나를 근거와 함께 정한다. 뒤의 두 결과는 material-kinetic 전체 목표의 부분 결과다. 이 판정 때문에 새 DAG를 생성하지 않는다.

### A07. Rust 내부상태 owner·canonical state·재시작

**선행:** A06. **질문:** 새 상태가 실제 native solver의 충분한 실행 상태로 구현되는가?

**파일:** 제안 `v1_qim_internal.rs`, `v1_qim_information.rs`; 기존 `v1_qim_engine.rs`, `v1_qim_route.rs`, `v1_qim_stream.rs`, `bin/metroflow-qim-run.rs`를 필요한 범위에서만 변경한다.

**작업:** stable vehicle-trip id keyed SoA와 trip-start 초기화, bounded scalar state, shared info/route handles, 다음 review 시각·남은 budget·입력 history composition을 구현한다. model/config identity를 새 버전으로 분리한다. physical callback과 passive diagnostic을 분리한다. root/frontend wheel에 과학적 Python fallback을 추가하지 않는다.

**수용/시험:** legacy mode는 기존 road law·routing schedule·canonical codec·state ordering까지 보존하여 기존 state/과학 관측 exact parity를 검사한다. 새 모델에서 `kappa=0` 또는 en-route off는 이 legacy 복원과 다르다. 새 모델의 uninterrupted/resume exact state; 미전달 메시지·RNG·pending proposal을 포함한 boundary checkpoint; stale handle·불일치 config·잘못된 state version의 명시적 거절; duplicate id; zero/empty population을 검사한다.

**검증 명령:** 제안된 test 이름을 구현한 뒤 `cargo test -p metroflow-rust --features native-cli adaptive_internal`, `cargo test -p metroflow-rust --features native-cli adaptive_restart`. 현재 존재하거나 통과한 test라는 뜻은 아니다.

**비용:** activity+clock+handle의 hot state는 첫 설계 목표 128 B/active vehicle 이하. 전체 109,308 vehicle legs를 모두 resident로 두는 보수적 수치라도 13,991,424 B이다. snapshot/route/allocator/capacity 비용은 별도 추가하여 8 GiB 전체 예산을 검사한다. 실제 active peak가 더 작다는 추정을 메모리 증거로 대신하지 않는다.

### A08. 실제 anchor-clock en-route 결합

**선행:** A07. **질문:** 기존 guard가 막은 domain을 물리 의미를 보존하면서 실제 실행 가능한가?

**작업:** A05의 chronological decision protocol을 native event path에 연결한다. source/carrier 입구·출구·정보의 epoch와 route tag commit을 맞춘 뒤에만 새 config의 en-route guard를 허용한다. A03의 passage/exit-state 연결을 해당 모델 identity에서 통합한다. activity가 바꾼 proposal이 실제 미래 turn에 사용되는지 확인한다.

**수용/시험:** departure→여러 entry→결정→hold→merge→arrival의 짧은 native run; anchor/report cut 변화; dt cut 변화; 재시작을 중간 decision 직전/직후에 삽입; 이전 예약 claim과 불일치가 없음. current route+alternative의 예측·실현 시간을 구분한 실제 probe.

A02의 물질적 내부 제어가 국소 참조에만 있고 도시에는 routing propensity만 들어간 경우, 자유 통과시간 대응을 통과해도 물질적 내부상태의 도시 통합을 완료 처리하지 않는다. 채택한 생성자·관측량·유효구간과 아직 이식하지 않은 항을 A06/A12에 명시한다.

**검증 명령:** `cargo test -p metroflow-rust --features native-cli adaptive_route`; affected legacy `qim` tests. 무관한 전체 저장소 재검증은 확대하지 않는다.

**비용/종료:** rejected evaluation도 next-review와 work ledger를 갱신한다. event work explosion이면 마지막 유효 checkpoint와 work attribution을 남기며 수요/정확도를 줄이지 않는다.

### A09. 동일 모형·동일 오차에서 병렬화·벡터화·경량화

**선행:** A08. **질문:** 변경된 모형을 바꾸지 않고 hot cost를 줄일 수 있는가?

**작업:** scalar Rust를 기준으로 activity affine batch/SoA, 정확한 캐시 key, immutable route arena, route handle 재사용, independent search scratch, deterministic proposal commit을 비교한다. common destination의 static admissible lower bound를 재사용할 수 있으나 시간의존 query의 최적 정책으로 오인하지 않는다. SIMD와 Rayon은 병목별로 채택한다.

**수용/시험:** scalar vs optimized same-input state/decision equality 또는 A06의 명시한 floating-point 오차; 1/2/4/8 thread; cold/warm cache; 실패 탐색을 많이 만드는 적대 입력; unique path 증가. deterministic total ordering과 RNG key가 있으면 실행 순서에 의존하지 않아야 한다.

**비용:** wall, CPU, peak RSS, allocations, queue peak, labels/heap ops, throughput, route bytes를 실제 측정한다. 고정 workload는 일반 탐색/실패 다발 2개이며 각 최대 10,000 active trips·20,000 query contexts다. scalar 1-thread와 최적화 후보 하나의 1/2/4/8-thread, cold/warm 각각 1회 warmup+3회 측정으로 **2×(1+4)×2×4=80회**, 각 120 wall s/8 GiB 상한이다. 최대 합 9,600 wall s다. 이 작은 benchmark 수요는 전체 도시 acceptance의 대체물이 아니다. 20% 이상의 개선은 선호 목표일 뿐 정확성 허가나 반드시 달성할 정리가 아니다. 이득이 없으면 scalar/serial 경로를 유지한다.

**종료:** 근사 binning/FP32를 도입하려면 값의 근접성뿐 아니라 guard 안정성·restart·receiver error를 확인한다. 빠른 실패가 실패 이유를 숨기는 최적화는 채택하지 않는다.

### A10. 작은 반례·기억 식별·지연 안정성·수렴

**선행:** A08. **질문:** 내부상태와 피드백이 필요한 정보를 실제로 보존하며, 물리적 불안정성과 수치 오류를 구분할 수 있는가?

**고정 검사군:** (i) 단일 도로/분할, (ii) 지연 leader 2차량, (iii) 2경로 우회, (iv) bottleneck merge, (v) 공지/미공지 폐쇄와 정보 도착, (vi) 같은 현재 macrostate/다른 내부 history. 각 계열 최대 64 차량·4 링크·1200s를 기본으로 하며 topology가 필요한 merge fixture는 그 명세의 최소 graph만 사용한다.

**활동도/지연 판별 격자:** `tau_a={0,120,600}s`, 추가 정보 latency `{0,60,300}s`, activation coupling `kappa={0,1,4}`의 27조합. 값은 경험적 교정치가 아니라 연구용 stress grid다. finite-radius/support 위반 검사는 별도의 한 쌍 개입으로 수행한다.

**수치 검사:** physical dt `{5,2.5,1.25}s` 중 각 fixture CFL이 허용하는 공통 3수준; 짧은 링크/6.2 m rank witness는 `{0.5,0.25,0.125}s`를 사용한다. 이 역시 실제 class 최고속도와 CFL을 먼저 확인한다. 정보 refresh `{60,30,15}s`는 모형의 데이터 이용률 변화이며 road discretization 오차와 분리한다. 내부 ODE는 piecewise exact; driver hold approximation은 관측 설계로 명시한다.

**유한 case table:** 각 case는 최대 두 coupled/preparation run이다. 6개 계열의 nominal 6 cases; 계열 (iii),(vi)만 27점 격자를 적용하여 중복 nominal을 제외한 52 cases 추가; 6계열에서 두 추가 road dt로 12 cases; 계열 (iii),(vi)에서 두 추가 refresh로 4 cases; 공간 support/미공개 정보/zero coupling/frozen-state 비교 4 cases를 둔다. **총 78 cases×최대 2 runs=156 short runs**와 6개의 지정 checkpoint continuation으로 **162회 이하**, 각 60 wall s/8 GiB다. 축을 전부 곱하지 않는다. 합계 상한은 9,720 wall s다. case ID·쌍의 intervention·nominal 중복 제거는 JSON에 고정한다.

**수용:** 정해진 conservation/domain/causal assertions; smooth free passage의 수렴; guard-event 변화의 계측; restart equality. 다른 상태·입력·난수는 같게 두고 activity의 모든 행동/물리 receiver coupling을 끄면 그 activity 차이의 결정 효과가 사라져야 한다. `alpha(a)` 등 물리 제어가 남아 있으면 `kappa=0`만으로 이 control이 되지 않는다. Frozen-state control은 시간진화와 초기 정적 이질성을 구분하며, 서로 다른 값을 freeze한 두 실행의 차이가 반드시 사라진다고 요구하지 않는다. 지연으로 생긴 경로 진동은 자동으로 실패 처리하지 않고, refinement에서 유지되는지·개입으로 이동하는지 분석한다. [L02–L03]

**종료:** 내부state가 spectator이거나 static nuisance parameter로 설명되는 경우 그 범위의 필요성 주장을 철회한다. 합성 witness의 성공을 실제 운전자 인지상태의 경험적 식별로 확대하지 않는다.

### A11. 고정 수요의 실제 도시 비교와 느린 피드백

**선행:** A09,A10. **질문:** 새 모델이 기존 실제 도시에서 실행되며, 새 연결·정보 이력·활동도에 대한 다른 예측을 재현 가능한 비용으로 내는가?

**기본 입력:** Q05의 103,000-person evolved city, 동일 OD/calendar/seed7, 24h, baseline 1586 링크와 합법 detour 1587 링크. 이 입력을 원래 frozen 100,000-person V03 acceptance로 재명명하지 않는다. 입력 byte hash와 semantic relation을 함께 보존한다. [B01]

**Primary 조건:** 도시 결과와 독립적으로 `tau_a=120s,kappa=1,추가 정보 latency=60s,refresh=60s,a0=0,t_*=1s,r_*=1`을 첫 연구점으로 고정한다. 기존 switch cap=2/cooldown=300s와 별도로 `B_eval=32/trip`을 두어 실패 시도도 제한한다. 이 값은 경험적 calibration이 아니다. A02/A04의 admissibility가 실패하면 parameter를 도시 결과에 맞춰 재선택하지 않고 해당 primary claim을 blocked/restricted로 닫는다. 물리 class와 제어 rates는 A02의 하나의 채택된 모형 identity를 모든 arm이 공유한다.

**유한 full-day matrix:** H0/H1 각각에서 (B0) **새 transport와 B2의 내부진화를 공유하되 en-route만 off**, (B1) en-route+instantaneous activity, (B2) en-route+finite memory, (B3) en-route+초기 activity 고정의 4 arm: 8회. B1/B3은 activity 시간법칙만 바꾸며, B1의 algebraic `a=u`는 알려진 driver 사건에서 평가하고 B3은 `a0=0`을 유지한다. Q05는 별도 archive reference이며 새로운 B0 두 cell을 대체하지 않는다. B2의 policy/internal seeds 11,23에 대해 H0/H1 4회, B2 seed7의 road dt 2.5/1.25s에 대해 H0/H1 4회로 **총 16 full-day cells**다. OD/calendar seed7은 고정한다. deterministic 모형에서 seed가 소비되지 않으면 동일 실행을 반복하지 않고 그 네 cell을 `not_applicable`로 닫는다. B2–B0는 같은 새 물리법칙에서 en-route 효과, B2–B1/B3는 선언된 내부 시간법칙의 효과다. 실제 longitudinal law도 activity에 의존하면 그 차이는 routing뿐 아니라 물리 제어 경로를 함께 포함한다.

**느린 연결:** H0/B0와 H0/B2의 동일한 epoch-0 출력은 위 matrix에서 재사용한다. 기존 QIM LUTI/접근성 consumer에 각각 전달하고 topology·외생 shock·scheduler를 고정해 epoch 1만 arm별 한 번 실행한다. **추가 full-day 2회**, 즉 arm별 정확히 두 epoch다. epoch-0 identity가 재사용 조건에 맞지 않으면 무단 재실행을 늘리지 않고 연결 검사를 blocked로 닫는다. source/feedback ledger를 비교하며 이것은 same-OD contrast와 별도 해석한다.

**관측:** vehicle/person/freight 수지, 완료·미완료 분모, 링크 density·flow·정체 유지시간, route choice/switch/failed evaluation, known vs predictor vs realized time, mean/p95/max/분포, activity distribution/history, 도달 불능 원인, energy/passage defect가 정의된 scope, wall/RSS/작업량.

**수용:** 각 run 7200 wall s/8 GiB의 기존 hard cap, 동일 모형·오차 조건, source/config/binary/input identity, 실제 exit/restart/residual. 최대 완료 mean/p95 개선을 pass 조건으로 삼지 않는다. 악화·분배·진동·tail 증가 역시 물리 결과일 수 있다. whole-city 완주 실패는 보존과 구분하여 보고한다.

**계산 계획:** matrix 16회(32 serial wall-hours) + 느린 epoch 2회(4시간) + B2/H0,H1의 mid-day checkpoint continuation 2회(각 같은 7200s cap, 합4시간)로 **도시 campaign 최대 20 invocations·40 serial wall-hours**다. 이 수는 실제 예상 실행시간이 아니라 각 hard cap의 합이다. A09의 80회와 A10의 162회를 더한 A09–A11 상한은 총 262 invocations·163,320 s(45시간 22분)다. 앞 노드의 작은 유도·구현 검사는 이 benchmark/campaign 합과 별도다. Q05의 관측 약 9분/arm을 새 모델의 보장 실행시간으로 외삽하지 않는다. 원래 예산을 못 맞추면 계산 성과를 부분 결과로 닫는다.

### A12. 한 번의 종합 판정과 연구 종료

**선행:** A01–A11이 각각 실행 완료 또는 근거 있는 제한·반증·blocked terminal 상태. **작업:** 성공 의존성과 달리 모든 terminal 결과를 수집하여 세 축을 별도로 판정하고 채택 모델·유효범위·남은 의무를 한 개의 결과 문서로 정리한다. A02/A03 참조, A06 projection, A10 반례, A11 실험을 한 claim→evidence 표로 연결한다. 실제 run이 확보된 범위에서 기존 frontend로 MP4/PNG/summary/timeseries/route probes/manifest를 만든다. 없는 실행을 시각화로 대체하지 않는다.

**수용:** 실제 구현·계산·증명된 내용과 미해결 내용을 분리; 가용 정보와 actual cost 분리; interpolation/물리시간 표시; 실패 로그 보존; state/binary/source/input identity. 새 renderer, 추가 UI framework, 자동 후속 epoch 또는 새 연구 노드를 만들지 않는다.

**게시·보존:** 각 완료 노드의 결과를 commit/push하고 remote SHA를 확인한다. 백업은 변경분을 포함하는 검증된 복구 경로를 유지한다. 오래된 bundle은 포함 관계와 복원 가능성이 확인된 중복만 정리하며 unique negative evidence를 보존한다. main merge·release는 이 계획의 연구 종료와 별도다.

## 8. 전체 DAG의 비증식·중단·재개 규칙

- 노드 집합은 A01–A12로 고정한다. 새 관측·반례는 해당 owner 노드의 근거/의무로 넣는다.
- 노드 내부에서 명확한 구현 오류·수학 오류를 수정할 수 있다. 결과를 바꿀 새 진단 없이 같은 실패를 반복하지 않는다.
- 모형 선택은 A02/A05의 명시한 후보와 A10/A11의 유한 matrix 안에서 한다. 실패를 이유로 새로운 solver·서비스·도시·문헌 프로젝트를 자동 추가하지 않는다.
- 수학적 실패, 수치/근사 실패, 구현 실패, 실행환경/자원 실패, 입력 의존성 실패를 나눠 기록한다. 조건부 결과는 그 조건으로 채택하고 강한 주장을 대체하지 않는다.
- 각 node는 `VERIFIED_SCOPED`, `RESTRICTED_RESULT`, `REFUTED_HYPOTHESIS`, `BLOCKED_DEPENDENCY` 중 근거에 맞는 결과를 낼 수 있다. scoped 성공과 전체 목표 달성을 구분한다.
- 선행의 필요한 claim이 실패하면 그 claim에 의존하는 작업은 실행하지 않는다. 독립된 연구는 기존 노드 안에서 계속할 수 있고, 마지막에 어느 목표가 미완료인지 보고한다.
- DAG는 최종 판정에서 종료한다. 후속 연구는 이 결과를 바탕으로 새 사용자 목표가 있을 때만 별도로 설계한다.

## 9. 파일·interface·검증의 최소 경계

| 책임 | 기존 관측 파일 | 제안된 변경/신규 책임 |
|---|---|---|
| free passage·storage·transfer | `crates/metroflow-rust/src/v1_qim_road.rs` | elapsed+exit state, 명시된 queue boundary |
| routing·query·route registry | `crates/metroflow-rust/src/v1_qim_route.rs` | individual context, bounded evaluations, prefix-preserving commit |
| 물리 사건·codec | `crates/metroflow-rust/src/v1_qim_engine.rs` | internal/message/proposal owner와 새 model identity |
| 내부상태 | 기존 carrier id 재사용 | **제안** `v1_qim_internal.rs` |
| 정보 전달 | 기존 route observer 재사용 | **제안** `v1_qim_information.rs` |
| 작은 물리 참조 | 기존 `v1_kcmb.rs`, characteristic | **제안** `v1_qim_internal_reference.rs` |
| 관측 | `v1_qim_stream.rs`, controller의 `qim_review.rs` | 실제 activation/history/review reason·known/predicted/realized costs |
| 화면 | `frontend/src/metroflow_frontend/spatial.py` | 기존 SVG에 native 관측을 표시; 수치 계산 재구현 없음 |

후속 구현 test는 각 node가 명명한 실제 assertion을 먼저 만들고 그 행동 실패를 확인한 뒤 고친다. import/build 실패를 물리 반례로 보고하지 않는다. 문서/JSON의 구조 검사는 과학적 유효성 검사를 대신하지 않는다.

## 10. 미해결 연구 선택의 현재 처리

이 계획은 작업을 시작하기 위해 사용자에게 다시 물어야 하는 항목을 만들지 않는다. 다음은 노드가 실제 연구로 결정해야 할 항목이다.

- 활동도 입력의 물리/행동 해석과 파라미터: A02/A04의 후보 가설과 A10의 사전 고정 stress grid로 비교한다. 경험적 교정은 데이터가 확보되지 않았으므로 주장하지 않는다.
- stop-line의 미시 감속층과 QIM jump의 연결: A03에서 conditional resolved/approximate boundary로 판정한다.
- finite belief·joint moments의 충분성: A06의 fibre/receiver 검사로 판정한다.
- hardware optimization: A09의 실제 동일 입력 측정으로 선택한다.
- 도시 효과의 부호와 안정성: A11에서 결과로 관측한다. 좋은 결과를 얻도록 acceptance를 바꾸지 않는다.

## 11. 핵심 원전

완전한 commit/blob/Library/source SHA와 검사 범위는 `SOURCES.json`에 있다. 아래는 읽기 편의를 위한 주요 링크다.

- [H01 최초 routing 설계](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/ROUTING_AND_LEARNING_DESIGN.md)
- [H04 연속속도·공리 gap 유도](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/123b22062bdbfb03573b3595d063303fbb3c0c62/docs/research/axiom_gap_20261024/DERIVATION_KO.md)
- [H05 원 공리 v0.1](https://chatgpt.com/library?file_id=libfile_9f7479b0bb0481919cdc47f1a33c9a0f&account_id=personal)
- [H07 joint-information 반례](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/2b1d21ed2774dc56a77ef7a8c09d65a71ba37926/docs/research/AKM_D13_TERMINAL_SYNTHESIS_20261129.md)
- [H12 Q05 routing source](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/a3a27ade61db0355a592771ead61b6c636231515/crates/metroflow-rust/src/v1_qim_route.rs)
- [K01 RKTE 2026-12-05 정본](https://chatgpt.com/library?file_id=libfile_5e32059dd084819180f7b352e90a014a&account_id=personal): §§II–V, 8.11, 15.11, 35.14.
- [K06 RKTE 적용 가이드 2026.12.5](https://chatgpt.com/library?file_id=libfile_4dc89d47ef948191bd862c02ce814e75&account_id=personal).
- [L01 Calvo–Nieto–Zagour 2019](https://www.mdpi.com/2073-8994/11/9/1093): continuum velocity/activity와 mean field; 원문 activity는 동역학적으로 변하지 않는 가정이 있다.
- [L02 Krall et al. 2021, v2](https://arxiv.org/html/2105.11790v2): 지연 정보로 인한 경로 흐름의 불안정성.
- [L03 Bianchin–Pasqualetti, v3](https://arxiv.org/html/2003.10018v3): 강단조/free-flow 등의 조건이 붙은 traffic/routing 안정성.
- [L04 Geisberger–Vetter 2011](https://ae.iti.kit.edu/download/turn_ch.pdf): turn-state routing과 합법적인 물리 node 재방문.
- [L05 Seifert 2012](https://arxiv.org/html/1205.4176v1): stochastic entropy의 reservoir/heat/work 해석 조건.

## 12. 현재 수행 상태

이번 작업에서 완료한 것은 현재 repo/ref 확인, 원전·history 조사, RKTE current source 대조, 공리·연결 주장에 대한 실제 반례/조건부 증명·유한 CAS 검산, 12노드 연구계획 작성과 구조 검증이다. 새 adaptive solver의 구현, 도시 실험, 성능 향상, 경험적 calibration은 아직 실행하지 않았다. 그 상태를 `PLAN.proposed.json`에 그대로 유지한다.
