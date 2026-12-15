# MetroFlow Q13 · 노드별 실행 계획

[개요와 의존성](README.md) · [인계 지시문](HANDOFF_KO.md)

**목표**　순차 f64 재생에서 합법적인 최적 경로를 잘못 배제하는 문제를 해결하고 새 패키지의 설치까지 검증한다. **구현**은 Rust, 증명은 Lean, 표시만 Python을 사용한다.

CTL은 `crates/metroflow-control/src`, SIM은 `crates/metroflow-rust/src`다. 경로의 중괄호는 파일 목록이다. 근거 파일의 공통 루트는 `results/q13_route_certification`이다. 새 파일명은 계획에서 제안한 인터페이스다.

각 노드는 아래 순서를 따른다. 반례 또는 실패 조건을 먼저 명시하고 해당 시험의 실패를 확인한다. 최소 수정을 적용한 뒤 같은 시험과 영향 시험을 다시 실행하고 영수증과 함께 해당 노드만 커밋해 push한다. 이론 노드는 유도·가정·반례·비용식과 기각 범위를 문서로 남긴다. 조기 중단·권한·출시 규칙은 README를 따른다.

## 기준선과 이론

### B00 기준선과 복구

**현재 ref와 복원 가능한 출발점** · 선행 없음 · 근거 `B00/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `AGENTS.md, docs/qim/PLAN.json, docs/qim/RESEARCH_SSOT_KO.md, results/q11_first_production_release_20261215/rc2/receipt.json`
- [ ] 원격과 로컬의 차이, 기존 변경·백업·사용 중인 worktree·공간을 대조한다. 배포 태그와 Q12를 구별해 입력·실행체·고유 실패의 복원 목록을 만든다. 새 분기는 HANDOFF 절차로 만든다.
- [ ] 다른 태그·미등재 필수 입력을 거부한다. 최신 백업에서 핵심 입력·코드 복원과 해시를 확인한다. 구형 보관물은 유일 자료가 없고 사용자 정리 범위가 명시된 경우에만 정리한다. 활성 AGENTS.md 변경은 보존한다.

### B01 54초 반례

**잘못된 Exact의 최소 재현** · 선행 B00 · 근거 `B01/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `계획 폴더의 metroflow_boundary.rs → crates/metroflow-control/tests/metroflow_boundary.rs`
- [ ] 고정 파일을 그대로 복사해 제품과 독립 계산을 비교한다. 원본 SHA-256은 1fb6182f1f7e4a2cc58c6dba7bad175f79042e6377355027f22dc44f82e7964b. 108셀·109회전·무순환, 자유시간 0.1초 100회, 2개 이진 선택을 보존한다.
- [ ] v1.5.1에서 첫 시험 성공, 두 번째 하한 포함 실패와 종료코드 101을 확인한다. 컴파일 오류는 반례 재현이 아니다. 기준선 실패를 기록하고 실제 시험 등록은 C01–C02에서 해결한다. 이미 수정된 후손에서는 원본과 현재를 각각 실행한다.

### R01 비용의 정의

**최적화 대상과 계산 순서** · 선행 B01 · 근거 `R01/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_theory.rs의 bin_index_clamped, CTL/q10_tdsp.rs의 through_from_tin·replay_path`
- [ ] 고정 offer부터 시작 셀과 종점 셀을 한 번씩 포함한다. 유한 비음수 binary64 시각, 양의 자유시간, 비음수 지연, 강제 폐쇄 대기와 자발적 대기 금지를 명시한다. 원 구현 순서로 더하고 실제 나눗셈 후 floor와 0..1439 제한을 적용한다. b*는 같은 실행 규칙에서 허용된 전체 경로의 최솟값이다.
- [ ] 단순 셀 경로와 순환 허용 Walk, 하루 이후 지연 연장과 관측시간 검열을 구별한다. 실수 산술과 실행값이 다른 예, 시작=종점, 비연결, NaN, 무한대, 중첩 폐쇄를 표로 확정한다.

### R02 경계와 누적 오차

**오차가 분기 선택을 바꾸는 조건** · 선행 R01 · 근거 `R02/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs의 reverse_h_free_with_next와 admissible_f, B01 원시 비트`
- [ ] 연속합의 오차와 구간 선택 오차를 분리한다. 실제 도착 39599.999999999956초를 39600초로 넘기는 최소 오차를 비트 단위로 기록한다. 순전파 누적과 역순 거리 합의 차이, next_down 1회의 한계를 별도로 분석한다.
- [ ] 59→60초 역전, 39600 전후, 구간 내부 지연 100→0→100을 구성한다. 맨 끝점만 취한 규칙이 놓치는 최솟값을 제시한다. 허용오차로 구간 번호의 변화나 54초 오류를 숨기지 않는다.

### R03 기준 하한

**항상 안전한 탐색 하한** · 선행 R02 · 근거 `R03/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `R01 비용 계약, CTL/q10_tdsp.rs의 접두사 시각·반환 비용`
- [ ] 도달한 접두사 시각 t에서 이후 갱신이 유한하고 시각을 감소시키지 않으면 fl(t−t0)는 모든 연장의 비용 이하이다. 귀납과 동일한 뺄셈의 단조성으로 보인다. 뒤 시각 라벨을 앞 시각에 흡수하지 않는다.
- [ ] 양의 증가량이 표현 간격보다 작아 시각이 정체되는 경우까지 포함한다. 무한대·오버플로·검증 안 된 항은 명시적으로 거절하거나 안전한 기준으로 복귀한다. 엄격 증가를 종료 증명에 쓰지 않는다.

### R04 순방향 하한

**더 강한 순방향 하한** · 선행 R03 · 근거 `R04/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs의 through_env·open_exact·is_fifo_cell`
- [ ] 실제 셀 함수 A에 대해 E(x)=min{A(y) | 유효한 표현 시각 y≥x}로 정의한다. 집합 포함으로 E는 비감소, x≤t이면 E(x)≤A(t)이다. 순방향 합성으로 경로별 하한이 유지된다. 진입 대기 후 τ에서 현재 구간과 가능한 모든 후속 구간 첫 표현값의 최솟값을 구한다. 허용 도달 집합을 더 넓혀도 하한은 유지된다.
- [ ] 실제 bin 판정의 원상 경계와 폐쇄 합성의 단조성을 확인한다. 각 구간 내 단조성 증명이 없으면 R03으로 복귀한다. 미래 구간 완화는 하한 계산용이고 실제 대기 허용과 다르다.

### R05 역방향 제거 조건

**다른 모든 가지치기 전제** · 선행 R02 · 근거 `R05/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs의 backward_latest_entry·backward_prune·active_all_fifo·forward_single_label`
- [ ] 목표비용 U에 대해 fl(T−t0)≤U를 만족하는 최후 시각을 보수적으로 상계한다. fl(t0+U)를 정확한 역함수로 간주하지 않는다. 역상 구간 전체를 포함한다는 근거가 없으면 latest 제거를 끈다. 단일 라벨 경로는 합법성을 재생한 상한으로 사용한다.
- [ ] 자유시간 하한, 목표 셀 하한, 초기 후보, 역방향 제거, FIFO 조기 종료를 독립 검토한다. 보장 없는 항과의 max 금지. 각 항만 켠 경우와 모든 조합에서 경계 반례의 최적 접두사가 남아야 한다.

### R06 중단과 종료

**중단 가능한 탐색의 증명** · 선행 R03,R05 · 근거 `R06/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs의 solve_trip_inner, stop_reason, frontier_min_s`
- [ ] 미완료 상태 L=min(U, min 미탐색 접두사 하한). 확장 중 부모의 미생성 자식과 병렬 작업 중인 가지도 포함한다. 검증된 공통 하한만 max로 강화한다. 유효한 후보가 없으면 도달불가 증명과 탐색 미완료를 구분한다.
- [ ] SimpleCell 유한성, Walk의 0진행 순환과 안전한 상태 중복 제거를 별도로 처리한다. 단순히 U/min_free를 안전한 깊이로 놓지 않는다. 시간·공간·확장 한도 중단은 Unresolved이고, Exact는 모든 개선 경로의 배제가 증명된 때만 허용한다.

### R07 후회와 검열

**후회와 표본 경계** · 선행 R01 · 근거 `R07/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_theory.rs의 trip_regret_interval·outward_mean_regret, CTL/bin/metroflow-q10-policy-eval.rs`
- [ ] 실현비용 C에 대해 L≤b*≤U이면 [C−U]₊≤[C−b*]₊≤[C−L]₊이다. C 자체가 구간이면 각 끝을 사용한다. 표본 ID·가중치를 고정하고 방향 반올림으로 합산한다. 검열 통행은 86400초 제한 관측과 완주시간 추론을 분리한다.
- [ ] 빈 표본, 중복·누락, 도달불가, 검열, 오차 폭 0과 합산 순서 변경을 검사한다. 비제어군 24535건의 기존 검열 수를 최신 결과와 대조한다. 상한을 모르는 완주비용은 유한값으로 단정하지 않는다.

### R08 계산량과 병렬화

**탐색 비용과 스케줄링** · 선행 R04,R06 · 근거 `R08/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs의 solve_batch·TdspScratch, SIM/v1_road.rs, SIM/fabric_eval.rs`
- [ ] 전처리·탐색·재생·집계 시간을 분리한다. 스레드별 힙, 경로 이력, scratch와 전체 RSS를 계측한다. 단순 경로 전수 열거의 최악 비용은 지수 이상일 수 있다. 목적지 캐시 공유, 결정적 Rayon 병합과 SIMD의 동일성을 검토한다.
- [ ] 부동합 재결합과 fast-math를 근거 없이 허용하지 않는다. 실행 순서에 따라 시간 중단 결과가 달라질 수 있으므로 고정 확장 예산 시험과 운영 시간 예산 시험을 분리한다. 정확성 희생으로 속도를 얻은 후보는 폐기한다.

### R09 정책 식별

**각 정책의 주장 한계** · 선행 R07 · 근거 `R09/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `results/q10_release_recovery/C06/2/policy.json, CTL/q10_gate.rs의 verify_c06_policy`
- [ ] 혼잡 전파 ON 및 OFF 대 fixed, ON 대 uncontrolled를 각각 전체·피크에서 비교한다. 개선군 후회 상한이 대조군 하한보다 엄격하게 작을 때만 감소를 확정한다. 반대 방향과 겹침·접촉도 판정한다. ON과 OFF의 동일 실행 여부를 별도로 검사한다.
- [ ] 기존 고정 대비 INCONCLUSIVE 허용, 비제어 대비 감소 요구를 유지한다. 증거가 바뀌면 구 판정을 철회하고 출시 요건 미충족을 남긴다. 목표를 맞추기 위해 비교군을 교체하지 않는다.

### R10 검증 명세

**실험 전 검증 계약 고정** · 선행 R08,R09 · 근거 `R10/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `제안 artifacts/q13_route_certification/contract.json, 기존 artifacts/q10_release_recovery_20261214/Q10_VERIFICATION_CONTRACT.json`
- [ ] R01–R09 명제마다 입력, 단위, Rust 함수, 독립 기준, 반례, 실패 처리, 원시 지표, 합격조건과 예산을 결합한다. 동일 자료 재평가와 새 엔진 실행을 별도 행으로 지정한다. 비교할 CPU·CUDA 설정과 사전 지정 반복 순서도 기록한다.
- [ ] R10 이전에 구현 단계로 전환하지 않는다. 이론이 기각된 가속식은 비활성화 대상으로 명시한다. 증명 의무와 측정에 의한 유한 범위 검증을 분리한다. 잠근 뒤 기준 변경은 버전·사유·영향을 별도 기록한다.

## Rust 구현과 실험

### C01 독립 경로 열거

**전수검사와 회귀시험** · 선행 R10 · 근거 `C01/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `crates/metroflow-control/tests/{metroflow_boundary,q10_route_oracle,q13_oracle}.rs`
- [ ] 동봉 시험을 실제 tests에 배치한다. q13_oracle은 소형 유향 그래프의 모든 합법 경로를 결정적 순서로 열거한다. 제품의 through와 가지치기를 공유하지 않고 순차 f64 계산과 정확한 이진 유리수 진단을 분리한다.
- [ ] B01 최소값 재생은 직접 계산과 비트 일치해야 한다. 59/60, 33개 폐쇄, 합류, 사이클, 0진행, 잘못된 입력과 도달불가 사례를 추가한다. 수정 전 제품 실패를 숨기지 말고 C02까지 실패 시험을 로컬에 유지한 뒤 초록 상태로 게시한다.

### C02 안전한 기준 탐색

**기준 탐색 구현** · 선행 C01 · 근거 `C02/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs, crates/metroflow-control/tests/q10_route_solver.rs`
- [ ] 동일한 TripQuery·PathDomain·SolveBudget→TripSolveResult 인터페이스를 유지한다. 기준 모드는 R03 하한으로 시작하고 미증명 f_free·f_tgt·역방향 제거·조기 Exact를 배제한다. 모든 후보는 replay_path로 확인한다.
- [ ] 두 동봉 시험과 C01 전수검사에 모두 통과한다. 동일 시각·같은 셀이라도 방문 집합이 달라지면 SimpleCell 접두사를 합치지 않는다. 기존 B01과 새 B01 이름공간을 혼동하지 않는다.

### C03 가속 탐색

**가속식의 선택적 복구** · 선행 C02 · 근거 `C03/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs의 admissible_f, through_env와 역방향 함수, 제안 crates/metroflow-control/tests/q13_bounds.rs`
- [ ] R04–R05에서 증명된 항만 하나씩 도입한다. 기준 모드와 같은 입력으로 비교하고 가지치기 사유, 기준 시각, 하한, U, 구간 번호를 실패 시 남긴다. 비용 구간이 경계를 걸치면 모든 관련 분기를 포함하거나 보수적 하한으로 낮춘다.
- [ ] 각 접두사에서 실제로 가능한 최적 연장보다 하한이 크지 않아야 한다. 강화 식이 실패하면 이전의 건전한 구현을 택해 통합 시험을 계속한다. 54초 오차를 허용범위 확대로 처리하지 않는다.

### C04 중단과 재개

**중단·재개와 결정성** · 선행 C03 · 근거 `C04/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_tdsp.rs, 제안 crates/metroflow-control/tests/q13_budget.rs`
- [ ] 탐색 중단 시 아직 살아 있는 부모, 미처리 후보, 전선, 최고 합법 경로와 설정·자료 식별자를 저장한다. 방문 상태를 복구할 수 없다면 해당 통행만 재시작한다. 오래된 하한은 재사용하지 않는다.
- [ ] 확장 한도 0/1/직전/직후, 전선 포화, 시간 중단을 주입한다. 모든 결과가 참값을 포함하고 미완료 시 Exact가 아니어야 한다. 고정 예산에서 1·8스레드와 재개가 동일한 비용·상태를 반환해야 한다.

### C05 수치 반증 시험

**적대적 수치 시험과 증명** · 선행 C04 · 근거 `C05/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `crates/metroflow-control/tests/q13_bounds.rs, formal/metroflow_qim_theorems/MetroflowQim/ 아래 제안 Q13.lean 및 기존 CheckAxioms.lean`
- [ ] 60k 근방 표현값 및 ±1·2·4·8·16 ULP, 누적 길이 1·2·31·32·100·256, 0.1 및 인접값, 시간 0·86400과 겹친 폐쇄를 조합한다. 실패 시 시드·토폴로지·입력 비트와 최소 사례를 보존한다. R03–R06의 불변식을 명제화한다.
- [ ] 전수 가능한 그래프에서 거짓 Exact, 참값을 제외한 구간과 잘못된 도달불가가 모두 0이어야 한다. 기존 Lean 40개와 추가 정리의 가정·공리를 검사한다. 실수부등식만 증명한 경우 Rust 반올림 구현에 대한 증명으로 세지 않는다.

### C06 실제 정책 재계산

**원시 통행 재평가** · 선행 C05 · 근거 `C06/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/bin/metroflow-q10-policy-eval.rs, CTL/q10_theory.rs, results/q10_release_recovery/C06/2/policy.json`
- [ ] 고정 Q09, Q10에서 실제 사용한 C04 자료, 현 후보의 새 실행을 분리한다. 네 조건 각각 외출 28,613건·피크 8,433건의 ID를 검증한다. 기존 분기 활성 대조군도 보존한다. 기존 upper보다 빠른 합법 경로, 새 lower와 기존 upper의 모순, unresolved와 검열을 분리한다.
- [ ] 모든 통행의 경로 재생 가능성, 비용 구간, 상태, 스레드, 해시, 새·구 차이를 저장한다. 기존 Exact가 의심되는 행은 별도 확인한다. R09의 세 비교를 재산출한다. 미결을 승리로 표기하거나, 합성 반례를 실제 오류 건수로 환산하지 않는다.

### C07 Rust 계산 소유권

**연구 코드의 Rust 경계** · 선행 R10 · 근거 `C07/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `Q12의 tools/perf/autosim_metroflow/{law,agent,adapter,collect_q12}.py, 제안 CTL/bin/metroflow-q13-queue.rs와 crates/metroflow-control/tests/q13_queue.rs`
- [ ] Q12 참조식·제안 알고리즘·오차계산·벤치마크·집계의 소유권을 조사한다. D(t)=min(A′(t),D(t−1)+c)와 누적최소식을 동일 dyadic 입력에서 독립 비교한다. 채택한 계산은 Rust로 이관한다. Python 샌드박스가 필수인 제안은 격리 보관하고 제품 경로와 새 과학 실행에서 제외한다.
- [ ] CPU 제품 실행은 Python·NumPy 없이 가능해야 한다. 0용량, 지연, 펄스 시작·끝, 장기 보존, 기존 5개 보류 사례를 검증한다. Q12 미채택이면 제품과 CI에 해당 의존성이 없음을 확인하고 실험의 남은 이관 범위를 명시한다.

### C08 CPU와 GPU 비교

**Q12 성능 재검증과 선별** · 선행 C07 · 근거 `C08/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `SIM/v1_road.rs, SIM/fabric_eval.rs, SIM/gpu_edt.rs, SIM/gpu/edt.cu, CTL/bin/metroflow-perf-crossover.rs`
- [ ] Q12의 합산·CPU 거리변환·선택 CUDA를 독립 후보로 다룬다. 같은 입력·도구·저부하에서 ABBAAB 전부를 재측정한다. QIM coarse A/B 750.16/613.31초와 CUDA 14.08/16.68초는 과거 경합 자료다. 실행 전후 CPU 부하·GPU 사용·RSS와 일별 상태를 기록한다.
- [ ] 1.25/0.625초 각 세 쌍, 대상 가속 실행 6건 모두 600초 미만·4 GiB 미만, 상태·출력 동일 여부를 확인한다. 13개 지도×6회 출력, CPU와 GPU 전송 포함 시간을 확인한다. 미지원·미검증 CUDA는 채택하지 않는다. Rust 전용 계산 조건상 신규 CUDA C++ 커널은 기본 패치에서 제외한다. 최적화 기각 시 출시 기준 CPU로 재측정한다.

### C09 통합 시뮬레이션

**최종 구성 결합 시험** · 선행 C06,C08 · 근거 `C09/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/bin/metroflow-q10-{city-traffic,morphology,product-integration}.rs, SIM/v1_qim_engine.rs, frontend/src/metroflow_frontend`
- [ ] 최종 후보에서 10만 명·86,400초, 43,200초 재개, 1·8스레드, dyadic·causal·dedicated의 개별·결합·기본값을 실제 확인한다. 15개 격자 비교, 3개 경로 격자, 서비스 2×2, 형태 50·218건과 접근성·다음 수요의 연결을 확인한다.
- [ ] 기존 적용 범위의 7200초·8 GiB, 물리 장부와 교착, 63,884 차량과 30,020 서비스 분모, 미세화·완료 문턱을 유지한다. 실현 상태가 C06과 달라지면 해당 입력부터 재평가한다. 지도·차종·구역·검열 표시와 첫·중간·끝 프레임 잘림을 확인한다.

### C10 출시 판정

**검사기와 문서 교정** · 선행 C09 · 근거 `C10/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `CTL/q10_gate.rs, CTL/qim_plan.rs, 제안 CTL/bin/metroflow-q13-release-gate.rs, crates/metroflow-control/tests/q13_gate.rs, docs/qim/PLAN.json, README.md`
- [ ] 기존 PLAN을 바이트 보존한 뒤 새 후보 판정을 분리한다. 실제 원시 행→경로·구간→정책→제품 판정을 Rust로 재집계한다. 새 --root . --require-approved 모드는 승인 자체를 생성하지 않는다. 이전 판정과 시점이 다른 GitHub 발행 기록을 연결한다.
- [ ] 누락·중복·타 후보 해시·뒤집힌 구간·유효 경로가 더 빠른 Exact·미결 승격·920초 재봉인·검열 삭제를 모두 비정상 종료시킨다. 지표값과 서술이 충돌하는 기존 철회 문구를 활성 문서에서 정리한다.

## 독립 재현과 발행

### V01 격리 설치

**설치와 전체 시험** · 선행 C10 · 근거 `V01/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `Cargo.lock, .github/workflows/product-ci.yml, 배포 패키지와 신규 릴리스 노트`
- [ ] 선택한 커밋을 격리해 Rust workspace·Lean·프런트엔드·회귀시험과 실제 설치를 수행한다. 도구 버전과 빌드 옵션, 빈 HOME의 CLI, Python 격리 임포트, 화면 실행, 필수 CI와 패키지 SHA를 확인한다.
- [ ] 깨끗한 설치에 암묵적 로컬 경로, 이전 실행 파일, 모델 캐시, pycache가 끼어들지 않아야 한다. 실행하지 못한 필수 시험은 명시적으로 BLOCKED 처리한다.

### V02 독립 감사와 수정

**독립 감사와 수정 반복** · 선행 V01 · 근거 `V02/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `V01 후보 트리, B01 원본과 C01–C10의 입력·부정 시험`
- [ ] 독립 검산자가 원자료와 명세만으로 네 경로와 네 정책을 대조한다. 아직 보지 않은 경계 입력, 판정 조작, 혼합된 바이너리, 도움말과 설치를 공격적으로 검토한다. 최소 실패 → 원인 노드 수정 → 영향 검증 → 독립 확인을 반복한다.
- [ ] 매 회차 SHA와 결함·수정·재검증을 연결한다. A 구현 결함과 B 보호 계약 위반이 모두 0이며 필수 미실행이 없을 때만 통과한다. 단순히 경고를 지우거나 재시도 번호를 바꿔 승인하지 않는다.

### V03 후보 봉인

**후보 봉인과 복구 시연** · 선행 V02 · 근거 `V03/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `최종 후보 커밋, CI run, 설치 해시, 별도 release manifest와 릴리스 노트`
- [ ] 최종 코드·문서·버전·승인 내용과 Q12 채택 목록을 확정한다. 배포해야 할 정확한 트리에서 V01·V02의 영향을 받는 검사를 다시 하고 최종 SHA와 증거를 트리 밖에 결합한다. 변경이 없다면 중복 재실행은 생략한다.
- [ ] 직전 설치본 및 데이터 호환성 복원과 검증을 시연한다. 이전 버전에 인증 결함이 있음을 롤백 문서에 명시한다. 실패한 후보 또는 증거와 다른 트리는 게시하지 않는다.

### P01 원격 발행

**승인된 새 릴리스 발행** · 선행 V03 · 근거 `P01/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `origin/main, 연구 브랜치, 새 주석 태그, GitHub Release`
- [ ] 대상 버전·사용자 권한·브랜치 보호·필수 CI·태그 미사용을 다시 확인한다. 승인된 PR 경로로 병합한다. 병합 SHA가 달라지면 트리 동일성, 실제 배포 대상의 CI와 패키지 검사를 확인한다. 트리가 다르면 해당 V01/V02부터 재검증한다.
- [ ] 실제 배포 SHA에 새 태그를 달고 CLI·프런트엔드·manifest·노트·체크섬을 게시한다. 부분 성공이면 원격을 다시 읽고 누락 항목만 처리한다. 기존 태그 재지정·강제 push 금지. V03 이후 증거는 원격 트리를 오염시키지 않게 별도 보존한다.

### P02 배포본 재검증

**원격 재설치와 종결** · 선행 P01 · 근거 `P02/<attempt>/receipt.json`

- [ ] 대상 파일과 입력을 고정한다. `게시 URL, 원격 main·태그, 최종 사용자 설치물`
- [ ] 캐시 없는 경로에서 원격 태그와 실제 게시 자산을 다시 받는다. peeled SHA, CI, 설치 해시, 빈 HOME의 CLI·프런트엔드·대표 시나리오, 태그 소스의 동봉 반례 두 시험과 배포 판정을 검증한다. 후속 main 변경은 조상 관계로 구분한다.
- [ ] 모두 성공할 때만 RELEASED_VERIFIED다. 불일치 시 완료 주장을 철회하고 권한 내 복구 후 새 버전으로 교정한다. 후속 검증 기록은 설치한 커밋 외부 또는 연구 ref에 남기고 최종 URL·SHA·한계·복구 경로를 보고한다.

## 명령과 기대 결과

- B01과 C01–C05는 `git research cargo test --locked -p metroflow-control --test metroflow_boundary -- --nocapture`로 B01 실패와 C02 이후 2/2 성공을 대조한다. C01부터 각 신규 tests 파일은 `git research cargo test --locked -p metroflow-control --test q13_oracle`처럼 해당 파일 stem을 지정한다. C03은 q13_bounds, C04는 q13_budget, C07은 q13_queue, C10은 q13_gate다. 해당 기능이 격리되어 미채택이면 그 이유와 제품 경로에서 제외된 증거를 기록한다.
- C05와 V01은 `git research cargo test --locked -p metroflow-control --test q10_route_solver --test q10_route_oracle --test q10_theory_suite`, `git research cargo test --locked -p metroflow-rust --test q10_event_skip --test q10_systematic_counts`, `(cd formal/metroflow_qim_theorems && lake build && lake env leanchecker MetroflowQim.Theorems && lake env lean MetroflowQim/CheckAxioms.lean)`을 포함한다. Q13 정리 모듈도 빌드와 공리 목록에 포함한다.
- C06은 기존 `metroflow-q10-policy-eval <ROOT> <BINS_DIR> <Q09_RAW_DIR> <WORK_DIR> <OUT_JSON> <INPUT_COMMIT> <C02_SHA> <C04_SHA>`의 계약을 확인한다. 원본 결과에 덮어쓰지 않는다. Q10 자료를 새 엔진 자료와 분리하고 필요하면 같은 인수 계약의 Q13 실행기를 만든다. 보호된 과거 해시를 새 파일에 그대로 복사하지 않는다.
- C08–C10은 `git research cargo test --locked -p metroflow-control --test q10_perf_reaggregation --test q10_product_integration --test q10_morphology_loto --test q10_release_gate`를 기존 버전 재현용으로 유지한다. 변경된 계획 계약은 해당 버전 시험에서 검증한다. V01은 `git research cargo test --release --workspace --locked --offline --no-fail-fast`와 실제 product-ci.yml의 프런트엔드 명령까지 포함한다. 필수 실패·누락 0건을 원시 로그에서 확인한다.
- V03과 P02의 검증 명령은 승인된 새 버전 바이너리의 `metroflow plan validate --root .`와 `metroflow-q13-release-gate --root . --require-approved`다. 버전, 대상 트리, 필수 증거 수와 최종 결과를 확인한다. 이전 검사기로 새 버전을 통과시키지 않는다.

## 수학적 참고

- [Higham, The Accuracy of Floating Point Summation](https://doi.org/10.1137/0914050) 및 [Rump, Error Estimation of Floating-Point Summation and Dot Product](https://www.tuhh.de/ti3/paper/rump/Ru11.pdf)는 합산 오차를 검토할 출발점이다. 불연속 지연표의 구간 선택까지 유효한지는 R02부터 별도로 증명한다.
- [Dean, Shortest Paths in FIFO Time-Dependent Networks](https://people.csail.mit.edu/bdean/tdsp.pdf)과 [Orda & Rom](https://doi.org/10.1145/79147.214078)의 대기·FIFO 전제를 실제 모델과 대조한다. Q13의 순방향 완화는 R04의 조건에 한정한 연구 가설로 검증한다.
