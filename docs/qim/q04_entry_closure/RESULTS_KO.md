# MetroFlow Q04: 보정된 성장·유도 수요·지연 LUTI 결과 — 과학·PLAN 및 C09 복원 완료

C09의 실제 과학·PLAN 검증을 정리한 보고서다. R01–R10 및 C01–C08의 공개 결과와 실제 v2 두 격자 효과, 세 도시의 26회·여섯 민감도 경로의 3회 producer 실행, 일곱 최종 물리 성분 및 C09의 실제 과학·PLAN·frontend 영수증을 반영했다. 동결 C07의 전체 과학 결합 판정과 PLAN 1.3 native admission은 실제 통과했다. C09의 실제 게시와 source/raw 독립 복원도 완료했다. 이 소스 고정 이후의 C10 게시·독립 복원·정리·최종 판정은 외부 영수증으로 결속한다. 링크는 이 문서의 디렉터리를 기준으로 하며, RAW는 /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204를 뜻한다.

## 1. 달성한 결과와 Q04 완료의 의미

현재 확인된 핵심 결과는 **사전 고정한 v2 인프라 실험에서 초기 혼잡 완화, 실제 서비스 수요와 도로 차량 offer의 양의 상호작용, 후기의 부분 반등이 5 s와 2.5 s에서 모두 성립한다**는 것이다. 기존 nodewait 진입 조건도 원래 자료를 소비하는 Rust 평가기로 닫혔으며, 선택된 경제·토지 상태의 epoch 15→16 연속과 완전한 느린 상태의 재시작이 확인됐다. 원래 C05 producer의 전체 suite가 실제 exit 0으로 끝났으며, 세 도시 각각 26회와 여섯 민감도 경로 각각 3회의 출력이 보존됐다. 세 도시와 네 witness의 최종 물리 성분도 모두 닫혔다(**7/7**). 그 뒤 동결 C07 소비자의 실제 전체 결합 판정이 exit 0으로 끝나 SCIENTIFIC_GATE의 13개 gate가 모두 true가 됐다. 후속 실제 PLAN 1.3 admission도 통과했다. C09의 게시·독립 복원도 실제 완료했다. 이 소스 고정 후의 C10 게시·독립 복원·행정 마감은 별도 외부 영수증의 권위다.[R01], [C04], [C06], [C08], [실제 두 격자 효과], [최종 도시 producer 요약], [민감도 producer 요약], [Valley 최종 물리], [River 최종 물리], [Coastal 최종 물리]

실제 SCI 실행은 2026-12-04 19:52:23.488592–19:58:38.503647 UTC이며, gate SHA256은 f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca다. 이 영수증은 13개 job·7개 최종 입력·18개 고유 전일 반복 프로세스·3636개 consumed-file pin과 여덟 component를 결속한다. native_scientific_consumer=true, scientific_q04_pass=true이지만 publication_and_backup_pending=true, full_q04_completion=false다. 양성 판정의 범위는 사전 고정된 v2의 유한 격자·합성 Q04 과학이며, 원래 v1 음성 결과는 보존된다.[C09], [SCI 실행 provenance]

Q04의 원래 목적은 약 10만 명 규모 합성 도시에서 교통, 접근성, 주거 성장, 선택, 토지·경제 제약의 지연 피드백을 설명 가능한 모형으로 구현하는 것이다. 외부 자료에 대한 경험적 추정이나 현실 도시 예측을 수행한 연구가 아니다. 원래 PLAN에 수치적 완료식이 없었으므로 R03에서 결과 전에 전체 계약을 명시했다. 이후 v1 실패를 보존하고 전향적 수정 하나를 v2로 고정했다. Q05, main/release 승격, 무한시간 평형 정리는 이 범위에 포함되지 않는다.[R01], [R03], [C05]

전체 계약은 Valley·River·Coastal 각각의 26회 own-prior 갱신, 여섯 개 3회 민감도 경로, 인프라×반응의 네 실험군 12회 갱신, 선택된 경제·토지 frontier 연속을 요구한다. 최종 세 도시와 네 witness에는 5 s 독립 전일 프로세스 세 개, 10/5/2.5 s 세분화와 새 프로세스의 28800→86400 s 재시작이 필요하다. 세분화 horizon은 Valley·River·witness 8시간, Coastal 12시간이다. 모든 실패·중단 시도도 자원 집계에 남는다.[계약 v2], [C05], [C06]

느린 epoch는 604800 s, 그 대표 교통일은 실제 86400 s다. 26회의 대표일은 182일의 느린 기간을 나타내며, 연속 182일의 교통을 적분한 결과는 아니다. 주거 캠페인의 epoch 3 초기 인구 103000명과 경제 frontier의 고정 인구 106000명은 서로 다른 선언된 상태 영역이다. 기존 경제 모형의 누적 토지 reserve를 주거 모형의 새 floor inventory로 해석하거나 초기화하지 않는다.[R03], [R06]

## 2. 모형 정의와 합성 보정

목적별 완전 분모 비용은 요청 인원 $q_i$, 완료 인원 $d_i$, 완료된 비용 합계 $c_i$로
\[
C=\frac{\sum_i[c_i+(q_i-d_i)D]}{\sum_iq_i},
\qquad D=86400\ {\rm s}
\]
로 정의한다. 서비스 목적에는 $C$, 업무 목적에는 같은 정의의 $W$를 사용한다. 요청이 0이면 관측 결측이며, 요청이 모두 미완료이면 비용은 86400 s다. 모형은 자기 실험군의 **직전 완료일** 관측을 다음 갱신에 사용한다.[R05], [R09]

서비스의 잠재 참여율과 주거 유입 요청은
\[
\Phi(C)=\frac{r_0}{2}+\frac{r_0}{1+\exp[(C-C_\star)/\theta]},
\quad r_{n+1}=(1-\alpha)r_n+\alpha\Phi(C_n),
\]
\[
G(W)=1000\!\left[\frac12+\frac1{1+\exp[(W-W_\star)/\theta_g]}\right],
\quad g_n=\operatorname{round}G(W_n)
\]
다. $r$은 무차원, $C,W,C_\star,W_\star,\theta,\theta_g$는 초, $g_n$은 한 느린 epoch에 요청하는 사람 수다. 결측 서비스 관측은 이전 $r$을, 결측 업무 관측은 이전 정수 $g$를 유지한다. 성장 요청의 초기값은 1000명이다. 기준 비용은 새로 실행한 초기일에서 측정하고 그 출처를 고정한다. witness의 네 군은 H0A0의 동일한 초기 기준을 공유하며 군마다 재중심화하지 않는다.[계약 v2], [response]

보정은 실험실 기준 43200 s에 대해 36000/50400 s에서 정상 참여 성향이 $1.25r_0/0.75r_0$, 연속 성장 요청이 1250/750명이고 서비스 직접 기억의 반감기가 한 epoch라는 합성 목표를 쓴다. 이 목표가 식별하는 값은
\[
\theta=\theta_g=\frac{7200}{\ln3}\ {\rm s}
\simeq6553.722431713229\ {\rm s},\qquad\alpha=\frac12
\]
다. 첫 한 단계의 참여율은 $1.125r_0/0.875r_0$이므로 정상 성향과 혼동하면 안 된다. 정수로 반올림된 750/1250명만으로는 $\theta_g$가 하나로 식별되지 않는다. 실험실에서 보류한 비용 28800, 39600, 43200, 46800, 57600 s는 해석식·범위·단조성과 역변환을 점검한다. 실제 도시 민감도는 별도로 $\alpha=0.25,0.75$, $\theta$ 배율 0.5,2, $\theta_g$ 배율 0.5,2의 여섯 own-prior 경로를 요구한다.[R03], [R05], [R07]

Rust의 fit_params, purpose_cost, update_rate, update_growth가 이 정의를 구현한다. 보정 잔차의 허용오차도 양별로 구분한다. 비율은 절대 $10^{-12}$, 시간은 절대 $10^{-8}$ s와 상대 $10^{-12}$, 연속 성장량은 $10^{-8}$명, 정수 장부는 정확한 등식이다. 이 수치는 경험적 신뢰구간이 아니다.[response], [계약 v2]

## 3. 엄밀한 결과의 가정·결론·구현 범위

### 인과적 출발 경로 선택

[R04]의 정리는 경로 변경을 자동차의 확정된 Offer 사건으로 제한하고 enroute=off를 전제로 한다. 경로 비용 갱신은 저장된 60 s 물리 시각에서 일어난다. 경계에서는 왼쪽 확정 상태로 비용을 갱신하고, 관측을 표본화하고, 기존 도로 출력을 정리한 뒤 같은 시각 heap과 새 Offer를 닫는다. 정확히 경계에서 일어난 crossing은 다음 비용 누적 구간에 속한다. 보고 간격을 더 잘게 나누는 일 자체는 새 경로 결정을 만들지 않는다.

기존 도로법의 반열린 prefix·0시간 정리, 결정적 heap 종료, 셀 내부 crossing 순서 보존을 가정하면, heap 사건·refresh·관측 경계와 최초 sink에 대한 preview 절단이 모든 허용 경로 결정 시각을 포함한다. 버린 preview는 비용 누적기나 trip 상태를 바꾸지 않는다. 완전한 clock·누적기·동적 경로·trip 상태를 저장하면 같은 격자의 재시작 귀납도 성립한다. 이는 임의의 도로 solver 정확성이나 다른 격자 사이의 보편적 bitwise 일치 정리가 아니다. enroute=on에는 내부 링크의 추가 결정 시각이 필요하므로 이 구현은 계속 거부한다. 연결 코드는 [engine]과 [route]이며, 비정렬 7.3 s refresh, 동시각 사건, 버린 preview, 실제 재시작 시험이 수행됐다.[C02]

### 유한 인과 오차와 직접 기억

비음수 오차 벡터가 $d\le a+Hd$를 만족하고 $H$가 크기 $s$의 엄밀한 하삼각 비음수 행렬이면
\[
H^s=0,\qquad d\le E=\sum_{k=0}^{s-1}H^ka,\qquad E=a+HE.
\]
이는 유한 인과 순서에 대한 정리이며 $\|H\|<1$을 요구하지 않는다. 계수가 크면 상계도 클 수 있다. 실제 입력 오차와 계수의 상계가 없는데 이 식만으로 전체 도시 오차가 인증되지는 않는다.[R05]

서비스 갱신에서 $\beta_n=1-\alpha_n$이라 놓으면
\[
r_N=\Big(\prod_{k<N}\beta_k\Big)r_{\rm init}
+\sum_{j<N}\alpha_j\Big(\prod_{j<k<N}\beta_k\Big)\Phi(C_j).
\]
같은 매개변수·관측 mask의 두 경로에서 비용 차이 상계를 $\epsilon_j$, 두 구현의 국소 산술 결함 상계의 합을 $\rho_j$라 놓으면, $L=r_0/(4\theta)$에 대해
\[
e_N\le\Big(\prod_{k<N}\beta_k\Big)e_0+
\sum_{j<N}\Big(\prod_{j<k<N}\beta_k\Big)
(\alpha_jL\epsilon_j+\rho_j).
\]
결측·의도적 고정 갱신은 $\alpha_n=0$이어서 기억을 감쇠시키지 않는다. 유효 관측 26개에 $\alpha_n\ge1/4$이면 직접 초기계수는
\[
(3/4)^{26}
=\frac{2541865828329}{4503599627370496}
\simeq0.0005644075936237503<10^{-3}
\]
이다. 내생 비용 $C_j$ 자체가 초기 상태에 따라 달라질 수 있으므로 이것은 닫힌 도시계의 수렴률이 아니다. [response]의 memory_budget, rate_error_budget, finite_causal_majorant는 이 유한 구조를 사용한다. 관측한 격자 차이로 만든 예산은 Estimated이며, libm 지수함수와 미지의 연속 물리 해에 대한 오차 인증으로 승격하지 않는다.[R05], [R07]

### 성장·대기 인구 보존과 정수화

양의 척도에서 $r_0/2\le r\le3r_0/2$는 볼록 갱신으로 불변이고, 연속 성장의 기울기는 $1000/(4\theta_g)$ 이하이다. 비음수 nearest rounding에 따라 $500\le g_n\le1500$이며 같은 매개변수의 관측 쌍에
\[
|g(W)-g(W')|\le\frac{1000}{4\theta_g}|W-W'|+1
\]
이 성립한다. 마지막 1명은 양쪽 반올림 오차이며 임계점에서 제거할 수 없다.

입주 인구 $P_n$, 미입주 대기 $U_n$, 실제 배치 $0\le x_n\le U_n+g_n$에 대해
\[
P_N+U_N=P_0+U_0+\sum_{n<N}g_n
\]
이 정확하다. 양의 계속 유입은 고정 인구로의 수렴을 뜻하지 않는다. Rule B의 construction 후보 제거와 water-fill free-set 감소는 유한 종료를 보장한다. 블록 수 $B$에 대해 원래 반복 구현의 보수적 준비 비용은 $O(B^3+B^2\log(B+1))$, 보조 저장은 $O(B)$이다. 실제 정수 배치·pending·site 제약은 [allocator]의 장부와 일곱 독립 기대값 fixture로 검증한다.[R06], [C04]

연속 work-capacity의 복원과 후속 계층적 정수 trip 표본화는 별개다. 예를 들어 연속 업무 목표 40000명이 실제 요청에서 40007명으로 나타날 수 있다는 원래 범위를 보존했다. [all-epoch audit]는 실제 proposal·balanced manifest로 연속 row/column 질량과 최소 이동 L1을 다시 계산한다. 실제 Valley 입력의 1.303178378명 overload mutant가 동일 소비자의 수치 비교에서 거부됐지만, 이를 실현된 정수 업무 요청이 항상 일자리 수 이하라는 정리로 확대하지 않는다.[C04], [C07]

### 충분한 보존 상태와 대기 관측량

전이 $F_n$, 관측 $O_n$, 보존 사상 $M$이
\[
MF_n=\bar F_nM,\qquad O_n=\bar O_nM
\]
을 만족해야 보존 상태만으로 같은 후속 전이와 관측을 재현할 수 있다. 같은 총인구·평균 비용만으로는 잠재율, block별 접근성, 누적 reserve를 복구할 수 없다. 입력의 순서가 같은 합계를 갖더라도 후속 참여율은 달라진다. 이 원리가 완전 checkpoint, fixed Reference, 실제 이전 관측, 전체 physical-key 검사의 근거다.[R05], [R06]

또한 준비시각 $a$, 방출시각 $d$인 대기 episode의 관측은
\[
\psi_T(a,d)=\int_0^T{\bf1}_{a\le t<d}\,dt
\]
라는 점유 적분이다. 마지막 queue가 0이고 완료가 1건인 두 경로라도 1 s와 9 s의 대기는 구별된다. compact Hausdorff 공간 $K$, 연속 $\psi$, $1$을 포함하는 유한차원 $V\subset C(K)$에서 질량 $N$의 양의 측도 두 개가 $V$의 모든 관측에 동의할 때 $\psi$의 최대 차이는 $2N\,\mathrm{dist}_\infty(\psi,V)$다. 이 sharp 결과는 전체 양의 측도 클래스에 대한 것이며 실제 도달 가능한 도시 상태 집합의 sharpness를 주장하지 않는다. 여기서 episode 질량은 고유 주민 수와도 다르다.[R05]

## 4. v1의 음성 결과와 v2의 실제 유도 수요

v1 초기 서비스 비용은 H0에서 910.820613562157 s, H1에서 910.7675859659661 s였다. $P=103000$, $r_0=0.15$에서 H1의 정상 성향 증가는 총 quota로 약 0.0312523291명에 불과해 반올림 경계 0.5명을 넘지 못한다. 초기율과 이 고정 target 사이의 불변 구간, 실제 transfer의 완전 manifest 불변, MM decoder의 물리 입력 일치를 결합하면 이후 실제 서비스·도로 offer 상호작용은 0이고 후기 완화는 초기 완화와 같다. 따라서 엄격한 v1 부등식을 통과할 수 없다. native 10000회 스칼라 갱신과 12회 manifest 재구성은 이를 점검했지만 미실행 물리일을 실행한 것으로 세지 않았다.[v1 proof], [C05]

원인은 아침 병목 창이 36000 s에 끝나 서비스 출발 36000–39600 s와 귀환 46800–50400 s를 충분히 포함하지 못한 것이었다. v2는 두 인프라군의 공통 창에서 **종료시각 하나만** 36000→86400 s로 바꿨다. 셀 44, 시작 21600 s, throughput 0.1, crossing 대비, 인구·선택·보정 목표·$\theta$·$\alpha$·후기 창·부등식은 유지했다. 새 H0A0 초기일을 같은 규칙으로 측정해 공통 기준을 만들었다. 이 설계는 v2 첫 결과 전에 고정됐고, v1 계약과 실패는 그대로 남아 있다.[v2 delta], [계약 v2]

$h=0,1$을 crossing 부재/존재, $a=0,1$을 고정율/적응율이라 하자. $D_{ha}(n)$은 실제 SERVICE 요청 인원, $V_{ha}(n)$은 실제 도로 차량 offer다. 목적함수는
\[
Y_{ha}(n)=\sum_c
\bigl(\mathrm{road\_ledger}_c[2]+\mathrm{road\_ledger}_c[3]\bigr)
\]
이며 단위는 vehicle-s다. source wait와 node-delay 점유를 미완료 대기까지 포함하고 free travel 및 별도 index 4의 transfer/source hold는 포함하지 않는다. 후기 집합은 결과 전에 고정한 $L=\{10,11,12\}$다. 통과식은 실제 crossing 사용과 함께
\[
G_0=Y_{00}(0)-Y_{10}(0)>0,\qquad
0<\sum_{n\in L}[Y_{01}(n)-Y_{11}(n)]<3G_0,
\]
\[
\sum_{n\in L}[(D_{11}-D_{10})-(D_{01}-D_{00})]>0
\]
이고 $V$에도 같은 상호작용식을 적용한다. [effects consumer]는 binary64 원래 잎 값을 exact signed dyadic으로 더해 부호를 결정한다. 아래 소수 표시의 반올림으로 판정을 다시 만들지 않는다.

| 실제 결과 | 5 s | 2.5 s |
|---|---:|---:|
| 초기 대기 감소 $G_0$ (vehicle-s) | 535214.0295909634 | 535214.0295912628 |
| 후기 대기 감소 합계 (vehicle-s, 3개 epoch) | 1193403.82273012 | 1193403.8227311142 |
| 후기 평균 감소, 표시용 근사 (vehicle-s) | 397801.27424337 | 397801.27424370 |
| 후기 SERVICE 상호작용 합계 (명) | 74 | 74 |
| 후기 도로 offer 상호작용 합계 (차량) | 60 | 60 |
| 초기 treatment의 완료 crossing 사용 | 7318 | 7318 |
| 고정된 다섯 효과 부등식 | 모두 통과 | 모두 통과 |

후기 10/11/12의 SERVICE 상호작용은 26/22/26명, offer 상호작용은 18/24/18대다. 16개의 논리적 초기·후기 입력은 완전 key 동등성으로 다섯 개의 실제 fine 입력에 대응했고, 다섯 새 2.5 s 프로세스가 실행됐다. 영수증은 601개 consumed-file binding을 보존한다. 이 결과는 **저장된 5 s 느린 궤적의 동일 입력**을 두 물리 격자에서 비교한 것이다. 2.5 s에서 12회 느린 궤적을 독립적으로 다시 진화시킨 결과도, 연속시간 극한의 인증도 아니다. 실제 영수증은 RAW/effects_v2/verification.json이며 SHA256은 c703cb3effbc521bf6cb18b7853d1c7cff607b166e28b45675a54f0137c6cda5다. 저장소에는 같은 bytes의 [실제 두 격자 효과] 영수증을 보존했다.

## 5. 고정점 대신 두 물리 입력 셀로 수렴하는 국소 결과

초기 v2 H1A1의 quota는 15450→15461→15469였지만 실제 SERVICE는 15450→15467→15463이었다. 계층적 systematic rounding은 순서 있는 누적 질량의 차이를 사용하고, 차량 정수 수는 $(k+\mathrm{phase})/v$ 형태의 출발 시각에도 들어간다. 따라서 서비스 scalar quota 증가나 총 offer 증가만으로 대기 증가를 추론할 수 없다. 특정 OD 변경이 초기 $Y$ 감소를 일으켰다는 별도 반사실 실험은 주장하지 않는다.[C07]

[C08]은 반복 aggregate 값 이상의 조건을 인증했다. phase A/B의 실제 비용에서 native 응답이 낸 정확한 binary64 상수를 $T_A,T_B$라 하면
\[
\widehat F_A(x)=\mathrm{RN}(x/2+T_A/2),\qquad
\widehat F_B(x)=\mathrm{RN}(x/2+T_B/2).
\]
native 곱셈·round를 포함한 $\widehat Q(x)=\operatorname{round}(103000x)$에 대해, 표현 가능한 구간 A의 양 끝 quota는 15465, B의 양 끝은 15462다. A의 끝점 bits는 3fc337d742cdb38e/3fc337f742cdb38e, B는 3fc336f6879a5710/3fc33706879a5710이며, native 끝점 계산과 단조성으로 $\widehat F_A(A)\subset B$, $\widehat F_B(B)\subset A$가 성립한다.

고정된 해당 witness 구조에서 rate 의존 물리 transfer 필드가 integer quota·고정 stock cap·고정 cohort gap을 통해 인수분해된다는 실제 소스 논증을 사용했다. 네 끝점의 transfer/reseal은 반대 phase의 완전 manifest와 MM의 모든 물리 필드를 재현했다. decoder, fresh-day 초기화, stock·choice·road·Params·Reference·관측·engine·5 s 격자도 결속했다. 끝점 표본 몇 개만으로 임의 도시 전이의 불변성을 선언한 것이 아니다.[cycle note], [cycle source]

native 상수를 실수로 해석한 비교 사상 $f_A(x)=(x+T_A)/2$, $f_B(x)=(x+T_B)/2$에는
\[
g(x)=f_B(f_A(x))=\frac{x}{4}+\frac{T_A}{4}+\frac{T_B}{2},
\quad a_\star=\frac{T_A+2T_B}{3},\quad b_\star=\frac{2T_A+T_B}{3}
\]
가 정확하다. native 사상에는 반올림 결함이 추가된다. 관련 midpoint가 $[1/8,1/4)$에 있고 half-product가 정확하므로 한 번의 가산 오차는 $\epsilon=2^{-56}$ 이하이며
\[
|a_k-a_\star|\le4^{-k}|a_0-a_\star|+2\epsilon(1-4^{-k}),
\quad |b_k-b_\star|\le|a_k-a_\star|/2+\epsilon
\]
이다. 이는 native target 상수에 대한 bound이고 지수함수의 실수 오차 bound가 아니다.

유한 순서집합 A의 단조 두 단계 자기 사상은 결국 정확한 고정점에 도달한다. A/B quota가 달라 한 단계 잠재율의 최소 주기는 2다. 실행한 Rust 진단은 20번의 스칼라 두 단계 뒤 bits 3fc337e79ea6f90e/3fc336feb586f9d0의 정확한 쌍을 찾았다. 물리 입력 phase는 반복되지만 checkpoint의 시간과 역사 전체가 주기 2라는 뜻은 아니다. 진단의 새 물리 실행 수는 0이며, 실제 후기 10–12와 두 격자 검증은 별도로 완료했다. 전역 흡인성, 임의 초기 도시의 주기, fine-grid 느린 피드백은 이 국소 정리 밖이다.[C08], [cycle result]

## 6. donor 적용과 검증·성능의 범위

| donor와 고정 출처 | 이 연구에서 실제로 적용한 부분 | 적용하지 않은 주장 |
|---|---|---|
| VigilODE, commit eb23798283e6723ba22e7a1a414b71e26b387934; causal_majorant blob 464022bce219bb78aa8d0973c4a1959b12315b75 | 유한 하삼각 majorant, Estimated/Bounded 구분, 확정 전이만 반영하는 preview transaction | ODE 해석을 전체 교통·LUTI의 전역 수축 정리로 이전하지 않음 |
| Quartz, commit 65e7d3e9596ca259ebfe523b0c74058692b6a755; coordinator blob e51e937141c7844a7af1040d6356e408b8fdd280 | private 검증 상태, 전체 freshness key, 소비 시 재검증, 같은 실제 입력의 물리일·검증 동등성 전달 | donor의 선택 부등식·tie rule이나 scalar-cost cache를 수입하지 않음 |
| Kernweave research76, archive SHA256 964d99a73c56cfffa3f23d429a44d88dc449dcfa3c882a236bd58aae9566598d | 실제 소비자에 유효 control과 수치·상태·identity mutant를 넣어 정확한 거부 지점을 구별 | parser 실패를 수치 predicate 도달로 부르거나 입력 변형을 source-code mutation으로 부르지 않음 |
| RKTE refoundation07, 03_closure SHA256 603f8ee2b1198d3b7c032f16a7a0fa6b59d4ad0d591c24e75e558a56d561917d | 보존 상태의 projectability, ordered memory, occupation observer와 누락 관측의 모호성 | 매끄러운 선형/PDE closure를 정수 guard에 무증명 적용하지 않으며 열역학·passivity를 주장하지 않음 |

RKTE의 observer 원문 03b_source_hierarchy SHA256은 8a04b5fecd0f471e86268553b13de4931e757f54121e6eb8a9f21416a54b235f다. 모든 donor는 선언한 commit/blob 또는 archive bytes로 추적하며 donor 작업 트리의 미커밋 변경은 근거에 포함하지 않았다. 실제 적용 범위와 반례는 [R02]·[R05]에 고정되어 있다.

기존 nodewait는 보존된 18개 전일과 두 selected replay를 새 Rust 소비자가 읽어 열 개 전제 gate를 통과했고 선택은 exchange_j50/index 2였다. 경제 frontier는 일자리 49000→50000, 서비스 stock 46000→46500, 원래 reserve 30787에서 누적 사용 6000→7500을 확인했다. 인구 106000명·freight 21000은 유지됐다. 이는 출처가 결속된 frontier 성분 결과다.[C04], [C06]

### 실제 세 도시 update 26의 producer 출력

아래는 C05 producer가 저장한 scalar를 그대로 옮긴 표다. 세 도시 모두 update 26, native/state epoch 29이며, 각 값의 원본 파일·JSON 위치와 실제 SHA는 [최종 도시 producer 요약]에 있다. 당일 비용은 epoch26 receipt.metrics이고, response26가 소비한 prior25 비용은 그 요약에서 별도 필드로 구분한다. 표 자체는 producer 출력이며, 전체 경로의 독립 native 재구성과 최종 conjunction은 후속 C07 실행의 양성 영수증으로 별도로 결속했다.[C09]

| native 필드 | Valley | River | Coastal |
|---|---:|---:|---:|
| P | 129309 | 129236 | 129123 |
| pending | 0 | 0 | 0 |
| 누적 성장 요청 | 26309 | 26236 | 26123 |
| 마지막 성장 요청 | 1015 | 1010 | 1006 |
| latent_rate | 0.1519926262379837 | 0.1514406018782415 | 0.4031579580586593 |
| requested | 66120 | 66034 | 52912 |
| completed | 66120 | 66034 | 52911 |
| unfinished | 0 | 0 | 0 |
| stranded | 0 | 0 | 0 |
| unreachable | 0 | 0 | 1 |
| service_requested | 19636 | 19537 | 39986 |
| work_requested | 39994 | 40039 | 12926 |
| service_cost_s | 568.9159124409479 | 649.8111233371291 | 624.3273664373063 |
| work_cost_s | 569.4553293055668 | 640.3181697241628 | 643.2675372026821 |
| road_vehicles_offered | 119558 | 121986 | 92456 |
| road_wait_vehicle_s | 577856.7357589797 | 404416.62889842456 | 177869.48349603845 |

세 도시의 기존 native memory 진단은 모두 $N_{\rm eff}=26$, initial_weight=1.4901161193847656e-8, status=Estimated, whole_city_convergence_claim=false다. 관측 mask를 여기서 다시 세거나 도시 수렴을 추정하지 않았다. Coastal의 requested 52912·completed 52911·unreachable 1과 unfinished/stranded 0을 그대로 보존한다. River의 실현된 정수 WORK 요청 40039명은 연속 capacity 40000명의 장부와 구분한다. 원래 River receipt의 scope는 continuous_daily_work_capacity_only이며, native 연속 excess는 2.921218822393712e-12명, 선언된 절대 허용오차는 4e-6명이다. 이 연속 복원은 개인 정수 직업 배정의 상한 정리가 아니다.[최종 도시 producer 요약]

### 실제 민감도 경로의 update 3

사전 선언한 여섯 경로를 각각 자신의 이전 관측으로 3회 진화시켰다. 비교 기준은 별도 새 실행이 아닌 long_valley의 실제 저장된 update 3이다. 모든 행의 native/state epoch는 6이며 pending은 0이다. 각 경로의 실제 매개변수·상태·비용·원본 SHA는 [민감도 producer 요약]에 보존했다.

기준 Valley와 여섯 민감도 경로의 update 0/native epoch 3 checkpoint에 저장된 초기 잠재율은 모두 $r_{\rm init}=0.15293708704101014$이며, nominal Params.r0=0.15와 다르다. 같은 checkpoint의 측정 기준 비용은 $C_\star=921.6025564633974$ s다. 이 경로들은 기존 native epoch 3의 잠재율을 이어받았고, 고정 인구 witness는 별도의 선언에 따라 $r_0$에서 시작한다.[계약 v2] 따라서 작은 α의 세 번째 출력이 단순히 더 작은 잠재율이어야 한다는 해석은 성립하지 않는다. 유지되는 초기 기억이 있고 각 경로의 실제 비용 피드백도 다르다. 이는 이미 실행된 초기조건의 기록이며 모형이나 캠페인의 변경이 아니다. 아래 원본 checkpoint의 /latent_rate, /params/r0, /params/service_anchor_s가 그 근거다.

| 초기 checkpoint 원본 경로 | SHA-256 |
|---|---|
| RAW/campaign_v2/long_valley/epoch_0/checkpoint.json | 2f275909722c18615060b2cc8ac7716561afd5137fe7664b6b8e7a171e852d85 |
| RAW/campaign_v2/sensitivity_1/epoch_0/checkpoint.json | 19066ed2a81794659efd1e54c4e66565237b7fdea30b64098613eaa7f80312e9 |
| RAW/campaign_v2/sensitivity_2/epoch_0/checkpoint.json | 273428127695d1bcab5f58457ad2403c276a5d7634f5628b7709555edd06007e |
| RAW/campaign_v2/sensitivity_3/epoch_0/checkpoint.json | b834fb90b24fa1a9bbf46128899593b52d070bb6630c6109b5bd4aee35c076c9 |
| RAW/campaign_v2/sensitivity_4/epoch_0/checkpoint.json | b48359b7015f75b145bf59f79b2198d6c1a383b656b0b53f9bf1f3b63c99e092 |
| RAW/campaign_v2/sensitivity_5/epoch_0/checkpoint.json | 540efecb95285ea97073b351d1a6e3798b8dbb2a0b787131ed58c4b912517f5a |
| RAW/campaign_v2/sensitivity_6/epoch_0/checkpoint.json | 060c8ce163b9d5ba67032380e782c55ed98f5665066d01dc10ddc14ff7b47d30 |

| 경로 | α | θ (s) | θg (s) | latent_rate | P | 마지막 성장 | 누적 요청 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 기준 Valley | 0.5 | 6553.722431713229 | 6553.722431713229 | 0.1511935205859129 | 106011 | 1008 | 3011 |
| α=0.25 | 0.25 | 6553.722431713229 | 6553.722431713229 | 0.1516657889528933 | 106012 | 1007 | 3012 |
| α=0.75 | 0.75 | 6553.722431713229 | 6553.722431713229 | 0.15101062131250054 | 106011 | 1007 | 3011 |
| θ×0.5 | 0.5 | 3276.8612158566143 | 6553.722431713229 | 0.15199407756521366 | 106010 | 1007 | 3010 |
| θ×2 | 0.5 | 13107.444863426457 | 6553.722431713229 | 0.1507897074021707 | 106010 | 1007 | 3010 |
| θg×0.5 | 0.5 | 6553.722431713229 | 3276.8612158566143 | 0.15118155040400177 | 106021 | 1014 | 3021 |
| θg×2 | 0.5 | 6553.722431713229 | 13107.444863426457 | 0.15124423102105244 | 106006 | 1004 | 3006 |

| 경로 | 당일3 SERVICE 비용 (s) | 당일3 WORK 비용 (s) |
|---|---:|---:|
| 기준 Valley | 681.6962646725731 | 726.1573831933072 |
| α=0.25 | 677.0433948084641 | 722.8079134787172 |
| α=0.75 | 682.8395569860414 | 716.4615254739533 |
| θ×0.5 | 665.663247352145 | 704.1016686539763 |
| θ×2 | 698.7444364292986 | 704.1198258364471 |
| θg×0.5 | 666.2050917152089 | 713.0212804871513 |
| θg×2 | 699.2016195429641 | 713.7157689137082 |

당일3 비용은 response3가 소비한 prior2 비용과 다르며, 후자는 [민감도 비용·출처 표]에 따로 적었다. 이 표에는 이미 native가 산출한 값만 옮겼다. 서로 다른 내생 궤적의 결과이므로 고정 비용에서의 편미분·단조성 검사나 전역 안정성의 증거로 해석하지 않는다. 전체 경로 결속은 별도로 완료된 C07 all_epoch_audit와 최종 SCI에서 통과했다.[C09]

### 실제 물리 반복과 재시작

C08에 공개된 느린 재시작은 Valley update 10/native epoch 13에서 새 C05 controller로 update 11/native epoch 14를 생성해 uninterrupted 결과와 비교했다. 과학 잎 227194개, access 잎 387306개, checkpoint 잎 54개가 일치했다. H0A0·H1A0 최종 물리 leaf와 H0A1의 엄밀한 alias도 공개됐다. active routing 상태는 비교에서 제거하지 않았다.

후속 H1A1 update 12의 최종 물리 검증도 controller exit 0, positive receipt로 완료됐다. 기록된 세 실제 process identity는 3367294/3408791/3466000이며, 두 fresh 비교 각각 과학 잎 218447개와 access 잎 375236개가 일치한다. 두 refinement 격자쌍은 정확한 차이 0으로 통과했고, 재시작은 과학 잎 786개와 완전 canonical state를 비교했다. routing exclusions는 빈 배열이다. 이 재시작 비교는 native `q.report`의 과학 항목과 canonical full-state를 대상으로 한다. 별도 standalone access/choice export와 재시작 전 보고 이력은 resume 출력에 포함되지 않으며, 전일 access 장부는 위의 두 fresh 전일 반복에서 별도로 비교했다. 실제 영수증은 RAW/verify_v2/witness_h1a1/verification.json이며 저장소의 [H1A1 최종 물리] 사본과 bytes가 같다. 따라서 H0A0·H0A1·H1A0·H1A1의 네 witness 최종 물리 성분이 모두 닫혔다. H0A1은 기존의 엄밀한 alias provenance를 유지한다.

Valley의 [26회 검사][Valley 26회 검사]는 초기 update 0을 포함한 27개 저장 상태와 update 26/native epoch 29까지의 실제 이전 관측·전이·소비 입력을 검사했다. 최종 입주 인구는 129309명, pending은 0명, 이 캠페인에서 누적된 성장 요청은 26309명이며 초기 103000명과 정확히 대응한다. 서비스와 업무 관측 mask는 각각 26개가 모두 true다. 서비스의 $N_{\rm eff}=26$, $\alpha=0.5$에서 직접 초기계수는 $2^{-26}=1.4901161193847656\times10^{-8}$이고, 구현이 보고한 상계는 $1.4901161193847828\times10^{-8}$이다. 영수증은 이를 **Estimated**로 표시하고 whole_city_convergence_claim=false를 유지한다. 내생 비용을 통한 간접 의존까지 사라졌다는 뜻은 아니다. 해당 prefix 소비자는 prefix_verified=true와 verified_through_update=26을 기록하면서 complete_horizon_claim=false, full_q04_completion=false를 유지한다. 이는 Valley의 실제 완료된 26회 자료에 대한 성분 검사다. 이 prefix 영수증 자체가 다른 도시·민감도 경로까지 검사한 것은 아니다. 후속 전체 C07 검사가13개 job을 별도로 재구성하여 결합 판정을 통과했다.[C09]

같은 Valley update 26 입력의 [최종 물리 검증][Valley 최종 물리]은 원래 전일 process 3587939와 새 전일 process 3609572/3633950을 결속한다. 두 fresh 비교 각각 과학 잎 232431개와 access 잎 392736개가 일치했다. 사전 고정된 28800 s에서 10/5/2.5 s의 두 격자쌍은 정의된 평균 차이와 누적 완료곡선 차이가 모두 정확히 0이었다. 귀환 평균은 두 arm 모두 그 horizon에 완료가 없어 원래 규칙의 NA_NO_COMPLETION_IN_BOTH다. 이 입력은 trip CSV를 내보내지 않았고 trips_sha256은 null이므로 CSV byte 일치를 추가로 주장하지 않는다.[Valley 실행 인계]

Valley의 28800→86400 s 새 프로세스 재시작은 native q.report의 과학 잎 743개와 완전 canonical state bytes를 비교했다. 경로 선택은 active=false, spec=fixed (observation only)다. 선언된 inactive observer 제외 항목은 `/route_choice/counters/cost_refreshes`, `/route_choice/counters/fifo_snapshot_violations`, `/route_choice/fifo_snapshot_violations`, `/route_choice/max_fifo_snapshot_excess_s`의 네 개이고 active routing 제외 항목은 없다. `/preview_workspace`는 process resource 진단으로 제외한다. H1A1과 마찬가지로 이 비교의 대상은 native 보고와 전체 물리 상태이며, resume이 출력하지 않는 별도 access/choice export나 재시작 전 보고 이력의 복원까지 주장하지 않는다. 전일 access 장부는 위의 fresh 전일 반복에서 따로 비교했다. 이후 River와 Coastal의 같은 최종 입력 의무도 완료되어 최종 물리 성분은 **7/7**이 닫혔다.[Valley 최종 물리], [Valley 실행 인계], [River 최종 물리], [Coastal 최종 물리]

River의 원래 전일 process 4010078과 새 전일 process 4034020/4060732는 fresh 비교마다 과학 잎 312909개·access 잎 600598개가 일치했다. Coastal의 원래 process 3954649와 새 process 3976606/3997864는 과학 잎 253267개·access 잎 502700개가 각각 일치했다. 두 도시 모두 10/5/2.5 s의 두 refinement 쌍에서 정의된 평균 차이와 누적 완료곡선 차이는 정확히 0이며, 귀환 평균은 양쪽 모두 그 horizon에 완료가 없는 원래 N/A 규칙을 적용했다.[River 실행 인계], [Coastal 실행 인계]

Coastal refinement는 원래 계약대로 **43200 s**다. 원래 전일 보고에는 43200 s state snapshot이 없어 full-day dt5 prefix 비교를 하지 않았고, 영수증은 compared=false와 그 이유를 명시한다. River는 28800 s refinement이며 그 원래 전일 prefix 비교도 수행했다. Coastal의 세 refinement 실행끼리의 검증을 존재하지 않는 원래 전일 snapshot과의 비교로 확대하지 않는다.[Coastal 최종 물리], [River 최종 물리]

River·Coastal의 28800→86400 s fresh restart는 각각 native q.report 과학 잎 773개·858개와 완전 canonical full-state를 비교했다. 두 도시의 static routing에 대한 inactive observer 제외는 Valley에서 열거한 동일한 네 필드이며 active routing 제외는 없다. /preview_workspace는 process resource 진단으로 제외한다. 재시작이 별도 standalone access/choice export나 재시작 전 보고 이력을 내보내지는 않는다는 범위도 같다. 두 도시의 전일 access 장부는 위의 독립 fresh 전일 반복에서 모두 별도로 일치했다. 개별 physical positive 영수증은 전체 SCIENTIFIC_GATE와 구분한다.[River 최종 물리], [Coastal 최종 물리]

세분화는 평균에 $\max(1\,\mathrm{s},0.02\,\mathrm{fine})$, 누적 hourly sink에 동일 입력 5 s 전일 offered 차량의 2%라는 원래 규칙을 사용한다.[C07], [C08]

과학 준비·갱신·스케줄·판정은 Rust가 수행한다. [C09 frontend 검증]은 **26개 통과·실패 0·skip 0**을 기록한다. 과학적 승인과 게시·완료 상태를 구분하는 표시, 중첩된 JSON 중복 키 거부, 원래 producer와 후속 validator의 출처 표시를 포함한다. 이 영수증의 새 물리 실행 수는 0, Python 과학 계산 추가는 false이며 scientific_q04_pass와 full_q04_completion도 false다. 이 초기 frontend 영수증 이후 실제 SCI에 결속된 PLAN 1.3 native admission과 frontend byte equality도 별도 실행에서 통과했다.[실제 PLAN admission] C07 native 일반 시험 146개는 통과했고, 직접 ignore된 두 보조 시험은 해당 subprocess/실자료 실행 경로로 별도 수행했다. 이 수치를 도시일 수나 수학적 정리 수로 세지 않는다. 실제 child에는 7200 s·8 GiB·engine thread 1 제한을 적용하고, 공유 OS lock 두 개로 전체 물리 동시 실행을 2개 이하로 제한한다. queue wait는 child wall과 별도이며, 재사용·복사된 기록은 동일 실제 process identity로 집계한다. 최종 전체 자원 census도 실제 C09 결합에서 passed=true로 판정됐다.[C05], [C07], [C09]

실제 resource_audit는 물리 시도175회 중 완료174회와 보존된 중단1회, 별도 시뮬레이션 전 native 거부1회를 기록한다. 준비까지 포함한 native 전체 시도는378회이며 측정 물리 peak RSS는3410059264 B다. 측정 child wall 합계58945.91399609598 s와 역사적 추가 상계2509.0339678096934 s를 구분하고, 보수적 합계 상계는61454.94796390567 s다. 최대 물리 동시성은2, 마감 시 활성 child는0이다. 이 합계를 캠페인의 실제 경과시간으로 읽거나, 완료 분류를 v1의 과학적 승인으로 읽지 않는다. queue wait는 child wall과 별도이고 동일 process의 재사용·복사는 한 번만 집계했다.[C09]

측정한 최적화의 범위는 다음과 같다.

- 4096-slot traversal memo는 여섯 binary64 입력의 전체 bit key를 사용하고 thread당 저장 상한이 256 KiB다. 실제 Valley 전일의 과학 bit·access bytes·snapshot이 모두 같은 비교에서 wall은 357.453873237→315.383171568 s, RSS는 655147008→655740928 B였다. 관측 비율 1.1333955는 이 실행 쌍에 한정된다.[optimizer parity]
- 정확한 key의 48-byte 비교와 copy에는 관측한 host에서 SSE/AVX2 경로가 쓰였다. 부동소수점 물리 연산의 SIMD화나 별도 SIMD 속도향상을 측정한 결과는 아니다.[C06]
- private fresh-entry inventory 전달은 293개 파일, 370422253 bytes의 중복 hash-read 한 번을 제거했다. 같은 frontier 영수증의 모든 bytes가 동일했다. wall 551.27→10.23 s는 I/O 압력·page cache가 달랐으므로 전부 코드 개선의 효과로 귀속하지 않는다.[C07]
- 두 worker의 atomic queue와 완전 identity 재사용은 독립 작업의 불필요한 대기를 줄인다. 잠재율이 바뀌면 quota가 같아도 producer의 물리일 재사용 자격은 없다. 국소 cycle 정리는 이 규칙을 완화하지 않는다.[C03], [C05], [C08]

### 실제 aggregate adverse control과 PLAN 1.3 승인

실제 양성 SCI를 기준으로 같은 C07 전체 소비자에 두 domain 변형을 넣었다. 유효한 H1A0 최종 물리 leaf와 그 정확한 SHA를 H1A1 slot에 넣으면 exit1, physical verification bound to wrong city/arm/final epoch에서 거부된다. original C05 디렉터리 대신 bin_c07을 전달하면 exit1, original C05 binary directory에서 거부된다. 두 번째 결과는 디렉터리 guard의 검사이며 뒤의 binary-hash guard 도달을 주장하지 않는다. 실제 wall은 각각346.0736020790064 s와0.006826149998232722 s다. 원래 권위 pin31개와 기록된 execution 파일751개의 전후 집합·해시가 그대로이며 새 물리 실행은0이다. 양성 SCI 자체를 다시 실행하지 않았다.[실제 aggregate control]

이후 실제 SCI SHA와 여덟 component bytes를 저장소의 C09/completion에 결속하고 PLAN1.3으로 승격했다. 실제 native control은 exit0, status=ACTIVE_CONTRACT_VALIDATED, version=1.3.0을 반환했다. PLAN의 Q04는 VERIFIED_SCOPED이고 Q05는 PLANNED, release_accepted는 false다. 기존 Python frontend를 거친 실제 호출도 exit0이며 stdout·stderr 모두 native 출력과 byte 단위로 일치한다. /usr/bin/time의 실제 wall은 native8.10 s와 frontend5.95 s다. 과학 판단은 Rust backend에서 수행하며 Python은 전달을 담당했다.[PLAN 실제 출력], [PLAN 실제 provenance], [실제 PLAN admission]

첫 행정 시도는 Cargo build exit0 이후 dep-info의 상대 경로를 launcher cwd에서 해석하다 FileNotFoundError: [Errno 2] No such file or directory: 'crates'로 중단됐다. 당시 final native/frontend admission은 실행되지 않았다. 실패 출력과 이미 적용된 세 source/PLAN/SSOT 변경을 보존하고, recovery1에서 그 세 파일의 해시를 확인한 뒤 dep-info를 실제 compile cwd인 REPO에 결속했다. 별도 출력 경로에서 실제 build·native·frontend 검증을 마쳤으며 원래 실패 디렉터리를 덮어쓰지 않았다. 이것은 행정 증거 수집의 경로 오류와 그 복구이며 과학 모형·동결 기준을 변경한 연구 수정이 아니다.[최초 admission 실패], [실제 PLAN admission]

실제 build inventory는298개 파일, 실제 emitted source248개, compiler artifact29개·dep-info29개를 기록한다. native executable·argv·PLAN·SCI·stdout·source inventory의 실제 SHA는 invocation provenance에 결속돼 있다.[실제 build source inventory], [PLAN 실제 provenance] 원래 V03의 acceptance_status=FAILED, historical_full_days=0/9, historical_refinements=0/3, original_v03=SUPERSEDED_HISTORICAL_BLOCKED를 그대로 보존한다. 이 역사적 수용 상태를 새 Q04 실패로 바꾸어 읽거나 지워서는 안 된다. 현재 amended_acceptance_status=VERIFIED_SCOPED와 제한된 Q04 승인, release_accepted=false를 함께 유지한다.[PLAN 실제 출력]

ADMISSION_COMPLETE는 scientific_scope_admitted=true, stdout_byte_equal=true, stderr_byte_equal=true, original_failed_attempt_preserved=true다. 해당 영수증 생성 시점에는 게시·복원·정리가 남아 full_q04_completion=false, publication_and_backup_pending=true를 기록했다. 이 두 상태의 구분은 실제 최종 외부 seal이 생긴 뒤에도 과학 소비자 원본에서는 유지한다.[실제 PLAN admission]

## 7. 핵심 소스·실행·영수증 identity

전체 생산 소스 목록은 [C05 source inventory], 실제 생산 binary lock은 [C05 binary lock], 별도 판정 구현은 [C07 validator lock]에 있다. 생산 controller와 판정 controller의 서로 다른 해시를 혼동하지 않는다.

| 대상 | SHA256 |
|---|---|
| prospective v2 계약 | 5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556 |
| 원래 v1 계약, 음성 결과로 보존 | 8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a |
| C05 전체 source inventory | 60b4446a84b17643539f20a23d64d2be9b52bc44ad23974895f5c40a343d6665 |
| full_response.rs | 3df14cba85af95816dfb48e3d89c4e5e4f00348772af42b103820f22c16a88cc |
| v1_qim_engine.rs | c65967b398811271eee23733338db5624e65cf184105f89615c5182a113720c1 |
| full_completion.rs | 5a96e97cba17907f16da409b5f0bbff6e9c203e967725a2a3106bc05e7abb447 |
| C05 생산 metroflow-qim-luti | 7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9 |
| C05 물리 metroflow-qim-run | 4f75bcf24ac8ce40366b31de65fee3f26dda9411d68a1b73c5bcd0a38e95b0ad |
| C07 판정 metroflow-qim-luti | a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5 |
| cycle_check.rs / 실행파일 | 038b5d4857442aa212ccd0f5d4dd60a946dd6c46a33e693e6bbd702a950f7923 / 8824483ce5520bda7ac398f970d94df25dfca32663fb737e8b5e59c646aea915 |
| 국소 two-cell 실행 결과 | b3e045b745d6748a5b4bd5101f173e382af942dead6c4c78a991bdd549dadbdd |
| 실제 frontier 판정 | 98dc73325c7a99f6fead28f9be2b15b2efc8121ba6ba6f5dac27199d4e25385e |
| 실제 느린 상태 재시작 | bdfd03e2d8e21ded26128b4c30e89079f34789c403d954cac52b1bf33c1483ee |
| 실제 두 격자 효과 판정 | c703cb3effbc521bf6cb18b7853d1c7cff607b166e28b45675a54f0137c6cda5 |
| [H1A1 최종 물리] | 0a32f004d34f60565deee41eff1f91074ba38712f6936fe72b57ece2e9564a67 |
| [Valley 26회 검사] | 21d0131905d418854b8864372bb8ffc292f9578f9e152ae3d07fffcc6a69be8a |
| [Valley 최종 물리] | a1104e27272eb559d6e80abd5404726429c154828b533e1520ddcd8272f84b9c |
| [Valley 실행 인계] | b7af9488403c94c7ff0c1d0546fb9086d2566094c13aaf55237676cfda502462 |
| [C09 frontend 검증] | 374a4ea13b1dbb9ecbb7853908d89ea1ca9da81ef96b9d5cc286300cb56fbd4c |
| [River 최종 물리] | 66a7573fe578f0d73318ae0d72e84b49c8967b0e204971f3f644c672d8d0ad5e |
| [Coastal 최종 물리] | 98a41d6d164b2310aed92ce0a2c5510d87d54b38db61419c0df8fcba53e83a5d |
| [최종 도시 producer 요약] | a07c450704fc48bc9d57bda1f6b67e91ffecedda6b2f52155d88cf260e741b4b |
| [민감도 producer 요약] | 3adb0ad6912e4076dc54ebd2f80d5ecd1d84dac0a079e1e1ec10f2ceee14949f |
| 실제 SCIENTIFIC_GATE ([C09]) | f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca |
| 실제 all_epoch_audit ([C09]) | ab5a3e312cb8de62099e5d2fbb2bed2e6e37dbe0f21b28150508cd809be50812 |
| 실제 resource_audit ([C09]) | 41e706cd7a3d7cdcce3786a52cb7351502789b975badb25bba2e7d862f250038 |
| [SCI 실행 provenance] | 9d9d70c3a374596cc50bdf2c3bb05cedcc093285a37c7e1cc15eb5ed567c676a |
| [실제 aggregate control] | 75dd4b3f6c7e4563d252d05307b3922746b81d43acced6880173c6fd55c4c131 |
| 승격된 PLAN 1.3 | 04a16989966b0f736a42d308666d4e2237a386868fbca7c3042724aecfe6e04f |
| [PLAN 실제 출력] | ff5add00950b3c63fa87abb62bc23deecd7687a652e2de05cf17eefe55250de6 |
| [PLAN 실제 provenance] | 80b11bc72248c240e91e1f03eefff4163b90c4ba52a17eba9e28617016151bbf |
| [실제 build source inventory] | e5f55b2694797e504e2559b2a1f4d5fd036ea1447076a5dc4ba0b6da9badde39 |
| [실제 PLAN admission] | 958c7c219a5d15b7544e70d6c75434b00e1115080d716c32ad4164a3d32f9100 |
| [최초 admission 실패] | b9e1b9b77e38de116274eb8cfffd227fc7873cf6751015e53f33468bad99d55c |

## 8. R/C 단계 index

아래19개 완료 단계는 [19개 실제 push 기록]에서 commit과 당시 확인된 remote가 같다. 각 단계의 완료 범위는 해당 문서에 한정된다. C10의20번째 commit과 최종 외부 판정은 이 소스 게시 이후의 실제 영수증에 결속한다.

| 단계 | 공개 내용 | commit = 확인된 remote |
|---|---|---|
| [R01] | 전체 Q04 목표와 원래 합성 범위 복구 | 27ad2bf282f602b31b48c62b32ebd6cc7a170a49 |
| [R02] | 기존 증거·실제 blocker와 donor 출처 고정 | cf385d7dc0f1fe5ba48355e954c95de965902e50 |
| [R03] | 결과 전 full-Q04 실행 계약 | 6a5f76c6870e610c0b2ec41782b61352e71cab1f |
| [R04] | 출발 경로 선택의 인과 clock·restart·비용 정리 | f4c0d9db8805d8d5f8d6892466ceb8286b53dcdc |
| [R05] | 유한 majorant·보정 식별·기억·보존 상태·관측 정리 | 7b7d2bea08eb75005025c36b97540f8af0e289cc |
| [R06] | 성장·pending 보존·Rule B 종료·완전 identity 재사용 | ea034e3c0733db8299d3897a58efeb980e961c7b |
| [R07] | 독립 CAS·유리수·반례 계산 | 59eb64090e974a8245b91bcce19d927428d22fee |
| [R08] | 세 번의 구체적 이론 수정과 독립 검토 | b4d6e6549b1d88784b1ba34817f5bcea39cca894 |
| [R09] | native 구현 경계와 반증 가능한 시험 인계 | 9a34662f450e4634be57a71c89bcc359420ea345 |
| [R10] | 이론 종료, 이후 coding 진입 | 0b7076e9a2a57f5e67bc54a7512c53d0cd05d27b |
| [C01] | 실제 기존 engine의 새 law 거부 RED | 13d232e77512ee37be015d4e7ffef1d79d4317ea |
| [C02] | 인과 clock·보정·성장·완전 checkpoint 구현 | 9d402631f36ffc5cf962cb0c3f8c2d3775387245 |
| [C03] | 정확히 두 worker의 동적 작업 queue·첫 campaign | b13623aad3949925cd3ba5555bf31f68a1dec4a3 |
| [C04] | 원래 nodewait 전제와 실제 allocation fixture | fa403e0890fd4909a43f50628f8070d21a51fab5 |
| [C05] | v1 음성 정리·prospective v2·bounded cache·producer 고정 | 488a97cccedb42629f1ac1c37a09f6ea19e32904 |
| [C06] | 독립 completion 소비자·실제 frontier·자원 집계 결속 | 88452a6a732de4aac99a5ec30b5ce04dac9f0f9a |
| [C07] | 실자료 수치 mutant·중복 I/O 제거·초기 물리 성분 | d976db226f661782e8cf7a037731aa66e22daa40 |
| [C08] | 실행된 two-cell 인증·느린 restart·alias domain 검증 | fe2fd05849fe60a1c8ad944f04d25069578ed18e |
| [C09] | 실제 전체 과학·PLAN 1.3 판정, aggregate control·frontend 전달·게시·source/raw 독립 복원 완료 | 323057b6c1c93fc5979d7f8d172efdce9f658019 |
| [C10] | 실제 C09 복원 증거와 비순환 최종 인계; 게시 후 추가 복원·정리·외부 seal | 실제20번째 SHA는 외부 FINAL_CLOSEOUT에 결속 |

[R01]: R01.md
[R02]: R02.md
[R03]: R03.md
[R04]: R04.md
[R05]: R05.md
[R06]: R06.md
[R07]: R07.md
[R08]: R08.md
[R09]: R09.md
[R10]: R10.md
[C01]: C01.md
[C02]: C02.md
[C03]: C03.md
[C04]: C04.md
[C05]: C05.md
[C06]: C06.md
[C07]: C07.md
[C08]: C08.md
[계약 v2]: ../../../artifacts/qim_q04_entry_closure_20261204/full_q04_contract_v2.json
[response]: ../../../crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs
[engine]: ../../../crates/metroflow-rust/src/v1_qim_engine.rs
[route]: ../../../crates/metroflow-rust/src/v1_qim_route.rs
[allocator]: ../../../crates/metroflow-rust/src/qim_luti.rs
[all-epoch audit]: ../../../crates/metroflow-rust/src/bin/qim_adaptive_growth/full_q04_audit.rs
[effects consumer]: ../../../crates/metroflow-rust/src/bin/qim_adaptive_growth/full_verify.rs
[v1 proof]: ../../../artifacts/qim_q04_entry_closure_20261204/C05/v1_deadzone_proof.md
[v2 delta]: ../../../artifacts/qim_q04_entry_closure_20261204/C05/v2_inputs/delta.json
[cycle note]: ../../../artifacts/qim_q04_entry_closure_20261204/C08/cycle_certificate/MATHEMATICAL_NOTE.md
[cycle source]: ../../../artifacts/qim_q04_entry_closure_20261204/C08/cycle_certificate/cycle_check.rs
[cycle result]: ../../../artifacts/qim_q04_entry_closure_20261204/C08/cycle_certificate/result_n8.json
[optimizer parity]: ../../../artifacts/qim_q04_entry_closure_20261204/C05/optimizer_parity.json
[C05 source inventory]: ../../../artifacts/qim_q04_entry_closure_20261204/C05/source_inventory.json
[C05 binary lock]: ../../../artifacts/qim_q04_entry_closure_20261204/C05/binary_lock.json
[C07 validator lock]: ../../../artifacts/qim_q04_entry_closure_20261204/C07/validator_lock.json

[실제 두 격자 효과]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/effects_verification.json
[H1A1 최종 물리]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/witness_h1a1_physical.json
[Valley 26회 검사]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/valley26_audit/verified.json
[Valley 최종 물리]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/long_valley_physical.json
[Valley 실행 인계]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/long_valley_handoff.json
[C09 frontend 검증]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/frontend/VERIFICATION2.json

[최종 도시 producer 요약]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/city_outputs/FINAL_CITY_FIELDS.json
[민감도 producer 요약]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/city_outputs/FINAL_SENSITIVITY_FIELDS.json
[민감도 비용·출처 표]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/city_outputs/FINAL_SENSITIVITY_FIELDS.md
[River 최종 물리]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/long_river_physical.json
[Coastal 최종 물리]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/long_coastal_physical.json
[River 실행 인계]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/long_river_handoff.json
[Coastal 실행 인계]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/long_coastal_handoff.json

[C09]: C09.md
[SCI 실행 provenance]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/executions/full_completion/provenance.json

[실제 aggregate control]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/adversarial_controls/SUMMARY.json
[PLAN 실제 출력]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/plan_admission/actual/final_plan_validation.json
[PLAN 실제 provenance]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/plan_admission/actual/final_plan_provenance.json
[실제 PLAN admission]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/plan_admission/actual/recovery1/ADMISSION_COMPLETE.json
[실제 build source inventory]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/plan_admission/actual/recovery1/source_inventory.json
[최초 admission 실패]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/plan_admission/actual/initial_failure/FAILED.json
[실제 SCI]: ../../../artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json

[C10]: C10.md
[19개 실제 push 기록]: ../../../artifacts/qim_q04_entry_closure_20261204/C10/push_receipts_before_C10.jsonl
[C09 source 실제 복원]: ../../../artifacts/qim_q04_entry_closure_20261204/C10/c09_restore/SOURCE_C09_RESTORE.json
[C09 RAW 실제 복원]: ../../../artifacts/qim_q04_entry_closure_20261204/C10/c09_restore/RAW_C09_RESTORE.json
[C09 RAW 실제 manifest]: ../../../artifacts/qim_q04_entry_closure_20261204/C10/c09_restore/RAW_C09_MANIFEST.json

## 9. 실제 C09 복원과 C10 외부 최종 판정의 경계

아래 표는 이 소스를 고정하기 전에 실제 완료한 C09까지의 상태다. C10의 후속 게시·복원·정리·최종 seal은 실행 이후의 외부 authority에 기록한다. 현재 미완료 항목을 성공으로 간주하지 않는다.

| 완료 항목 | 현재 상태와 나중에 넣을 실제 근거 |
|---|---|
| 세 도시의 전량 26회·여섯 민감도 경로 | 실제 실행 완료. C07 all_epoch_audit의13개 job 재구성 및 최종 SCI 결합도 통과했고 정확한 영수증 SHA를 반영함 |
| 네 witness와 두 격자 효과 | 실제 네 군12회·최종 물리·두 격자 후기 효과와 C07의 원자료 재검증·전체 결합 판정 통과 |
| 일곱 최종 physical subject | 7/7 성분 및 전체 conjunction 통과. 고유 전일 반복 process18개를 결속하며 Coastal43200 s의 원래 prefix snapshot 부재·restart export 범위를 그대로 유지 |
| C09 frontend | 26개 통과·실패 0·skip 0의 실제 영수증 반영 완료. 전체 과학 판정과 실제 PLAN 1.3 admission을 대체하지 않음 |
| 전체 자원 census | 실제 native 판정 통과. 물리175회·중단1회·시뮬레이션 전 거부1회·최대 동시성2·활성0 및 전체 consumed 실행 membership 결속 |
| SCIENTIFIC_GATE | 실제 exit0, 13/13 gate true, 여덟 component와3636개 consumed pin. SHA f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca; scientific_q04_pass=true, full_q04_completion=false |
| aggregate adverse controls | 같은 native 전체 소비자에서 두 지정 domain 거부를 실제 확인. 31개 권위 pin·751개 execution 파일 불변, 새 물리 실행0 |
| PLAN 1.3 admission | 실제 native exit0·ACTIVE_CONTRACT_VALIDATED/1.3.0, 기존 frontend stdout·stderr byte equality. 초기 행정 cwd 실패와 recovery1 성공을 함께 보존 |
| C09 게시 | 실제 commit=remote323057b6c1c93fc5979d7f8d172efdce9f658019, tree70666bc7c4ab1e4276f6bd5190163caca7893cb2. 정확한19행 ledger 사본 보존 |
| C09 source/raw 복원 | 실제 독립 복원 통과. source current ref124개·역사적 object92개·strict fsck0·alternates없음; RAW6233files·7401356556logicalB |
| C10 게시·독립 복원·최종 정리 | 이 소스 게시 뒤 실제20번째 push와 새 C10 복원을 수행하고, 외부 preliminary seal·cleanup actions·FINAL_CLOSEOUT으로 결속 |

C09의 실제 native 과학 소비자·PLAN 1.3 admission·게시·첫 독립 복원은 완료했다. 과학·PLAN 영수증의 scientific_q04_pass=true, scientific_scope_admitted=true와 publication_and_backup_pending=true, full_q04_completion=false는 각 소비자의 원래 책임 범위를 유지한다. C10의 후속 실제 복원·종료 증거까지 외부 최종 authority가 결합했을 때만 **명시적 v2 범위의 Q04 COMPLETE**를 보고한다. v1 음성 결과, 초기 실패·부분 실행, 보호 원본과 기존 backup 의존성은 그 결론에서도 보존한다.

### 실제 C09 게시와 독립 복원

C09의 실제 commit과 확인된 remote는323057b6c1c93fc5979d7f8d172efdce9f658019, tree는70666bc7c4ab1e4276f6bd5190163caca7893cb2다. [19개 실제 push 기록]은 R01–R10/C01–C09의19행 원본 사본이며 SHA256은0fc0599a879927526eff0de53307200d4d79a133b35090699ed5849895ce603a다. 각 행의 commit=remote equality가 기록돼 있다.

C09 source는 기존의 보호된 두 canonical bundle에 새 increment를 추가한 세 layer로 새 bare repository에 실제 복원됐다. current ref124개, 정확한 역사적 object→tree 대응92개, C09 commit/tree와 strict fsck exit0을 확인했고 alternates와 복원 중 원본 repository 읽기는 없었다.[C09 source 실제 복원]

C09 RAW는 closure RAW·nodewait RAW·외부 consumed-input 사본의 세 root를 새 목적지에 실제 복원했다. manifest는7419개 path entry, regular file6233개, logical bytes7401356556이다. 압축 base의 실제 크기는2185556450 bytes다. 원본 RAW를 읽거나 symlink를 따라가며 복원 성공을 대신하지 않았다.[C09 RAW 실제 복원], [C09 RAW 실제 manifest]

| 실제 C09 증거 | SHA-256 |
|---|---|
| SOURCE_CHAIN.C09.json | a1b259e9a95fe2a63f8c4cffdbcb2fc3efb527ae2de1be84000fd21ecc14b85f |
| SOURCE_C09_RESTORE.json | ea4ae90de7e5374b4249223d51167b3488b9ec41e4a82879a87e70bcfaf1e340 |
| RAW_CHAIN.C09.json | 300cf38ef7433bec1ee95bd0e546f3ebe115639ecbaaa6da859e94272d85cb21 |
| RAW_C09_MANIFEST.json | 7145834d87a22ee8a2d0c85900750213939fc9bd4567d3677c57abbb2fe17c73 |
| RAW_C09_RESTORE.json | 5e89c82cd77c6201f802f8225ea525cf1516d19a5edb17e80ac341bfd9da74e4 |

복원 identity는 경로·유형·regular bytes/size/mode와 symlink target/size/mode다. timestamp·uid/gid·ACL·xattr·allocation/inode/hardlink topology는 포함하지 않는다. 열 개의 absolute launcher link는 원래 target 문자열을 유지하고 검증 중 따라가지 않으며, 외부 payload의 사본은 별도 root에 결속했다. 원래 base/delta locators가 필요한 이 복원을 다른 host의 완전한 실행 환경이나 경로 독립 실행으로 해석하지 않는다.[C10]

기존 source-bundle의 현재 삭제 적격 집합은0개이며 남은13개는 필요한 canonical/dictionary chain이다. 이전47개 payload·6개 alias 정리를 이번 단계에서 다시 수행했다고 세지 않는다. 네 개의 소유된 C09/C10 source/raw 검증용 복원 working copy만 후속 실제 증거와 preliminary seal 뒤 삭제/유지 판정의 후보가 된다. 현재 문서 작성 시점에는 삭제 결과를 주장하지 않는다.[C10]

### 외부 최종 판정의 비순환 결속

이 소스의 C10 commit SHA와 그 뒤의 원격 확인·C10 독립 복원·cleanup은 이 소스가 게시된 뒤에야 생긴다. 따라서 이 파일에 미리20번째 SHA를 쓰거나 미래 복원 성공을 추가하지 않는다. [C10]이 지정한 외부 authority는 /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/FINAL_CLOSEOUT.json이다. 그 실제 영수증이20개 push, C10 source/raw 복원, 정확한 과학·PLAN 권위, 원본·archive 보존과 실제 cleanup을 결속하여 full_q04_completion=true를 기록할 때만 Q04 COMPLETE를 보고한다. 최종 영수증의 SHA는 이후 전달 메시지/외부 사본에 결속하고 이 소스나 sealed RAW에 역으로 삽입하지 않는다.
