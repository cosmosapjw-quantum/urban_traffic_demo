# AKM3 이후 Rust backend 복구 및 최적화

기준: d72921f6380597f0d11995f0e5a0a934553e49ab (AKM3 K15 종결).
새 과학 epoch나 원본 V03 release를 시작하지 않는다.

## 실행 계약
- 새 물리 계산, 실험 스케줄, 계측은 Rust. Python 배포물은 frontend, JSON 입출력, native 명령 전달만 소유한다.
- 기존 Python ActiveMeso의 two-speed reaction, residence stages, capacity-constrained node allocation, finite-response choice를 Rust로 이식했다. AKM3 rank law와 기존 six-moment active_network를 대체하지 않는다.
- Flat SoA state, 재사용 workspace, 반응계수 cache, 경로 및 base-cost 중복 제거, ordered reductions, AVX2 stage kernel, Rayon 독립 leg/실험 병렬화. 고정 graph/route/step과 원래 물리적 제약을 유지한다.
- 기본 kernel은 cached scalar. AVX2 및 intra-run Rayon은 명시적으로 선택한다. 이 workload에서는 independent batch 병렬화가 더 유리하다.
- Historical Python source는 삭제하지 않았다. src/metroflow는 METROFLOW_ENABLE_PYTHON_ORACLE=1을 명시한 archival parity 테스트만 허용한다. 새 연구 runtime에서 이 flag, NumPy/JAX backend 또는 PyO3 orchestration을 사용하지 않는다.
- Root wheel 및 frontend wheel은 frontend/src에서만 패키징한다. 물리 backend를 찾지 못하면 exit 127, 실행 오류는 126/실제 native exit; Python fallback 금지. 기존 tools/run_active_meso_research.py도 native suite launcher다.
- 이전 Python CI는 명시적 archival oracle 용도로 수동 실행으로 분리했다. Native CI는 기존 별도 workflow를 유지한다. 전체 CI를 이번 작업에서 실행하지 않았다.

## 검증 및 실측
artifacts/rust_backend_recovery_20261130/DISPOSITION.json 참조.
12개 frozen Python 사례, 6477 step, 390 snapshots, 85664 numeric fields, max abs error 4.547473508864641e-13 (abs1e-7/rel1e-10 contract).
2 및 256 cohorts, 400 ticks, 동일 입력: Python 3회/Rust 5회 중앙값 각각 0.0913531389/0.000883589 s, 10.3702881309/0.097546714 s. 256 final state max abs 1.8189894035458565e-12. 준비/프로세스 시작/결과 출력 비용을 제외한 해당 solver loop 측정이며 전체 도시 엔진 성능 주장이 아니다.
256 cohort scalar baseline/cached/AVX2: 0.103971117/0.097546714/0.097077599 s. Intra-run parallel 4 threads 0.101942356 s, parallel AVX2 4/8 threads 0.106640761/0.106345814 s. 6 kernels 동일 final SHA. AVX2 실제 6963200/7168000 lanes. Base cost 1024->8 scalar values, 전체 RSS 128배 감소를 뜻하지 않는다.
Allocator instrumentation 별도 동일상태 실행: 초기 400 ticks 58 calls/196032 requested bytes, 마지막 200 ticks 0/0. 초기화/모든 workload 무할당 주장 아님.
12 독립 case (각 256 groups, 400 ticks), 3회: 1/4/8/12 threads 1.206177065/0.318157669/0.216556114/0.161396899 s, ordered 12 state SHA 동일. 실제 단일 도시 분할 scaling과 구분한다.
Rust control/headless 158 pass, frontend 18 pass. Reaction/dispatch RED->GREEN, 나머지 parity/통합은 구현 후 검증. Native suite 32 signal/service checks, authored map smoke 600 ticks. Generic run 및 batch 1/4 threads 동일 state hashes. 실제 root wheel 6 frontend/shim Python files, no default dependency. Native binary 부재 fail-closed 테스트.
최종 generic batch CLI binary와 earlier benchmark binary는 hash로 별도 식별한다. Receipt sampling cadence 및 fingerprint는 historical Python JSON과 byte-identical하다는 주장이 아니다. Full historical generated map 및 plot 실행은 미검증. 기존 Python 전체 모듈은 모두 이식된 것이 아니며 필요한 consumer부터 port한다.
V1 PLAN/release matrix, AKM3 PLAN/SSOT, historical ActiveMeso source/test bytes unchanged. K15 synthesis byte replay exact; DAG 16 terminal, 15 scoped/accepted, 0 READY. 원본 V03 BLOCKED 유지.

## 실행
```sh
cargo build --offline --release -p metroflow-headless --bin metroflow-two-speed -p metroflow-control --bin metroflow
target/release/metroflow native two-speed run INPUT.json OUT.json cached 1
target/release/metroflow native two-speed batch CASES.json OUT.json cached 12
target/release/metroflow plan validate --root .
```
입력 예시는 artifacts/rust_backend_recovery_20261130/integration/run_input.json 및 batch_input.json.
frontend 설치: pip install . (Rust 실행파일 별도 준비), metroflow-v1 --bin-dir target/release native list.
