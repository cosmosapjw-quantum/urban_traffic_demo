# Metroflow Urban Traffic Research Simulator

## 세 도시의 우회로 개통 전후를 비교하는 데스크톱

저장소 루트에서 다음 명령으로 설치한다. Python 3.12 이상, Tk와 한글 글꼴이 필요하다. Linux에서는 Noto Sans CJK와 DejaVu Sans를 사용한다. 다른 경로의 글꼴은 [화면 안내](experiments/dynamic_traffic/DYNAMIC_GUI_KO.md)를 참조한다.

```sh
python3 -m pip install '.[studio]'
metroflow-ui
# 0 하천형, 1 해안형, 2 계곡형. 288은 24시까지의 마지막 5분 관측이다.
metroflow-studio --city 0 --week 0 --sample 288 --bus
metroflow-ui --studio --page river --png river.png
```

Rust가 계산한 주별 외출 의향, 실제 요청 수, 도로별 통과량과 승객의 대기시간을 Python 창에서 비교한다. 재생에 필요한 세 도시의 관측 자료는 설치 파일에 들어 있다. 실시간 수치 계산은 하지 않는다. 세 도시 모두 이번 초기조건에서는 정수 통행 수요가 첫 주부터 같았다. 탑승·환승 대기와 차량의 구간 진입 속력을 분리한 하천형 대조는 **하천형 원인** 버튼으로 연다.

[계산 및 재현](experiments/dynamic_traffic/README_KO.md) · [한국어 연구보고서](experiments/dynamic_traffic/report/MetroFlow_Dynamic_20261229_KO.pdf) · [영상](experiments/dynamic_traffic/videos)

전체 데스크톱은 저장소 루트에서 설치한다. `./frontend`만 설치하면 기존 영수증 조회기만 제공된다. 기존 `metroflow-ui day.json`과 명시적인 HTML 내보내기는 그대로 사용할 수 있다. 녹화에는 libx264를 제공하는 FFmpeg가 필요하다.

---

Metroflow는 결정론적 합성 도시, mesoscopic link/node flow, 동적 경로 탐색,
active agents, replay 및 지연 도시발전 연구용 프로토타입이다.

**기존 QIM-KW v1.5.2 실행 기록**
[과학 정본](docs/qim/RESEARCH_SSOT_KO.md)과 [실행 계획](docs/qim/PLAN.json)을 따른다. `metroflow plan validate --root .`로 계획을 확인하고 `metroflow-q13-release-gate --root .`로 통행별 경로·후회값과 통합 결과를 다시 검산한다. `--require-approved`는 이미 기록된 승인만 확인한다. 실제 발행 여부는 [GitHub 릴리스](https://github.com/cosmosapjw-quantum/urban_traffic_demo/releases)에서 확인한다.
v1.5.1에는 76.5초인 합법 경로를 제외하고 130.5초를 최적이라고 인증한 결함이 있다. 기존 결과를 해석할 때 [수정 내역](results/q13_route_certification/C06/1/README.md)과 [이전 계획](artifacts/q13_route_certification/PLAN_1_5_1.json)을 함께 참조한다.
원본 exact V03은 역사적 참조 모형으로 보존하며, 25,760 s의 미완주 기록과 이전 수용 계약은
변경 없이 유지한다. QIM-KW는 100,000명 세 도시 실제 24h replay 기반의 개발 엔진이다.
새 후보 수용과 제품 release는 별도 판정한다.
v1.5.1 후보 정비 기록(Q11)은 [과학 정본 Q11](docs/qim/RESEARCH_SSOT_KO.md)과 [형태 기록 §10.19](docs/research/CITY_MORPHOLOGY_20261207.md)에 있다. 생산 생성기 v2.1의 블록 면적 분포는 v2.0보다 참조 도시 분포에서 멀어졌고, 사전 등록한 v2.2 교정은 기준 미달로 철회했다. 기존 `v1.5.0` 태그는 Q09 코드가 없는 `01c80b43`을 가리키고, Q09 릴리스 상태는 `46287c81`이다.

[교통 물리와 경로 선택 실험](docs/research/Q08_TRAFFIC_PHYSICS_KO.md) · [실험 결과](results/q08_release_candidate_20261209/s3/)

네 시간 간격 비교는 Rust 실행기 `metroflow-grid`와 `metroflow qim-converge physics-audit`로 수행한다.
물리 관측은 선택 사항이며 경로 정책을 자동으로 바꾸지 않는다.

```sh
cargo build --release --workspace --bins
export PATH="$PWD/target/release:$PATH"
# Native prepare + multimodal sidecar (held-out growth trajectory).
metroflow native prepare-frozen . scenarios/v1/release_matrix.json valley_weekday_s7 1 5 valley.json prep.json
metroflow native qim-mm-prepare . scenarios/v1/release_matrix.json valley_weekday_s7 valley.json arterial-high mm.json
metroflow plan validate --root .
# Repeat scoped active-model acceptance on a fresh directory:
# metroflow qim-acceptance --root . --out NEW_OUTPUT
metroflow run --manifest valley.json --mm mm.json --until 86400 --out day.json --digest-times 28800,43200,86400
python -m pip install ".[studio]"
metroflow-ui day.json
```

QIM-KW with offer wait clock and live-transfer dispatch is the default run engine. Supply an explicit sidecar via `--mm`. QIM uses one simulation thread per process.
`--checkpoint` writes a native saved state and checkpoint receipt; `--resume` requires `--prior-receipt` and verifies checkpoint, manifest and multimodal identity before continuing its saved law.
The active contract preserves the v1.0.0 failed Coastal 8h empty-cohort result and validates a documented 12h weekend observation window, unchanged tolerances. All nine physical days and independent restarts passed. Product release remains a separate user decision.
Use `--spec 'kinematic-wave;admit=offer;wait_clock=offer'` for the pass comparison law.
Use `--engine exact` and `metroflow plan-akm4` for historical runs and plans.

No native command calls Python or silently falls back to Python science. Missing
backend binaries fail closed. Old Python/NumPy/JAX/Torch code in src/metroflow
and tools is preserved for compatibility, reference comparisons and explicit
oracles; root Python package is historical, not the new active frontend.
Use `METROFLOW_ENABLE_PYTHON_ORACLE=1` for opted-in legacy CLI science.
Historical extension build: `maturin develop --manifest-path crates/metroflow-rust/Cargo.toml --no-default-features --features python-extension`.
Do not infer complete feature migration or Rust language share from native CLI coverage.

## Historical implementation notes (2026-07 onward; not current backend authority)

외부 감사용 전체 발전사, 알고리즘 설명, 실패한 실험, claim boundary, 재현
절차는 `docs/audit/metroflow_external_audit_20260711/README.md`에서 시작한다.
그 문서의 정지 verdict는 `96e54ca` source baseline과 `e428de8` audit delivery의
역사적 negative control이다. 2026-07-12 후속 수정은 generated route-to-turn-demand
연결과 정확한 turn/sink token commit을 NumPy baseline에서 닫았으며, 범위와 남은
한계는 audit packet의 `10_RUNTIME_CLOSURE_REMEDIATION_20260712.md`에 기록한다.
이는 seed 41 소형 probe의 내부 검증일 뿐 100k scale, 실도시, 물리적 통행시간,
통합 LUTI, 또는 재배포 권한을 검증하지 않는다.

## 로컬 Python / GPU 기준
- Ubuntu 24.04 기본 Python 3.12를 기준으로 한다.
- repo-local `.venv`를 사용한다.
- 역사적 Python oracle의 기본 설치는 NumPy만 요구한다.
- NVIDIA RTX 3080 Ti 12GB는 optional `jax` extra의 JAX CUDA 13과 Optax를
  GPU benchmark/NN experiment에만 선택적으로 사용한다.
- 당시 역사적 core loop 기본값은 NumPy baseline이었다. 현재 manifest 실행은 Rust다.
- JAX/GPU와 NN surrogate는 route scoring, policy scoring, dense flow batch처럼 tensor-friendly stage의
  후보 실험 표면으로 유지한다. 아래 Python/NumPy replay authority 및 optional Rust accelerator 설명은 역사적 상태이며 현재 native 실행 계약이 아니다.
- cost-to-go NN 실험은 baseline Dijkstra label, ID-free versioned model inputs,
  target-independent destination-group split을 먼저 요구한다. Row-local v1은
  cross-city 일반화 증거가 아니며 runtime route legality를 소유하지 않는다.
- multi-city audit는 row-local v1의 target conflict가 높아 MLP 경로를
  fail-closed로 거부했다. 이후 adjacency/edge-state tensor와 graph-aware JAX
  실험도 accuracy/determinism gate를 통과하지 못했으며 baseline Dijkstra
  authority는 유지된다.
- graph tensor 계약은 directed edge index, dynamic edge features/blocked mask,
  baseline node target mask, byte-bounded padding, static-network holdout을
  read-only NumPy로 고정한다. 이는 PR51 실험 substrate이며 runtime NN backend가 아니다.
- PR51 canonical graph-aware JAX bakeoff는 평균 held-out normalized-MAE ratio
  `1.0581`, seed gate `0/3`, repeat determinism 실패로 graph signal을 지지하지
  못했다. Threshold/architecture를 재조정하지 않고 현재 graph cost-to-go
  runtime NN 경로를 닫는다.
- `edge_backend="rust_cpu"`와 `edge_backend="jax"`는 실패 시 예외를 내고,
  `edge_backend="auto"`만 `rust_cpu` → `jax` → `baseline` 순서의 fallback을 허용한다.
- `SimulationConfig`의 runtime backend 기본값은 `edge_backend="baseline"`,
  `flow_backend="baseline"`, `routing_backend="baseline"`, `agent_backend="baseline"`이다. Rust routing backend는
  dynamic-potential node cost-to-go, next-link action scoring,
  deterministic greedy single-candidate path core, ranked-K candidate enumeration,
  candidate cost/path-size metadata, candidate selection, reroute decision core를 담당한다.
  Rust agent backend는 active-agent movement action plan만 반환하며 Python이 immutable
  `ActiveAgentPool` replacement를 적용한다.
- `route_max_candidates`는 기본값 1을 유지하지만 2 이상을 명시하면 Python baseline이
  dynamic-potential heuristic과 turn restriction을 사용해 결정론적 ranked K 후보 경로를 생성한다.
  `routing_backend="rust_cpu"` 또는 Rust 사용 가능한 `auto`에서는 같은 ranked-K enumeration을
  Rust CPU copy-boundary backend로 실행할 수 있으며, 후보 cost/path-size metadata도 같은
  Rust boundary에서 계산한다. runtime candidate selection도 Rust backend에서 선택적으로
  수행할 수 있으며, 이 결과는 baseline 결과와 parity를 유지해야 한다.
  candidate set metadata는 각 후보의 baseline path cost와 path-size factor를 함께 기록한다.
  `route_path_size_gamma` 기본값은 0.0이라 기존 비용 기반 선택을 보존하고, 0보다 크게 설정하면
  `-cost + gamma * log(path_size)` utility로 중복 경로를 보정한다.
- 디스플레이 GPU 메모리 여유가 필요하면 실행 전에 `XLA_PYTHON_CLIENT_MEM_FRACTION=.70`처럼 제한한다.

설치/확인:

```bash
python3.12 -m venv .venv
.venv/bin/python -m pip install --upgrade pip
.venv/bin/python -m pip install -e ".[dev]"
.venv/bin/python -m pytest -q
```

선택 JAX/CUDA 경로 확인:

```bash
.venv/bin/python -m pip install -e ".[dev,jax]"
XLA_PYTHON_CLIENT_MEM_FRACTION=.70 .venv/bin/python -c "import jax; print(jax.default_backend()); print(jax.devices())"
XLA_PYTHON_CLIENT_MEM_FRACTION=.70 .venv/bin/python -m pytest tests/test_meso_core.py::test_evolve_edges_fast_tick_jax_backend_matches_baseline_output -q
```

Dense-flow persistent-device GPU bakeoff:

```bash
XLA_PYTHON_CLIENT_MEM_FRACTION=.70 .venv/bin/python \
  -m metroflow.benchmarks.gpu_flow_bakeoff \
  --output-dir artifacts/gpu_dense_flow_bakeoff_20260711 \
  --link-counts 4096,16384,65536 --seeds 41,42,43 \
  --num-steps 512 --turns-per-link 3
```

이 bakeoff는 chunk 내부의 demand/capacity/topology를 고정한 GPU 실험이다. 현재 runtime의
per-tick host synchronization, event/agent mutation, replay를 검증하지 않으므로
`flow_backend="jax"`를 허가하지 않는다. canonical 결과에서 4,096/16,384 links는 실험 gate를
통과하지만 65,536 links는 `1e-3` drift gate를 넘어서 탈락한다.

선택 Rust CPU edge backend 빌드/확인:

```bash
.venv/bin/python -m maturin develop --manifest-path crates/metroflow-rust/Cargo.toml
.venv/bin/python -m pytest tests/test_meso_core.py::test_evolve_edges_fast_tick_rust_backend_matches_baseline_output -q
.venv/bin/python -m pytest tests/test_flow_engine_rust_backend.py::test_rust_flow_backend_matches_baseline_output -q
.venv/bin/python -m pytest tests/test_routing_rust_backend.py -q
.venv/bin/python -m pytest tests/test_active_agent_rust_backend.py -q
```

Rust extension crate는 crate-local `crates/metroflow-rust/pyproject.toml`에서 distribution name을
`metroflow-rust`로 둔다. root Python package `metroflow`를 덮어쓰면
`python -m metroflow...` CLI와 normal imports가 깨지므로, Rust build metadata는 root
`pyproject.toml`과 분리되어야 한다.

현재 Rust CPU backend는 `traffic.meso` edge batch evolution과 `flow.engine` baseline flow array
core, `routing.dynamic_potential` node cost-to-go, next-link action scoring,
greedy single-candidate route path core, ranked-K route candidate enumeration,
candidate cost/path-size metadata, candidate selection, reroute decision core, active-agent
movement action planning을 담당한다.
Python wrapper가 NumPy-compatible
입력을 edge는 `Vec<f64>`, flow는 `Vec<f32>` / `Vec<i32>` / `Vec<bool>`, routing은 CSR/비용 배열
`Vec<i32>` / `Vec<f32>` / `Vec<bool>`, active-agent slot/action 배열은 `Vec<i32>`로 복사한 뒤
Rust 확장 `_metroflow_rust`를 호출한다.
explicit `rust_cpu` backend는 실패 시 예외를 내고, `auto`만 baseline fallback을 허용한다.
ranked-K route candidate generation, metadata, selection과 reroute decision은 Python baseline을 authority로 유지하며,
Rust routing backend는 같은 contract를 optional accelerator로 제공한다.
`torch_cuda`와 `custom_cuda`는 아직 runtime config 값이 아니며, 단일 stage가 3개 이상의 deterministic
seed에서 wall time의 30%를 지속적으로 넘고 Rust/baseline parity가 green일 때 별도 slice로만 연다.

## 외부 `metro/` 구현 비교 반영
- `metro/` 폴더는 v1 목적에 가까운 donor 구현으로 취급한다.
- 현재 루트의 실행 기준은 Ubuntu 24.04 + Python 3.12 + RTX 3080 Ti CUDA 13이다.
- `metro/` 코드는 루트 runtime policy, deterministic replay, baseline fallback을 유지하는 단위로 흡수한다.
- root `src/metroflow/`와 `tests/`는 외부 `metro/` 폴더 없이 import/test가 가능해야 한다.
- 1차 반영 대상은 deterministic city backbone 생성, baseline dynamic-potential routing,
  RoadNetworkCSR, link/node flow state, active-agent pool, OD-UCB/policy blend, generator_v2 preview/gate contract이다.
- 추가 흡수된 foundation slice는 zoning/POI placement, deterministic citizen/trip demand,
  UI packet/stream-buffer contracts, simulation state/control/invariant contracts, UI snapshot/control/preset adapters이다.
- baseline `sim.init.build_initial_simulation_state`와 `sim.step.simulation_step`은 donor 의존성 없이
  city→demand→event effects→route/agent intent→turn/sink demand→flow→exact commit→invariant→UI snapshot의
  deterministic runtime spine substrate를 제공한다. Finalized generated topology의 exhaustive
  incoming×outgoing turn authority와 active route-tail turn/sink demand를 사용해 Python/NumPy
  baseline이 정확한 정수 movement token을 agent와 queue에 함께 commit한다.
- active-agent spine은 activated trip을 선택된 route candidate의 첫 링크에 배정하고, source link queue에
  차량 1대를 삽입한다. 새로 삽입된 agent는 같은 tick에 이동하지 않으며, 이후 link-to-link 이동은
  해당 route turn의 realized token만 소비한다. Source service와 downstream receiving capacity는
  fractional residual을 가진 하나의 deterministic integer authority로 조정된다.
- agent slot memory는 선택된 candidate id/index/count와 baseline path cost/path-size factor,
  path-size utility를 보존한다.
- runtime reroute는 incident 또는 route refresh cadence에서만 현재 링크 이후 tail 후보를 검토한다.
  cooldown이 남은 slot은 기존 route tail을 유지하고 cooldown만 감소한다.
- final-link completion은 sink discharge budget을 소비한다. link-to-link movement는
  internal turn과 같은 deficit scheduler에서 source-service token을 공정하게 경쟁하고,
  agent 제거와 final-link queue 감소를 같은 transaction으로 적용한다. final link의
  `dst_node_id`가 agent destination과 다르면 fail-closed한다. sink discharge budget 때문에 대기한 agent 수는
  `active_agent_sink_wait_this_tick` 및 `active_agent_sink_wait_total` telemetry/metrics에 기록된다.
- 기본 `traffic_model="point_queue_v1"`에서는 agent가 tick당 최대 한 route turn만 통과하며
  `progress_01`은 물리 위치 authority가 아니다. 명시적 NumPy
  `traffic_model="spatial_queue_v1"`에서는 `progress_01`이 링크 길이·자유류 속도·tick 길이에 따른
  link-residency를 나타내고, exit-ready agent만 turn/sink demand를 제출한다. 링크 저장량은
  `floor(length_m * lanes / jam_spacing_m)` 차량이며 source/downstream full 조건은 deterministic
  spillback으로 대기한다. 이 모드는 lane-level, shockwave, 또는 실증 보정 교통모형이 아니다.
  새 per-turn agent ABI는 Python authority이며 unsupported Rust agent/flow 선택은 fail-closed한다.
- reporting/experiment 표면으로 simulator-only learning experience, run summary comparison,
  Navigator UI stream packetization, benchmark smoke runner, scenario presets, adaptive policy plugin registry를 흡수했다.
- `SimulationState` runtime replay는 `make_runtime_replay_boundary`와 `replay_simulation_sequence`를 사용한다.
  replay boundary는 전체 config, 실제 static routing authority, initial dynamic-state fingerprint를
  기록하고 결과는 final dynamic-state fingerprint를 보존한다. Host timing 진단만 제외하며
  service/receiving/turn residual, sink flow, demand lifecycle, agent 배열/경로를 포함한다.
- integrated runtime benchmark는 `run_measured_runtime_spine_benchmark`를 사용하며 flow/routing/agent
  backend와 `traffic_model`, route candidate/dynamic-potential cache counters, active-agent update wall time 및
  timing totals를 결과에 보존한다.
  `format_runtime_stage_timing_markdown`은 flow, route candidate refresh, dynamic potential,
  reroute decision, active-agent update stage의 wall-time share와 future GPU 후보 stage를
  reviewer-facing section으로 렌더링한다.
  nested timing으로 route candidate potential/path-build/metadata와 active-agent allocation/movement도
  함께 기록해 coarse stage 안의 병목을 분해한다. active-agent allocation은 candidate selection과
  pool write로 한 번 더 나눠 NN/JAX scorer 후보와 CPU/Rust state-write 후보를 분리한다.
  `summarize_runtime_gpu_candidate_gate`와 `format_runtime_gpu_candidate_gate_markdown`은
  3개 이상의 unique deterministic seed 결과를 집계해 모든 run에서 30% 이상인 stage만 GPU
  review 후보로 남긴다.
  `run_measured_runtime_spine_benchmark_suite`는 seed별 runtime benchmark를 실행한 뒤 같은
  gate report와 markdown을 함께 반환하는 Python orchestration surface다.
  `format_runtime_benchmark_suite_markdown`은 suite result를 reviewer-facing markdown으로 렌더링한다.
  `run_runtime_benchmark_suite`는 suite result, aggregate GPU candidate gate report, reviewer-facing
  markdown을 함께 반환하는 public benchmark runner facade다.
  CLI에서는 `python -m metroflow.benchmarks.run --runtime-suite --runtime-suite-seeds 41,42,43
  --runtime-suite-steps 8`로 같은 review artifact를 stdout에 출력한다.
  `--runtime-suite-report-path artifacts/runtime-suite.md`를 함께 주면 markdown artifact를 파일로 남긴다.
  `--runtime-suite-json-path artifacts/runtime-suite.json`은 같은 suite result와 GPU candidate gate를
  machine-readable JSON으로 저장한다.
  `--runtime-suite-html-path artifacts/runtime-suite.html`은 stage gate와 per-seed backend를
  standalone review HTML로 렌더링한다.
  `--runtime-suite-artifact-prefix artifacts/runtime-suite`는 `.md`, `.json`, `.html`,
  `.manifest.json`을 한 번에 쓰는 long-run review bundle 표면이다.
  `--runtime-suite-eager-trip-generation`은 초기 trip demand를 생성해 routing/active-agent 단계가
  비어 있는 smoke 결과만 보지 않도록 한다.
  JSON/HTML/manifest에는 GPU gate와 별도로 acceleration candidate report를 포함한다. 이 report는
  stage별 JAX/GPU 적합도, NN surrogate 적합도, Rust CPU 적합도, 다음 timing probe와 coarse/nested
  timing overlap 경고를 남기며, C++/CUDA 또는 NN 구현 허가가 아니라 다음 실험 선택 자료다.
  manifest의 `*_candidate_stage_names`는 구조적 적합도 목록이고, `*_review_ready_stage_names`는
  현재 workload의 GPU gate까지 통과한 목록이다.
- whole-code hardware-fit atlas는 static AST/text scan으로 function/class symbol의 role tag,
  data surface, hotspot signal, hardware fit, compact CCoT, decision card를 만든다. 이 artifact는
  JAX, torch, CUDA, `_metroflow_rust`를 import하지 않으며, GPU/C++/NN 구현 허가가 아니라
  다음 measurement probe 선택 자료다.
  `python -m metroflow.benchmarks.run --hardware-atlas --hardware-atlas-artifact-prefix
  artifacts/runtime_spine_review/hardware-fit-atlas`로 `.md`, `.json`, `.html`, `.manifest.json`
  bundle을 생성한다. 기존 runtime suite JSON을 함께 연결하려면
  `--hardware-atlas-runtime-suite-json artifacts/runtime_spine_review/runtime-suite-eager-smoke.json`을
  추가한다.
- isolated routing candidate benchmark는 `run_measured_routing_candidate_benchmark`를 사용하며
  dynamic-potential recompute/cache counters와 timing totals, final candidate path, ranked-K candidate
  paths/costs/path-size metadata, routing copy-boundary note를 기록한다.
- review visualization은 `run_runtime_diagnostic_rollout`와 `write_runtime_diagnostic_html`로 생성한다.
  산출물은 static HTML/SVG이며 smoke diagnostic으로만 해석한다.
- generated city map 검토는 `build_static_city_map_artifact`와 `write_static_city_map_html`을 사용한다.
  산출물은 typed centerline/section 폭, road class, zone/POI, bridge, connectivity repair link,
  queue/congestion overlay를 포함하는 static HTML/SVG이다.
- 로컬 OSM XML reference는 `import_osm_xml_file`로 meter-space typed geometry/topology에
  정규화할 수 있다. 이 경로는 표준 라이브러리만 사용하고 네트워크 요청을 하지 않으며,
  default runtime 입력이나 synthetic generator validation evidence가 아니다.
- same-layer 교차를 graph node로 승격한 검토용 topology는
  `CityGenerationConfig(topology_mode="sidecar_local_fabric_planar")`로 명시한다.
  이 모드는 topology/geometry gate를 통과하지만 초기화 비용과 route-ID 호환성 때문에
  runtime default로 승격되지 않았다.
- terrain, continuous streets, planar blocks, block land use, POIs, sections,
  turns, CSR을 하나의 simulation input으로 컴파일하는 현실형 경로는
  `CityGenerationConfig(topology_mode="realistic_synthetic_v1",
  zone_poi_coupling_mode="block_based_v1")`로 명시한다. 이 조합은
  fail-closed이며 legacy fallback이 없고 아직 runtime default가 아니다.
  `metroflow.city.generate_city_map(config, scenario_id, seed)`가 composed
  blueprint와 runtime map의 권위 entrypoint다.
- 현실형 family의 고정 plausibility audit은
  `python -m metroflow.benchmarks.realistic_city_audit --artifact-prefix
  artifacts/runtime_spine_review/realistic-city-pr62-plausibility`로 실행한다.
  6 styles x seeds `17,29,41,44,53`의 canonical 결과는 `0/30` pass로
  fail-closed다. 모든 map이 empirical dead-end share 하한과 mean-degree
  상한을 벗어나며 7개 map은 developed branch-free corridor 800m gate도
  넘는다. 이는 deterministic simulation-input substrate를 폐기하지 않지만
  현실형 generator의 default promotion을 차단한다.
- 현실형 scale/hardware-fit audit은
  `python -m metroflow.benchmarks.realistic_city_scale --artifact-prefix
  artifacts/runtime_spine_review/realistic-city-pr63-scale`로 실행한다.
  canonical 1k/10k/100k x seeds `17,29,41` 결과는 generation,
  actual-population, equal-budget throughput gate를 실패했고 단일 Rust
  generation stage도 승인하지 않았다. RSS와 20-tick latency 일부 통과는
  PR62 morphology 실패나 다른 PR63 실패를 상쇄하지 않는다.
- PR64 default promotion 결정은
  `docs/harness/REALISTIC_CITY_DEFAULT_PROMOTION_DECISION.md`에 `BLOCKED`로
  고정되어 있다. 기본 `standard`와 legacy zone/POI coupling은 변경되지
  않았으며 재개에는 수정된 generator의 PR62/PR63 전체 재통과가 필요하다.
- 방사형 이외의 합성 형태는 `CityGenerationConfig(morphology_style_id=...)`로 선택한다.
  지원 값은 `grid_core`, `polycentric_tod`, `river_constrained`, `superblock_mixed`,
  `organic`, `ring_radial`이며 기본 `auto`는 기존 scenario별 선택을 보존한다. 문헌 기반
  실측값과 생성 morphometric은 reference/diagnostic 전용이고 특정 실제 도시 재현 주장이 아니다.
  `grid_core`, `river_constrained`, `superblock_mixed`, `organic`은 sidecar topology mode에서만
  허용되며 지원하지 않는 `standard` 조합은 fail-closed한다.
- 동일 seed의 형태 비교 bundle은
  `python -m metroflow.ui.morphology_atlas --output-dir artifacts/city_morphology_atlas_20260710
  --seed 17`로 생성한다.
- `step_world`의 긴 인자 목록은 호환용으로 유지하고, 신규 호출자는 `step_world_from_inputs`와
  `FastTickInput`/`MediumTickInput`을 우선 사용한다.
- 새 이식 코드는 baseline fallback, immutable `WorldState`, explicit units, deterministic replay 요구를 유지해야 한다.
- visual/render dependencies는 optional이어야 하며, core import를 막으면 안 된다.

## 핵심 구현 순서
- 먼저 S2:
  - WorldState
  - contracts
  - multirate scheduler
  - cache invalidation
  - replay benchmark
- 다음 S1:
  - mesoscopic hybrid core
  - generalized-cost routing
  - candidate path K + path-size correction
  - event-triggered reroute
  - lagged land-use feedback

## 다음 작업
- `docs/harness/PROJECT_STATE.md`, `docs/harness/CLAIM_LEDGER.md`, 그리고
  `docs/audit/metroflow_external_audit_20260711/README.md`를 현재 authority로 사용한다.
- seed 41에서 통과한 functional closure와 exact dynamic-state replay를 더 넓은 generated/event
  workload와 scale/memory benchmark로 확장하고 물리적 link traversal 의미를 명시한다.
- legacy accessibility/land-use cadence를 `SimulationState`에 통합하거나 complete LUTI claim을
  명시적으로 폐기하기 전에는 city-to-traffic-to-LUTI loop를 완결됐다고 부르지 않는다.
