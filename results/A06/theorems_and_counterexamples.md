# A06 관측량별 축약과 오차

**ROUTING_ONLY_PROJECTION.** trip별 내부 축약은 주어진 방출·전달 순서에서 행동 receiver를 정의한다. 물질계의 control mode와 gap의 결합분포를 소거하면 속도 도함수와 도달 사건을 잃는다. 실수 산술의 조건부 대응과 witness 실행을 아래에 기록한다. 기준은 계획 2cb38b2e, Q05 원본 a3a27ade이다. 실제 native 배선·재시작, 수요 고정 도시 실험은 각각 A07/A08, A11에서 판정한다.

## 구간과 사건에 대한 충분조건

유한 horizon에서 $M_c(t,x)$가 문맥 $c$의 retained state다. 같은 fibre 위에서 $V=\partial_tM+D_xM X$가 일정하면 reduced derivative를 그 공통값으로 정의할 수 있다. reduced IVP가 유일하면 같은 외생 입력의 두 준비는 다음 사건 전까지 같은 projection을 낸다. 모든 guard(가능 여부·시간·동률 선택)가 이 projection과 같은 외생 입력의 함수이고, 각 jump의 post-projection도 pre-projection의 함수라면 그 첫 사건과 직후 상태가 일치한다. 일정 horizon에 사건이 유한하고 terminal readout이 factorize할 때 각 사건에서 귀납한다. 시시각각 바뀌는 topology·허용 turn·signal·release를 외생 문맥에 포함한다. 유일한 reduced flow, factorized source, 동일한 tie ordering 중 하나라도 비면 이 귀납의 해당 귀결은 열려 있다.

확률계에는 다음 hazard와 projected jump law 전체가 fibre에서 같고 reduced process가 law에서 유일해야 한다. 다음 상태의 평균이 1/2인 Bernoulli(1/2)와 deterministic 1/2는 threshold 3/4 test의 기대가 각각 1/2와 0이다. Coupled pathwise 비교는 공통 난수 input과 순서를 보존한다. Continuous flow 부분은 Horstmeyer & Atay, Def. 1 및 §2.2의 projectable vector field 조건과 대응한다. Hybrid 사건 귀납과 여기의 개별 검사들은 본 연구의 유도다. [원문](https://arxiv.org/html/1607.01237v2)

## 반례와 receiver

| 제거한 정보 | 두 준비와 계산 | 영향을 받는 관측량 |
|---|---|---|
| Birth–speed 결합 | 길이 30 m, 일정 속도. $(b[s],v[m/s])=(0,15),(4,5)$를 $(0,5),(4,15)$로 바꿔도 두 주변분포가 같다. $b+30/v\le3$인 수는 1과 0. | 시간별 도착수. 양세계의 eventual count는 2. H07–H09의 D13 구조를 작은 정수로 재현. |
| Gap–speed 결합 | 속도 10, 2 m/s, 순간 gap 8, 20 m. 국소 controller $g<v^2/(2b), b=4\,m/s^2$의 발동 수가 배치를 맞바꾸면 1에서 0이 된다. | 이 선언된 controller의 braking source. 일반 safety 증명은 A02 소관. |
| 물질적 mode | $s=v=0, U=10\,m/s,\tau_v=10\,s,\alpha=\nu=0$, 동일한 routing marks. mode 0에서 정지, mode 1에서 $v=U(1-e^{-t/\tau_v})$. $t=10\ln 2$에서 위치 0과 19.314718 m, 속도 0과 5 m/s. | 속도·구동 source와 19 m 경계 통과. 한 세계만 유한시간에 도달. 정적 mode는 A02 참조계의 지정 경계조건이다. |
| 개별 활동도 | $T_o=400,T_n=315$ s, $\kappa=1$. guard $G=85-60(2-a)$. 활동도 $(0,1)$ 대 $(1/2,1/2)$의 평균은 같고 통과 수는 1과 0. 양세계에서 $\kappa=0$일 때 두 차량 모두 통과. | 합법 alternative·예산·clock이 같은 경우의 switch count. |
| 미전달 message | 같은 release 전 상태로 시작해 하나의 branch에서만 $t=60$ s에 $u=1$ 수신. $a_0=0,\tau_a=120$ s. $t=180$ s에 $a=1-e^{-1}$ 대 0. $T_o=400,T_n=306$ s에서 서로 다른 결정. | pending delivery의 누락, snapshot epoch/context 누락이 다음 결정의 재현성을 깬다. |

단위 count는 이동 시 donor에서 1을 빼고 receiver에 1을 더해 보존한다. Person/freight는 각 물리 mark로 따로 가중한다. 이 계산에서 vacuum의 속도 평균은 정의하지 않는다. 도착 분포도 미완료 질량을 포함한 risk set을 별도 유지한다. 원 Q05의 물리 event/legacy 경로와 새 실험의 B0 matched control의 역할은 projection_contract.json에 명시했다.

## 오차의 단위와 비교 규칙

- 같은 마지막 $H$초 동안 driver·시간축·양의 $\tau_a$가 동일하면 과거 상태의 불확실성은 $e^{-H/\tau_a}|\delta a_0|$다. 오래된 activity를 대체하는 경우에만 적용한다. held driver, 다음 시각과 정규화 파라미터를 보존한다. Lipschitz 연속 driver $L_u$를 구간 첫 값으로 고정한 한 스텝 오차는 적분핵에서 $L_u[h-\tau_a(1-e^{-h/\tau_a})]\le L_uh^2/(2\tau_a)$. 입력 jump마다 분할한다. Wolfram 독립 적분에서 affine driver $u+ls$의 정확한 잔차는 $l[h-\tau_a(1-e^{-h/\tau_a})]$로 일치했다.
- $B(T)=\max(60\,s,0.15T)$, $G=T_o-T_n-B(T_o)(1+\kappa(1-a))$. $0\le a,\tilde a\le1$. 삼각부등식과 $|\Delta B|\le0.15|\Delta T_o|$에서 $E_G=[1+(1+\kappa)0.15]\epsilon_o+\epsilon_n+\kappa B(\tilde T_o)\epsilon_a$초. $|G|>E_G$면 같은 판정. $|G|\le E_G$인 시도는 paired event 단위로 보존한다. predictor·정보·허용 후보가 같을 때만 적용한다. $G=0$은 채택되는 tie이며 $T_n$에 $10^{-7}$초를 더하면 거절한다. 같은 후보집합에 대한 path당 균일오차 $\epsilon_P$이면 근사 최적 path의 true regret는 $2\epsilon_P$ 이하이다. 두 비용 오차의 합으로 직접 증명된다.
- Free interior에서 두 궤적이 같은 출구를 통과하고, 두 통과시각을 포함하는 구간에서 참 속도 $v\ge v_{min}>0$, $\sup|\tilde s-s|\le\epsilon_s$이면 참 위치를 두 시각에서 적분해 $|\tilde T-T|\le\epsilon_s/v_{min}$. 정지·hold·흡수 경계와 비횡단 접촉에는 이 분모가 없다. 도시의 stop-line 지연과 통과 power에는 검증된 균일 bound가 없다.
- 비용·오차는 동일한 초기 점유·traveller preparation, 경로 후보 및 무작위화를 전제로 한다. Topology, released belief, profile, held input, event sequence, 수요 epoch 중 하나가 바뀌면 해당 cache/비교를 무효화한다. 도시의 미래 queue·신호연쇄에 한 decision의 regret를 대입할 수 없다.

## 실행 비용과 검산

매 검토 직후 다음 검토 시각을 적어도 300 s 전진시키면 $t_j\ge t_1+(j-1)300$이므로 $R_i\le\min(32,1+\lfloor T_i/300\rfloor)$. 성공한 switch는 $S_i\le\min(2,R_i)$. 실패를 포함하는 모든 시도에서 갱신해야 한다. 출발과 도시 physics는 별도 비용이다. 유일한 route 삽입은 출발 또는 수락된 switch마다 최대 하나이므로 append-only registry의 lifetime 크기를 전체 trip에 걸쳐 합산한다. Q05의 route_intern은 extension, dyn_routes, index에 path payload를 따로 보관한다. 실제 Vec capacity·reader-held Arc 복사·query scratch를 포함하여 work_memory_bound.json의 식을 사용한다. 이 상계는 8 GiB/7200초 달성의 실측 근거가 아니다.

실행한 명령은 `rustc --edition 2021 --test results/A06/projection_witness.rs -o /tmp/metroflow_a06_proj_20261205`와 `/tmp/metroflow_a06_proj_20261205 --test-threads=1`다. x86_64 rustc 1.99.0에서 6/6이 통과했다. 결과 파일에는 test별 이름이 있다. 위 도함수 및 사건 귀납은 해석적이고, 유한 입력 checks는 경계 사례의 독립 재현이다.
