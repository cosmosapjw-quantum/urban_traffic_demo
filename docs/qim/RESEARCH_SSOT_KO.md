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

## 2026-12-07 도시 형태·한도 재검토·성장형 10만 명 도시 — 현재 상태

연구 branch `research/city-morphology-audit-20261207`(`51d03e51`에서 분기)의 연구 identity 결과다.
main merge·release, 원래 V03 exact lane·0/9·0/3, 원본 checkpoint, AKM4 E1·E9 판정은 바꾸지 않았다.
600 s/4 GiB 설계 목표와 7,200 s/8 GiB hard limit도 그대로이며 모든 실행에 `prlimit --as=8 GiB`를 적용했다.
상세는 `docs/research/CITY_MORPHOLOGY_20261207.md`에 있다.

- 한도 재검토: frozen city link bound 10,000은 유지하고 native snapshot만 40,000으로 올렸다.
  실측 38개 도시의 street network는 directed link 1,744–19,120(중앙값 6,595)이다.
  메모리는 도로망이 아니라 dense 수요 달력(18·H·D leg, leg당 0.68–0.75 kB)이 먼저 한계에 닿는다.
  `systematic_integer_v1` 정수 실현은 dense와 같은 systematic sampling을 달력 생성 중에 적용한다.
  lattice flagship에서 trip이 하나하나 같았고, 최대 RSS는 1.79 → 0.166 GB로 줄었다.
- OSM 조사: 14개국 10만 명 규모 38개 도시의 집계 통계만 저장했다(© OpenStreetMap contributors, ODbL).
  지오메트리는 커밋하지 않았고 생성기도 읽지 않는다.
  lattice 생성기는 compact 그룹 범위 27개 중 15개 안에 든다.
- 성장형 생성기(`atlas_grow`, `patch-*` 5유형): 평면 분할로 간선 망 → 지구 조직 → 분할 → 분기·막다른길·루프 순으로 만든다.
  평지 seed 11 기준으로 유형별 그룹 범위 27개 중 compact 27, finegrain 23, estates 13, gridiron 23, mixed 26개 안에 든다.
  5유형 × 5지형 × 4시드 100개 중 95개를 내보냈고, 모두 snapshot 검증기와 PRD 동결 기준을 통과했다.
  5개는 이유를 명시해 거절했다(분기 없는 구간 초과 2, 계곡 지형 수용 용량 부족 3).
  PRD 동결 기준을 벗어난 도시는 내보내지 않는다(fail closed).
  계수는 공학적 prior이며 관측으로 보정한 값이 아니다.
- 성장형 10만 명 도시 하루 시뮬레이션(`patch-compact`, 하천 지형, 12 km, seed 11, identity `933845ebbf0d81f3`):
  directed link 8,636개, 블록 1,119개, 교량 6개, 시가지 14.9 km².
  `morph_weekday_a`, 1.25 s, 정수 실현 달력(dense 2,981,433 leg 중 92,689 leg 유지), 단일 thread로 실행했다.
  - 기준일: 승용차 57,570건, 화물 396건, 버스 13,500 구간을 모두 완료했고 판정은 `cleared`다.
    승용차 통행시간은 평균 465.5 s, p95 769.5 s다. 동시 주행 차량은 최대 951대였다.
    wall 188.6 s, 최대 RSS 0.21 GB다.
  - 버스 통행 2,762건은 정류장 접근 거리 안에 정류장이 없거나(1,291) 노선이 이어지지 않아(90) 도달 불가로 장부에 남았다.
    여기에 해당 귀가 통행 1,381건이 더해진다. 비용 0이나 수단 변경으로 처리하지 않았다.
    그래서 사람 통행 완료율은 97.7 %다.
  - 반복 실행 digest 4개가 같았다. 43,200 s에 저장한 뒤 재개해도 최종 hash가 같았다.
    dense 달력과 정수 실현은 차량 71,466건과 사람 46,611건이 행 단위로 같았다(RSS 2.15 → 0.21 GB).
  - 고정 신호(150개 교차로): 평균 554.1 s, 출발 시 경로 변경 5,968건, 주행 중 변경 4,323건이었고 판정은 `cleared`다.
  - 07:00–10:00 교량 폐쇄 규칙(무게중심에 가장 가까운 교량, rank 0)이 고른 교량은 기준일 통행량이 0이었다.
    그래서 결과가 기준일과 같았다. 이 null 결과는 기록해 둔다.
  - 통행량이 가장 많은 교량(rank 2)을 같은 시간대에 폐쇄하면 `absorbing_gridlock`이 된다.
    10:00 재개통 후에도 정체가 풀리지 않았고, 저녁 첨두를 거쳐 20:00 이후 9,587대에서 멈췄다.
    마지막 digest에서는 7개 link가 닫힌 순환을 이룬다.
    순환 위치는 폐쇄 교량 동쪽 끝으로, 교량에 붙은 간선 link 2개와 옆 블록의 국지 link 5개로 된 약 380 m 고리다.
    미완료 승용차 통행은 12,726건이고 사람 통행 완료율은 69.7 %다.
    수요가 경로 선택 외에는 반응하지 않는 조건에서의 도로망 여유 시험이며 예측이 아니다.
  - 같은 교량을 같은 시간대에 용량 50 %로 줄이면 기준일과 사실상 같다(평균 465.5 s, 경로 변경 0건, `cleared`).
    교량 통행량이 용량보다 훨씬 작다. 망을 잠그는 것은 교통을 소교량과 국지 가로로 보내는 완전 폐쇄다.
- 미해결·한계: 형태 비교 그룹이 작다(3–10개 도시). 한국 OSM의 세가로가 희박하다.
  수요는 목적지가 거리와 무관한 기존 합성 달력이다. 버스 노선은 간선 사슬을 따르며 정류장을 coverage 기준으로 배치하지 않았다.
  감사 B의 adaptive law 상태는 바뀌지 않았다.
  새 실측 보정, 평형, release 인증은 주장하지 않는다.

## 2026-12-07 성장형 생성기 독립 검토(cda5edd8)와 수정 — 현재 상태

- 검토 경위
  - 별도 검토 agent가 `cda5edd8`을 검토했다. 이 agent는 코드를 읽고 실행만 했고 수정하지 않았다.
  - blocker는 없었다. 중요 결함 2건, 경미한 결함 6건이 나왔다.
  - 수정 커밋은 `91f2e4b9`다. 자세한 내용은 `docs/research/CITY_MORPHOLOGY_20261207.md` 9절에 있다.
- 중요 1: fork가 막다른 길의 간격 규칙을 깼다.
  - fork는 새 접합점을 블록 안으로 최대 약 12 m 옮긴다. 이때 같은 블록에 먼저 놓인 막다른 길의 간격 규칙(끝점 13 m, 조각 9 m)을 다시 확인하지 않았다.
  - `cda5edd8`로 도시 200개를 만들었다. 그중 35개 도시에서 막다른 길 끝점 41개가 가로에서 9 m 안에 있었다(최소 4.44 m).
  - 수정 후 같은 200개 도시에서 9 m 안의 끝점은 0개다.
  - fork는 이동을 거부만 하고 난수를 뽑지 않는다. 그래서 그런 이동이 없던 도시는 바이트 단위로 같다. 200개 중 59개가 그렇다.
- 중요 2: 최단 구간이 영수증과 달랐다.
  - fork가 교차 가로의 반쪽을 약 13.1 m까지 줄였다. 그런데 영수증은 최단 구간을 13.5 m로 적었다.
  - 이제 fork는 두 반쪽을 13.5 m 이상으로 유지한다. 영수증에는 실측 최단 구간을 설계값과 나란히 적는다.
  - 분할 접합점은 좌표마다 0.3 m 옮겨진다. 그래서 구간은 여전히 최대 0.85 m 짧아질 수 있다(하한 12.65 m).
  - 엔진 하한 12.5 m는 그대로 지켜진다. 수정된 sweep의 최단 구간은 13.12 m다.
- 경미한 결함의 처리
  - exits()는 시가지 안 빈터로 들어가는 간선도 남긴다. 주석만 고쳤고 동작은 유지했다.
  - exits()는 구간을 평면 길이로 재고, 동결 검사는 지면 길이로 잰다. 이 차이는 남은 과제로 기록했다.
    sweep 400회에서 이 차이 때문에 거부된 도시는 없다. 거부된 구간은 모두 지면 길이 811 m 이상이었다.
  - 블록 크기 검사 뒤에 일어나는 fork 때문에 520 m² 미만 면이 생긴다. 기록만 했다.
  - 코드와 맞지 않던 주장은 고쳤다: "구성상 평면", "큰 부지에는 가로가 들어가지 않음".
  - 세지 않던 생략(놓지 못한 arm·ring 구간, 어느 지구 ring에도 없는 면)을 영수증에 센다.
  - 시험이 이 결함을 잡도록 강화했다. 강화한 시험은 `cda5edd8`에서 실패하고 수정 후 통과한다.
  - 동결 검사가 false이거나 빠졌거나 true가 아니면 도시를 거부하는지 확인하는 시험을 추가했다.
- 결과에 미친 영향
  - 시뮬레이션한 기준 도시(`933845ebbf0d81f3`)는 수정 후에도 같은 identity로 재생성된다. 6절 결과는 그대로 유효하다.
  - 격자 생성기의 identity도 같다.
  - 포락선(27개 지표 중 범위 안): compact 27, finegrain 24(이전 23), estates 11(이전 13), gridiron 23, mixed 26.
  - sweep(시드 3, 11, 29, 47)에서는 92개가 생성되고 8개가 거부되었다(junction 없는 구간 5개, 용량 3개).
  - 두 번째 100개(시드 5, 7, 13, 17)에서는 98개가 생성되었다.
  - 200개 기준으로 수정 전에는 9개, 수정 후에는 10개가 거부되었다. 59개 도시는 같고, 나머지는 거부된 fork 하나로 이후 성장이 모두 달라진다. 그래서 이 차이를 견고성 변화의 근거로 보지 않는다.
- 결과 파일: `results/city_morphology_20261207/grown/review/`.
- 수정 재검토(같은 검토 agent, `0c3536d1..91f2e4b9`): blocker와 중요 결함은 없다.
  - 실행된 fork 이동을 모두 따로 감사했다. 전체 fabric 20개에서 85,475회, 시험 mesh 720개에서 470,764회다.
  - 조각·끝점·각도 규칙을 깬 이동은 없었다. 이동 뒤 가장 짧은 반쪽은 13.97 m였다.
  - fabric 20개에서 움직인 가로의 9 m 안에 든 막다른 길 조각은 수정 전 41개에서 0개로 줄었다.
  - 기준 도시와 격자 baseline은 수정 전후 binary에서 바이트 단위로 같다.
- 정정 1: 중요 2의 원인 설명이 틀렸다.
  - "fork가 반쪽을 13.5 m 아래로 줄였다"는 원리상 가능하지만 실제로는 일어나지 않았다. `cda5edd8`의 fork 이동 122,057회 중 0회였다(최소 14.50 m).
  - 인용한 짧은 구간은 모두 분할 접합점의 0.3 m 변위에서 생겼다. 위 SSOT 항목과 커밋 `91f2e4b9`의 메시지에도 같은 정정이 적용된다.
  - 13.5 m 보호 규칙은 남겨 두었다. 아직 한 번도 작동한 적이 없다.
- 정정 2: 교량 사례는 끝점이 닿지 않는 구간에서 11.2 m 떨어진 경우다.
  - 끝점 13 m 규칙은 가로 fabric에만 적용된다. 지형 단계에서 나중에 추가되는 교량 상판은 이 규칙의 대상이 아니다.
- 시험 보강: 새 규칙 중 계획 막다른 길 규칙과 각도 규칙은 기존 시험이 한 번도 건드리지 않았다.
  - 각 규칙을 구성한 사례로 확인하는 단위 시험을 추가했다.
  - 규칙을 하나씩 끄면 이 시험이 매번 실패한다(4회 중 4회).

### 2026-12-08 도시 생성기 v2 (`fabric-*`, 브랜치 `research/city-generator-v2-20261207`)
- 사용자 요청(2026-12-07 22:46): 남은 문제 해결, OSM 자료로 정한 수치만 쓰는 생성기 개선(선행연구·공개 코드 조사 포함), GUI에 도시 구역 표시.
- 선행연구: `docs/research/CITY_GENERATOR_PRIOR_WORK_20261207.md`(28편, DOI 확인). 측정 도시로 보정하고 제외 도시로 검증한 블록 단위 생성기는 찾지 못했다.
- 자료: OSM 111개 도시(73개 추가)의 분위함수·1 km 타일·토지이용 집계만 커밋했다(`results/city_morphology_20261207/osm/fab2/`). 원시 추출·창은 커밋하지 않았다. 실제 지도 기하는 생성기에 들어가지 않는다.
- 생성기: 별도 정체성 `fabric-*`(Rust `atlas_fabric`). 블록·주간선 셀·각도·막다른 길·토지이용 수치를 가족 바리센터 또는 기증 타일에서 뽑는다. 고정 규칙(SHORT·NEAR·TIP·ANGLE·SNAP, 최소 블록·지구, 650 m 회랑, FILL 등)은 보정값이 아니라 선언된 규칙으로 문서에 남겼다.
- v1 보존: `patch-*` 5종, 기준 도시 `933845ebbf0d81f3`, 격자 `2cdae6102bd79c46`가 바이트 단위로 같다. 새 fork 규칙은 `fork_guard` 뒤에, 지면 길이 측정은 `Finish::ground_corridor`(v2만)에 있다.
- 남은 문제 4건(§9): 지면 기준 회랑 측정 적용; 막다른 길은 건축 블록에만(남은 77개는 800 m 규칙 때문에 미건축지 옆에 둔 회랑 차단로); 520 m² 미만 면 0개(73개 병합); 30° 미만 모서리 115→20, 20° 미만 2→1(48개 도시).
- 제외 도시 검증(109개 도시 × 2 seed, 212/218 생성): 블록 면적·형태, 주간선 셀, 굴절, 4지 비율, 격자 질서는 compact·fine-grain·mixed에서 실제 도시 간 퍼짐의 1.0-1.6배. 교차점·가로 밀도(1.3-6.6배), stem 각도(1.8-5.9배), 막다른 길, estates 가족은 미달. 원인: 생성 도시는 큰 블록(상위 10%가 면적의 33-40%, 실제 42-52%)이 모자라 km²당 블록이 1.6-2.8배. Pareto 꼬리 시도는 효과가 없어 철회했다.
- 100,000명 `fabric-compact` 강변 seed 11(`5950dcbac5304679`) 24시간: 사람 통행 97.24% 완료, 46 s, 164 MB, 반복·dense/sparse·저장 재개 동일, 정체 고착 없음. 신호·교량 폐쇄 실행도 완료.
- GUI: 구역 = 집산·간선도로로 갈리지 않는 블록 묶음. 상세 관측 화면과 단일 실행 공간 재생에 구역 윤곽·이름·패널을 추가했다. 브라우저 검사 통과.
- main 병합·release는 하지 않았다. 기존 E1·E9 판정, V03 lane, 원본 checkpoint는 건드리지 않았다.
