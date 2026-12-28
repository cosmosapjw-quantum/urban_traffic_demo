# Q17 독립 회귀 시험과 승인 계약

[CASES.tsv](CASES.tsv)는 정상 대조 17개와 거부 대조 72개를 지정한다. `expect`는 Q17에 도입할 안정된 판정 코드다. v1.5.5에서 관측한 기준값과 추가 시험을 함께 수록했다. Q17 실행 결과는 각 시도에서 별도로 생성한다.

## 공통 실행 경로

기준 코드는 태그 v1.5.5(`c5c0d05700439e42a7357c37483432f77e813c29`)이고 공개 후 증거는 `3d895b500c0ee739732936fe2c372d1e5de26567`의 [Q16 결과](https://github.com/cosmosapjw-quantum/urban_traffic_demo/tree/3d895b500c0ee739732936fe2c372d1e5de26567/results/q16_release)다. 아래 `R`은 해당 결과 디렉터리, `W`는 보관한 Q16 실행 자료의 `work`, `B`는 검증한 설치본의 `bin`이다. G는 `coarse`와 `fine` 각각을 뜻한다. 시험별 외부 입력과 지문은 B00에서 찾아 고정한다. 쓰기는 매번 새 임시 사본으로 제한한다. 하드링크와 외부 심볼릭 링크를 따라 원본을 바꾸지 않는다.

1. 과거 실행기에서 정상 사례가 실제로 통과하는지 확인한다. 한 조건만 변이한 뒤 대조군을 복원해 다시 통과시키고 사본을 격리한다. 복합 반례는 단독 변이의 결과도 보고한다. 알려진 오승인, 원래 거절된 대조, 이번에 제안한 신규 시험을 구분한다. 과거 증거가 없으면 합성 사례에 한정해 표시하고 실자료 재검증까지 열어 둔다.
2. `crates/metroflow-control/tests/q17_contracts.rs`를 새 Rust 통합시험으로 구현한다. `CASES.tsv`의 각 ID를 소문자로 바꾼 최상위 시험 하나씩을 둔다. 매크로 사용 시 매개변수에 사례 ID를 정적으로 고정한다. 기대 코드를 제품의 실제 출력에서 만들지 않는다. 시험은 공개 API와 CLI를 모두 거치며 각 계층의 입력·결과·로그 지문을 남긴다. 합성 자료는 일반 CI에서, 도시·후보·배포본은 격리된 수용 환경에서도 전수 실행한다. CI 결과에 없는 실자료 커버리지를 합산하지 않는다.
3. POS는 정상 종료·예상 값·산출물 일치, NEG는 지정한 검증 단계·필드·코드의 일치와 잘못된 승인·반출·게시 0건을 요구한다. 거부는 Rust 오류 유형 또는 CLI의 구조화한 사유와 지정된 비정상 종료값으로 확인한다. 안전한 캐시 재계산 경로는 **검증기의 거부 기록**과 함께 `reused=false` 및 새 실행 증거를 확인한다. 툴 누락, 빌드 실패, 타임아웃, panic, 필터 0건, 다른 이유의 실패는 해당 목표를 충족하지 않는다.
4. 호출과 결과를 분리해 `case, variant, grid, trial, stage, source_sha, binary_sha, fixture_sha, delta_sha, expect, observed, field, rc, side_effect, log_sha, verdict`를 기록한다. `variant`에 API·CLI·합성·실자료를 구분한다. 한 행에서 양 격자·다중 배율·설치본 검증을 요구하면 하위 실행을 모두 기록한다. 사전 등록한 키 집합과 **완전 일치**해야 한다. V02는 별도 Rust 참조 구현으로 원본에서 기대값을 재구성한다. 공유 금지 대상은 제품 판정 함수, 그 함수가 생성한 기대표, 동일 실패 경로를 그대로 복사한 검증기다.

통합시험을 추가한 뒤 저장소 루트에서 다음 명령으로 기존 회귀와 신규 표본을 재현한다. `running 1 test`와 정확한 이름을 확인하고 전체 시험에서도 89개 ID의 실제 실행을 별도 대조한다. 실행 자료가 부족한 환경에서 기능 시험 통과를 실자료 합격으로 기록하지 않는다.

```bash
set -euo pipefail
for mode in debug release; do
  opts=()
  if test "$mode" = release; then opts=(--release); fi
  for src in crates/metroflow-control/tests/{q14_review,q16_c*,q17_contracts}.rs; do
    test -f "$src"
    suite=$(basename "$src" .rs)
    cargo test --locked --offline "${opts[@]}" -p metroflow-control --test "$suite" -- --test-threads=1
  done
done
cargo test --locked --offline --release -p metroflow-control --test q17_contracts -- d08_n01 --exact --nocapture
```

기존 `q14_review` 7건, `q16_c01_graph_domain`부터 `q16_c09_release_gate`까지 8개 묶음 22건의 이름과 의미를 유지한다. 구판 유한 경로와 매우 큰 비용, 공개 그래프 오류, 엄격 JSON 중복 키, 원시 셀 보존, 2단계 HTML, 설치 검증을 축소하지 않는다. 실제 전수 집계 전에 시험 목록과 무시·필터 내역을 수집한다.

## D01 · C01과 C09 · 승인 증거의 실제 내용

기준 명령은 `"$B/metroflow-q16-release-gate" --root "$copy" --require-approved`다. `copy`는 검증된 저장소의 별도 복원본이다. `R/V02/2/mutations.tsv`의 36개 PASS를 모두 FAIL로 바꿔서 Q16의 허위 승인을 재현하고, `R/C08/1/coarse_branches.tsv` 끝에 개행을 추가한 별도 사본에서 후보 해시 거절을 확인한다. 새 검증기는 일회용 Q17 시험 후보에도 같은 조작을 반복한다.

- **바이트 경계.** N01·N09·N10·N11은 외부 기준을 고정한 상태에서 파일만 교체한다. N11은 묶음 내부의 참조 지문까지 모두 갱신하고 독립 보관한 루트만 유지한다. `audit.tsv → A*.json·J01.json → artifacts[].file`의 실제 바이트를 재귀 확인한다. 경로 이탈·링크·중복·모호한 상대경로·순환을 막고 실제로 검증한 바이트를 파싱한다. 설치 목록 자체와 설치된 각 파일을 고정된 배포 신원에 연결한다.
- **내용 경계.** N02–N08은 별도 합성 후보에서 외피와 내부 지문을 합법적으로 생성해 해당 오류에 도달하거나 의미 검사 API를 직접 호출한다. 중복 ID 검사를 누락 검사보다 먼저 한다. 확인서 내부 SHA가 맞아도 FAIL 한 건, 표본 누락, 다른 후보 판정이면 승인하지 않는다. 실제 제품 CLI에서도 그 사본을 거절해야 한다. CLI에서 먼저 발생한 외피 오류로 내부 의미 시험을 대체할 수 없다.
- **시간 경계.** 승인 시점에는 이미 생성된 증거만 고정한다. V02가 자기 자신의 최종 결과를 참조하는 구조를 피하도록 고정된 시험용 후보를 변이한다. 실제 V02 결과 전체의 바이트와 의미는 후속 독립 승인 단계에서 검증한다. 발행 후 증거는 이전 승인 지문에 연결해 별도 검증하고 과거 승인 입력을 소급 변경하지 않는다.

## D02 · C02와 C08 · 증명 검증기

기준 입력은 `R/C07/1/${G}_{domain,prefix}.json`, `R/C08/1/${G}_{branches.tsv,minimum.json}`, `W/c07/$G/trace_40500_on.json`이다. `metroflow-q16-causal verify --domain … --prefix … --branches … --minimum …`와 `verify-trace --trace …`를 분리 실행한다. Q16 양 격자에서 오승인한 7가지 반례는 N01–N06과 N09다. N11은 거절되던 대조다. 분기 파일은 1부터 센 열 3·5·7의 헤더를 먼저 확인한다.

N07은 빈 배열, N08은 미결 경계만 남겨 따로 검사한다. N09 복합 사례는 빈 추적을 먼저 보고해야 한다. 모호한 경계가 있으면 결론 미확정으로 기록하고 승인을 중단한다. 허용 길이의 SHA도 해당 실행 영수증과 비교한다. 구판의 필드 누락이 Q17 검증을 가리면 완전한 소형 Q17 양성 번들에 동일 결함을 이식한다. N14의 32·130은 Q16 고정 표에 대한 산술 대조다. 교정 후 실제 표에서는 독립 열거로 찾은 해를 하나씩 빼서 다시 검증한다.

## D03 · C07과 C08 · 최초 합법 진입

[개입 명세](CAUSAL_KO.md)에 따라 `crates/metroflow-rust/src/v1_qim_road.rs`의 후보 생성부터 갱신까지 순서를 추적한다. `W/c08/$G/pb_m34_86400/trace.json`의 차량 26702 첫 보류와 C07 사실 경로의 동일 시각 거절을 맞춘다. 40,191.25초에는 길이 부족이고 사실 진입은 약 40,194.940551초다. 이 시각을 다른 반사실 경로의 강제 발동 시각으로 쓰지 않는다.

N01–N07은 변이한 사건 기록을 독립 판정기에 공급해 오류 코드를 확인한다. N01의 과거 시각은 활성 창 시작 전이기도 하다. 공간 부족을 단독 검사할 때는 해당 사건을 포함하도록 창을 넓힌 소형 대조도 함께 사용한다. 원래 창에서는 조기 발동의 시간 위반도 따로 확인한다. N06의 해제 시각은 해제 목표 이상인 첫 합법 처리 경계다. 교정한 엔진 자체에는 동일 조건을 주되 금지 사건의 발생 수가 0이어야 한다. 첫 합법 승자가 나오기 전의 상태·큐·경합 순서와 난수 소비를 비교한다. 반복 대기 확인과 첫 발동 횟수를 구분한다. 34와 160 양쪽 해제 시각 민감도, 미발동 기회, 실제 예방과 물리적 충분조건의 차이는 C08 전체 열거에서 검증한다.

## D04·D05 · C05와 C04 · 캐시 의미와 입력

아래 `p`는 `$W/c09/city_traffic/cfl/fabric_compact_river_s11/1.25`, `ex`는 연결 도시 Q09 `input/connected/closure0`의 경로 접두다. `tmp`는 새로 만든 빈 폴더다. 기준 실행과 캐시 적중은 같은 입력 및 캐시 경로로 실행한다. 최초 생성용 명령은 아래와 같다.

```bash
"$B/metroflow" --bin-dir "$B" qim-exec-replay --manifest "$p/prepared/manifest.json" \
  --mm "$p/mm.json" --city "$p/prepared/city.json" --threads 1 --until 120 \
  --digest-times 30,90,120 --cache-dir "$tmp/frames" >"$tmp/frame-receipt.json"
"$B/metroflow" --bin-dir "$B" qim-exec-replay --manifest "$ex.manifest.sparse.json" \
  --mm "$ex.mm.json" --threads 1 --until 26400 --digest-times 10000,25200,26400 \
  --cache-dir "$tmp/active" --trip-table-out "$tmp/fresh.csv" >"$tmp/trip-receipt.json"
```

변이마다 영수증이 가리키는 임시 항목을 원상 복원하고 `index.json`의 `artifacts`에서 해당 항목의 바이트 수와 SHA-256도 갱신한다. 캐시와 독립된 관측 증거나 직접 재생 결과를 기준으로 한다. 지문 단계에서 일찍 거절된 경우 내용 검증 함수에도 변이 데이터를 직접 주어 두 경계를 모두 확인한다.

- **D04.** `qim_exec_replay.rs`와 `qim_frame_audit.rs` 양쪽을 검사한다. `spatial.json`의 `frames[0].state_sha256`와 `day.json`의 `state_digests[0].sha256`를 따로, 함께 바꾼다. `temporal.json`의 90초 행 삭제는 실제 스키마의 시간축을 확인한 뒤 수행한다. 화면 미생성 경로에서도 시간축·수치·대상 요청을 확인한다. 장시간 실험은 기본·통합 화면별 900초 간격 96시점, 1·8스레드, 43,200초 저장과 재개를 대조한다. 직접 HTML 게시 차단과 정상 `--pending-html` → Python 화면 렌더 → `--html-file` → 적중도 유지한다.
- **D05.** `trip_table.csv`는 차량 ID로 찾아 `entered`와 `leg`를 따로 바꾼다. 입력에서 정적 열을, 독립 여정 사건에서 시각과 관측 가능 여부를 결정한다. 미지원 값, 대기 중인 차량, 완료된 차량의 규약을 분리한다. v1.5.5 기준 Q09는 30,297개 데이터 행이며 차종 0, 차량 45의 출발·진입·이탈·완료 순서와 각 시각을 보존한다. 반출 경로를 매번 바꾸고 수정된 바이트가 유출되지 않는지 대조한다. N07은 구판에서 실증하지 않은 경쟁 조건에 대한 추가 시험이다. 합성 자료의 읽기와 봉인 사이에 Rust 동기화 장벽을 두고 교체한다. 입력을 미리 고정해 교체가 무효인 구현은 최초 바이트의 정확한 봉인과 새 요청 재사용 거부를 증명하고, 거짓 사후 봉인을 검증기에 전달해 `INPUT_CHANGED`를 확인한다.

## D06 · C03 · 원장과 단위

`diamond9`의 지평은 7,200초, 관측은 3,600·7,200초다. 다음은 v1.5.5 설치 루트에 `example/diamond9.json`이 있는 경우의 재현 명령이다. 해당 입력과 설정의 지문부터 기록한다.

```bash
spec='kinematic-wave;admit=offer;wait_clock=offer;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;adaptive=finite;activity_tau=120;activity_kappa=1;info_latency=60;policy_seed=7;enroute=on;route_spillback=causal'
METROFLOW_QIM_TRIP_TABLE="$tmp/dia.csv" "$B/metroflow-qim-run" --threads=1 \
  "$B/../example/diamond9.json" 7200 "$tmp/dia.json" 3600,7200 "$spec"
"$B/metroflow" --bin-dir "$B" qim-ledger "$tmp/dia.json" --until 7200 --digest-times 3600,7200
```

모든 시각에서 셀·차종·전체 합계를 독립 합산한다. N01은 도로가 비어 있다는 모순을 정점 중복보다 먼저 검사한다. N07과 N08은 실제 순환이 확인된 별도 표본을 써서 방향·선두의 대응을 확인한다. Q09는 D05 명령의 `day.json`을 쓰며 기준은 3,507 = 1,671 + 109 + 1,663 + 64다. N06은 완료 1대 감소만으로 보존 잔차가 0일 수 있으므로 신뢰한 독립 시각별 여정 또는 재생 결과와 대조하는 단계에서 판정한다. 단독 원장이 제공하지 않는 정보로 합격을 추론하지 않는다.

배율은 지원 범위 1–64와 요청 설정을 각각 검증한다. 엔진이 행별로 보관하는 원자와 보고하는 차량의 정의를 먼저 고정하고 실제 r=1·2·64 소형 실행에서 두 단위로 재계산한다. Q16의 `on_road × r` 표기와 원자 수 직접 합산 차이를 시험 없이 한쪽으로 맞추지 않는다.

## D07 · C06과 C10 · 계측

`R/C10/4/profile.json`의 `lanes[G]` 각각과 `W/c10/$G/attempts.jsonl`을 읽는다. 단일 격자 JSON을 `"$B/metroflow-q16-perf" reaggregate "$lane"`에 준다. 과거 자료는 두 격자 합계 16회 중 14개 채택·2개 폐기다. 시도별 슬롯·재시도 번호, A·B·P, 실행기 지문, 설정, 종료 코드, CPU 원시 계수와 시각, 4개 상태의 시각·해시를 대응시킨다. 빈 배열이나 공란 중앙값은 동치나 속도비의 증거가 될 수 없다.

N03은 슬롯이 있어도 군이 다른 경우, N04는 슬롯 자체도 사라진 경우다. N07은 정상 실행에서 차이가 날 수 있다는 사실을 허용하면서 허위 동치 주장을 거절한다. 실제 차이를 재집계할 때도 동치를 전제하는 후보 승인 단계는 실패해야 한다. 재개 시 폐기 이력까지 재독해 각 슬롯의 허용된 시도 하나만 집계한다. `PATH`에서 Python을 찾을 수 없는 환경도 시험한다. 신규 측정의 실제 시도 횟수와 처리 시간을 과거 수치에 맞추지 않는다.

## D08 · C01·C09와 V02 · 실패 이유의 독립성

Q16의 `R/V02/2/mutations.tsv` 36행을 별도 고정 자료로 보존한다. 과거 M26–M30은 기대 문자열이 비어 있었다. 분기 미확정, 더 작은 해 삽입, 동률 해 누락, 접두 불일치, 충분집합 교체의 각각에 대해 정상 입력과 단일 변이, 검사 위치와 구조화된 코드를 실행 전에 명시하고 다시 검증한다. 원래 잘못된 이유로 거절됐는지는 미확정이다.

- **M32·M33**은 D06의 `diamond9`를 쓴다. 정상 두 시각에서 마지막 차종별 `completed[0]=999`와 마지막 `stuck_census` 삭제를 각각 독립 실행한다. 구판 정상 기준은 car 이탈 8대이며 거부는 `999 > exited 8`과 `missing stuck_census`에 대응해야 한다.
- 정상 원장에만 3개 시각 `1800,3600,7200`을 요구해 시간 오류를 따로 확인한다. M32와 M33 각각에 잘못된 시각을 겹쳐 같은 선행 시간 오류를 강제로 만들고 그 로그를 내용 오류로 인용한 가상 결과를 심사한다. 심사기가 `REASON_MISMATCH`로 거절해야 한다. 시간 오류 검출만으로 원장 결함 수정을 판정할 수 없다.
- 검사기 자체의 시험에는 정상·실패한 대조군, 빈 기대 코드, 패닉 및 실행 0건을 담은 독립 합성 기록을 사용한다. 실패한 내부 실험과 그 실패를 정확히 분류한 외부 시험의 종료값을 구분한다. V02는 사전 등록한 사례 전체와 과거 회귀를 재실행한 뒤 독립 신규 변이를 추가한다. 실패 시 원인 노드부터 수정하고 변경된 입력에 의존하는 결과를 다시 생성한다. 기존 실패 기록과 당시 판정은 유지한다.
