# MetroFlow QIM-KW 개발 정본 v1.3.0

2026-12-02 사용자가 QIM-KW로 개발 기반과 수용 하네스 전환을 명시적으로 승인했다. 주 연구·제품 실행 계획은 이 디렉터리의 PLAN.json이다. 원본 exact V03의 수용 기록은 24h 0/9, refinement 0/3, Valley 25,760 s이며 연구·참조 용도로 동결한다. 과거 판정과 체크포인트 및 docs/v1/PLAN.json의 바이트는 그대로 보존한다. AKM/AKM4의 정본은 해당 역사적 연구를 재현하는 권위로 남는다.

최초 PRD(0492364)와 Constitution(6524500)은 설명 가능한 100k 도시 교통·접근성·도시발전·행동/학습, 결정론적 재현, SI 단위, 보존 및 지연 피드백을 목표로 했다. 당시 이후 추가된 원본 interval-FIFO 표현 및 bit identity는 현재 QIM 모델과 구분한다. 전환 근거는 QIM 구조 감사, G0–G8, routing, multimodal, LUTI 보고서와 174cffac의 실제 세 도시 36일 검증이다. 현재 QIM은 finite footprint, kinematic wave, node supply, offer 시각, 전체 요청 분모를 보존한다. 원본 모델과의 차이는 버전·모형 정체성으로 기록한다.

## 수용 시험

동일한 동결 matrix의 River weekday 17, Coastal weekend 41, Valley weekday 7. 모집단 100,000, horizon 86,400 s, 각 3개의 실제 독립 프로세스, 각 wall <= 7,200 s 및 peak RSS, address-space <= 8 GiB. 공급은 arterial-high의 고정 노선·서비스다. 기준 시나리오는 동결된 seed·OD·calendar를 사용한다. Q03 행동 후보는 공통 전일 관측으로 mode share, destination weight, outward departure profile만 갱신하며 모집단·목적별 연속 수요·기회 stock·도로·서비스·법을 보존한다. 각 후보의 반복·격자 비교·재시작은 동일한 갱신 입력을 사용하고, 격자 비교에서는 step 및 파생 identity만 바꾼다. QIM integerization 계약과 불확실성은 독립적이다. 완료/미완료/미도달/미지원 요청을 모두 기록하고 stranded는 unfinished의 부분집합이다. 0명 미관측의 평균은 미정이다. 모든 자료는 manifest static/city identity, 법·run spec, sidecar identity, 실행 바이너리 SHA-256에 묶는다. 원래 6 GiB 내부 표현 회계와 event quota는 역사적 exact 계약이다. QIM의 물리 및 자원 한계와 별개로 해석한다.

기본 법은 검증된 QIM-KW offer wait clock 및 live-transfer dispatch다. 기존 pass 법은 명시적 대조군으로 남긴다. 후보의 수용 시험은 5 s 세 번의 상태 hash 및 수송/접근 장부 재현, 8h 동일 고정 input의 10/5/2.5 s refinement, 28,800 s 체크포인트의 새 프로세스 resume로 구분한다. T04 평균 허용오차 max(1 s, finer mean의 2%), 누적 완료곡선 최대차 2% 당일 demand. T04는 car outward/return release→completion, road offer→exit 평균을 비교한다. 8h hourly sink의 누락·중복·순서 오류는 거부하고 0–7의 누적 곡선을 비교하며 분모는 같은 도시 dt5 full-day vehicle trips offered이다. Outward 평균은 양 수치 모두 정의돼야 한다. 주말 Coastal의 동결 달력에서 8h에 세 격자 모두 완료된 자동차 외출 통행이 0이었으므로 초기 v1.0.0 수용 결과는 FAILED로 둔다. 1.1.0은 Coastal만 43,200 s(12h)까지 같은 행렬·공급·격자와 차량 수 분모로 관측한다. 허용오차는 변하지 않는다. Valley/River의 8h 결과와 Coastal의 12h 결과를 결합한 개정 수용 기록은 VERIFIED_SCOPED이다. 기존 실패 receipt와 추가 비교의 모든 원자료 SHA를 보존한다. 다른 평균은 양 arm 모두 완료가 없을 경우에만 N/A를 기록한다. 동일 도시·서비스·시드의 실험이어야 한다. 무자료·미실행·failure는 따로 기록한다. 시계와 물리 관측의 차이는 모형 승인 사유로 기록한다.

QIM-KW의 개발 기반 승인 자체와 후보의 공식 실제 실행 수용은 별개 상태다. 기존 및 신규 수용 결과를 섞지 않는다. main 병합/release/E9 판정은 별도 사용자 결정이다.

## 새 실행 경계

Rust 계산·준비·스케줄링·계측 하네스를 사용하고 Python은 frontend, 직렬화 또는 명시적 독립 oracle만 담당한다. 새 계산 경로의 Python fallback은 금지된다. 수학 정리와 관측을 연결하고 같은 입력·오차에서 병렬·벡터화·메모리 측정을 수행한다. 기존 이론 자산을 소비 가능한 모듈로 재사용한다. R1–R10 후 C1–C10의 단계별 push와 원자료·실패·재현 코드 보존을 수행한다.

Q01 수용 및 Q02 live scheduling은 개정 수용 범위에서 VERIFIED_SCOPED이다. 2026-12-03 Q03은 공통 전일 관측에 결속된 mode/destination/time 동시 갱신, 연속 work-capacity 복원, 세 도시 각각 실제 후속 3일과 최종 adapted-input 수용 시험의 범위에서 VERIFIED_SCOPED로 판정했다. 근거는 artifacts/qim_q03_closure_20261203/Q03_GATE.json이며 실제 native plan validate 결과는 C10_plan_validation.json이다. R1에서 고정한 구체적인 실행 진입조건을 사용했고, 기존 READY를 과거에 존재하지 않았던 Boolean gate로 재해석하지 않았다. 이전 PLAN1.1 bytes와 초기 실패는 보존한다. 위 2026-12-03 판정 당시 Q04 induced demand·성장 보정·장기 LUTI 및 Q05 frontend 통합은 PLANNED였다. 전역 수렴·행동 calibration·개인 정수 직업 배정은 이번 판정의 증명 범위에 포함하지 않는다. 한 번 실패를 재명명하거나 같은 quota를 반복적으로 높이는 방식으로 결과를 주장하지 않는다.

실행 하네스는 `metroflow qim-acceptance --root REPO --out NEW_OUTPUT [--case CASE]`이다. Rust orchestration이 네 native binary와 입력 SHA를 고정하고 매 실행의 wall/user/system/maxRSS 및 종료 상태를 저장한다. 결과 디렉터리는 새로 만들어야 한다. case 지정 결과의 scope는 해당 도시이며 세 도시 총괄 승격을 하지 않는다. 전체 결과는 세 도시가 모두 full/replay/refinement/restart/access 장부를 만족한 경우 VERIFIED_SCOPED이다. 이전 pass 상태의 primary CLI resume은 prior save receipt를 요구하고 manifest/state hash, multimodal identity와 저장된 법을 재사용한다.

## Q04 과학적 범위 승인과 남은 행정 마감

2026-12-05 (KST) PLAN 1.3.0은 동결된 v2 계약에 대한 native 과학 검증을 근거로 Q04를 VERIFIED_SCOPED로 승인한다. 범위는 synthetic 기준점의 성장·SERVICE 반응 보정과 여섯 민감도 경로, 세 도시 각각 자신의 이전 상태를 사용하는 26회 갱신, 네 고정 인구 witness arm의 12회 갱신 및 사전 고정된 10–12회 창의 두 격자 induced-demand 효과, 선택된 경제 frontier의 실제 epoch 15→16, 일곱 최종 물리 입력의 반복·격자·새 프로세스 재시작, 전체 느린 상태의 native epoch 13→14 재시작, 보존된 모든 실제 시도의 자원 한계다. 기준점은 합성 모형 내부의 calibration이며 외부 관측 적합이나 전역 평형·고정점 수렴, 개인 정수 직업 배정의 증명이 아니다. v1의 실패와 v2의 사전 등록된 단일 병목 종료시각 변경은 별개로 보존한다.

과학적 권위는 `artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json` (SHA-256 `f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca`) 및 그 정확한 여덟 component 보고서다. v2 계약 SHA-256은 `5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556`이다. 실제 native `metroflow plan validate`가 PLAN 승격과 입력 해시·실행 목록 불변성을 다시 검사한다. Q05는 PLANNED이며 release_accepted=false를 유지한다. R01–R10/C01–C10의 정확한 단계 push, source/raw 실제 복원 검증과 증명된 중복의 정리 및 외부 최종 seal은 별도 행정 마감이다. 이 문단과 PLAN의 과학적 승인만으로 full_q04_completion을 선언하지 않으며, C10 최종 seal 전에는 publication_and_backup_pending=true, full_q04_completion=false다.


## 2026-12-05 Q05 통합 마감 — 현재 상태

Q05를 `VERIFIED_SCOPED`로 마감한다. 권위는 PLAN 1.4.0과
`artifacts/q05_integration_20261205/Q05_GATE.json`의 다섯 SHA 결속 component다.
기존 Q01–Q04, frozen 100,000명 acceptance, Coastal 43,200 s refinement 예외와
`release_accepted=false`는 유지한다. 아래 103,000명 사례는 기존 Q04에서 진화한 별도 검토 대조쌍이다.

- 같은 도시·OD·출발 달력의 기준/합법 우회로 두 86,400 s native 실행이 완료됐다.
  기존 결과의 과학 필드 20개, 선택 통계 2개, hourly 행 24개(`wall_s` 제외),
  28,800/86,400 s digest 객체 및 전체 trip CSV가 정확히 일치한다. `access_0.json`도 byte 동일하다.
- 27,000 s checkpoint의 새 프로세스 28,800 s 재시작은 연속 실행의 canonical state와 road ledger가 같다.
- Rust가 5 s 동역학에서 기록한 300 s 관측 288개씩을 검증·투영했다.
  913,824개 link/frame에서 N=E-X와 구간 보존 잔차가 정수 0이다.
  Python은 기존 SVG 표시를 구성하며 물리 관측량 계산은 Rust에 있다.
- 실제 Chrome 288 frame의 표시값, 재생/정지·시각·방향 선택을 확인했다.
  MP4는 1600×1000, 24 fps, 72 s, 1,728 frame이며 실제 sample 하나를 6 frame 유지한다.
  보간된 차량 궤적은 없다. 검토 ZIP의 44개 member는 전체 CRC와 payload SHA가 확인됐다.
- 사람 journey 121,198건 중 120,836건이 완료됐고, 362건은 unsupported-outward-tree 장부에 남는다.
  차량/차량-leg 109,308건 완료와 구분한다. 평균·p95 감소와 최대 통행시간 증가를 모두 보고한다.
- 평균속도와 동시 참조 true route cost는 측정하지 않아 null이다. 실제 운전자 정보 시각·perceived cost와
  ex-post road duration은 bounded 37개 probe로 별도 기록하며 대표 표본이라 주장하지 않는다.
- 추가 bridge는 원래 manifest가 기존 교량의 290.4321242165713 m 길이를 재사용한 것이다.
  polyline이 없으므로 지도 끝점 chord만 schematic으로 표시하고 물리 길이는 바꾸지 않았다.

새 연속시간 수렴, 평형, Braess 역설, 실측 보정 또는 전체 v1 release 인증을 주장하지 않는다.
실행 설정 누락과 미디어 metadata parser 오류는 원인·실패 로그를 보존했고,
각각 원래 관측 설정 복원과 parser 수정으로 해소했다. 검증 조건을 완화하거나 실패 필드를 합성하지 않았다.
검토 패키지의 source/binary/input identity와 재현 진입점은
`metroflow_v1_review.zip`의 `manifest.json` 및 `reproduce.sh`에 있다.
