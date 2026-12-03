# Q03 단독 연구 루프 결과 — 2026-12-03

## 판정

R1–R10 및 C1–C10을 실제 유도·구현·실행으로 완료하고 각 단계 끝에 commit/push했다. 확정된 이론·코딩 감사를 연결한 전체 Rust 판정기 `metroflow plan validate`가 exit0으로 PLAN1.2.0을 검증했다. Q03은 **VERIFIED_SCOPED**다. Q01/Q02의 기존 상태, Q04/Q05 PLANNED, release_accepted=false 및 역사적 실패를 유지한다.

원래 PLAN의 Q03은 READY였고 별도 Boolean 진입 gate는 없었다. 이번 R01에서 먼저 고정한 기준은 같은 실제 전일 관측을 사용하는 mode/destination/time 갱신, 고정 물리 조건 및 연속 work-capacity 보존, 여러 실제 후속 하루, 최종 후보에 대한 원래 수치·재현성·자원 검증이다. 이를 사후에 바꾸지 않고 모두 실행했다.

## 실제 시뮬레이션

| 도시 | 최초 완료/요청 | 세 번째 적응 하루 완료/요청 | 최초→마지막 미도달 | 최종 입력 3회 반복 | refinement | 새 프로세스 재시작 |
|---|---:|---:|---:|---:|---:|---:|
| River |52887/60000|58999/60000|7113→1001|3/3|PASS,28800s|PASS|
| Coastal |48285/50000|49634/50001|1715→367|3/3|PASS,43200s|PASS|
| Valley |54726/59999|59131/60001|5273→870|3/3|PASS,28800s|PASS|

모든 도시는 모집단100000으로 고정했다. 하루 목적별 연속 외출 수요는60000/50000/60000이고, 정수화 요청은 기존±1명 범위에 있다. 마지막 세 도시 모두 unfinished/stranded/unsupported는0이다. 완료 개선은 이번 유한 궤적의 관측 결과다.

실행: 적응86400s9회, 최종 후보86400s9회,10/5/2.5s refinement9회,28800s 저장→86400s 새 프로세스 resume3쌍. 본 캠페인의90개 child process는 모두 exit0이고, 최대 외부 wall104.863437707s, 최대RSS3385819136bytes로7200s/8GiB 한도 안이다. 총 관측 실행시간1245.96s. 최대 평균 차이는 River0.1146494s,Coastal0.0265459s,Valley0.3474679s; 모두 기존 max(1s, finer mean의2%) 이내다. 최대 누적 완료곡선 차이는 전체 차량 demand 대비 각각0.0001307043,0.0001048493,0.0001287817로 기존0.02 이내다.

## 정리와 수치 확인

완전한 가정·증명은 R05.md에 있다. 행 r의 고정 질량 a_r, 정규화된 목적지 q_r, mode s, 시간 밀도 f_g를 사용해 P(r,d,m,t)=(a_r/A)q_r(d)s(m)f_g(t), A=Σa_r를 정의했다.

1. 유한 관측 지지집합의 entropy tilt를 α=1/2로 완화하면 정규화와 양의 지지집합이 보존되고 관측되지 않은 성분은 그대로다. frozen measured cost의 감소는 Cov(c,exp(-c/θ))≤0에서 따른다. θ=7200s는 미보정 모형 parameter다.
2. 같은 완료된 전일의 비용을 쓰는 세 독립 factor 작용은 순서에 무관하게 같은 product measure를 낸다. 각 a_r와 짝지어진 return person mass를 보존하며, vehicle mass는 mode 변화에 따라 변할 수 있다. 이것은 유한 단계 admissibility이고 평형 수렴 정리가 아니다.
3. 이전/신규 sparse destination union과 공통 시간 endpoint partition을 쓰면 product TV를 정확히 계산할 수 있다. 바뀌지 않은 목적지들의 공통 stock 비율은 하나의 complement 항으로 합쳐진다. 조밀한 joint tensor가 필요하지 않으며, stock index 이후 산술 O((K+R)MB), 추가 저장 O(K+R+GB)다. 정렬 map 비용과 stock indexing은 별도다.
4. X=B+E>0, B_ij=a_i s_j/S, D≤S에서 용량 초과 T를 제거하고 slack에 채우면 row mass와 양의 baseline을 보존하면서 column cap을 만족한다. 모든 feasible 보정은 L1≥2T이고 이 구성이2T를 달성한다. 이 기존 보정 정리를 재사용했다.
5. 동시 제안 Q 뒤에 work-cap 보정을 적용한 Z는 **TV(Z,Q)=T/A**를 만족한다. 따라서 TV(Z,P)≤min(1,TV(Q,P)+T/A), 고정 L∈[l,u]에 대해 |E_ZL−E_PL|≤(u−l)TV(Z,P)다. 이를 실제 Rust 증명서와 연결한 것이 이번 합성 결과다.

전 지지집합·유한 비용·가산 비용일 때의 full Gibbs 최적성과, 관측 일부를 고정하는 update는 구별했다. 각 factor proxy가 감소해도 전체 결합 비용이 증가하는 정확한 반례를 구성했다: old13K/25, new673K/1225, 증가36K/1225. Fraction 및 Wolfram 계산으로 확인했다. 따라서 비선형 실제 교통 비용의 단조 감소를 진입조건의 증명으로 잘못 사용하지 않는다.

100개 작은 유리수 상태의 capacity/최소L1/TV 검산과27개 실제 product의 독립 조밀한 long-double 적분을 실행했다. 실제 TV 최대 차이는2.2062836583722211792e-16이고 사전에 정한5e-12 기준을 통과했다. long-double significand는64bits다. 이 유한 검산과 해석적 증명을 서로 구별한다.

## 구현·최적화·감사

새 Q03 계산·준비·인과 실행제어·계측·수용·증거 판정은 Rust다. Python frontend 체제를 유지하며 추가 Python 파일은 독립 oracle/audit 용도다. 새 joint 명령은 기존 세 kernel을 하나의 공통 전일에 적용하고 한 번 reseal한다. 새 supplied-input acceptance는 최종 적응 입력을 기존 수용 함수에 그대로 전달한다.

첫 갱신의 TV 항은 River3395472→340686,Coastal1836954→299076,Valley612144→197160으로 줄었다. 희소한 계산식을 실제 실행비용으로 연결했으며 simulator 전체 speedup 배수는 주장하지 않는다. 기존 destination Rayon/AVX 경로를 joint에서 재사용했고, 명시적인1worker/scalar 대4worker/AVX3도시 비교에서9파일 쌍과 canonical9쌍이 byte-identical이다. 기본 실행은 검증된1thread다.

Release updater15/15, 최종 control29/29 테스트와 build가 통과했다. 독립 검토자는 별도로 updater15, 기존 control23, 새 gate 관련6개 테스트,6개 부정 CLI 입력,3도시 전체 raw-file audit를 수행했다. 전체 workspace 테스트는 NOT_RUN이다. 원래 library warning126개는 이번 변경의 해결 범위에 포함하지 않았다.

이론 루프 종료 감사는 누락된 full-support Gibbs 가정을 지적했다. **수정1회**로 정리 범위를 바로잡고 누락된 column-cap assert 및 Wolfram 입력 기록을 고친 뒤, corrected statement에 대해 proved as written 판정을 받았다. 코딩 종료 감사는 **PASS_SCOPED, open_blockers0, 추가 수정0회**다. 최대5회 예산에서 필요한 수정만 사용했다. 감사 원문은 THEORY_AUDIT.md와 CODING_AUDIT.md다.

## 근거·재현·남은 범위

- 정본: ../PLAN.json 및 ../RESEARCH_SSOT_KO.md; Q03_GATE.json의 실제 파일 hash를 Rust가 검사한다.
- 실행·검산·자원: artifacts/qim_q03_closure_20261203의 C08_campaign.json,C08_metrics.json,C08_resources.json,C08_dense_product_oracle.json.
- 입력·소스 연결: input_provenance.tsv,C07_manifest_bindings.json,source_inventory.json.
- 전체 native gate 실제 결과: C10_plan_validation.json. 역사적 FAILED가 남아 있는 것은 새로운 Q03 실패가 아니라 보존된 최초 판정이다.
- 단계별 push: stage_push_receipts.tsv. 모든20단계 local/remote HEAD 일치를 확인했다.
- 재실행·backup/restore 명령 및 원자료 절대경로: C10.md.

미해결 범위는 선호 calibration, 전역 비선형 비용 감소·평형 수렴, 개인별 정수 직업배정, 성장 및 장기 LUTI, 대화형 제품 통합이다. 이번 결과는 실제 유한 Q03 피드백 경로의 진입조건 통과이며, 이 범위를 넘는 완료 판정은 하지 않는다.
