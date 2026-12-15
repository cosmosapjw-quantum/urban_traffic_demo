# AKM3 상세 노드 실행계획

## K00 Rust 실행 권위 및 기준선 고정
- 선행: 없음; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/1
- 연구 질문: 어떤 실행과 데이터가 현재 실제 Rust에 속하는가?
- 이론 및 증명: 기존 AKM2 identity와 원본 제품계약을 분리. 이동/보존 법칙은 변경하지 않는다.
- 구현: metroflow-control native CLI와 Rust DAG, 원래 native entrypoint 연계, 별도 stdlib-only frontend, Python 전체 파일별 inventory 및 포팅 backlog.
- 실제 실험: 기존 native manifest fixture 직접 CLI, 역사적 Python/Rust report parity, native-only 빌드와 회귀, no fallback.
- 최적화 연구: 측정/입력 경로에서 Python 계산을 제거하고 비교기는 Rust로 이식. 기존 구현을 재사용.
- 완료 기준: 실제 Rust 경로/테스트/입력 SHA 증거; 아직 미이식 Python 계산은 별도 표기. 이 노드는 전체 레거시 완전 포팅을 뜻하지 않는다.
- 실패·중단: 실행/패키징/소스 누락을 정확히 분류; K01은 native 기반이 확보되면 진행, 미이식 기능은 소비 노드에 할당.
- Python 전환 범위: legacy Python scheduler·measurement·CLI; 활성 제어/계획/비교기부터 전환

## K01 순서 의존 kinetic 생성법칙
- 선행: K00; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 어떤 leader/gap 상태가 실제 first passage 및 비평형 응답을 결정하는가?
- 이론 및 증명: f(x,v,v*,b,c,r), directed pair G(h,v,w,v*,...)의 양의 측도. ∂t f+v∂x f+∂v(af)=Q[G]+R; G의 BBGKY형 세쌍 의존성과 junction source를 분리. 폐쇄 후보는 order-resolved conditional quadrature 또는 양의 Markov pair transition. G04 same-local-joint witness 재현. 정확한 moments와 조건부 positivity/invariant cone, Fourier mode 및 vacuum 극한을 유도. 차원 m,s,veh; bounded acceleration. 임의의 gap source/entropy claim 금지.
- 구현: 기존 pair_dynamics,active_kinetic,gap_clock,marked_transport를 실제 소비하는 공통 generator trait 및 positive SoA atoms. 새 module은 proposed crates/metroflow-headless/src/akm3/pair.rs.
- 실제 실험: 동일 marginal 다른 order, pulse/ring/mixed class, phase/variance/hazard/first passage, 3 time levels 및 독립 ordered micro reference. 한정 두 후보.
- 최적화 연구: SoA vs AoS, lane-local gather, preallocated quadrature, indexed Rayon block. 비교량은 same equations/achieved error; memory and allocations.
- 완료 기준: 양의 질량 및 admissible state, G04 order 차이 재현, held-out gap/flux/arrival 관측 개선이 timestep discrepancy보다 큼; 실패 시 제한된 P1 유지와 정직한 omission.
- 실패·중단: MODEL_INSUFFICIENT vs NUMERICAL vs IMPLEMENTATION. 최대2 differentiated attempts; 실패하면 K02는 명시적 terminal dependency로 제한 후보 사용 여부 판정.
- Python 전환 범위: periodic_gap.py, gap_transport.py, foundation_kinetics.py, active_meso.py; 원본 oracle 대조, 필요한 operator Rust 구현

## K02 P1과 pair closure의 동일 생성법칙 결합
- 선행: K01; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 새 pair law가 P1의 실제 이동도와 수송을 바꾸는가?
- 이론 및 증명: p,u response를 conditional expectation of same generator로 연결; ν=β∫F(h)dG normalized; gap source가 바뀌면 positivity와 measure normalization 확인. P1 eta 고정 극한, ν bounds와 finite response; stationary flux와 nonlinear response의 조건부 정리. Source mixing과 order evolution 구분.
- 구현: G08 Clock, G04 reference, G05 marks reuse; physical law ID 분리. one actual consumer, no duplicate simulator. Retain P1 fallback as explicit reference, never silent switch.
- 실제 실험: same marked demand, ring→one-link→merge, identical boundary conditions; ∆ν, ∆u, cumulative passage and marked W1; unsteady pulse plus incident holdout. No runtime-only selection.
- 최적화 연구: fused local moment/hazard and response, eliminate scans over finished owners, SIMD for admissible same-mode atoms, compare exact or specified numerical tolerance.
- 완료 기준: 동일 생성법칙으로 hazard와 first passage 산출, joint state consistency와 actual physical discriminator; choose at most one closure or bounded original P1 with documented limits.
- 실패·중단: No new unsupported full closure claim. If new closure fails retain scoped reference only; downstream continuity needs explicit model identity, no silent admission.
- Python 전환 범위: active_meso.py, v1/kinetics.py, pure_traffic/fluid_reference.py

## K03 구간 경계의 실제 속도·가속도 연속성
- 선행: K02; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 구간 이동 시 preferred speed와 actual speed를 혼동하지 않는 transfer가 가능한가?
- 이론 및 증명: Carry (v_actual,v_pref,b,class,route,owner); at boundary v+ = v− (unless explicit modeled instantaneous collision law); relaxation v(t)=v*+(v0-v*)exp(-t/τ), exact frozen distance v*h+τ(v0-v*)(1-exp(-h/τ)); root of monotone integral with u>=0; stop case finite/infinite reach. Positivity, bounded acceleration and splitting/replay, no artificial re-initialization.
- 구현: Reuse marked owner+credit and K02 generator. proposed velocity_transfer.rs. Use reference root solver, optional certified interval/bin only if same readiness; no per-vehicle full position production default.
- 실제 실험: single segment split vs unsplit homogeneous environment, discontinuous downstream target, queue stop/release, mixed marks and parent, independent high-accuracy ODE/root. Compare speed trace, arrival, acceleration.
- 최적화 연구: stable expm1, safeguarded Newton/bisection, cached coefficients; vectorized brackets and shared hazard, bounded workspace. Count all probes.
- 완료 기준: no spurious velocity jump, actual distance and mass ledger, vacuum and frozen analytic limits. At least three dt values and error compared to independent reference; not assert global continuum.
- 실패·중단: If stop/no arrival mark as residual, no forced positive speed; typed failures and preserve prior P1.
- Python 전환 범위: v1/kinetics.py, ordered_lane.py, packet_network.py; adapt current Rust owner rather than translating obsolete engine line-by-line

## K04 공통 공간극한을 갖는 공급·저장 모형
- 선행: K03; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 내부 cell을 추가해도 물리적 공급법칙이 일관되는가?
- 이론 및 증명: Define physical density by footprint and conserved marked flux; discrete cell-average conservation m_i^{n+1}=m_i^n+F_{i-1/2}-F_{i+1/2}+S_i. Interface Riemann or cumulative rank supply derived from same stated constitutive law. CFL/local event causality and positivity; finite backward wave, receiving, node storage, no same-tick relay; physical lane boundaries fixed while refinement artificial cells must not add integer gates. Exact continuum claim only under proved assumptions; compare CTM/LTM reference not import theorem.
- 구현: Use G05 credit, v1_road/v1_kcmb_node, K03 state; proposed finite_volume.rs. separate physical geometry vs discretization. derive and test common physical source and shared node flux allocation.
- 실제 실험: Riemann free/congested, shock speed, red/green, merge and diverge, 1/2/4/8 cell levels and 3 dt levels. Compare cumulative counts, mass-weighted arrival/marked W1, receiving peak, queue length.
- 최적화 연구: fixed geometry CSR, reusable node flux buffers, sparse active lists, contiguous owner spans; no per-split heap growth. Match physical error before speed comparison.
- 완료 기준: capacity and positivity exact, common boundary flux and mass ledger; demonstrate refinement observable behavior relative to analytic/reference and document unresolved continuum hypotheses. No gate for every proof beyond scoped experiment.
- 실패·중단: if refinement changes physical law mark model change, do not label converged; retain negative and stop candidate if cannot support K05.
- Python 전환 범위: flow/engine.py,pure_traffic/ctm.py,active_suffix/*,v1/transport.py,v1/nodes.py

## K05 공통 owner 상태 및 보존형 junction·checkpoint
- 선행: K04; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 상태 압축·재개에도 route/class/birth/velocity/obligation이 동일하게 남는가?
- 이론 및 증명: Mass/person/cargo distinct; mark-conditioned measure pushforward; rank/interval compression only if sufficient state exact or controlled projection with error. At junction one immutable pre-state proposal, shared cap constraints, deterministic commit. Define live/retired ownership and bounded checkpoint transients.
- 구현: Reuse v1_journey,v1_stage,v1_history,v1_ready_rank,v1_parallel,v1_trace, marked_fifo and actual K04 flux. Stable checkpoint schema+hash+atomic commit; no Python state authority.
- 실제 실험: adversarial mixed marks, partial service/merge, repeated splits, source schedule, restart across red/green, topology version; compare exact replay for same discrete law and physical tolerance for projected law.
- 최적화 연구: compact indices/CSR, arena/free list, rank spans, bounded streaming history, no full history scan per tick; track unique allocation and scratch peak, hot-loop zero heap as target not assumed.
- 완료 기준: all obligations/owner/cargo/footprint conserved, deterministic thread/serial and continuous/restart equivalence in tested domain; measured peak working state; no lossy deletion.
- 실패·중단: if exact representation blows up use proved bounded projection under separate identity; retain old checkpoint, no cap increase.
- Python 전환 범위: v1/fifo_rank.py, active_suffix/interval.py, v1/checkpoint.py, sim/replay.py

## K06 실제 서비스 registry와 multi-modal 활동 가능성
- 선행: K05; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 원본 서비스 부족을 어떤 합법적인 시간표/환승 구조로 해소할 수 있는가?
- 이론 및 증명: G06 exact static upper unchanged; time-expanded graph with departure/arrival, capacity, walking access, dwell and parent, directed legality, vehicle reuse and cargo ledger. Cut upper vs conditional witness vs actual dynamic completion. Fixed original run and separate corrected registry, never change original mode weights silently.
- 구현: Rust v1_area,v1_calendar,v1_journey,service_feasibility plus new timetable graph and deterministic capacity assignment. Native city/manifest generator. All original unsupported records preserved.
- 실제 실험: Original Valley static census; separate declared alternative with reverse OD/transfer/freight and actual K05 travel times; compare schedule feasibility, missed returns and capacity cuts. OutOnly and scarce seat controls.
- 최적화 연구: compressed time-expanded adjacency, sorted event sweeps, cohort batching with exact labels, streaming OD group, avoid Cartesian materialization.
- 완료 기준: legal timed assignment with exact seat/fleet and parent, original ceiling reproduced, distinct new registry hash; no assumption that schedule implies travel completion.
- 실패·중단: service-supply vs physical/numerical. Unsupported stays explicit. If no feasible new registry retain original and run original incomplete accounting, no release promotion.
- Python 전환 범위: city/transit_builder.py,transit_schema.py,v1/services.py,v1/release_services.py,demand/trips.py

## K07 동역학적 다차종·환승·화물 결합
- 선행: K06; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 실제 carrier 도착에서 사람·화물·다음 leg가 인과적으로 발전하는가?
- 이론 및 증명: Persistent owner DAG, readiness=max(parent actual arrival+dwell,scheduled release), distinct stock location/in-flight, capacity/transfer constraints. No double boarding, teleport, same-tick feedback. Actual arrival event only completion; chain J and leg A separately.
- 구현: Extend G09 service ownership to general K05 network; use native v1_journey, G07/G11 metrics, event queue; no Python drivers.
- 실제 실험: small connected transfer network then original-derived full demand subsets only as research; shared mixed footprints, missed connection, cargo depot, multi-epoch and checkpoint with in-flight carrier.
- 최적화 연구: batched manifests, sparse departure heap/calendar cursor, event-triggered owner activation, reuse seat blocks, deterministic indexed proposals.
- 완료 기준: exact passenger/carrier/cargo ledgers; actual transfer chain and nonzero bus/cargo completion where supported; every incomplete owner retained; original structural unsupported separate.
- 실패·중단: no reschedule/implicit completion. If particular mode unsupported report and do not claim full multi-modal acceptance.
- Python 전환 범위: v1/journey.py,v1/release_runtime.py,v1/release_driver.py,sim/step.py,environment/demand.py

## K08 실제 passage 기반 routing·활동·도시발전
- 선행: K07; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 정보와 인프라 변화가 미래 수요를 어떻게 바꾸는가?
- 이론 및 증명: Finite causal reports s+latency+d/c<=t, age limit; legal path-size logit and boundary-only reroute with prefix/owner preserve. Lagged A,J diagnostics, growth consumes earlier stamp, P+pending conservation. Define topology mutation atomic and invalidate caches. Keep actual observation versus prior distinct.
- 구현: Reuse causal,causal_routing,lagged_growth,akm_d07,g07,akm_g09/g10,g11; add general route consumer and city growth state. Native snapshot frontend.
- 실제 실험: paired same-owner bottleneck/bypass and removal, wide/narrow, reroute harms/gains; positive and negative growth, two slow epochs, persistent location; no after-the-fact threshold tune.
- 최적화 연구: cached legal adjacency, bounded K paths, incremental invalidation, SIMD cost scoring, read-only shared graph, deterministic route parallelism.
- 완료 기준: strict causality and path legality, actual topology/stock and future demand feedback, matched paired ledger; no welfare universality.
- 실패·중단: no future leakage or dropped demand; negative effect is valid; scope unmodeled urban calibration.
- Python 전환 범위: routing/*,sim/routing_runtime.py,landuse/evolution.py,city/growth_*,learning/* (only required behavioral features)

## K09 상호작용하는 연결 도시의 단계적 규모 확장
- 선행: K08; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 한 도로망의 공유 공급과 owner가 실제 대규모로 동작하는가?
- 이론 및 증명: Single connected directed graph and cross-district trips, not product-domain replicas. Flow balance cuts and shared bottleneck; capacity/route and finite communication. Preserve original factorized OD and all modes. Separate scalable authored graph identity from original release manifest.
- 구현: Reuse atlas_generate/v1_prepare_city/v1_calendar, actual integrated state with general graph. Native input and checkpoint. No return to Python generator.
- 실제 실험: 1k/10k/30k/100k linked residents and representative 06–10h + PM windows, multiple ODs and shared links, include stress; check cross-district nonzero transfers. Original inputs where physical scope supports.
- 최적화 연구: SoA layout, compressed dictionaries, one active graph, static vs dynamic residency, spatial partition with boundary proposal/commit, no replicated simulation masquerade.
- 완료 기준: actual linked 100k window reaches declared end or typed failure, exact ledgers and relevant refinement; measure bytes/time, no extrapolated 24h pass.
- 실패·중단: retain last valid state and bottleneck attribution, no shrinking original demand/relax cap. K10 only if useful scoped performance evidence.
- Python 전환 범위: city/generator_v2.py,scalable_*.py,terrain_city/*,map/*; reuse atlas modules and port missing consumer-specific geometry

## K10 동일오차 계산경제: 벡터화·병렬화·경량화
- 선행: K09; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 24h 목표에서 실제 지배 비용을 줄일 수 있는가?
- 이론 및 증명: Distinguish representation equivalence from approximation. Matched-error baseline, use exact same input and physical observables; cost W includes preparation, synchronization, failed probes, checkpoint, IO. Budget decomposition peak static+live+scratch+IO; no sum of incomparable peak times.
- 구현: Rust profiles/bench harness and actual K09 backend. SIMD architecture-dispatched scalar fallback, Rayon fixed workers and deterministic reductions, arena/SoA, incremental indices, event coalescing only certified, bounded caches and streamed logs. Avoid false sharing/nested pools.
- 실제 실험: repeat≥3 matched workload, scalar vs auto SIMD, 1/2/4/8 threads where supported, ablation each option, peak RSS/allocations/bytes/tick and p50/p95/p99. Test platform feature detection and thread-independent semantic result.
- 최적화 연구: mandatory actual profiler-driven experiment; compiler vectorization/disassembly or measured kernel evidence, zero-allocation target for stable hot loop; reject regressions or inaccurate variants. No performance promise from code alone.
- 완료 기준: resource within selected matched window, deterministic replay and predeclared physics tolerances; retain direct reference and choose only measured improvement.
- 실패·중단: resource fail separate from model; no indiscriminate faer/GPU/unsafe. No guard-only cycle. Use actual hot path.
- Python 전환 범위: benchmarks/*,metrics/benchmarks.py,tools/measure_v1_native*.py; new measurements native only

## K11 24h 사전실행 및 checkpoint 경제
- 선행: K10; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 실제 daily active-state worst case가 기존 예산에 들어가는가?
- 이론 및 증명: 86400/7200=12× physical/wall target. Uniform 10s gives8640 steps and .8333s average incl all overhead; .0625s requires1,382,400 steps and .005208s. These are budget arithmetic not predicted runtime. Sample peak windows and bound/sum actual work; adaptive multirate only where causal and error certified.
- 구현: Native campaign/receipt, resource limiter 6GiB accounting/8GiB AS/RSS/7200s, compact restart, progress journal, preserve final/unique failure only. Prepare original three manifests exact hashes; separate AKM3 authored model/campaign identity.
- 실제 실험: real linked city prefix through known original morning and evening phases, continuous/resume and matched refined physical intervals. Measure actual phase costs, checkpoint write/read peaks, owner and support; bound full-day risk but no projected acceptance.
- 최적화 연구: profile active-row/event/route/cache/checkpoint, stream compression, rate-limited observations, bounded event scheduler, no accumulated giant repeated raw dumps.
- 완료 기준: one actual preflight/prefix with preserved input and credible measured resource margin; if blocked classify and choose one distinct repair. No requirement to prove eventual success from prefix.
- 실패·중단: resource/blocker receipt and recoverable checkpoint; not a new gate for every tick. Original exact historical reference time budget ≤15% except actual selected city objective.
- Python 전환 범위: tools/run_v1_acceptance.py,run_v1_local_acceptance.py; native v03-campaign and AKM3 distinct campaign

## K12 최초 실제 연결 100k · 86400초 run
- 선행: K11; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: 선택된 AKM3 모형으로 실제 하루를 끝낼 수 있는가?
- 이론 및 증명: Run completion != every trip completed; exact full ledger includes unsupported/unreleased/active/pending/completed, physical carrier and people separately, final state validity. Original Valley case/input preserved; if alternative service identity used label as research variant not product.
- 구현: Use actual native integrated solver and native supervised runner, original manifest and optional one distinctly authored service alternative only. Fixed time target, input SHA, final checkpoint and deterministic replay.
- 실제 실험: Valley weekday seed7, 100000, physical0→86400, wall<=7200, peakRSS<=8GiB, AS/accounting original caps. One bounded real run; second only for diagnosed substantive repair. Not independent districts, not prefix; no deletion of unsupported demand.
- 최적화 연구: carry K10 accepted optimizations only; measure full elapsed incl prepare/IO/replay separately per existing PLAN accounting; preserve actual cap.
- 완료 기준: end time exactly86400, complete ledger, legal network, cap, source/receipt identities and resume proof. If physically unmet still execution result, not full product acceptance.
- 실패·중단: failure preserved with physical clock/resource/ledger/last valid checkpoint. Do not invent 24h success. On failure K13 dependent terminal classification; final synthesis still runs.
- Python 전환 범위: no Python orchestration or state; migrate any discovered production dependency before run

## K13 독립 원본 도시·weekday/weekend 24h 확장
- 선행: K12; terminal: 없음
- 상태: VERIFIED_SCOPED; 사용 시도: 1/2
- 연구 질문: Valley 결과가 독립 원본 도시에서도 성립하는가?
- 이론 및 증명: Same model/version and units, topology/demand held-out; no retuning. Source registry and feasibility may differ; compare conditional and all-demand metrics with censoring.
- 구현: Reuse K12 native campaign, river/coastal original fixed matrix; retain scope for separately authored service change.
- 실제 실험: river_weekday_s17 and coastal_weekend_s41, 100000 each, actual 86400s under original caps. Matched refined intervals as required, observed AM/PM and distribution differences.
- 최적화 연구: only preselected measured backend, record per-case wall/RSS, load imbalance and actual phases; no reuse of outcome across different seed.
- 완료 기준: both actual full-day receipts or typed terminal failures; no claim universal scaling.
- 실패·중단: no cap change or city substitution; failure is bounded evidence.
- Python 전환 범위: no Python scientific fallback

## K14 원본 V03 3×3 재현·refinement 및 제품 검토
- 선행: K13; terminal: 없음
- 상태: BLOCKED_TERMINAL; 사용 시도: 1/2
- 연구 질문: 연구 성공이 원래 제품 수용계약을 실제로 만족하는가?
- 이론 및 증명: V1 PLAN immutable, exact original matrix and release rules; model change requires explicit product decision, semantic vs byte replay. No shortcut from alternate registry or new model identity.
- 구현: Existing metroflow-v03-campaign reuse where actual candidate compatible; otherwise distinct research campaign and product review request, not automatic release. Native receipts and checks.
- 실제 실험: 3 original cities×3 full days, 3 matched8h refinement (10s/5s as original), replay and wall/RSS criteria; only with matching product contract. Preserve negative support.
- 최적화 연구: same candidate, fixed threads measured, no posthoc threshold changes; archive compact receipts and needed checkpoints.
- 완료 기준: product readiness only if original contracts actually met AND explicit product review; otherwise scoped research/blocked. No merge/tag.
- 실패·중단: If incompatible model/registry or lack of release approval, mark STOPPED/ BLOCKED_TERMINAL and retain all evidence. No automatic release.
- Python 전환 범위: replace all active acceptance Python with native; historical Python comparison remains explicit

## K15 AKM3 종합 판정 및 종료
- 선행: 없음; terminal: K00, K01, K02, K03, K04, K05, K06, K07, K08, K09, K10, K11, K12, K13, K14
- 상태: VERIFIED_SCOPED; 사용 시도: 1/1
- 연구 질문: 어떤 주장·모형·실제 하루 실행이 확보되었는가?
- 이론 및 증명: Q1–Q5/A1–A7 scope and negatives; separate full-day research, supported service, runtime and product acceptance. No universal no-go from finite runs.
- 구현: Rust terminal synthesis over pinned receipts, read-only frontend, compact backup restore. No automatic new epoch.
- 실제 실험: all preceding terminal receipts; independent key checks; record actual full-day completed count, cap outcomes, unresolved physics and port backlog.
- 최적화 연구: cost and physics matched results consolidated; no duplicated raw data; verified backup dedup.
- 완료 기준: all paths terminal with evidence; no automatic restart or release.
- 실패·중단: bounded failures carried; future work separate user decision.
- Python 전환 범위: remaining unported Python explicitly listed, no fake percentage
