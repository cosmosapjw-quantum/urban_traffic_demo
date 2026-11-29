# MetroFlow AKM 2.0.0 연구 정본 및 유한 연구계획
2026-11-29 | Active Kinetic Mesoscopy, second scientific epoch

## 0. 권위와 종료 경계
사용자의 새 연구 요청에 따라 이 문서가 이후 과학연구 방향·순서·판정의 정본이다. 기존 docs/akm/RESEARCH_SSOT_KO.md v1.0.0과 D13 terminal 결과는 변경하지 않고 역사적 연구 증거로 보존한다. 기존 docs/v1/PLAN.json v1.1.55는 제품 수용·릴리스의 유일한 정본이다. V03 8GiB/7200s, 원본 100k·3도시×3회24h/3회 refinement, 물리·재현성 기준을 변경하지 않는다. 새 연구의 성공은 제품 수용과 분리한다. 현재 V1 19/21 scoped, 5/21 accepted, 24h0/9, refinement0/3, V03 BLOCKED (기존 기록). 새 원본 도시는 실행하지 않았다. main merge/full CI/release는 별도 사용자 승인.

## 1. North Star: 원래 일곱 관찰의 회복
최초 0492364 PRD/traffic/routing, 6524500 constitution, 2026-10-24의 AXIOMATIC_FOUNDATIONS_KO.md v0.1 원문을 복구하였다. Library source identities와 Git history는 artifacts/akm2_gap_clock_20261129/R01_*에 있다. A1 연속 (s,v) 및 물리 경계, A2 유형·목적·행동, A3 공간·시간상 유한한 정보, A4 분포와 모멘트, A5 gap/leader/pair 상관, A6 환경의 기계적·행동적·가치 함수 구분, A7 상하향 인과 결합이 연구의 근본 조건이다. p'=alpha(1-p)-nu*p 및 density-square hazard는 선택한 조건부 폐쇄식이며 공리 자체가 아니다. 원문 자료에 근거한 초기 연구: 자기구동 차량의 미시 생성법칙 → 양의 kinetic 분포와 관측 → 같은 생성법칙의 조건부 first-passage time → 지연 정보 하의 legal routing → 접근성 및 지연 개발 → 미래 수요/환경. 100k급 집계 구현은 목표의 일부이며 개별 차량 위치 전수 적분은 production 기본 해법이 아니다.

Q1: 유한 반응·gap/leader 상관이 정상 flux와 비평형 응답·혼잡을 어떻게 결정하는가?
Q2: 어떤 속도/출발/순서 표지를 보존해야 유한 공급·저장·도달시간이 재현되는가?
Q3: 실제 completed passage와 유한 정보가 경로 선택 및 인프라 개입을 어떻게 바꾸는가?
Q4: 접근성–활동–입지–미래 수요의 지연 feedback은 어떤 물리적 조건에서 성립하는가?
Q5: 위 모형을 합법적 다차종 네트워크·100k·24h로 확장할 때 정확도/비용/미지원 수요가 어떻게 바뀌는가?
비목표: 모든 물리 현상의 무조건적 안전성/보정/해석, 무근거 MIPS나 운동량 보존, 새로운 파일·commit·tick 수를 성과로 간주, 릴리스 통과를 위한 수요 삭제·한계 완화·mode 몰래 대체, GPU/RL/UI 미관 우선.

## 2. 적대감사 결론: blocker의 범위가 곧 연구의 범위는 아니다
| 발견 | 무엇을 막는가 | 금지할 확대해석 및 우회 |
|---|---|---|
| V03 resource/record/event/history/guard | 해당 solver의 원본 수용 및 계산 확장 | 이론/국소/다른 closure 탐색을 막지 않는다. exact lineage는 bounded reference로, old checkpoint 보존 |
| D05 A moment cone 실패, refinement 차이 | 해당 수치 run과 whole-network 정확도 | kinetic generator의 positivity 정리를 부정하지 않는다. positive quadrature/marked transport를 별도 비교 |
| D05 B receiving peak gap | projected queue 해당 물리 진단 | 다른 누적 경계 표현이나 정확한 wave supply 가능성을 배제하지 않는다 |
| D09 D sealed-cohort 7s bias | arbitrary-arrival free-flow consistency | 모든 mesoscopy no-go 아님. independent characteristic/cumulative measure로 우회 |
| D09 fixed service owner shortage | 원본 전체 수요의 서비스 가능성 | 원본 registry에서 47884.03508925/120000 person trips 미완료 하계. 24 single-run buses×40=960 vs30000 intents. 일반 교통 물리와 별개. 다른 수요/서비스 시나리오는 별도 identity, 원본 acceptance credit 없음 |
| D09 actual26310s | 당시 assistant-chosen session slice 종료 | resource failure/7200s 불가능성 증거가 아니다 |
| D11 NO_CANDIDATE 및 D13 | AKM v1 A/B/D 승격 종료 | 새 epoch 명시 승인으로 새 과학 가설 구성. old decision 그대로 유지 |
2026-11-16~29 first-parent 제목 집계 611개 중 V03 261개; 제목만으로 연구시간/가치/실제 목적을 정량 판정할 수 없다. 반복된 표현 연구가 실제 parity/복구/공유·한정 물리 결과를 낸 점을 인정한다. 문제는 exact frontier를 과학 목표 자체로 승격시키는 scheduler였다. 이 문서는 blocker를 claim-scoped로 제한하되 실제 도시 실행/서비스를 버리지 않는다.

## 3. 수학적 모델 및 분기
상세 유도와 R01–R10, 문헌/재사용/반례는 THEORY_R01_R10_KO.md.
P1 positive gap/leader/velocity/mark quadrature: velocity/mark flux를 보존하는 conditional generator 및 pair closure; 기존 gap_viability/KCMB의 연속 특성, D13 mark 반례 재사용.
P2 GCM shared dynamic characteristic clock (현재 구현된 첫 lab): gap shape eta, occupancy phi=N/K, g=ell(1-phi)/phi, two-point h=g(1±eta). nu=nu_bg+beta phi^2(1+x^2)/(1-x^2)^2, x=(1-phi)eta; eta=0은 원래 제곱밀도 hazard. Gap law는 authored conditional distribution, 자체 동역학 미해결. 기존 Mobility::advance로 frozen finite response 및 integral clock xi=integral Uu dt. 각 entry cohort due=xi(entry)+L; 유한 공급/저장 및 marked FIFO prefix에서 실현 flow. Birth timestamp/route를 보존. 공통 속도 field는 conditional mean closure, 개별 first-passage·속도 상관·node 간 개별 연속가속을 보장하지 않음. Whole-link storage는 공간 shock/finite backward wave를 해상하지 않는다.
P3 cumulative rank/marked boundary transport: 기존 suffix/rank/owner/finite storage를 재사용하되 physical count flux와 arrival/age observables 및 backward supply를 구분한다. LTM-like candidate requires matched FD/wave assumptions.
P4 Mori–Zwanzig-style finite memory는 탐색 기록에 보존하되 이번 epoch의 별도 solver로 자동 활성화하지 않는다.
P5 service feasibility는 물리 transport와 독립 lane. 원본 fixed registry, 가능한 service time/OD/mode compatibility, capacity-cut lower bound; 신규 서비스 공급/활동 law는 명시적 별도 연구 scenario. 질량 보존·미지원 수요 명시.
현재 P2는 exploratory, production default는 이전 exact native. P1/P3의 물리적 대안 가치가 남아 있다. 최대 세 transport 후보(P1/P2/P3); 새 family 추가는 연구 epoch를 명시적으로 재정의할 때만. P5는 transport 후보 개수에 넣지 않는다.

## 4. 현재 실제 증거 및 남은 취약점
새 Rust module crates/metroflow-headless/src/gap_clock.rs, CLI metroflow-gcm-lab, Python frontend read_gcm_lab. 이전 active_kinetic::Mobility::advance 및 kinetics::Kinetics::passage 실제 재사용. native science, Python only display/serialization or explicitly independent oracle. 이전 solver/checkpoint와 동일 model identity로 간주하지 않는다.
- R07 exact rational gap 272 cases; C03 independent RK4 108 frozen rate/duration cases. At phi=.5, eta0/.8 nu=.2/.328798 s^-1, equilibrium u=.666667/.548849. Equal-gap limit and positive gap correction derived and tested.
- C07/C08 local harmonic response 24 runs: eta0/.8, omega .05/.2/1, amp1e-4/.2, 512/1024 steps per period, 16 cycles. Fine linear max relative error1.57646e-6. Finite amplitude .2, omega=.2 loop area .0615975→.0341479 for eta0→.8. Smaller loop area despite lower stationary mobility; not thermodynamic entropy production or self-organized oscillation.
- Native free-flow independent pulse readiness 10/13s at h1/.5/.25, old sealed continuum counterexample 10/20. New dynamic clock is not arbitrary heterogeneous speed first passage; exact existing Kinetics yields mean 40/3s for 5/15m/s at100m vs inverse mean10s.
- Synthetic single-class 3-link two-path merge with 300veh release/incident120–200s and actual finite storage. 32 h/eta/mode/policy arms; initial31/32, one binary64 sub-ULP split blocked (C07 retained). C08 underfill fix leaves quota unused, no mass pruning, 6.50521e-19 veh total deferred quota in that arm. 32/32 now horizon900, all 300veh completed within numerical tolerance. Max mass residual2.84217e-12veh, birth2.54659e-10veh*s, quota excess4.44089e-16veh. At h=.25 fixed route Dynamic eta0/.8 mean123.404948/130.914510s, FrozenEntry115.652385/123.825490s. Difference is model-sensitive physics, not validation against real world. Finest adjacent Dynamic mean gaps .3615–.6483%, matched sampled cumulative completion gaps .1667–.2641% demand. Frozen mean gaps1.4048–1.9494%, completion gaps .9417–1.2%. Only time-grid ladder, not spatial/gap/velocity convergence theorem.
- Adaptive source choice observes completed trip ages with lag40s and cadence20s; initial static prior may change source shares, no finite spatial radius, no moving-cohort reroute, no original network integration. Adaptive vs fixed means differ and small; no Braess/welfare claim. Overload actual1200 release,556.45 completed,579.95 pending,63.6 active; no hidden deletion. Current support/work scans live rows and completion history; bounded fixture, not claim of 100k scaling. Peak rows up to2218 in fine standard cases; global bound not proved. Arrival marks preserve birth first moment, not velocity-birth joint.
- C06 same-identity JSON in-memory checkpoint at180 to900: numerical ledger continuation, not byte-identical serialized state or durable full-city replay. Final CLI receipt repeated byte-identical from fresh execution. 31 prior successful matrix cases unchanged after surgical numerical repair (excluding added metrics). Independent 1485 sampled ledger checks; not independent generation of network trajectories or every per-tick state.
- Original PLAN/AKM1 bytes preserved, exact V03 untouched. Headless regression40 and Python14 scoped tests, no full CI/main merge. Native subagent unavailable. RED/GREEN recorded for gap law, sub-ULP allocation and presentation; remaining tests-after not labelled TDD. Actual raw logs and evidence authoritative.
Evidence: artifacts/akm2_gap_clock_20261129/C09_lab.json (Rust summary and raw), C09_independent.json, C07_lab.json negative, C08_repair.md, C09_headless.log, C09_front_green.log; docs/akm2/THEORY_R01_R10_KO.md.

## 5. Anti-drift & anti-local-minima watchdog (한 번의 짧은 기록)
AD1 purpose: each research unit states original Q and A1–A7 relation, one physical observable/derived claim and discriminating experiment or proof. Explicitly distinguish a product, a scientific model, and a data structure. If only record reduction/tick/commit count, classify reference engineering, not physics progress.
AD2 semantics: freeze model, units, geometry/demand/seed and observable population/time/closure before comparison. Preserve all persons/veh/cargo and source/active/pending/completed obligations, legal topology, nonanticipative information, finite physical storage/supply, valid restart identity. Distinguish actual individual vs mean, mark/owner vs aggregate, byte identity vs semantic/physical equivalence. Failure of one closure does not rule out all.
ALM1 science lane is default; old exact V03 reference/guard optimization may take at most 15% of epoch work time in principle unless explicitly requested or justified by a concrete discriminator. Record actual elapsed scope when available; do not invent fraction when not measured, do not add a timing gate. Prefer direct scientific experiment/derivation over audit packaging. One bounded old reference run only if it resolves named uncertainty.
ALM2 same failed operation: at most one diagnostic retry; no blind loop. At most two differentiated attempts per future scientific node, each with explicit mechanism and finite matrix. An actual new theorem/physical result/repair that fixes the diagnosed defect is progress, not equivalent retry. When exhausted, STOPPED with evidence and a positive next action; independent lanes remain eligible. Never reset attempts by relabeling failure, raising cap, changing demand, or moving to the next tick. No backwards edges. If the first attempt gives a decisive negative or sufficient scoped answer, close early.
ALM3 review bound: one primary verification plus at most one risk-justified independent check, no recursively auditing reports. When two process-only cycles produce no science/implementation, stop meta work, preserve and return to shortest executable research unit. No mandatory R/C loop just to fill a quota.
Record once per node: original question, exact blocker scope (what it blocks/doesn't block), positive physical output and units, negative findings, code/receipt identity, next bounded action. Distinguish model/numerical/implementation/resource/environment/service-supply; mark nonblocking hardening as backlog. Maintain claim admission separate from exploration permission: uncertainty can remain in exploratory result, not in acceptance. This watchdog is not a new DAG node or extra release gate.

## 6. Finite DAG and continuation rules
DAG JSON below is the only machine-readable scientific scheduling authority of AKM2. Generated DAG.dot/mmd are views. One ready node default; two independent nodes with disjoint mutable files if helpful. G04/G05/G06/G07 are independent scientific routes. A service failure cannot block local kinetic research. G08 selects at most one integration candidate or none, with physical/observable evidence, no runtime-only ranking. G09 requires an explicit selected identity in G08; if none, mark G09 STOPPED and G10 BLOCKED_TERMINAL, no automatic new candidate. G09 can use clearly authored alternative service scenario while preserving original unmet ledger; cannot certify original city acceptance. G10 scale and holdout is research only, not 3x3 release. G11 terminal synthesis consumes terminal prerequisites, no automatic research restart. The V1 PLAN stays separate; no release campaign launched by this DAG.
At most 20 attempts in current finite epoch. Terminated nodes stay terminal. Scoped status is not global validation. For STOPPED or BLOCKED_TERMINAL retain evidence even if predecessor did not pass. If a current prerequisite makes a descendant impossible, close it with reason and proceed to terminal decision, don't create new gate.

<!-- AKM2_DAG_BEGIN -->
```json
{
  "plan_id": "METROFLOW-AKM2",
  "version": "2.0.0",
  "baseline": "c98f29078bc19611b43eeda03fdeddf0508042eb",
  "release_authority": "docs/v1/PLAN.json",
  "maximum_candidates": 3,
  "maximum_work_in_progress": 2,
  "max_reference_work_fraction": 0.15,
  "maximum_total_attempts": 20,
  "nodes": [
    {
      "id": "G00",
      "name": "원동기·blocker 재정초",
      "requires": [],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "history",
      "attempts_used": 1,
      "max_attempts": 1,
      "deliverable": "원문 A1–A7 및 Git 계보 복구, blocker scope 감사",
      "claim_gate": "정본/제품 수용 분리, old negatives 보존",
      "evidence": "artifacts/akm2_gap_clock_20261129/R01_library_sources.md"
    },
    {
      "id": "G01",
      "name": "Gap-conditioned local kinetic response",
      "requires": [
        "G00"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "kinetic",
      "attempts_used": 1,
      "max_attempts": 1,
      "deliverable": "등간격 극한, gap hazard 및 강제 비평형 응답",
      "claim_gate": "정확 산술/국소 응답; 경험적 보정 미주장",
      "evidence": "artifacts/akm2_gap_clock_20261129/C09_lab.json"
    },
    {
      "id": "G02",
      "name": "Dynamic marked characteristic transport",
      "requires": [
        "G00",
        "G01"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "transport",
      "attempts_used": 1,
      "max_attempts": 1,
      "deliverable": "두 pulse, finite storage, marked split, 32-case lab",
      "claim_gate": "동일 입력 자유류 및 보존; 미해결 속도 상관 명시",
      "evidence": "artifacts/akm2_gap_clock_20261129/C09_lab.json"
    },
    {
      "id": "G03",
      "name": "인과적 source policy와 연구 frontend",
      "requires": [
        "G02"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "policy",
      "attempts_used": 1,
      "max_attempts": 1,
      "deliverable": "실제 완료 관측의 40s lag, fixed/adaptive paired comparison",
      "claim_gate": "미래정보 불사용 및 원본 도시와 구별",
      "evidence": "artifacts/akm2_gap_clock_20261129/C09_independent.json"
    },
    {
      "id": "G04",
      "name": "동역학적 gap/leader correlation",
      "requires": [
        "G01"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "kinetic",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "기존 gap_viability 및 conditional distribution을 이용해 적어도 두 gap dynamics 가설, 동일 f1 다른 G 및 비균질 perturbation 판별",
      "claim_gate": "양성/단위/제동범위, local response와 nonlocal wave 관측; 불안정/안전 과대해석 금지",
      "evidence": "artifacts/akm2_g04_pair_dynamics_20261129/C08_lab.json",
      "last_attempt_result": "ORDERED_PAIR_REFERENCE_AND_ANNEALED_DISCRIMINATED",
      "scope": "finite source-free ring; exact gap/covariance identities, conditional invariant cone, finite Fourier spectrum, 52 Rust cases; not production or full-network closure",
      "next_action": "G05 independently: preserve velocity/birth/ordering; use G04 correlation witness as design guidance, not new dependency."
    },
    {
      "id": "G05",
      "name": "Velocity/birth/순서 보존 수송",
      "requires": [
        "G02"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "transport",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "P1 양의 joint quadrature 또는 P3 marked cumulative 비교, D13 witness와 자유류/혼잡 곡선, complexity ladder",
      "claim_gate": "같은 source/geometry에서 birth/age/first-passage, finite backward supply 및 class footprints; no mass prune",
      "evidence": "artifacts/akm2_g05_certified_transport_20261129/C08_summary.json",
      "last_attempt_result": "MARKED_CREDIT_TRANSPORT_AND_EXACT_CERTIFIED_BACKEND_VERIFIED_SCOPED",
      "scope": "finite positive velocity/birth/class/route measure, delayed footprint-credit supply, 96 matched discrete cases; no full GCM, pair closure, LWR equivalence or release",
      "next_action": "G06 and G07 independently; G08 candidate comparison now eligible after G04/G05 terminal. No performance-only promotion."
    },
    {
      "id": "G06",
      "name": "독립 서비스·활동 가능성",
      "requires": [
        "G00"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "service",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "원본 owner registry와 capacity bound, 저비용 feasibility certificate; 명시적 별도 authored multimodal scenario 최대1",
      "claim_gate": "원본 미지원 수요/parent obligation 불변; alternative identity 및 person/veh/cargo ledger",
      "evidence": "artifacts/akm2_g06_service_certificate_20261129/C08_summary.json",
      "last_attempt_result": "ORIGINAL_DIRECT_SERVICE_CUT_AND_CONDITIONAL_PAIRED_WITNESS_VERIFIED",
      "scope": "original fixed manifest; exact bus OD/time/parent upper and native owner census; one separate authored service-level paired scenario, no dynamic city or release",
      "next_action": "G07 causal routing/LUTI next; G08 independently eligible; retain original unmet ledger and do not auto-promote alternative service."
    },
    {
      "id": "G07",
      "name": "경로와 지연 LUTI 과학 연구",
      "requires": [
        "G03"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "policy",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "D07/D08 및 기존 routing/lagged_growth 재사용, 정보 radius/age/latency와 paired bottleneck/bypass/activity experiments",
      "claim_gate": "same-input interventions, strict lag, gains/harms, pending obligations; original-city claim 금지",
      "evidence": "artifacts/akm2_g07_finite_information_luti_20261129/C08_summary.json",
      "last_attempt_result": "FINITE_INFORMATION_AND_CENSORED_ACCESS_WITH_LAGGED_GROWTH_VERIFIED_SCOPED",
      "scope": "44 synthetic one-way owner windows, 72 matched comparisons, finite spatial information and strict prior-epoch growth; same stock outcomes in slow metric arms; no original city or multimodal integration",
      "next_action": "G08 bounded candidate choice based on physical observables and known negative evidence; no automatic integration or release."
    },
    {
      "id": "G08",
      "name": "제한된 후보 통합 선택",
      "requires": [
        "G02"
      ],
      "requires_terminal": [
        "G04",
        "G05"
      ],
      "status": "VERIFIED_SCOPED",
      "lane": "decision",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "P1/P2/P3 scoped Pareto/claim matrix, choose one or none",
      "claim_gate": "physical observables, known counterexamples, accuracy/complexity, no runtime-only selection",
      "evidence": "artifacts/akm2_g08_marked_clock_selection_20261129/C10_DECISION.json",
      "selected_candidate": "P1",
      "selected_identity": "akm2-p1-conditional-marked-clock-eta8-v0",
      "last_attempt_result": "P1_CONDITIONAL_MARKED_CLOCK_SELECTED_FOR_SCOPED_INTEGRATION",
      "scope": "same G05 boundaries, 168 matched cases, 72 reference parity, 167 drained; conditional gap shape and preferred-speed marks, not full pair/leader closure or release",
      "next_action": "G09 use explicit selected identity; actual route/service owner and two lagged epochs; preserve original unmet ledger, separate authored scenario; no candidate or release switch."
    },
    {
      "id": "G09",
      "name": "선택 모형의 다차종·서비스 결합",
      "requires": [
        "G06",
        "G07",
        "G08"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "integration",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "명시적 선택 identity, 실제 native owner/route/service 및 두 slow epochs, 원본 unsupported ledger 또는 별도 authored scenario",
      "claim_gate": "no selected candidate => STOPPED; finite physical/replay tests, no source deletion",
      "evidence": "artifacts/akm2_g09_p1_activity_integration_20261129/C10_DISPOSITION.json",
      "selected_identity": "akm2-p1-conditional-marked-clock-eta8-v0",
      "scenario_identity": "akm2-g09-bidirectional-activity-90-v0",
      "last_attempt_result": "P1_ACTUAL_CARRIER_PARENT_CAUSAL_ROUTE_AND_LAGGED_GROWTH_INTEGRATED_SCOPED",
      "scope": "12 authored cases,36 drained vehicle/credit windows,24 prior-epoch growth transitions with no development, real car/bus service and persistent away resident ledger; no original city or release",
      "next_action": "G10 held-out and scale using selected P1 identity; preserve unmet, measure actual scale and accuracy; no original release promotion."
    },
    {
      "id": "G10",
      "name": "Held-out 및 규모 ladder",
      "requires": [
        "G09"
      ],
      "requires_terminal": [],
      "status": "VERIFIED_SCOPED",
      "lane": "scaling",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "독립 geometry/weekday/scale와 time/space/velocity refinement, measured RSS/wall; bounded city trial only if physical scope warrants",
      "claim_gate": "명시한 common-domain scope, unchanged original caps for original city, no proxy acceptance",
      "evidence": "artifacts/akm2_g10_heldout_scale_20261129/C10_DISPOSITION.json",
      "selected_identity": "akm2-p1-conditional-marked-clock-eta8-v0",
      "scenario_identity": "akm2-g10-compact-district-v0",
      "last_attempt_result": "HELDOUT_POSITIVE_LAGGED_GROWTH_FIXED_CORRIDOR_SATURATION_AND_INDEPENDENT_PRODUCT_SCALE_MEASURED",
      "scope": "14 heldout cases,42 windows,28 growth updates; stress3072 incomplete781 pending42 resident; 2048 separate districts98304 residents actual compact workload, not connected city; no original V03 or release",
      "next_action": "G11 final scientific synthesis with limitations and original negative evidence; no automatic further research or release."
    },
    {
      "id": "G11",
      "name": "최종 과학 판정 및 종료",
      "requires": [
        "G03"
      ],
      "requires_terminal": [
        "G04",
        "G05",
        "G06",
        "G07",
        "G08",
        "G09",
        "G10"
      ],
      "status": "VERIFIED_SCOPED",
      "lane": "decision",
      "attempts_used": 1,
      "max_attempts": 2,
      "deliverable": "종합 Q1–Q5, 후보/실패/계산 범위·backup, 다음 연구 승인 여부",
      "claim_gate": "all paths terminal; no automatic epoch, no release claim",
      "evidence": "artifacts/akm2_g11_terminal_synthesis_20261129/C10_DISPOSITION.json",
      "selected_identity": "akm2-p1-conditional-marked-clock-eta8-v0",
      "last_attempt_result": "TERMINAL_RESEARCH_SCOPED_P1_NOT_RELEASE",
      "scope": "final Q1–Q5/A1–A7 synthesis; 82 archived owner windows,164 chain/leg observations, conditional return cuts and52 retrospective growth checks; no new transport or release",
      "next_action": "NO_AUTOMATIC_NODE; finite epoch terminated; separate explicit authorization for new research or release"
    }
  ]
}
```
<!-- AKM2_DAG_END -->

## 7. 재현 및 인계
Rust 실행: cargo run --offline --release -q -p metroflow-headless --bin metroflow-gcm-lab. Python은 frontend/독립 oracle/계획 rendering만 담당. python tools/akm2_plan.py validate/render/next. 기존 tools/akm_plan.py는 v1 역사 검증 전용. 새 READY 노드를 선택하며 제품 V1 PLAN의 positive_next_action을 연구 scheduler로 사용하지 않는다.

## 8. 첫 후속 노드의 최소 실행점 (새 gate가 아닌 현재 연구 설계)
- G04: GCM의 고정 eta를 물리적으로 정초한다. 기존 gap_viability의 conditional characteristic을 micro oracle로 사용하고, 같은 평균 gap·속도와 다른 상관을 가진 두 분포에서 d E[h]/dt=E[w-v], d Var(h)/dt=2 Cov(h,w-v)를 대조한다. 위 두 식은 고정 pair weights·연속 trajectory 구간에서 직접 유도됨; 교체/합류의 source term 미해결. Chosen hazard F(h)=(ell/(ell+h))²에서 0<=E[F]-F(E[h])<=min(3 Var(h)/ell²,1-F(E[h]))이므로 gap variance가 closure error budget으로 직접 연결된다. Bounded support면 lower bound도 존재 (상세 이론 및 C10_gap_bound_oracle.json). 첫 시도는 고정 eta vs 양의 pair quadrature의 finite pulse/periodic response 비교, 두 번째 시도는 새 covariance/leader law가 실제 차이를 설명할 때만. Whole-city exact guard와 무관.
- G05: D13의 동일 speed marginals/다른 birth coupling과 free-flow 5/15m/s heterogeneous first passage를 판별량으로 사용한다. P1 joint positive velocity/birth/gap quadrature 및 P3 marked cumulative boundary 후보 중 실제 구현 가능한 하나를 먼저 선택하고 P2와 같은 1-link/merge 입력에서 arrival curve, class storage, marked flux, blocked supply를 비교한다. 독립 공간·속도·시간 해상도 ladder; fixed physical source profile. 모든 완료질량이 같을 때만 arrival-measure W1/mean 비교; 미완료는 별도 mass and censored horizon 기록. 두 번째 후보/시도는 관측 가능한 실패 원인이 다를 때만. G04/G05 결과를 G08이 비교하며 어느 하나의 불확실성도 다른 독립 lane을 막지 않는다.
- G06: original service feasibility는 24h solver 선행 없이 fixed eligible intent/run time-capacity graph의 낙관적 flow/cut bound로 진단한다. Parent/return constraint를 무시한 upper bound는 필요조건일 뿐. 새 transit/noncar law는 별도 authored scenario와 explicit mode identity를 주고 원본 unmet ledger를 비교한다. 초기 PRD의 transit 범위와 후속 제품계약의 강화는 구별하되 PLAN을 몰래 수정하지 않는다.
- G07: 기존 causal routing 및 lagged_growth의 실제 code reuse. Physical bypass/incident arm과 finite-information policy arm을 분리하고 동일 birth/owner에서 gain/harm·queue/age를 계산한다. Slow accessibility는 completed/availability-conditioned observable과 pending을 분리하여 다음 epoch에만 작용하게 한다. 초기 source-only logit의 한계(공간 radius 없음, moving reroute 없음)를 해결하는 작은 별도 실험.

## 9. 2026-11-29 G04: 동역학적 gap/leader 연구
G04 VERIFIED_SCOPED, 1/2 attempts. [G04 report](G04_PAIR_DYNAMICS_20261129_KO.md). Ordered OVM and annealed mean-leader reference: exact S'=2 Cov(h,w-v), neighbor hierarchy, same local joint (h,v) but different ordered derivative -4/-2m²/s. Pair-source quotient-rule extension derived, source law unresolved. Conditional invariant cone tau<=s0(1-s0/T) and SSPRK2 proved; finite Fourier stability and long-wave speed -ell/T, known OVM dispersion attribution. 10368 exact cone cases and 96 discriminant checks, 605 numerical spectral cases evaluated. 40 trajectories and12 exact-mode runs native Rust, 52/52; min observed order1.999449, fine max scaled error6.41065e-6, max gap-sum drift2.84217e-13m. Cosine sine projection at8s ordered-.678927m vs annealed2.5934e-16m; same density, distinct variance/hazard. Independent840 observations,10 RK4 reruns and12 complex modes; max fine final gap/speed errors5.04571e-5m/1.20139e-5m/s. Passive AKM response separate, not physical feedback. Scoped headless47, Python17 tests. G05/G06/G07 independently READY; no production candidate admission, no city retry or release gate change. AD/ALM in report; exact source/receipt identity and old AKM1 preserved, V1 PLAN byte-identical.

## 10. 2026-11-29 G05: 인증형 marked transport와 donor meta-architecture
G05 VERIFIED_SCOPED, attempts1/2. [G05 report](G05_CERTIFIED_MARKED_TRANSPORT_20261129_KO.md). M01–M10 preceding donor theory (VigilODE/Quartz pinned source, no donor mutation), then R01–R10 and C01–C10. Exact monotone readiness interval certificate, deterministic split/direct fallback, same-state induction, B=8 bounded extra divisions; physical closure distinct from arithmetic backend. Integer mass/birth/class/route conservation and delayed footprint credits A+O+D=K, ready-time FIFO with overtaking, no LWR equivalence. 96 paired physical configurations, 192 executions, all drained, canonical receipts equal, 345600 exact ledger ticks per backend. 32 probes, 29376/63699/4096 exact theory checks, independent2832 sampled ledgers/446521 completion records/208 quantile comparisons and1 coarse merge replay. Free pulse exact13.34375 vs common speed10s; merge dt.0625,k1 exact191.448676 vs mean177.994880s, marked W1 18.934868s; no full GCM equivalence. Spatial/velocity model errors remain, Bin2 not monotone vs Bin4. Probe divisions5120→1404, but exact merge577594→614451; four matched timing pairs inconsistent benefit. Direct protected reference, no speed-only promotion; optional Certified where warranted. 55 headless/19 Python tests; no new original-city run; V1 unchanged. G06/G07 READY; G08 eligible by terminal dependencies; no automatic candidate selection. AD/ALM scope and failed oracle retained.

## 11. 2026-11-29 G06: 원본 서비스 cut과 별도 paired service witness
G06 VERIFIED_SCOPED, attempts1/2. [G06 report](G06_SERVICE_CERTIFICATE_20261129_KO.md). Original Valley exact manifest recovered; actual native owner census rerun matches D09 apart from wall_s. 918450 legs, 120000 person-trip, 58801 vehicle-equivalent, 1000kg; bus30000 and24x40 seats. Exact decimal factorized bus measure, Q=16000000000/person. Proved tight ordered timetable suffix cut by greedy last-idle argument; 729 exact brute cases and1280 top-K exchange checks. Four one-way direct ODs no reverse; all bus return and full chain ceiling0. OD/declared-ready/fixed direct upper1.6769625 across18 legs and12 assigned runs, zero capacity-binding runs; parent upper0.56175375, exact uncompleted lower29999.43824625. Native original all-mode lower47884.03508925 person trips/1199.97870485 vehicle-equivalent/1.175kg; no overlapping deficit sum. One separate authored paired scenario akm2-g06-paired-service-24-v0, original runs retained unused in witness, 12 new dedicated pairs, 24 added carriers, fixed dep43200/75600 and authored ride3600s, original legal paths, 36 cohorts, 99.18912 activity mass/198.37824 conditional trips and29801.62176 unallocated; other modes unchanged/unassessed, no road-time or full fleet feasibility guarantee. Exact independent reconstruction of153036 bus cohorts,50794 interzonal groups,16 cuts,24 fixed run checks,48 legal paths and36 paired cohort witnesses. 61 headless and21 frontend tests. Native raw/summary byte replay. No new original V03 tick or acceptance; G07 READY and G08 eligible independently. AD/ALM in report, prior V1/AKM1/G04/G05 bytes unchanged.

## 12. 2026-11-29 G07: 유한 정보, realized accessibility 및 lagged growth
G07 VERIFIED_SCOPED, attempts1/2. [G07 report](G07_FINITE_INFORMATION_LUTI_20261129_KO.md). Finite causal spatial radius/latency/age using D07 Information and actual ready boundary positions, independent bypass/incident/reroute arms, existing D07 physical kernel and D08 Growth. Realized A_H=sum_completed exp(-age/120)/N, explicit unavailable/unfinished and censor upper, Jensen bounds/reversal, same-owner restricted exposure harm/gain, strict prior stamp. R07 1944/14400/4096/512 finite checks. 32 fast arms150 supported/30 unavailable each and12 slow windows, all drain supported by1800; 72 paired comparisons. Bypass16/16 net gains, incident16/16 harms, reroute4 gain4 harm8 tie; wide incident no bypass reroute +772 veh*s vs bypass -183. Narrow source coverage0 while boundary receives; wider/faster information no universal improvement. Four slow arms identical stock180->205->230, cumulative615 requests/511 completed supported/104 unavailable per arm; both metrics below100s at both updates, no retuning. Eight fast threshold disagreements, no additional slow trajectories. Independent27194 delivered key checks,25969 passages,462 reroutes,21600 paired owner-cutoff differences,8 growth transitions. Legacy D07/D08 representative replay checkpoint SHA equal; D07 source wrapper changed, all other pinned predecessors byte-identical. Native334 passed2 ignored, headless61, frontend23. Native matrix/summary byte replay. Original V03 unchanged, no actual city/service integration; G08 eligible next, no selected candidate. AD/ALM and limitations in report.

## 13. 2026-11-29 G08: 조건부 marked clock 후보 선택
G08 VERIFIED_SCOPED, attempts1/2. [G08 report](G08_MARKED_CLOCK_SELECTION_20261129_KO.md). Selected P1 / akm2-p1-conditional-marked-clock-eta8-v0 for G09 research only, not full P1 gap/leader closure. P1 v*u_e, P2 10*u_e on same G05 delayed credit boundaries, P3 original fixed speed; GCM frozen mobility and two-gap shape eta, footprint phi not empirical pair gap. Invariant p,u in[1/3,1]; positive integer clock1e9 units/s, vacuum discrete equivalence and exact mark/storage ledgers. R07 528/3348/3288 exact cases. 168 matched Rust runs,167 drained; P1Eta8 Merge k4 dt.5 0.875veh resident at900s retained; no full mean or W1 for incomplete arms. 72 prior G05 parity checks,604800 ticks,3477600 clock updates. Fine k1 dt.0625 P1Eta8 mean285.550390625s vs P2Eta8 248.21494921875 vs P3 191.4486764323; adjacent marked W1 .4840651042 vs physical effects46.1740924479/96.4360097656s. Active D13 fast birth moments0/4veh*s, same marginals. P1 selected by predeclared physical discriminator, not runtime; G04 leader dynamics, intercell velocity continuity, spatial limit, actual owner/multimodal integration unresolved. Independent738273 completion records,4956 sampled ledgers,24696 clock samples,328 distances+6 refusals,1 coarse active merge4310 exact completion records. Rust69/Python25 tests. V1/AKM1 unchanged, original V03 no new tick. G09 READY by dependencies, explicit selected identity and obligations in C10_DECISION.json; no automatic integration.

## 14. 2026-11-29 G09: 선택된 P1의 실제 service/owner/routing/LUTI 결합
G09 VERIFIED_SCOPED, attempts1/2. [G09 report](G09_P1_ACTIVITY_INTEGRATION_20261129_KO.md). Selected identity akm2-p1-conditional-marked-clock-eta8-v0 unchanged, authored scenario akm2-g09-bidirectional-activity-90-v0. Existing P1 Clock/G05 Cell, whole-carrier integer-second slots, physical cars/buses with separate passengers, seat/parent constraints, actual completed-car passage Information/Routing and prior-prefix G07 access/Growth. Persistent away IDs block new trips, old unmet retained, no teleport. 12 cases x3 windows all road/credits drained; 24 actual lagged updates, all final90 residents+24 pending no development at fixed120s. Paired408/540 completed across3 windows,22 bus chains each, away2/4/6; OutOnly300/540, zero bus chains, away24/30/30. Fine Wide A .28628/.28656/.28688 vs .26045/.24108/.23100; service effects larger than radius/time discrepancies in this finite matrix, no empirical/continuum claim. 3402 carriers,13608 passages,475200 ticks,5702400 clock updates,60 matched epoch comparisons. Independent3240 person records,4248 assignments,162 slots,12960 clock samples,38880 information keys,10800 matched leg checks,1 coarse road replay384 exact passages. Native339 passed2 ignored/headless72/Python27; G08 full168-case byte replay. Original G06 source and unmet ledger unchanged; no original V03 ticks, no product acceptance. G10 READY, no automatic execution; full leader closure/continuity/spatial limit/real multimodal/cargo/held-out scaling unresolved.

## 15. 2026-11-29 G10: held-out 및 scale ladder
G10 VERIFIED_SCOPED, attempts1/2. [G10 report](G10_HELDOUT_SCALE_20261129_KO.md). Same selected P1 and new compact district, authored weekday/weekend, macro passage across explicit internal gates, time/space/velocity sensitivity. 14 cases x3 windows all drain,28 lagged growth updates, all P48->60->72 at unchanged120s; G09 negative retained. First weekday E fine84.012s, dt.5 delta-.194s, k4+11.422s, Bin2+4.686s; no common PDE limit. Fixed corridor P48/192/768/3072 cutoff80/240/748/752, final80/240/808/1464; last781 pending42 resident, no reset, no full city. Separate actual independent district scale1/16/128/512/2048, largest98304 residents and196608 requests/163840 completed, 88473600 clock updates,4.71s/16024KiB, compact hashed receipt per component; not connected100k city. Serial/parallel16 and prefixes exact; all native raw replay byte-identical. Independent46 windows,27310 passages,25200 clock samples,69300 info keys,2705 compact product rows,1 coarse fixed-dispatch replay216 passages. Native344 passed2 ignored/headless73/frontend29; old G09 entire12-case raw identity. Original V03 untouched, G06 unmet preserved. User cleanup:602 exact temp duplicates, inactive incremental cache,21 lossless archives11089 files;42625523712 estimated net bytes released, full local manifests, no unique deletion. G11 READY by dependencies; no automatic execution, no release.

## 16. 2026-11-29 G11: AKM2 최종 과학적 종합과 종료
G11 VERIFIED_SCOPED, attempts1/2. [G11 terminal report](G11_TERMINAL_SYNTHESIS_20261129_KO.md). Final selected conditional P1 remains research-only; earlier sections are historical inception/intermediate state, not a new schedule. New realized chain score J=sum sqrt(x_i y_i)/P, exact A-J=sum(sqrt(x_i)-sqrt(y_i))²/(2P), nonidentifiability witness, actual-parent suffix cut and disjoint capacity/timing/policy/transport deficit. Native 40 pinned sources,82 archived windows/164 observations, G09 return deficits180 capacity+36 timing, G10 heldout42 timing, stress16 timing; all82 final boards reach conditional cut, no global optimum. G09 fine Wide paired J=.276069 all epochs, out-only J=.226707 despite declining A; 18 paired descriptive completion-quality decompositions. G09 0/24 and G10 28/28 growth eligibility unchanged under retrospective chain score, no new policy trajectory. Original bus score upper149801/8000000000, chain0 under unchanged direct registry, original all-mode person ceiling fraction.60096637425625, unmet/source preserved. Independent656 overall+mode groups,7196 cut values,52 growth checks,36 decompositions. Headless77/Python31 passed; byte replay. Q1/Q2 partial or scoped, Q3/Q4 scoped causal activity, Q5 fixed corridor saturation and independent product only. All12 nodes terminal,12/20 attempts used, no READY, NO_AUTOMATIC_NODE. V1 PLAN/AKM1/old negatives unchanged, original V03 BLOCKED, zero city ticks, no full CI/main merge/release. New epoch or product acceptance only with separate explicit authorization.
