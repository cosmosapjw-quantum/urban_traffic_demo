# AKM3 Rust-first 이행 및 잔여 포팅 계약
2026-11-29, K00. 기준 bcbc8cee059fea5e298246087b38c1e150b71527. 전환은 실행 권위에 관한 것이며 기존 Python 코드를 전부 번역했다는 뜻이 아니다.

## 1. 활성 실행 경로
| 기능 | Rust 소유자 | 검증/한계 |
|---|---|---|
| 연구 계획, DAG, node readiness | crates/metroflow-control/src/plan.rs | native validate/next/render; PLAN.json 유일한 AKM3 scheduler authority |
| 통합 명령 및 실행 선택 | crates/metroflow-control/src/main.rs | 명시된 기존 native 바이너리에 전달; 미설치 시 실패, Python fallback 없음 |
| 도시·manifest·수요 전처리 | 기존 metroflow-rust native city/preparation/manifest 모듈 | 기존 네이티브 경로 재사용; 새로운 AKM3 도시 solver 아님 |
| 교통 및 AKM2 연구 | 기존 metroflow-rust, metroflow-headless | 모델 identity 유지; 42개 alias target 실제 빌드 |
| checkpoint 및 재개 | 기존 metroflow-native-run | native fixture 10+10s vs fresh20s, byte-identical; original full-day 아님 |
| 수요 시간구간 적분 | crates/metroflow-rust/src/akm3_calendar_audit.rs | 실제 Valley manifest, 918450 legs/7 profiles; 1824 bins; 5574 독립 비교 |
| 기존 비교 영수증 분석 | crates/metroflow-control/src/compare.rs | 256-leg report의 215개 leaf; checkpoint 원본 미보유, 별도 NOT_AVAILABLE |
| 언어 inventory | crates/metroflow-control/src/inventory.rs | 추적 소스 바이트/역할/SHA; Linguist 비율 또는 parity 증명이 아님 |
| 표시/조회 | frontend/src/metroflow_frontend | stdlib-only 별도 패키지, JSON 읽기/표시; no science compute |

기본 cargo build --release --workspace --bins 에 Python/PyO3 없음. 역사적 extension은 --no-default-features --features python-extension 또는 명시된 maturin config로 opt-in. extension cargo check만 실행했고 새 wheel 전체 빌드는 미검증. frontend는 별도로 pip install ./frontend 하며 과학 패키지 의존성이 없다. 기존 src/metroflow 및 root Python distribution, 옛 CLI/benchmark/CI 및 직접 호출 가능한 reference API들은 보존한다. 이들은 AKM3 production 실행 권위가 아니며 일부 직접 호출은 여전히 Python 계산을 수행할 수 있다. 수치 코드를 감추거나 언어 비율을 바꾸기 위해 대량 이동·삭제하지 않는다.

## 2. 현재 포팅 범위와 책임
파일별 목록은 artifacts/akm3_bootstrap_20261129/LANGUAGE_INVENTORY.json. Rust crate 소스 124개/53469 newline/2248687 bytes. 기존 Python 과학·지원 249개/92315 newline/3722257 bytes는 모두 완전 포팅으로 인정하지 않는다. legacy UI 13개도 소비자 검토 대상이다. 183개 tools 및 327개 tests의 일괄 Rust 번역은 현 단계에서 수행하지 않았다. 42개의 역사/독립 oracle 파일은 독립성 유지를 위해 그대로 보존한다. 역할 분류는 보수적인 경로 기반 inventory로서 전수 callgraph/기능 동등성 검증은 아니다. 루트 패키지 소스의 물리적 제거/격리는 모든 관련 소비자의 대체 경로 확인 후 별도 수행한다.

| 남은 작업 계열 | 소비 노드 | 기준 |
|---|---|---|
| gap/leader, kinetic generator, pair closure | K01–K02 | 같은 생성법칙과 actual passage, 기존 모듈 재사용 |
| 속도/수송/공급/저장·junction·owner | K03–K05 | 보존, 공통 공간 refinement, exact mark/owner 재개 |
| 서비스/환승/화물/활동 | K06–K07 | timetable 및 실제 carrier 도착, registry 별도 identity |
| routing, land-use/growth, behavioral operators | K08 | 인과 정보, lagged state, no silent demand deletion |
| 실제 도시/지도/연결 확장 | K09 | 실제 cross-district flows, 필요한 legacy geometry만 이식 |
| benchmarking, metrics, allocation, SIMD/parallel | K10 | measured matched-accuracy; 신규 측정 native only |
| 캠페인, original input/restart/release tooling | K11–K14 | 기존 native 실행기 재사용/필요한 기능 이식; original contract 보존 |
| 역사적 oracle와 결과 display | 전 노드 | 명시적 oracle 및 stdlib frontend만 Python 허용 |

모든 신규 생산 소비 경로는 순수 Rust. 이전 기능이 실제 필요해지면 native port와 독립 parity 검증, 또는 typed unsupported; Python fallback 금지. K00 VERIFIED_SCOPED는 이 기반의 검증 완료를 의미하며 full Python migration이나 K01–K14 성공을 의미하지 않는다.

## 3. 동일 입력 계산경제 실증
각 departure profile p의 질량 벡터 M_p=sum_{i:profile(i)=p}m_i, window overlap F_p(a,b)일 때 D(a,b)=sum_p M_p F_p(a,b). 같은 선형 적분을 결합한 것이라 exact arithmetic에서 동일하다. 실제 f64에서는 compensated sum을 사용한다. N=918450, P=7, B=12의 동일 interval query benchmark, scalar O(NB), profile-grouped O(N+PB), grouping time 포함. 실제 3회 scalar 0.048722908/0.049119285/0.04566531 s, grouped 0.004345017/0.004404301/0.005300321 s. 중앙값 비 약 11.06. 동일 source의 exact Fraction product oracle로 900/300/60s 1824 bins 및 5574 scalar checks, 최대 3.637978807091713e-12. 하루 requested 120000 person trips / 58801 vehicle-equivalent / 1000 kg cargo. 이 값은 수요 적분이지 실제 차량 이동이나 완료를 의미하지 않는다. 원본 manifest는 불변. 전체 audit wall 0.33s, peak RSS 141948 KiB는 해당 실행에서만 측정. 새 교통 solver 전체 speedup/SIMD/parallel 측정은 아니다. 이번 그룹화에서는 반복 full scan을 제거하는 것이 최적화 대상; SIMD/parallel은 이후 실제 hot path에서 측정한다.

## 4. 실행 및 재현
- cargo build --release --workspace --bins
- target/release/metroflow plan validate --root .
- target/release/metroflow plan next --root .
- target/release/metroflow native list
- target/release/metroflow native calendar-audit artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json
- target/release/metroflow compare-v1-report artifacts/v1_rust_runtime_20261116
- target/release/metroflow run --manifest crates/metroflow-rust/fixtures/native_declaration.json --until 20 --threads 1 --checkpoint /tmp/NEW.bin --out /tmp/NEW.json
- PYTHONPATH=frontend/src python -S -m metroflow_frontend RECEIPT.json

원본 V03는 BLOCKED. 기존 native exact 모델이 기본이고 새로운 AKM3 integrated city 모델은 미구현. 24h 실제 도시 run 미수행. 기존 acceptance workflow 변경 및 full CI, merge, release 미수행. 현재 manual native CI workflow는 생성만 했으며 로컬 suite로 검증. native subagent tool unavailable; 직접 구현과 독립 oracle 검증. 다음 K01은 순서 의존 kinetic 생성법칙으로 들어간다.
