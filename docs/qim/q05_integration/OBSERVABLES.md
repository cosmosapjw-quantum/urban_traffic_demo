# Q05 통합 관측량: 정의, 보존 증명과 표시 계약

작성일: 2026-12-05 (KST). 근거 소스: `d13ad87b45d10da682575866142b4acbbc5c24dc`.
문서 범위는 Q05 통합에 필요한 R5 유도와 R7 경량 검산이다. 새 교통 법칙이나 새 렌더러를 제안하지 않는다.
직접 유도, 소스 확인, 유한 CAS 검산과 문헌의 역할을 구분한다. 신규성은 주장하지 않는다.
검산 원자료와 소스 SHA-256은 `artifacts/q05_integration_20261205/theory_check.json`에 있다.

현재 통합 목표는 기존 동적 출발 경로 선택의 native 대조쌍, 300 s 관측, 72 s MP4 sample-and-hold 재생이다.
이 문서의 초기 소스 검토에서 확인한 fixed-only stream 제한은 초기 버전의 사실이다.
이후 통합에서 기존 departure-only 경로를 연결할 수 있으며 그 실행·동치 검증은 별도 구현 evidence로 판정한다.

## 1. 표기, 단위와 실제 구현

방향 링크 \(\ell\)의 길이는 \(L_\ell>0\) m, 모의 시각은 \(t\) s다.
빈 도로에서 시작하는 unit-replica QIM-KW의 원자 계수는 정수다.
원자 하나는 해당 차량/차량-leg이며 승객 한 명이나 화물 1 kg를 뜻하지 않는다.
버스 승객, 사람-leg, 차량/차량-leg와 화물 kg 장부는 분리한다.

| 기호 | 현재 Rust 정의 | 해석 |
|---|---|---|
| \(N_\ell\) | `QimCell.queue.len()` | 주행 중과 stop-line 대기를 모두 포함한 링크 재고 |
| \(P_\ell\) | `QimCell.pending.len()` | 아직 링크에 진입하지 못한 외부 진입 대기 |
| \(E_\ell\) | `c.counters[0]` | 해당 링크 누적 진입 원자 수 |
| \(X_\ell\) | `c.counters[1]` | 해당 링크 누적 유출 원자 수 |
| `c.speed` | 기존 bulk 상태용 필드 | QIM-KW의 측정된 평균속도가 아님 |

소스 연결:

- `crates/metroflow-rust/src/v1_qim_stream.rs`: `StreamObserver::frame`은 위 네 계수, 단조 누적계수와 링크 수지를 검사한다.
- `crates/metroflow-rust/src/v1_qim_road.rs`: `QimCell` 및 비 bulk receiving 분기는 `queue`에 free-traversal 완료 전 원자도 넣는다.
- `crates/metroflow-control/src/qim_spatial.rs`: 출력 이름은 이미 `internal_speed_field_not_observed_velocity`다.
- `crates/metroflow-rust/src/v1_qim_engine.rs`: `check`, `report`는 차량·사람·화물 장부를 구분한다.

그러므로 `queue.len()`를 정체 차량 수라고 부르지 않는다.
정체/ready 재고를 별도로 관측한다면 `a.target <= t`의 실제 의미와 해당 모형의 시각 경계를 사용해야 한다.

## 2. 링크 및 도로 전체 보존 정리 — derived

**가정.** 초기 재고와 누적계수의 초기값이 일치하며, 링크 내부에서 원자 생성·소멸이 없다.
한 진입 사건은 \(N,E\)를 같은 양만큼 증가시키고 한 유출 사건은 \(N\)를 감소시키며 \(X\)를 같은 양만큼 증가시킨다.
진입 대기 \(P\)는 아직 \(N\)에 포함되지 않는다.

**정리.** 모든 허용 시각에

\[
N_\ell(t)-N_\ell(t_0)
=[E_\ell(t)-E_\ell(t_0)]-[X_\ell(t)-X_\ell(t_0)].
\]

**증명.** 진입 사건에서 \(N-E+X\)의 변화는 \(1-1+0=0\),
유출 사건에서는 \(-1-0+1=0\)이다. 내부 이동과 서비스 진행은 세 계수를 바꾸지 않는다.
사건열에 대한 귀납으로 \(N-E+X\)가 초기값을 유지하며, 이를 정리하면 결론이다.
다수 원자 사건도 동일량을 곱하면 된다. 처음부터 존재하는 재고는 초기항으로 남긴다.
빈 초기 도로 및 영 누적계수에서는 \(N_\ell=E_\ell-X_\ell\).
이 등식은 현재 stream의 실제 정수 검사와 일치한다. □

시각 \(t_j<t_{j+1}\) 사이의 정수 잔차를

\[
r_{\ell,j}=N_{\ell,j+1}-N_{\ell,j}
-(E_{\ell,j+1}-E_{\ell,j})+(X_{\ell,j+1}-X_{\ell,j})
\]

로 정의하면 정확한 수지에서 0이다. 합산하면 중간항이 소거되어

\[
\sum_{j=0}^{J-1}r_{\ell,j}
=N_{\ell,J}-N_{\ell,0}-(E_{\ell,J}-E_{\ell,0})+(X_{\ell,J}-X_{\ell,0}).
\]

따라서 구간 합치기는 총 수지를 보존한다. 최종 잔차만 검사하면 구간 오차 상쇄를 놓칠 수 있으므로,
최대 절대 구간 잔차도 함께 기록한다. 일반 재시작에서는 초기 재고를 0으로 가정하지 않는다.

도로 전체 합에서 내부 링크 간 전달은 유출/진입 항끼리 상쇄된다.
현재 `QimEngine::check`의 별도 불변량은

\[
V_{\rm offered}=V_{\rm exited}+\sum_\ell N_\ell+\sum_\ell P_\ell
\]

이다. 링크 \(X_\ell\)의 합은 최종 도착 차량 수가 아니다.
동일 차량의 여러 링크 통과가 반복 계수되기 때문이다.

**계산형.** 정수 계수의 checked subtraction/addition으로 잔차를 계산한다.
부호 있는 잔차가 필요하면 충분히 넓은 signed 정수형을 사용한다.
0을 기대하는 정수 보존 검사에 임의 float tolerance를 도입하지 않는다.

## 3. 밀도와 구간 유량 — definition / derived

방향 링크 전체 차로를 합한 길이당 원자 밀도는

\[
\rho_\ell(t)=N_\ell(t)/L_\ell\quad[\mathrm{atoms/m}],
\qquad
\rho_{\ell,\mathrm{km}}=1000N_\ell/L_\ell .
\]

`density_atoms_per_km`와 `density_scope=directed_link_all_lanes`로 표시할 수 있다.
이는 차량 footprint로 가중한 점유율이나 차로당 밀도가 아니다.
차로당 값에는 실제 차로 수의 별도 결속이 필요하다. 혼합 차종에서 원자 수는 PCE도 아니다.

구간 \([t_j,t_{j+1}]\)의 출구 유량은

\[
\bar q_{\ell,j}^{\rm out}
=\frac{X_\ell(t_{j+1})-X_\ell(t_j)}{t_{j+1}-t_j}
\quad[\mathrm{atoms/s}].
\]

입구도 동일하다. 시간당 값은 3600을 곱한다.
정수 numerator, interval_start_s, interval_end_s를 함께 저장한다.
이 값은 시간 구간 평균이며 순간 유량이 아니다. 이전 계수가 없는 첫 프레임은 null이다.
fresh 영 초기조건이 manifest로 확인되었을 때만 \(t=0\)의 영 계수에 연결한다.

네 계수의 검증·관측량 계산은 링크당 상수 연산, \(N\)개 링크와 \(F\)개 프레임에 대해 \(O(NF)\)다.
이전/현재 링크 상태를 유지하면 추가 상태는 \(O(N)\)이고 전체 프레임 기록을 메모리에 보유할 필요가 없다.
이는 연산량 설명이며 실측 병렬/SIMD 속도향상 주장이 아니다.

## 4. 평균속도와 미관측 값

현재 네 계수에는 개별 원자의 이동거리나 체류시간 적분이 없다.
\((\Delta X/\Delta t)/(N(t)/L)\)를 순간 평균속도라고 부르면 공간·시간 평균 영역을 혼합한다.

**제한된 데이터 투영 반례.** 길이 1000 m 링크 안의 원자 한 개가 위치 100 m에서 시작한다.
1 s 동안 정지하는 경우와 10 m 이동하는 경우는 둘 다
\(N=1,\Delta E=\Delta X=0\)을 주지만 평균속도는 0과 10 m/s다.
그러므로 이 네 계수라는 데이터 자체는 속도 측정값을 제공하지 않는다.
이는 동일한 고정 QIM 법칙 및 전체 상태에서 복원이 불가능하다는 strong no-go가 아니다.

같은 공간–시간 영역 \(A\)에 대한 이동거리 \(d_i\), 체류시간 \(\tau_i\)를 실제로 측정한다면

\[
q_A=\frac{\sum_i d_i}{|A|},\qquad
k_A=\frac{\sum_i\tau_i}{|A|},\qquad
v_A=\frac{\sum_i d_i}{\sum_i\tau_i}
\]

처럼 일관된 영역에 정의할 수 있다. 마지막 분모가 0이면 속도는 미정이다.
이 항등적 정의를 현재 관측에 없는 값의 추정 근거로 사용하지 않는다.

권장 JSON 표현:

```json
{
  "mean_speed_m_s": null,
  "mean_speed_status": "not_observed",
  "mean_speed_reason": "Link stocks and boundary counts do not include matched distance/time observations."
}
```

null, 0, 미실행, 실패를 구분한다. 0은 실제 관측된 영 값에만 사용한다.

## 5. 유한정보와 실제 통행시간

기존 `v1_qim_route.rs`의 reactive routing을 재사용한다.
refresh 시각 \(t_k\)의 저장 비용은 코드상

\[
\widehat c_\ell(t_k)=f_\ell+
\max\{o_\ell(t_k),d_{\ell,q}(t_k),w_{\ell,\rm head}(t_k),b_\ell(t_k)\},
\]

여기서 \(f\)는 manifest free-route cost, \(r\)는 ready 원자 수,
\(\mu\)는 머리 원자 movement의 discharge rate,
\(d_q=r/\mu\)는 \(\mu>0\)일 때의 queue 항이다.
코드는 \(\mu=0\)이면 \(d_q=0\)으로 두고 head-wait/announced-closure 항을 적용한다.
이 구현 분기를 숨긴 채 \(r/0\)을 정의하지 않는다.
관측 지연 \(o\)는 완료 샘플이 있으면 이전 값과 해당 샘플 평균을 각각 1/2 가중한다.
샘플 없이 ready queue가 있으면 유지하고, 둘 다 없으면 절반으로 감소시킨다.

default refresh는 60 s다. 갱신 사이에는 저장 비용을 사용한다.
출발 전환에는 expected delay 및 gain threshold가 있으며

\[
\mathrm{gain}\ge\max\{\mathrm{rel\_gain}\,C_{\rm current},\mathrm{abs\_gain}\}.
\]

default는 relative 0.15, absolute 60 s다. 경로는 합법 turn chain과 차량 footprint 적합성을 만족해야 한다.
이 선택은 반응적 유한정보 규칙이며 dynamic user equilibrium을 계산했다는 뜻이 아니다.

초기 소스의 `route_report`는 집계 counter/rate를, `trip_table_csv`는 원/최종 tag와 free cost 및 실현 시각을 기록한다.
의사결정 당시 후보와 perceived costs를 과거 집계 파일로 사후 복원했다고 주장하지 않는다.
현재 Q05 통합은 실제 departure-only 결정 지점의 제한된 diagnostic probe를 추가할 수 있다.
probe는 다음을 구분한다.

- decision_time_s와 information_time_s, information_age_s.
- 원/후보 경로와 운전자가 실제 사용한 perceived costs.
- threshold, 선택 결과와 실제 reroute count.
- 해당 차량이 완료한 뒤 결속하는 realized offer-to-exit time.
- 동시 현재상태 estimator를 별도로 계산했으면 reference_estimate라고 명시.
- 미래 실제 통행시간은 결정 당시 known information이 아니다.

완료된 matched cohort의 예측오차를 보고할 때 unfinished와 unobserved 건수를 같이 둔다.
미완료 trip의 realized value는 null과 명확한 사유를 갖는다.
기존 anchors physical routing은 active departure-only에서 시각 경계를 소유한다.
새 observer는 이 동역학을 변경하지 않아야 하며, 실제 동일-input state comparison으로 확인한다.

## 6. 실제 프레임과 영상 재생

이번 목표는 실제 300 s 관측과 72 s MP4 sample-and-hold 재생이다.
24 h를 72 s로 압축하면 전체 시각 배속은 1200배이고,
300 s 물리 샘플 하나는 0.25 s 영상 시간을 차지한다.
첫/끝 프레임 처리 및 실제 frame count는 최종 manifest의 값으로 확정한다.
영상 fps를 늘려도 300 s 물리 해상도가 증가하지 않는다.

모의 시각, 배속, 관측 간격, 밀도 또는 유량의 단위를 화면에 표시한다.
색과 계수는 기록된 sample 사이에 유지한다. 보간을 추가한다면 표시 보간임을 별도 선언해야 한다.
개별 차량 위치를 원자 재고로부터 꾸며내지 않는다.
300 s보다 짧은 파동의 전파나 정체해소 시각은 해당 관측만으로 해상되지 않는다.

## 7. R7 검산과 외부 근거

Wolfram Language에서 임의 기호 \(e_i,x_i\)의 구간 수지·telescoping 전개를
\(J=1,\ldots,32\)에 대해 정확 대수로 확인했다.

```text
finite_cases -> 32
all_link_balances_zero -> True
all_telescope_zero -> True
```

정확 실행 code와 원문 결과는 theory_check.json에 보존한다.
유한 CAS 검산은 2절 사건 귀납 증명을 대체하지 않으며 native 실행 성공을 뜻하지 않는다.
Wolfram context의 traffic query에는 유효 결과가 없었고 이를 근거로 사용하지 않았다.

문헌을 외부의 신규 정리로 도입하지 않고 기존 관측/보존 맥락만 확인했다.

1. C. F. Daganzo, The cell transmission model: A dynamic representation of highway traffic consistent with the hydrodynamic theory,
   Transportation Research B 28 (1994), 269–287. DOI 10.1016/0191-2615(94)90002-7.
   Publisher abstract: https://www.sciencedirect.com/science/article/abs/pii/0191261594900027
   차분식의 hydrodynamic 대응 및 queue 형성·전파·소멸을 서술한다.
2. C. F. Daganzo, The Lagged Cell-Transmission Model.
   Author-hosted source: http://faculty.ce.berkeley.edu/daganzo/Publications/ISTTT_PA.PDF
   링크/셀 재고와 경계 통과량에 의한 보존 갱신을 설명한다.
3. D. Ni and J. D. Leonard, Direct Methods of Determining Traffic Stream Characteristics by Definition,
   TRB 85th Annual Meeting (2006).
   Author bibliography: https://people.umass.edu/ndh/Publication.html
   SciSpace record: https://scispace.com/papers/direct-methods-of-determining-traffic-stream-characteristics-3a67p6jeqv
   Exa의 cached abstract와 bibliography로 서지를 확인했으나
   https://works.bepress.com/daiheng_ni/26/download 의 live fetch는 2025-04 서비스 종료 페이지로 이동했다.
   이를 full-text 검증이라고 기록하지 않는다. 이 논문은 위 보존 증명의 전제가 아니다.

## 판정과 구현 인계

보존 정리: stated assumptions 아래 derived.
32개 기호식: symbolic finite check 완료.
초기 Rust 관측 의미: read-only source inspection으로 확인.
신규 departure-only 통합, 실제 영상·수치 해상도·route probe: 해당 구현/실행 evidence가 담당한다.
수지·관측 정의에 열린 보조정리는 없다. whole-model convergence, 외부 도시 calibration,
Braess paradox의 실제 발생, release 승인 및 새 renderer는 이 문서가 판정하지 않는다.

최소 수정은 정확한 label, 실제 route probe 또는 null 사유, 물리시간과 영상시간의 분리다.
기존 Rust backend/Python presentation 경계와 사람·차량·화물 장부를 보존한다.
