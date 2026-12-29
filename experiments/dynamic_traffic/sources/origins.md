# MetroFlow의 초기 질문과 검증 가능한 범위

## 초기 기록

2026년 3월 26일 최초 저장소 문서의 문제 제기는 “도로를 하나 더 놓아도 왜 같은 교량과 나들목이 다시 막히는가”로 요약할 수 있다. 이 문장은 기록의 해석이다. 개인 대화 원문의 직접 인용은 아니다. 당시 설계는 약 10만 명의 시민과 일과를 보존하고, 서로 다른 도로를 선택하는 움직임이 합쳐져 혼잡을 만들어 가는 과정, 그 혼잡이 다시 다음 선택과 입지에 미치는 영향을 추적하려 했다. 우회로를 추가한 직후의 완화와 뒤따르는 부분적 수요 반등을 함께 시험하려는 의도가 이미 적혀 있다.

- [최초 문제와 성공 기준, 3–47행](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/PRD.md#L3-L47)
- [초기 도로·토지 이용 생성, 3–34행](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/CITY_GENERATION_DESIGN.md#L3-L34). 지형의 장벽, 도로의 위계, 주거·업무·상업·산업·여가의 위치를 함께 생성한다.
- [초기 교통 설계, 17–35행](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/TRAFFIC_DYNAMICS_DESIGN.md#L17-L35). 차량이 빠져나가는 속도는 상류가 보낼 수 있는 양, 하류가 받을 수 있는 양, 교차로가 통과시킬 수 있는 양 중 가장 작은 것으로 제한된다. 교통, 길 찾기·접근성, 입지의 반응 시간을 구분했다.
- [경로 선택, 7–38행](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/ROUTING_AND_LEARNING_DESIGN.md#L7-L38). 하류 밀도·대기열·교차로 압력·주변 방향의 기억·긴급성을 포함하는 능동물질 비유가 초기 설계에 등장한다. 현 실행에 각각이 적용됐다고 추정할 수 없다. [2026년 12월 5일의 후속 제안](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/docs/adaptive_routing/RESEARCH_PLAN_KO.md#L3-L9)은 내부 상태와 선택의 상호작용을 별도 연구 문제로 명시한다.
- [관측 화면, 3–34행](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/049236458fdb5a7e327b0e494ab5f5cc3ad25b61/docs/VISUALIZATION_AND_UI.md#L3-L34). 왜 막히는지, 언제 바뀌는지, 어느 조치의 효과인지를 읽을 수 있게 하며 관측 간격에 따른 착시를 경계한다.

## 선행 관측 두 가지

이하 수치는 전부 103,000명 규모의 과거 합성 계곡형 실험에 속한다. 지금의 세 도시 우회로 실험과 분리해서 기술해야 한다. 원자료 재실행 대신 해당 발행판에 담긴 표와 계산식 및 해시를 대조했다.

1. 같은 출발 일정·목적지에 대해 출발할 때만 경로를 선택한 두 하루를 대조했다. 외향 승용차 통행 각 46,357건에서 요청부터 완료까지 평균은 677.58→642.36초, 95백분위는 1,247.59→1,101.11초, 최댓값은 2,244.47→3,146.87초였다. 두 집단 각각의 최댓값이므로 같은 사람의 악화를 뜻하지 않는다. [원자료](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/artifacts/q05_integration_20261205/comparison.json) SHA-256 3b660f4d5b8a693aebdb9a48cb7bad03cc00ac9893d3be0ecde641d21024b895.
2. 별도의 장기 대조에서는 인구를 고정하고 교량 추가 H와 서비스 목적 통행의 시차 적응 A를 0과 1로 바꾸어 네 경우를 비교했다. 서비스 목적 통행은 대중교통 승객 수와 다른 양이다. [먼저 병목이 06–10시뿐인 설정](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/artifacts/qim_q04_entry_closure_20261204/C05/V1_NEGATIVE_WITNESS.json)에서는 이산화된 물리 입력이 고정되어 수요 교호작용이 0임을 판정했다. 이후 일수를 실측한 것이 아니다. [새 실험](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/artifacts/qim_q04_entry_closure_20261204/full_q04_contract_v2.json)은 양쪽 병목을 모두 06–24시로 연장해 서비스 외출 10–11시·귀환 13–14시와 겹치게 했다. 입구 대기와 교차로 지체를 미완료분까지 합산한 차량초 Y에서 Y00(0)−Y10(0)=535214.0295909634이며, 10–12회 갱신에 걸친 Y01−Y11의 합은 1193403.82273012다. 이를 3으로 나눠 비교하면 148.67056→110.50035 차량시간이 절약되고, 초기 절감분 중 25.67436%가 사라진다. 후기 세 번에 걸친 (D11−D10)−(D01−D00)의 합은 서비스 목적 이동 신청이 +74명, 도로 차량 진입 요청이 +60회였다. 5초 격자의 같은 적응 경로 입력을 2.5초로 재평가해 부호가 유지됐다. 독립적인 두 적응 경로나 연속 극한 결과로 확대할 수 없다. [산식](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_verify.rs#L1107-L1148) · [관측 자료](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/artifacts/qim_q04_entry_closure_20261204/C09/executions/effects_verification.json) SHA-256 c703cb3effbc521bf6cb18b7853d1c7cff607b166e28b45675a54f0137c6cda5. 단위 변환 및 감소율은 Rust로 별도 검산했다.

## 이번 비교의 과학적 해석

우회로의 새 용량이 병목 상류의 저장 공간을 언제 비워 주는가. 그 빈 공간이 연이어 전달되어 다른 구간이나 반대편 이동의 지체까지 바꾸는가. 기존 경로만 한산해지고 같은 수의 차가 다른 대기열로 옮겨 갔는가. 이를 가르려면 동일한 수요와 출발 달력에서 물리적으로 같은 단면을 정의하고, 그 단면의 기존 통과량·우회 통과량·합계의 누적곡선, 합류 직후의 점유, 미완료를 포함한 차량시간과 장시간 지체를 함께 제시한다. 신설 도로가 다중 구간이라면 한 경계만 세고 회차 중복을 명시한다. 하루 대조의 이용률 증가만으로 유발수요·브라에스 역설·실증적 보편성을 결론 내리지 않는다. 지형별 요일·주민 분포가 다르면 시간대별 반응을 각 도시의 짝 안에서 우선 비교한다.

이렇게 고정 수요에서의 재배치, 작은 용량 변화가 순환 정체를 풀 수 있는 이산 공간 제약, 시차를 둔 적응의 부분 반등을 분리하는 것이 이 연구의 검증 가능한 기여다. 보편적 최초성이나 세 도시 모두의 효과 방향은 원자료 없이 단정할 수 없다.

## 원고 수요식과 단위의 보충 근거

- [반응함수와 갱신](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs#L248-L295), [서비스 비용의 분모와 미완료 벌점](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs#L380-L400), [통학 배분 후의 정수 상한](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs#L226-L238). 위 effects_verification.json에 기록된 공통 기준은 957.3480690135833초, r0=0.15, alpha=0.5, theta=6553.722431713229초다.
- [대기합 정의](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_entry.rs#L228-L245). comparison.json의 양쪽 road_ledger_by_class 각 세 행에서 인덱스 2와 3을 Rust로 각각 합산. 교량 추가 전 37,202.978438895254 및 2,630,051.463905516 차량초, 추가 후 59,212.59811283004 및 2,072,827.8146406177 차량초. 양쪽 총 대기 차이 535,214.0295909634 차량초가 선행 adaptation 실험의 초기 비교와 일치한다.
- [승용차의 경로 변경 조건과 비용 갱신](https://github.com/cosmosapjw-quantum/urban_traffic_demo/blob/ec2c763fdfcb5a01564d390280cdef4154f508f6/crates/metroflow-rust/src/v1_qim_route.rs#L1-L31). 출발 시 지체가 절대 문턱 이상이며 예상 이득이 절대 문턱과 상대 문턱을 동시에 넘어야 한다. 과거 실험의 경로 변경은 출발 때에 한정된다.
