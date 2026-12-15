# MetroFlow 원리·공리·이론의 비판적 재검증

작성일: 2026-12-05, Asia/Seoul. 기준 source: `a3a27ade61db0355a592771ead61b6c636231515`. 이 문서는 새 DAG의 실행 계획만 제시하는 문서가 아니라, **이번에 수행한 원전 대조, 직접 증명, 반례, 코드 조사와 유한 대수 검산**의 결과다.

## 판정 범위

원 공리 A1–A7은 단순한 두 상태 현상론을 이미 넘어선다. 연속 위치·속도, 유한 정보, 양의 분포, leader/gap 상관, mechanical potential과 행동비용의 구별, 상하향 결합의 중복 방지를 명시한다. 또한 closure와 지연 안전성 등 열린 의무를 스스로 남긴다. 따라서 아래 비판은 원문이 주장하지 않은 보편 정리를 원문에 돌려 반박하는 방식이 아니다. **원 공리, 제한된 유도, 현재 QIM 모델, 새 RKTE 이식의 더 강한 주장**을 분리한다. [H04–H05,K01]

| 구분 | 이번 결과 |
|---|---|
| `established / source-inspected` | 특정 commit의 실제 규칙과 원문 명세를 확인했다. 이는 실행 검증과 다르다. |
| `derived` | 아래 정의·전제에서 직접 증명 또는 정확한 반례를 제시했다. 신규 정리라는 우선권 주장은 없다. |
| `numerically checked` | 유한 유리수 또는 Wolfram 대수/수치 검산을 수행했다. 전체 모형 검증으로 확대하지 않는다. |
| `implementation-verified` | 이번 새 adaptive 모델에 대해서는 해당 없음. 원래 Q05의 기존 증거는 그대로 보존한다. |
| `conjectural / proposed` | driver 함수, 활동도에 의존하는 행동/제어율, 구현 선택과 경험적 해석. |
| `unresolved` | 도시 전체의 material kinetic 대응, 연속 안전성, 실제 운전자 calibration 및 성능. |

아래 R01–R10은 감사 항목이지 새 연구 DAG 노드가 아니다. 각 결과의 후속 책임은 기존 A01–A12에 배정한다. 출처 identity와 읽은 범위는 `SOURCES.json`에 있다.

## R01. 공리계는 일관된 모형 계열을 제한하지만 유일한 동역학을 정하지 않는다

**판정: 원리 유지, 유일성/보편 closure 주장은 기각. 책임: A01,A02,A06.**

A1–A7에서 특정 반응률, 운전자 선호, 잡음 세기, 정보 반경, closure를 하나로 도출할 수 없다. 예를 들어 양의 유계 반응률 `alpha(a)`와 다른 양의 유계 반응률은 모두 동일한 positivity·causality 원리를 만족할 수 있지만 서로 다른 경로/속도 분포를 만든다. 이들을 구별하는 receiver와 경험적 자료가 추가로 필요하다. RKTE의 positive preparation/test 형식도 carrier·operation·물리적 readout를 지정한 모형의 명세이지 material ontology를 관측 없이 증명하는 정리가 아니다. [H05,K01 §8.11]

공리 A5가 상관을 남긴 이유는 다음 정확한 반례로 재확인된다. 길이 100 m의 주기 도로에 길이 5 m의 차량 네 대를 두고 속도를 모두 2 m/s로 둔다. 순수 gap은 (20,20,20,20) m 또는 (5,35,5,35) m다. 두 배치를 도로 위에서 균일하게 무작위 평행이동하면 one-particle 분포는 모두 `f1=0.04 δ(v−2)`, 평균 gap은 20 m다. 그러나 다음 국소 상호작용 test를 정하면

\[
A(h)=-2\left(\frac{5\,\mathrm m}{h}\right)^2\mathrm{m\,s^{-2}},
\qquad \langle A\rangle_1=-\frac18\mathrm{m\,s^{-2}},\quad
\langle A\rangle_2=-\frac{50}{49}\mathrm{m\,s^{-2}}.
\]

따라서 같은 one-particle density·mean velocity·velocity variance·mean gap으로 다음 평균 가속도를 결정할 수 없다. 이는 **지정된 generator test의 비폐쇄**이며 그 힘 하나가 장시간 collision-free 교통 모형이라는 증명은 아니다. 원전의 반례를 재계산한 결과이며, correlation을 없애도 exact하다는 강한 주장에 대한 반례다. [H05]

| 원 공리 | 이번 판정 | 새 계획에서 필요한 제한 |
|---|---|---|
| A1 연속 운동 | 국소 finite-response와 양립 | 현재 junction reset은 전역 연속속도 구현과 다르다. |
| A2 차종·목적 | 유지 | 물리 class, 여정 목적, 반응률의 기호와 owner를 구별한다. |
| A3 유한 정보 | 유지 | 전역 truth snapshot과 실제 개인 수신정보를 구별한다. |
| A4 양의 분포 | 유지 | 양성·질량보존은 closure·safety를 함의하지 않는다. |
| A5 상관·환경 교환 | 유지 | gap/내부-속도 joint state를 임의로 factorize하지 않는다. |
| A6 potential 구분 | 유지 | 비용[s], 에너지[J], 단위질량 potential[m²/s²]의 변환을 명시한다. |
| A7 상하향 결합 | 유지 | 실제 source→관측→제어→물리흐름과 중복 계산 검사를 둔다. |

## R02. 링크 내부의 정확한 통과시간은 전역 연속속도를 보장하지 않는다

**판정: 현재 source에서 확인된 물리적 해석의 불일치. 책임: A03.**

기준 commit의 `v1_qim_road.rs::qim_traversal`은 진입속도와 finite-response `Motion::passage`를 사용한다. 그러나 whole-footprint/non-bulk transfer는 `cross_time−atom.target>2s`이면 출구 mark를 0, 아니면 upstream 자유속도로 설정한다. 실제 characteristic의 terminal velocity를 전달하지 않는다. receiving target에는 그 mark와 FIFO 순서가 들어간다. 이 규칙이 선언된 QIM hybrid 모델과 다른 코드 버그라는 결론은 내리지 않는다. 다만 그것이 A1의 같은 연속 운동을 링크마다 이어 붙인 것이라는 해석은 다음 반례에 실패한다. [H12: road `qim_traversal`, whole-footprint transfer, receiving target]

### 정확한 자유 통과 반례

신호·queue·선행차가 없는 동일한 직선 도로에서

\[
\dot v=(U-v)/\tau,quad v(0)=0,quad
U=10\ \mathrm{m/s},\quad \tau=10\ \mathrm s
\]

를 둔다. 가속도 상한을 1 m/s² 이상으로 두면 clipping은 일어나지 않는다. 직접 적분하면

\[
v(t)=U(1-e^{-t/\tau}),\qquad
s(t)=U[t-\tau(1-e^{-t/\tau})].
\]

길이를 `L=U tau (ln 2−1/2)`로 정하면

\[
L=19.31471805599453\ \mathrm m,
\quad T_1=\tau\ln2=6.931471805599453\ \mathrm s,
\quad v(T_1)=U/2=5\ \mathrm{m/s}.
\]

현재 unqueued interface는 다음 링크에 10 m/s를 전달하므로, 동일한 L 링크 두 개의 합은

\[
T_{\rm reset}=\tau\ln2+L/U=8.862943611198906\ \mathrm s.
\]

반면 길이 2L의 단일 도로, 또는 실제 terminal velocity를 전달한 두 링크는

\[
U[T_{\rm cont}-\tau(1-e^{-T_{\rm cont}/\tau})]=2L,
\quad T_{\rm cont}=10.288914049385017\ \mathrm s
\]

이며 차이는 **1.425970438186111 s**다. Lambert W로는 `T_cont=tau[ln 4+W_0(−1/4)]`다. 이 부등식의 성립은 root finder에 의존하지 않는다. 첫 링크 출구속도는 U보다 작고 이후 모든 유한시각에도 U보다 작으므로, 남은 L의 물리적 통과시간은 엄밀히 L/U보다 크다.

이는 `dt→0`으로 사라지는 시간 적분 오차가 아니라 **인터페이스 reset에 따른 도로 분할 의존성**이다. 위 반례는 dt=1 s에서도 길이/최고속도 CFL을 만족한다. 기존 103k 도시에서 오차가 얼마나 큰지, Q05 보존·재시작 결과가 무효인지에 대해서는 이 반례만으로 결론낼 수 없다.

### Queue 경계의 별도 의무

`target=max(individual_free_target,previous_target)`에는 FIFO catch-up이 포함될 수 있다. 따라서 `exit−target`은 실제 정지·감속 history의 충분통계가 아니다. 2 s 부근의 speed 0/U reset은 정의 가능한 coarse law지만 유한 제동의 유도는 아니다. 기존 anchor clock이 reporting cut에 따른 분류 변경을 고쳤다는 사실과, 이 경계 법칙의 물리적 정당성은 별개다.

교정은 `Passage { elapsed_s, exit_speed_m_s }`를 같은 characteristic에서 얻고, queue boundary의 resolved braking 또는 선언된 approximation을 별도로 두는 것이다. 후자가 닫히지 않으면 연속속도 claim을 road interior/free passage에 한정해야 한다.

## R03. 경로 proxy·예측 통과시간·실현 통과시간은 다른 양이다

**판정: 현재 비용은 명시된 surrogate이며 같은-generator 최적화 정리는 성립하지 않는다. 책임: A03,A05,A06.**

현재 `v1_prepare_city.rs`와 `v1_qim_route.rs::free_time`은 `L/min(class speed,road speed)`의 ballistic 기준을 쓴다. `route_after_step`의 completed delay는 `exit−enter−ballistic_free`다. R02의 예에서 ballistic 시간은 1.931471805599453 s, 실제 free passage는 6.931471805599453 s이므로 queue 없이도 residual은 정확히 5 s다. 따라서 source header의 “zero in free flow”는 이미 목표속도인 특수 경우 또는 별도 정의에서만 맞는다. [H12]

현재 기본 class인 `U_max=10m/s,tau=2s,accel=2m/s²`에서도 순위 반례가 존재한다. 두 분기 모두 정지 출발이며 queue는 없다.

| 분기 | 길이 | road speed cap | ballistic cost | finite-response passage |
|---|---:|---:|---:|---:|
| A | 30 m | 10 m/s | 3 s | 5.691750593543107 s |
| B | 6.2 m | 2 m/s | 3.1 s | 4.929980672216126 s |

A는 3 s 동안 2 m/s²로 가속해 9 m, 6 m/s에 도달한다. 이후 시간 r에 대한 거리식은 `10r+8 exp(−r/2)=29`, 총 시간은 `3+r`다. B는 clipping 없이 `t+2 exp(−t/2)=5.1`을 만족한다. 두 근의 순서가 proxy와 반대다. 이는 선언된 finite-response law의 수치 검산이며 native routing run은 아니다. 기본 60 s gain 문턱은 이 작은 차이로 인한 switching을 억제하므로 “Q05가 이 경로를 잘못 바꿨다”는 주장을 하지 않는다.

### 기존 FIFO Dijkstra를 잘못 비판해서도 안 된다

한 query 동안 고정된 비음수 c와 사전에 공지된 closure의 nondecreasing availability map A가 있으면 `F(t)=A(A(t)+c)`는 nondecreasing이다. 따라서 현재의 그 제한된 query domain에서 FIFO label-setting은 정당하다. refresh 사이의 비용 하락이 존재한다는 사실만으로 이 동결 query의 FIFO 성질이 깨지지는 않는다. [H12]

새로운 비용이 incoming velocity, activity, 아직 받지 않은 정보에 의존하면 node 하나의 scalar label로 충분하다는 보장은 사라진다. 계획은 동결 belief surrogate로 대안을 찾고, 현재 suffix와 같은 predictor로 forward 재평가하는 bounded policy를 채택한다. 미래 truth를 안다는 최적해 주장은 하지 않는다.

Turn restriction이 있으면 합법 경로가 물리 node를 재방문해야 할 수도 있다. edge/turn-expanded state의 경로와 물리 node 방문 금지는 별개의 개념이다. `no_admissible_suffix_under_policy`와 실제 disconnected OD를 구별해야 한다. [L04]

## R04. 정보 인과성·기억·재시작에는 실제 초기준비와 driver 사건이 필요하다

**판정: timestamp만으로 개인 정보모형이 완성되지 않으며, 초기 memory를 버리는 축약은 일반적으로 거짓이다. 책임: A04,A05,A07.**

현재 `route_refresh`는 모든 링크의 queue/head-wait/send-receive 상태를 읽어 공통 비용 벡터를 만든다. 이는 인과적인 전역 서비스 모형으로 선언할 수 있지만, 차량별 유한 공간 support·수신 지연·수신 성공을 가진 원 A3와 자동으로 같지는 않다. source time, release time, decision time 및 실제 수신 집합을 따로 기록해야 한다. [H05,H12]

### 정확한 memory 제거식

유한차원 상수계수계

\[
\dot x=Ax+Bz,\qquad \dot z=Cx+Dz
\]

의 variation of constants는

\[
z(t)=e^{D(t-t_0)}z_0+\int_{t_0}^t e^{D(t-s)}Cx(s)\,ds
\]

를 준다. 따라서

\[
\dot x=Ax+Be^{D(t-t_0)}z_0
 +\int_{t_0}^t Be^{D(t-s)}Cx(s)\,ds.
\]

반대로 이 식과 위의 z 정의를 미분하면 원 ODE와 초기값을 회복한다. 그러므로 초기항을 포함할 때 정확히 동치다. 시간의존 D에는 실제 propagator가 필요하며, 가환성을 증명하지 않은 `exp(integral D)`로 대체할 수 없다. reset/context transfer도 memory source에 포함해야 한다. [K01 §IV,15.11]

단일 activity `tau da/dt=u−a`에서 u=0, `a0=0`과 `a0=1`은 각각 0과 `exp(−t/tau)`다. 예시 receiver로 first-review intensity `lambda(a)=lambda0+beta a`, `lambda0,beta>=0 [s^-1]`를 명시하면 horizon T의 no-event 확률은

\[
S_0=e^{-\lambda_0T},\qquad
S_1=\exp[-\lambda_0T-\beta\tau(1-e^{-T/\tau})].
\]

`beta>0,T>0`이면 다르다. 같은 현재 driver라도 초기준비를 제거하면 미래 decision law를 잘못 합친다. `beta=0`에서는 이 receiver에 대해 spectator가 된다. 이 예는 정보 필요성의 정확한 witness이며 실제 운전자 반응률을 측정한 결과는 아니다.

### 양의 activity update와 causal 사건 순서

`a0∈[0,1],0<=u<=1,tau>0`이면 적분 해는 비음수 가중치의 평균이므로 `[0,1]`을 보존한다. 같은 driver의 두 해 차이는 `exp(−t/tau)`로 감소한다. 상수 입력 구간에서

\[
a(t+h)=u+[a(t)-u]e^{-h/\tau}
\]

는 정확하다. Lipschitz driver의 기울기 상계가 `L_u [s^-1]`이면 held-input 한 스텝 오차는

\[
\frac{L_u}{\tau}\int_0^h e^{-(h-s)/\tau}s\,ds
=L_u[h-\tau(1-e^{-h/\tau})]
\le\frac{L_u h^2}{2\tau}.
\]

마지막 부등식은 kernel을 1로 위에서 제한하여 얻는다. report jump에는 이 Lipschitz 근사를 쓰지 않고 구간을 분리한다. 입력이 suffix에 의존하므로 **정보 도착뿐 아니라 link entry·route commit·흡수**도 driver 변경 사건이다. 이전 입력으로 사건시각까지 전진 → 사건 반영 → 새 driver 저장의 순서를 쓴다.

Active cosmology의 실제 piecewise-linear endpoint 적분식이 양성을 보존한다는 사실은 교통 운전자가 미래 endpoint를 안다는 뜻이 아니다. 미래에 수신될 값을 온라인 정책에 앞당겨 넣으면 인과성이 깨진다. [K02–K03]

완전한 restart에는 activity·held driver·마지막 시각, 정보 handle/미전달 메시지, next-review/budget, physical claims, 경로 registry, pending proposal, RNG key/counter, 동시각 ordering과 model/config identity가 필요하다. 현재 `QimAtom.id`는 vehicle-trip id이므로 여정 시작 초기화와 여정 사이 영속 기억을 혼동하지 않는다.

## R05. RKTE 예측 quotient에는 모든 허용 continuation과 사건 법칙이 들어간다

**판정: 조건부 정확 정리는 유효. 국소 closure → 변경된 도시 전체 closure라는 추론은 반례로 기각. 책임: A06.**

Context c의 full state z, attainable domain, `dz/dt=X_c(t,z)`, retained map `M_c(t,z)`를 정한다. 다음을 가정한다.

1. 정칙 구간에서 chain rule과 full solution이 존재한다.
2. `V_c=partial_t M_c+D M_c X_c`가 같은 **전체 attainable fibre** 위에서 일정하다.
3. 이에 따라 정의되는 reduced IVP가 reachable domain에서 유일하다.
4. 허용 transfer K에 대해 `M^-z=M^-z' => M^+Kz=M^+Kz'`다.
5. event enabling·발생시각·선택이 retained state/history를 통해 결정된다. 외부 사건은 두 history에 공통이다.
6. 고려 horizon의 사건 수가 유한하며 terminal receiver가 retained state로 factorize한다.

**명제.** 같은 retained 초기준비를 갖는 두 full history의 retained history와 receiver는 해당 horizon에서 같다.

**증명.** Chain rule과 2에 의해 두 projected history는 같은 reduced ODE를 따른다. 3의 유일성으로 다음 사건 전까지 같고, 5에 의해 다음 사건도 같다. 4가 사건 직후 동일성을 보존한다. 유한 사건 수에 대해 귀납하고 6의 receiver를 적용한다. □

확률 모형에는 projected hazard·jump kernel의 fibre compatibility와 uniqueness in law를 별도로 요구한다. 평균 post-state만 같아서는 충분하지 않다. 독립 난수의 표본경로 equality와 law equality를 구별한다. 이 정리는 reduced state가 유한차원, 저비용 또는 경험적으로 옳다는 결론을 포함하지 않는다. [K01 §III]

### Context 변경 반례

세 상태 a,b,d의 column probability F에 대해

\[
M=\begin{pmatrix}1&1&0\\0&0&1\end{pmatrix},\qquad
Q_0=0,\qquad
Q_1=\begin{pmatrix}-r&0&0\\0&-2r&0\\r&2r&0\end{pmatrix},\quad r>0.
\]

비대각 rate는 비음수이고 열합은 0이다. Q0에서는 retained live/done count가 정확하게 닫힌다. 그러나 `F=(1,0,0)^T`, `G=(0,1,0)^T`는 `MF=MG`이면서

\[
MQ_1F=(-r,r)^T,\qquad MQ_1G=(-2r,2r)^T
\]

다. 새 context의 완료확률은 각각 `1−e^(−rt)`, `1−e^(−2rt)`다. context label을 로그에 추가하는 것만으로 잃어버린 a/b 준비를 복구할 수 없다. 허용 operation family에 새 도로·정보·turn 정책을 처음부터 포함하거나, loss를 명시한 근사로 유지해야 한다.

## R06. 두 상태의 가역 주변분포와 실제 물질적 구동은 양립한다

**판정: scalar relaxation만으로 energetic activity를 증명할 수 없다. 그러나 두 상태라서 active model이 불가능하다는 반대 주장도 거짓. 책임: A02,A06,A08.**

`tau_a da/dt=u−a`는 고정 u에 대해 `0→1` rate `u/tau_a`, `1→0` rate `(1−u)/tau_a`인 두 상태 체인의 평균과 같다. 정상분포 `(1−u,u)`의 내부 전류는 0이다. 따라서 이 scalar law만으로 에너지 throughput이나 비가역성을 주장할 수 없다. 비용의 logit 온도와 물리적 열역학 온도, Shannon 변화와 실제 열을 동일시하려면 reservoir·local detailed balance 등 별도 구조가 필요하다. [L05]

### 연속속도와 결합된 정확한 PDMP 참조

상수 `m>0 [kg],U>0 [m/s],tau>0 [s],alpha,nu>0 [s^-1]`에 대해

\[
\dot s=v,\qquad \dot v=(U\sigma-v)/\tau,
\qquad 0\xrightarrow{\alpha}1,\quad1\xrightarrow{\nu}0
\]

를 둔다. `v0∈[0,U]`이면 경계에서 drift가 안쪽을 향하고 sigma jump는 v를 바꾸지 않으므로 속도는 연속이고 `[0,U]`를 보존한다. 속도의 가속도는 유계이며 제어 jump에서 가속도 자체는 불연속일 수 있다.

`p=E sigma,mu=E v,r=E(sigma v),z=E v²`에 generator를 적용하면 정확히

\[
\dot p=\alpha-(\alpha+\nu)p,\qquad
\dot\mu=(Up-\mu)/\tau,
\]
\[
\dot r=(Up-r)/\tau+\alpha\mu-(\alpha+\nu)r,\qquad
\dot z=2(Ur-z)/\tau.
\]

여기서 `sigma²=sigma`를 사용했다. 정상해는

\[
p_*={\alpha\over\alpha+\nu},\quad \mu_*=Up_*,\quad
r_*={Up_*(1+\alpha\tau)\over1+(\alpha+\nu)\tau},\quad z_*=Ur_*.
\]

따라서

\[
\operatorname{Var}(v)={U^2p_*(1-p_*)\over1+(\alpha+\nu)\tau}.
\]

물리적 구동력/저항력을 각각 `mU sigma/tau`, `mv/tau`로 지정하면

\[
{d\over dt}{mv^2\over2}
 ={mU\sigma v\over\tau}-{mv^2\over\tau}
 =P_{\rm drive}-D.
\]

정상에서 `E P_drive=E D=mU r_*/tau>0`다. **내부 두 상태의 정상 순환이 0이라는 사실은 결합 차량계의 양의 구동·소산을 배제하지 않는다.** 유한 연료 또는 clipping·leader coupling을 추가하면 generator가 달라지므로 위 네 모멘트의 exact closure를 다시 확인해야 한다. 위 결과는 외부 공급을 가진 국소 참조이며 유한 연료의 무한시간 지속성이나 완전한 reservoir 열역학을 증명하지 않는다.

정상 joint density도 직접 확인할 수 있다. `y=v/U∈(0,1),A=alpha tau,B=nu tau`로 두면

\[
f(y)={y^{A-1}(1-y)^{B-1}\over\mathrm B(A,B)},\qquad
f_1=yf,\quad f_0=(1-y)f.
\]

`d[y(1−y)f]/dy=[A(1−y)−By]f`를 두 forward equation에 대입하면 잔차는 0이다. A,B>0에서 경계 flux는 0이며 총 확률은 1이다. 속도방향 전류는 `j1=y(1−y)f/tau`, `j0=−j1`로 일반적으로 0이 아니다. 전류의 내부 주변 적분만 0이다. 이 결과는 직접 유도와 유한 Wolfram 검산으로 재확인했다.

이 구분에 따라 도시 production에서 a가 routing propensity만 바꾸면 behavioral adaptive claim을 인정한다. 실제 sigma/drive와 연결하고 물리 receiver를 검증한 범위에서만 material active claim을 인정한다. scalar에 이름만 붙이거나 세 상태 순환을 억지로 추가할 필요는 없다.

## R07. 평균 활동도 폐쇄와 작은 residual은 경로 결정을 보장하지 않는다

**판정: 무조건적 closure/guard 안정성은 기각. 정량 margin이 있는 제한된 결과는 유도. 책임: A06,A09,A10.**

`mu=(delta_0+delta_1)/2`, `nu=delta_(1/2)`는 모두 `E a=1/2`이지만 `E a²`는 1/2와 1/4다. 따라서 `lambda(a)∝a²`의 다음 사건률은 다르다. 평균 활동도로 nonlinear 정책을 닫는 것은 별도 근사다.

Guard `g>0`에서 switch하는 모델은 `g=±epsilon`의 임의로 가까운 상태를 다른 경로로 보낸다. Hysteresis는 평가 횟수와 chatter를 줄일 수 있지만 문턱의 불연속 자체를 없애지 않는다.

### 실제 비용·활동도 의존 guard의 충분조건

\[
G=T_o-T_n-B(T_o)H(a),\quad
B(T)=\max(g_{\rm abs},g_{\rm rel}T),\quad
H(a)=1+\kappa(1-a).
\]

`a,tilde a∈[0,1]`, 비용은 비음수, `kappa,g_rel>=0`라 하자. 비용·활동도 오차 상계를 `epsilon_o,epsilon_n,epsilon_a`로 둔다. B는 `g_rel`-Lipschitz이고 `|H|<=1+kappa`이므로

\[
\begin{split}
|G-\widetilde G|
&\le \epsilon_o+\epsilon_n
 +|B(T_o)-B(\widetilde T_o)|\,|H(a)|
 +B(\widetilde T_o)|H(a)-H(\widetilde a)|\\
&\le [1+(1+\kappa)g_{\rm rel}]\epsilon_o
 +\epsilon_n+\kappa B(\widetilde T_o)\epsilon_a.
\end{split}
\]

따라서 원래 `|G|`가 이 전체 상계보다 클 때 guard 부호가 보존된다. gain 오차만 더하면 old cost와 activity가 threshold 자체를 움직이는 항을 놓친다. 모든 항의 단위는 s다.

동일한 허용 path 집합에서 모든 path 비용 근사가 `epsilon_P` 이내이면, 근사 최적 path p의 참 비용은 참 최적 p*에 대해

`C(p)<=C_tilde(p)+epsilon_P<=C_tilde(p*)+epsilon_P<=C(p*)+2epsilon_P`.

이 regret 정리는 해당 고정 query에만 적용된다. 원래 path 집합이 달라지거나 state-dependent cost의 충분한 label이 없으면 그 전제가 아니다.

### 유한 사건 horizon에서의 조건부 오차 전파

같은 branch의 vector field가 L-Lipschitz이고 정칙 defect가 epsilon(t)이면

\[
E(t)=e^{Lt}E(0)+\int_0^t e^{L(t-s)}\epsilon(s)\,ds
\]

가 상태 오차 상계다. 각 guard에 대해 `|g_k(x(t_k))|>L_g,k E(t_k)+epsilon_guard,k`와 discrete legality identity가 유지되면 같은 branch를 따른다. reset의 Lipschitz 상수와 defect가 `L_R,eta`이면 `E^+<=L_R E^-+eta`다. 유한 횟수로 반복해 receiver 오차를 전파한다. event time까지 비교하려면 crossing의 transversal 하한 및 국소 유일성이 필요하며 grazing에서는 이 결론이 없다. RKTE의 선형 regular residual identity를 조건 없이 도시의 불연속 경로 전체로 확대하지 않는다.

## R08. Top-down field와 bottom-up pair law의 중복을 수식으로 검사해야 한다

**판정: 원 A7 유지, 이중계산의 정확한 반례와 충분조건 도출. 책임: A02,A05.**

`mu_N=N^-1 sum_j delta_(z_j)`와 pair kernel K에서

\[
F_i={1\over N}\sum_{j\ne i}K(z_i,z_j)
 =\int K(z_i,z')\,d\mu_N(z')-{K(z_i,z_i)\over N}.
\]

우변을 독립적인 city force라고 이름 붙여 좌변에 다시 더하면 같은 힘을 정확히 두 번 계산한다. N=2, `z0=0,z1=1,K(z,z')=z'−z`이면 direct 1/2, 같은 empirical field 1/2를 더해 1이 된다. 다른 코드 모듈이라는 사실은 다른 물리 원인의 증거가 아니다.

구성적으로 `0<=chi<=1`, `K_near=chi K`, `K_far=(1−chi)K`로 두고 direct sum과 field integral에 각각 배정하며 동일 self-term 규약을 쓰면 합은 원 K와 정확히 같다. smooth far measure로 바꾸면 bounded kernel에서 TV norm, Lipschitz kernel에서 W1 오차를 별도로 제한해야 한다. singular leader selection에는 그 regularity를 자동으로 적용할 수 없다.

반대로 도시 정보가 운전자의 기억·목표·신호 제어 상태를 바꾸고 그 상태가 실제 drive/turn을 바꾸는 causal channel은 다른 모형 항이 될 수 있다. 그때는 실제 물리 source, causal observation/memory, control-to-force/turn map을 각각 정의하고 receiver로 검사한다.

시간 비용도 같다. 실현 duration에 queue/signal stop이 이미 포함되어 있다면 그것을 순수 travel time에 다시 더하지 않는다. phase indicator가 거의 모든 시각에서 합 1인 분해를 쓰거나 겹친 부분을 명시한다. 별도의 행동 불편 비용은 추가할 수 있으나 의미와 단위를 구별한다.

## R09. 인과적인 지연 정보와 연속 안전성은 별도 의무다

**판정: causality 또는 QIM storage만으로 collision-free finite-braking을 증명할 수 없음. 국소 충분조건과 O(1) 안전검사 유도. 책임: A02,A03.**

앞차 속도 w, 뒤차 속도 v, bumper gap h, 최소 간격 h0, headway `T_h>0 [s]`에 대해 `H=h−h0−T_h v`를 둔다. `h'=w−v,v'=a`이므로

\[
\dot H=w-v-T_h a.
\]

`dot H+gamma H>=0`, `gamma>=0 [s^-1]`의 충분조건은

\[
a\le {w-v+\gamma H\over T_h}.
\]

제동 한계 `a>=−b`와 양립하려면 `w−v+gamma H+T_h b>=0`이 필요하다. `H>=0`만으로 이 조건은 나오지 않는다. 속도 경계에서는 음속과 vmax 초과를 막는 control interval도 함께 교차해야 한다. 비어 있는 interval을 projection으로 숨기지 않는다.

지연 delta의 정확 관측 `h_s,w_s`와 앞차 감속 한계 bL, 뒤차 자신의 실제 이동 Df를 알면

\[
q=\min(\delta,w_s/b_L),\quad
w_{\rm low}=\max(w_s-b_L\delta,0),\quad
h_{\rm low}=h_s+w_s q-\tfrac12 b_Lq^2-D_f
\]

는 현재 w,h의 하한이다. 이 하한으로 barrier를 **held-control 구간 전체**에서 지키면 실제 barrier도 지킨다. 적분인자로 `H(t)>=e^(−gamma(t−t0))H(t0)>=0`을 얻는다. 샘플시각에서만 확인하고 중간 안전성을 주장할 수 없다. 관측 오차는 하한을 만들기 전에 포함한다.

### 정지거리의 마지막 값만으로는 충분하지 않다

선언된 지연·제동 protocol에서 뒤차의 최대 이동 dF(t), 앞차의 최소 이동 dL(t)에 대해

\[
S=\sup_{t\ge0}[d_F(t)-d_L(t)],\qquad h\ge h_0+S
\]

이면 모든 시각에 gap>=h0다. piecewise-constant acceleration와 정지 이후 속도 0인 경우 이 차이는 유한 piecewise quadratic이다. t=0, 지연 끝, 두 정지시각, 각 구간의 상대속도 0인 점만 검사하면 S를 **O(1)** 연산으로 구할 수 있다.

정확한 반례로 `delta=0,v=10,w=8 m/s,bF=10,bL=1 m/s²`를 택하면 최종 정지거리 차이는 `5−32=−27m`지만 최대 순간 closing은 `t=2/9s`에서 `2/9m`다. 최종 값의 양의 부분만 쓰면 필요한 gap을 0으로 잘못 판단한다. 이 결과는 고정 braking protocol의 안전조건이며 모든 causal policy의 불가능성 정리는 아니다.

생산 도시의 route 정보 channel과 지역 safety sensing channel의 latency/support를 분리한다. QIM의 footprint·storage 보존과 물리 차량의 유한제동 충돌 회피를 같은 claim으로 합치지 않는다.

## R10. 실행비용·양성·종료와 재현성은 각각 조건을 갖는다

**판정: 아래 유한 상계는 유도됨. 도시 실행 성능 자체는 미측정. 책임: A06–A12.**

### 양성과 수 보존

유한차원 시간독립 column generator Q의 off-diagonal이 비음수이고 열합이 0이라 하자. `lambda>=max_j(−Q_jj)>0`를 택하면 `P=I+Q/lambda`는 column-stochastic이고

\[
e^{tQ}=e^{-\lambda t}\sum_{k=0}^{\infty}{(\lambda t)^k\over k!}P^k
\]

는 t>=0에서 양의 질량보존 연산자다. Q=0이면 identity다. 실제 junction의 승인 이동도 각 container에서 한 번 빼고 한 번 더하면 전체 수를 보존한다. 이 사실은 crash safety, 무교착 또는 모든 수요 완료를 함의하지 않는다.

### 실패를 포함한 평가 횟수

각 검토 시도마다 최소 `Delta_review>0`만큼 다음 시각을 미루고 trip별 cap B를 소모하면, trip 물리 길이 T에 대해

\[
R(T)\le\min\{B,1+\lfloor T/\Delta_{\rm review}\rfloor\}.
\]

서로 다른 시도시각은 최소 Delta만큼 떨어지므로 등간격 packing bound다. 성공만 cap에 넣으면 반복 no-path 검색에는 적용되지 않는다. 실제 switch 수는 별도 cap과 R의 최소값 이하다. 이 정리는 모든 solver 사건의 finite-time non-explosion을 대신하지 않는다. link 길이, event clock, 메시지 방출과 tie 처리는 별도 유한 계약을 가져야 한다.

### 실제 자료구조의 비용

현재 Rust의 `BinaryHeap` 중복 삽입 방식에 대해 동결 비음수 turn graph의 보수적 query 상계는

\[
O\big((V'+E')\log(2+V'+E')\big)
\]

이며 closure-window 조회/arrival-function 평가를 더한다. `O(E'+V' log V')`를 일반 binary heap의 정리로 쓰면 안 된다. candidate forward passage의 `sum_p |p| C_passage`, 상태 전진·관측·route materialization 비용도 전체 상계에 포함한다. finite candidate K=2와 eval cap이 실제로 비용을 제한하는 것과, full city가 7200 s/8 GiB를 만족하는 것은 다른 주장이다.

**실험 식별성 교정:** A03의 물리법칙을 바꾼 새 모델과 옛 Q05의 차이는 routing 효과만이 아니다. 따라서 도시 B0는 새 transport·같은 내부진화를 공유하고 en-route만 끈 matched control이다. 옛 Q05는 archive reference로 남긴다. Frozen-state control은 서로 다른 초기 activity를 그대로 유지할 수 있으므로 차이가 반드시 소실되어야 한다고 요구하지 않는다.

**유한 종료:** 12개 노드는 고정한다. A12는 선행 성공만 기다리지 않고 모든 terminal status를 모은다. 필요한 선행 claim이 반증되면 dependent claim을 blocked로 닫고, 남은 범위를 최종 판정한다. 실패를 새 노드·epoch·실험 격자의 자동 증가로 바꾸지 않는다.

## 실제 검산 기록과 미수행 항목

이번 감사는 코드 변경 없이 source 조사, 직접 유도, Wolfram 및 Python 표준 유리수 계산을 수행했다. Python 검산은 연구용 대수 점검이며 생산 scientific backend 또는 fallback을 추가한 것이 아니다.

| 실제 수행한 검사 | 결과 | 해석 범위 |
|---|---|---|
| Wolfram 정상 4모멘트 해, drive−drag, variance | 위 R06 식, 정상 power 차이 0 | 고정 계수 PDMP의 대수 |
| Wolfram R02 passage/exit 및 2L root | 5 m/s, 차이 1.425970438186111 s | analytic witness의 수치 평가 |
| 같은 driver의 activity 두 구간 합성 | residual 0 | 실제 입력 history가 같은 구간 |
| nonlinear mean activity | 1/2 대 1/4 | R07 반례 |
| 유리수 `alpha=2,nu=3,tau=1/2,U=20,m=1000` | p=2/5, mean v=8, r=32/7, z=640/7, power=1280000/7 W | 유한 parameter 대수 |
| 같은 empirical pair/field | 1/2+1/2=1 | R08 이중계산 반례 |
| transient stopping witness | 최종 −27 m, peak 2/9 m | R09 지정 protocol |
| delay 1 s, v=w=20, bF=5,bL=10 | 필요 closing 40 m | 별도 유한 지연 예 |

Root Wolfram 두 호출은 error 없이 결과를 반환했다. 별도 joint-density 검산에서는 `Symbol::undefined2` 경고가 함께 있었고, 반환 residual 0 및 위의 수동 미분식으로 확인했다. 경고를 삭제하고 전체 CAS clean pass라고 보고하지 않는다. 원 유리수 체크 JSON의 SHA-256은 `SOURCES.json`의 검산 provenance에 남긴다. 실행 가능한 전체 재현식은 위 식과 아래 코드에 있다.

```wolfram
Module[{alpha, nu, tau, u, p, mu, r, z, sol},
 sol = FullSimplify[
   Solve[{0 == alpha - (alpha + nu) p,
     0 == (u p - mu)/tau,
     0 == (u p - r)/tau + alpha mu - (alpha + nu) r,
     0 == 2 (u r - z)/tau}, {p, mu, r, z}],
   Assumptions -> alpha > 0 && nu > 0 && tau > 0 && u > 0];
 {sol, FullSimplify[(u r - z)/tau /. First[sol]],
  FullSimplify[(z - mu^2) /. First[sol]]}]
```

**수행하지 않은 것:** 새 native adaptive solver 구현, 새 Rust test의 실행, 103k 도시 재실행, 성능 비교, 경험적 운전자 식별, whole-city material kinetic limit의 증명. 이 항목은 A02–A11의 후속 과제이며 이번 감사의 PASS로 표시하지 않는다. Q05의 기존 증거와 현재 강한 물리 해석의 열린 의무를 함께 보존한다.

## 주요 원전

- [원 공리 v0.1](https://chatgpt.com/library?file_id=libfile_9f7479b0bb0481919cdc47f1a33c9a0f&account_id=personal)
- [2026-10-24 연속속도/공리 gap 연구](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/123b22062bdbfb03573b3595d063303fbb3c0c62/docs/research/axiom_gap_20261024/DERIVATION_KO.md)
- [기준 QIM road source](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/a3a27ade61db0355a592771ead61b6c636231515/crates/metroflow-rust/src/v1_qim_road.rs)
- [기준 QIM route source](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/a3a27ade61db0355a592771ead61b6c636231515/crates/metroflow-rust/src/v1_qim_route.rs)
- [RKTE BHIF 2026-12-05 정본](https://chatgpt.com/library?file_id=libfile_5e32059dd084819180f7b352e90a014a&account_id=personal)
- [Geisberger–Vetter: turn costs](https://ae.iti.kit.edu/download/turn_ch.pdf)
- [Seifert: stochastic thermodynamics](https://arxiv.org/html/1205.4176v1)

상세 provenance와 원문을 실제로 읽은 범위는 `SOURCES.json`의 source별 기록이 권위다. 수식의 적용 전제는 이 문서의 각 명제에 적힌 조건이다.
