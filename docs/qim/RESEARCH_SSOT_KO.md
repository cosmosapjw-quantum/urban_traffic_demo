# MetroFlow QIM-KW 개발 정본 v1.5.2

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

### 2026-12-08 v2 생성기 독립 검토 반영과 정정 (`f8b7d6af`, `3b47d067`)
- 독립 검토(`056ab302..5175fe68`, 읽기·실행 전용 agent): blocker 없음, 중요 5건, 경미 4건. v1 출력은 구조상 변하지 않는다. 반영 내용:
  - 빈 분위 목록: 뽑으면 NaN이 되어 `min`·`max`가 조용히 버렸다. 막다른 길 길이가 빈 타일 47개 중 막다른 길이 있는 5개가 쓰이면 블록 깊이 전체 길이의 막다른 길이 깔렸다. 이제 표 적재 때 가족 자체 목록이 없으면 거부하고, 타일의 빈 목록은 가족 목록으로 채운다. 실제로 그 목록에서 뽑는 지구 수를 ledger(`districts_with_family_lists`)에 남긴다.
  - fork: 읽고 버리던 타일 fork 비율을 지웠다. 모든 fork가 가족의 측정 관통 굴절 분포에서 각을 뽑는다(kink = 1). 분포에 직진 fork가 이미 들어 있어 별도 비율은 이중 계산이다. 선언했다.
  - 직교화: 셀 중심을 지나는 선 기준이던 것을 실제 절단선 기준으로 고쳤다.
  - 선언하지 않았던 수치를 선언했다: 도달 2.3R + 500 m, k개 부채꼴 안 균일 방위, √2 옥타브(이어 붙인 가로), 막다른 길 5회 시도, 가족 축 정렬 비율을 확률로 사용. receipt의 "모든 형태 수치가 OSM" 문구를 고쳤다. `5175fe68`의 48개 도시에서 간선 324개 중 57개 미부설(gridiron 80개 중 20개), 미절단 블록 855개였다.
  - 검증 재현성: 출력 캐시를 binary·지문·측정 스크립트 해시로 묶고, 실패 단계와 로그 끝을 기록하고, git revision·해시·도시 identity를 보고서에 남긴다. 설계는 같은 109개 도시 결과를 보며 정했으므로 제외 도시 비율은 보정의 검증이지 설계의 검증이 아니다.
- 위 v2 항목 정정:
  - "남은 77개는 800 m 규칙 때문"은 확인하지 않은 주장이다. 650 m 회랑 규칙이 미건축지 옆에 둔 차단로다.
  - "Pareto 꼬리는 효과 없음"은 기록이 없고 이전 출력 재사용과 구별할 수 없어 철회한다.
  - "km²당 블록 1.6-2.8배"와 큰 블록 원인 설명은 철회한다. 기록된 진단(`fabric_v2/block_size_diagnosis_5175fe68.json`): 제외 도시 대비 km²당 블록 1.42-2.56배. 상위 10% 블록의 면적 비중은 생성 0.33-0.40, 실제 0.43-0.52다.
  - stem 각도 비율은 거리의 비라 방향이 없다. 분위로 보면 생성 stem은 90°에서 9-14°(중앙값), 실제 도시는 1-5.5°다.
  - mixed 주간선 셀 1.64는 "1.0-1.6" 밖이다. gridiron ψ4(2.97)와 블록 세장비(1.81)도 미달이다.
- 블록 크기 원인, 두 번째 수선(`3b47d067`):
  - 블록 절단 추적에서 블록의 28-32%가 뽑은 면적의 0.67-0.77(중앙값)인 잔여 셀이었다.
  - 행을 뽑은 면적의 계획으로 자르도록 바꿨다. 합이 셀 면적에 가장 가까운 개수만큼 연속으로 뽑고, 셀을 채우도록 축척한다. 절단마다 계획 블록을 두 조각에 나눈다. √2 정지 규칙이 없어지고 잔여 조각이 생기지 않는다.
  - 결과: 적합도 변화 없음(비율 60개의 기하평균 1.83, 이전 1.78, seed 잡음 범위). km²당 블록 1.51-2.56배. 잔여 조각은 블록이 작은 원인이 아니었다.
  - 같은 원인에 두 번 수선했으므로 미해결 원인으로 기록한다. 측정된 부분: 타일 묶음이 도시의 가장 큰 블록을 덜 담는다(97.5% 수준에서 0.61-0.73). 중앙값의 8-27% 부족은 원인 미확인. 다음 단계는 블록 하나를 뽑기부터 면까지 막다른 길·회랑·병합을 거쳐 추적하는 것이다.
  - 수선 2는 유지한다. 고정 규칙 하나를 없애면서 적합도는 같다. 제외 도시 거부가 4개에서 1개로, sweep 미절단 블록이 463개에서 244개로 줄었다. 대신 30° 미만 모서리는 11개에서 23개로 늘었다.
- stem 각도 원인: fork를 끄면 10-15°, 굴곡을 끄면 8-15°(현재 9-14°)여서 둘 다 주원인이 아니다. 원인 미확인. 접합점 스냅과 벌어진 변 직교화는 시험하지 않았다.
- 최종 검증(`3b47d067`, `fabric_v2/validation_holdout_3b47d067.json`): 218개 중 217개 생성(1개 회랑 거부). sweep 50개 중 46개(용량 2, 회랑 2).
- 기준 도시 재생성(`3b47d067`, identity `375f5552052f8d98`, 블록 728개, 구역 42개) 24시간: 사람 통행 96.82% 완료(116,184/120,000), 기준 53 s·155 MB, 신호·교량 폐쇄 실행 완료, 반복·dense/sparse·저장 재개 동일, 물리적 정체 고착 없음. 공간 재생 화면과 구역을 이 도시로 다시 만들었다.
- main 병합·release는 하지 않았다. 기존 E1·E9 판정, V03 lane, 원본 checkpoint는 건드리지 않았다.

### 2026-12-08 v2 생성기 두 번째 독립 검토 반영 (`33d716fb`)
- 두 번째 검토(`5175fe68..71e859b2`): blocker 없음, 중요 5건, 경미 9건. 바로 위 항목을 아래처럼 정정한다.
- 판상 블록(중요 1): 수선 2가 띠가 아닌 절단의 두 조각을 모두 박리 전용으로 만들어, 넓은 잔여 셀이 행을 놓지 못하고 긴 변을 가로질러 잘렸다. 제외 도시 블록 세장비 92.5% 수준이 올랐다(gridiron 4.41→5.71). 이제 두 조각이 원래 셀의 행 여부를 물려받는다. 92.5% 수준은 3.95-4.41로 돌아왔다(실제 3.79-4.47).
- 간선 √2 규칙(중요 3): 간선 셀은 여전히 √2 정지 규칙과 옥타브 규칙을 쓴다. "√2 정지 규칙이 없어졌다"는 블록에만 해당한다. 모듈 문서 2단계에 적고 선언했다.
- 위 항목의 주장 정정(중요 4):
  - 잔여 셀 제거는 최종 refine 추적으로 확인했다. 블록의 99.89-99.96%가 계획 블록 하나로 끝난다. 그래도 refine은 타일 혼합이 주는 수보다 1.09-1.24배 많은 블록을 만들고 중앙값은 0.81-0.90이다. 짧은 행에서 큰 블록이 덜 남는 계획 개수 규칙이 유력하나 시험하지 않았다.
  - 열린 막다른 길 77개의 출처는 확인되지 않았다.
  - "적합도 변화 없음"은 비율 60개의 기하평균에만 해당한다. estates 주간선 셀과 gridiron ψ4는 직교화 수정(`f8b7d6af`)에서, gridiron 4지 비율은 수선 2에서 seed 차이보다 크게 움직였다(`fabric_v2/per_seed_ratios.json`).
- "이전" 수치(중요 5): 커밋 직전 작업 트리로 만든 binary의 결과였다. `f8b7d6af`를 새로 빌드하면 sweep 46개 도시 identity가 모두 같다. 보고서를 `validation_holdout_f8b7d6af.json`, `sweep_audit_f8b7d6af.json`으로 커밋했다.
- 검증 캐시 키(중요 2): 지형·인구·크기·`street_fabric.py`를 넣었다. receipt가 요청과 같을 때만 재사용한다.
- 경미: stem 각도 중앙값은 47.5% 수준이 아니라 50% 수준으로 다시 냈다(실제 1.1-6.3°, 생성 10.1-15.4°). 굴곡이 4개 가족에서 1.6-3.1°를 더하고 fork는 영향이 없다. 남은 5-10° 차이는 원인 미확인. fallback은 ledger에 센다(최종 sweep에서 0). 남은 엔진 수치를 선언했다.
- 최종 검증(`33d716fb`): 218개 중 215개 생성(회랑 1, snapshot 2), 비율 60개 기하평균 1.85. sweep 50개 중 46개. km²당 블록 1.54-2.61배, 블록 크기 차이는 두 번 수선 뒤에도 미해결.
- 기준 도시(`33d716fb`, identity `50df3ff7c46f2421`, 블록 836개, 구역 45개) 24시간: 사람 통행 96.74%(116,082/119,998), 기준 47.5 s·162 MB, 신호·교량 폐쇄 완료, 반복·dense/sparse·저장 재개 동일, 물리적 정체 고착 없음. 공간 재생 화면과 구역을 다시 만들었다.
- main 병합·release는 하지 않았다.

### 2026-12-08 v2 생성기 세 번째 독립 검토 반영 (`634673e7`)
- 세 번째 검토(`71e859b2..138c4fe6`): blocker 없음, 중요 3건, 경미 10건. 바로 위 항목을 아래처럼 정정한다. 도시 identity는 바뀌지 않았다(sweep 46개 모두 `33d716fb`와 같음, 기준 도시 `50df3ff7c46f2421` 포함; estates 제외 검증의 identity와 비율 동일).
- 블록 세장비(중요 1): 판상 블록 수정은 92.5% 수준만 맞췄다. 20개 수준 중 16-19개에서 생성 블록이 실제 도시보다 덜 길쭉하다(47.5% 수준 1.68-1.75, 실제 1.77-2.16). 세장비 검증 비율은 `3b47d067`보다 네 가족에서 나빠졌다(compact 1.15→1.21, fine-grain 1.28→1.36, gridiron 1.65→1.98, mixed 1.02→1.09). 검토 전(`5175fe68`)보다도 같은 네 가족에서 높다. 원인 규칙은 측정으로 가려지지 않았다. 블록 형태 차이를 별도 미해결 항목으로 기록한다(`fabric_v2/block_elongation_levels.json`).
- 블록 수 과잉(중요 2): 타일 혼합 대비 블록 수는 `3b47d067`에서 1.04-1.13으로 줄었다가 `33d716fb`에서 1.09-1.24로 돌아왔다(`fabric_v2/block_count_vs_tile_mixture.json`). 기제는 시험하지 않았으므로 "유력"이라는 표현을 거둔다. 후보는 `plan_row`의 개수 규칙과, 부모의 나머지 계획 블록을 버리는 strip 절단의 재계획이다. 블록 크기 차이는 두 번 수선한 뒤에도 미해결이다.
- 문서와 계수(중요 3): strip 절단의 재계획을 모듈 문서에 적었다. 실패한 간선 절단을 센다(`main_cells_left_uncut`, sweep 46개에서 0). tile 목록이 세 band가 아닌 표는 거부한다(테스트 추가). 검토가 찾은 미선언 고정 규칙을 선언했다. 위 항목의 "남은 엔진 수치를 선언했다"는 "검토가 찾은 수치를 선언했다"로 정정한다.
- 경미: per-seed 비율을 seed 기준으로 다시 맞췄다(`3b47d067` gridiron ψ4 (3.325, 3.333), 4지 비율 (1.10, 1.17), `5175fe68` fine-grain 세장비 (0.96, 1.03); 두 seed 기하평균 차이 0.01-0.08). 위 항목의 블록 "중앙값"은 47.5% 수준이다. 추적의 99.89-99.96%는 구성상 100%에 가까우며 `33d716fb`의 추적이다. "생성 10.1-15.4°"는 `3b47d067` 수치다. fork를 없애면 stem 각도 중앙값이 다섯 가족 모두 0.25-1.35° 오르므로, fork는 영향이 없는 것이 아니라 각도를 조금 낮춘다. 기준 도시의 최대 RSS는 162.5/163.0/163.9 MiB다. `bin_f8b7d6af`와 `bin_a`는 SHA-256이 같다. 검증 스크립트의 재사용 검사를 보강했다(도시 없는 측정은 *.orphan으로 옮기고 다시 생성하며, 아무것도 지우지 않는다).
- 시험: lib 530 통과·8 무시, frontend 42 통과·3 건너뜀. main 병합·release는 하지 않았다.

### 2026-12-08 v2 생성기 네 번째 검토 반영 (`7a203fc2`)
- 네 번째 검토(`138c4fe6..33402427`): blocker와 중요 지적 없음, 경미 지적만 있었다. 도시 identity는 그대로다(sweep 46개, 새 캐시 키로 다시 생성한 estates 제외 검증 모두 `33d716fb`와 같음).
- 위 항목 정정: 판상 블록 수정이 92.5% 수준을 실제에 가깝게 맞춘 것은 네 가족이며 mixed는 아니다(3.99 대 4.39). fork를 없앨 때 stem 각도가 모든 도시에서 오르는 것은 estates와 mixed뿐이고, compact·fine-grain·gridiron에서는 도시별 차이의 부호가 섞인다. 보고서의 mixed 세장비 비율(`5175fe68`)은 1.01이 아니라 1.00이다.
- 검증 스크립트: 측정은 읽을 수 있고 옆 도시의 identity를 담을 때만 재사용한다(아니면 *.orphan으로 옮기고 다시 만든다). 측정은 임시 파일에 쓰고 완성되면 이름을 바꾼다. receipt는 style과 size도 맞아야 한다. 한 도시 단계의 오류는 그 도시의 실패로 기록하고 전체 실행을 멈추지 않는다. 재사용 검사를 테스트 6개로 남겼다.
- 엔진: 중심에서 출발하게 된 arm을 센다(`arms_started_at_the_centre`, sweep 46개에서 0). 간선 계수를 `build`로 구동하는 테스트를 추가했다. 모듈 문서의 peel·halving·corridor break 설명을 코드와 맞췄다.
- 시험: lib 531 통과·8 무시, 검증 스크립트 6 통과, frontend 42 통과·3 건너뜀. main 병합·release는 하지 않았다.

### 2026-12-08 블록 수 기제 ablation과 `7a203fc2` 전체 제외 검증
- `7a203fc2` 전체 제외 검증(다섯 가족, seed 11·12, `prlimit --as=8589934592`·`timeout 7200`): 218개 중 215개 생성. 215개 모두 `33d716fb`와 identity가 같고, 거부 3개(회랑 1, snapshot 2)와 요약 수치 450개가 같다(`fabric_v2/validation_holdout_7a203fc2.json`). 바로 위 항목까지 estates 외 네 가족의 identity는 추론이었으나 이제 측정으로 확인했다.
- 블록 수 기제 ablation(scratch 빌드, 생성기 변경 없음, `fabric_v2/ablation/*.diff`): `trace`(계수만 추가, 도시 identity 동일), `nostrip`(strip 절단이 계획을 새로 세우지 않고 셀의 계획 블록을 나눠 줌), `count`(`plan_row`가 면적/추출 평균 개수를 확률적으로 반올림해 계획), `both`.
- 결과(`fabric_v2/block_count_ablation_7a203fc2.json`, 제외 도시 중앙값): 타일 혼합 대비 블록 수는 현재 1.10-1.21, `nostrip` 0.98-1.02, `count` 0.97-0.98, `both` 0.96-1.00. 현재 빌드에서 `plan_row`의 개수 규칙은 계획 하나당 면적/μ_draw보다 0.57-0.86개 많은 블록을 계획하고, strip 재계획 때문에 기대 블록당 계획이 0.36-0.50개 생긴다. 둘 중 하나만 없애도 과잉이 사라지므로, 과잉은 두 규칙이 함께 있을 때 생긴다.
- km²당 블록 수는 두 규칙을 모두 없애도 실제 도시의 1.40-2.31배다(현재 1.54-2.61배). 두 규칙은 타일 혼합 대비 과잉을 설명하지만 실제 도시 대비 밀도 차이의 대부분은 설명하지 않는다. 나머지 원인은 시험하지 않았다. 가장 큰 블록(97.5% 수준)도 여전히 실제의 0.41-0.64배다.
- 블록 크기는 이미 두 번 수선했으므로 두 규칙 모두 생성기에 넣지 않는다. 블록 형태(세장비) 차이는 사용자 결정에 따라 블록 크기와 별개 원인으로 보고 두 번까지 수선할 수 있다(이번 라운드에는 수선하지 않음).
- 시험: ablation 도구 6개, 검증 스크립트 6개 통과. 생성기와 그 시험은 `7a203fc2` 그대로다. main 병합·release는 하지 않았다.

### 2026-12-08 블록 수 ablation 독립 검토 반영 (`25b1e25b`)
- 검토(`b012f63b..75510586`, 읽기·실행만): blocker 없음, 중요 1건, 경미 6건. identity, 도구 재실행 결과, patch, `mean_draw`, 타일 혼합 절차를 재현했다. 바로 위 항목을 아래처럼 정정한다. ablation 도시, 표의 수치, 결론은 바뀌지 않는다.
- 두 기준(중요): 타일의 블록 면적 분위는 20개가 아니라 10개 수준이다(가족과 도시는 20개). 타일 혼합 대비 비율과 실제로 뽑힌 타일의 추출 평균 대비 비율의 차이는 수준 평균 하나가 아니라 세 요인의 곱이다: 뽑힌 타일 대 혼합 기대(`count` 0.990-0.999), refine이 자르는 셀 면적 대 receipt 링 면적(1.010-1.020), 10개 수준 평균 대 추출 평균(0.978-0.986); 곱 0.982-0.996. 수준 평균 효과는 면적 효과와 대부분 상쇄된다.
- 추출 평균 기준으로 보면 `nostrip`에도 0-3%가 남는다(만든 블록/추출 평균 기대 1.00-1.03, 현재 1.12-1.20, `count`·`both` 0.99-1.00). "두 규칙이 함께 있을 때 과잉이 생긴다"는 과잉의 대부분에 해당한다.
- `count`는 블록 수뿐 아니라 블록 크기도 바꾼다(47.5% 수준 쌍별 변화 1.16-1.48, `both` 1.08-1.20). 빌드마다 거부한 도시가 달라 표의 중앙값은 각 빌드의 도시 집합 기준이고, 쌍 비교는 공통 도시만 쓴다(타일 혼합 대비 92-100%의 쌍에서 감소). 재현 명령의 patch 줄을 `patch -d SCRATCH -p1 < …`로 고쳤다. `7a203fc2` 전체 검증 명령을 raw 쪽 `scripts/loto_f_all.sh`에 남겼다. `prlimit`의 주소 공간 한도는 프로세스마다, `timeout`은 일괄 실행 전체에 걸린다.
- 시험: ablation 도구 8개, 검증 스크립트 6개 통과. main 병합·release는 하지 않았다.

### 2026-12-08 블록 수 ablation 두 번째 검토 반영 (`a6af2f08`)
- 두 번째 검토(`75510586..b66509cd`, 읽기·실행만): blocker 없음, 중요 1건, 경미 2건, nit 4건. 도구 재실행 결과가 커밋된 파일과 같았다. 바로 위 항목을 아래처럼 정정한다. §10.13 표의 수치는 바뀌지 않는다.
- 면적 요인(중요): refine의 fork(`atlas_grow.rs`의 `Mesh::fork`)가 새 교차점을 자르는 셀 안쪽으로 옮기므로, 경계 위 교차점이 옮겨지면 이웃 구역이 면적을 얻는다. 처음 refine한 구역의 셀은 링과 같고(중앙값 1.0000-1.0001), 나중 구역은 더 크다(도시별 중앙값 1.003-1.012). 그래서 나중 구역은 앞 구역이 이미 계획한 면적을 다시 계획한다. 링 면적의 추출 평균 기준으로 만든 블록 수는 현재 1.128-1.226, `nostrip` 1.015-1.049, `count` 1.000-1.018, `both` 1.006-1.015다. 두 규칙을 모두 없애도 0.6-1.5%가 남고, `nostrip`은 0-3%가 아니라 1.5-4.9%를 남긴다. fork의 ablation은 하지 않았다.
- 경미: 현재 빌드(`trace`)는 de_tuebingen 11과 ee_tartu 11을 snapshot 한도로도 거부하며, ablation 세 빌드는 둘 다 만든다(두 관문 모두에서 집합이 다름). 모든 쌍이 구역 배치와 첫 구역의 타일을 공유하고, 나중 구역의 99.0-99.1%는 다른 타일을 뽑는다.
- nit: 위 항목의 "결론은 바뀌지 않는다"는 "두 결론이 단서를 얻는다"로 읽는다. `count`가 짧은 계획의 블록을 고르게 만든다는 설명은 코드에서 읽은 것이며 측정하지 않았다. 도구의 곱 검사를 실제로 실패할 수 있는 검사로 바꿨다(추적 구역 = 혼합이 세는 구역, 추적 타일 평균 = 같은 band·같은 도시 타일의 평균; 추적한 모든 도시에서 성립).
- 시험: ablation 도구 11개, 검증 스크립트 6개 통과. main 병합·release는 하지 않았다.

### 2026-12-08 블록 수 ablation 세 번째 검토 반영 (`f118f372`)
- 세 번째 검토(`b66509cd..da9073d1`, 읽기·실행만): blocker와 중요 지적 없음, 경미 3건, nit 4건. 바로 위 항목을 아래처럼 정정한다. §10.13-§10.15의 수치는 바뀌지 않는다.
- `Mesh::fork`는 refine의 절단뿐 아니라 각 구역 refine 뒤에 놓는 막다른 길(`dead_ends`, 확률 1)에서도 불린다. 경계 위 막다른 길도 이웃에 면적을 준다. 두 호출의 몫은 측정하지 않았고, fork ablation은 둘 다 다뤄야 한다. fork는 이동이 1.5 m 이상이고 여유·단순성·guard 검사를 통과할 때만 교차점을 옮긴다.
- `nostrip`: 계획 시점 면적 기준으로는 0-3%, 링 면적 기준으로는 1.5-4.9%(`both` 0.6-1.5%)를 남긴다. `both`를 넘는 몫은 가족별 0.9-3.4%p다(중앙값). `both`의 0.6-1.5%는 가족 중앙값 범위이며 217개 도시 중 35개는 1 미만이다.
- 근거 측정: 앞서 refine한 구역에 닿는(어느 한 링의 꼭짓점이 다른 링에서 1 m 이내) 나중 구역 50,353개는 셀/링 중앙값 1.004-1.013, 평균 1.013-1.026이고, 닿지 않는 3,760개는 중앙값·평균 모두 1.0000이다. 가중 없는 셀/링 합 비는 1.010-1.020이다.
- 시험: ablation 도구 13개, 검증 스크립트 6개 통과. 이 정정은 스크립트로 파일과 대조했으나 다시 검토받지 않았다. main 병합·release는 하지 않았다.

### 2026-12-08 잔여 밀도 격차 분리, `Mesh::fork` ablation, 블록 형태 1차 수선 시도 및 철회 (`3e683cc4`, `06ab8eea`, `18ff0987`, `f008671f`, `3c65f9ab`)
- 잔여 블록 밀도 격차 분리(빌드 없음, `3e683cc4`, `fabric_v2/density_gap_split_7a203fc2.json`): 109개 가족 도시 전체(타일 누락 도시 0개)에서 각 도시 자신의 1 km 타일 통계만으로도 측정 블록 수보다 많은 블록이 산출된다(가족별 도시 중앙값 범위). 20수준 중위질량 평균의 꼬리 절단(`town_tail_over_q20`)은 1.053-1.128, 블록 수 가중 자체 타일 기대는 1.177-1.299, 마스크 면적 가중 자체 타일 기대는 1.212-1.441(band·용도 가중 1.218-1.448), 도시 전체 마스크에 적용하면 1.579-2.793이며, 실제 도시 마스크의 블록 면적 비율(`face_share_of_mask`)은 0.531-0.765(estates 최저 0.531)다. `both`(217개 도시, km²당 블록 수 비 중앙값 1.403-2.313, 기하평균 1.454-2.215)의 6요인 곱 분해(오차 1e-15 미만, 가족 기하평균): `own_tile_over_town` 1.215-1.457, `heldout_mix_over_own_tile` 0.895-1.100, `made_over_mixture` 0.970-0.995, `footprint_over_refined_density` 0.909-1.092, `raster_over_footprint_density` 1.043-1.112, `face_share_ratio` 1.049-1.366(estates 1.366; 생성 도시 마스크 블록 면적 비율 중앙값 0.708-0.848). 두 규칙 제거 후 남은 밀도 격차의 대부분은 refine의 블록 수가 아니라 타일 통계와 더 높은 마스크 블록 면적 비율에 이미 들어 있다.
- `Mesh::fork` 진단 ablation(`06ab8eea`, `both` 위 scratch 빌드 3종, `fabric_v2/fork_ablation_7a203fc2.json`, `fabric_v2/ablation/both_nofork*.diff`, 생성기 미반영): 218개 중 `both_nofork_refine` 217개(회랑 1건), `both_nofork_dead` 216개(회랑 2건), `both_nofork` 214개(회랑 4건) 생성. 두 호출을 모두 끈 `both_nofork`에서 비가중 셀/링 합 비(`area_over_ring`, 가족 중앙값)는 `both` 1.0099-1.0205에서 다섯 가족 모두 1.0000으로, 닿는 나중 구역 셀/링 중앙값(50,033개)도 1.0035-1.0125에서 1.0000으로 수렴했다. 링 면적 추출 평균 기대 대비 블록 수(`made_over_ring_draw`, 가족 중앙값)는 `both` 1.006-1.015에서 `both_nofork_refine` 0.992-0.999, `both_nofork_dead` 1.006-1.014, `both_nofork` 0.990-0.998로 내려갔다(`both` 대비 `(town, seed)` 쌍별 비 `both_nofork` 0.980-0.990, 다섯 가족 모두 95% 도시 부트스트랩 상한 1 미만; `area_over_ring` 쌍별 비 0.9799-0.9903). `refine` 절단의 fork가 대부분을 차지하고 `dead_ends`의 fork는 estates에서 `area_over_ring` 쌍별 비 0.99795(95% CI [0.99710, 0.99928]), 나머지 네 가족에서 0.99947-0.99988을 차지한다. 이로써 `both`의 0.6-1.5% 잔여는 `Mesh::fork`에서 옴이 확인되었다.
- 블록 형태(`block_elongation`) 1차 수선 시도 및 철회(`18ff0987`, 결과 `f008671f`, 철회 `3c65f9ab`): `tools/research/fabric_elongation_diagnosis.py`로 기준 `7a203fc2`(세장비 validation ratio compact 1.213, fine-grain 1.362, estates 1.336, gridiron 1.981, mixed 1.086; 60지표 기하평균 1.848; 47.5% 수준 1.681-1.745 대 도시 1.772-2.163; 50% 중앙값 1.719-1.788 대 도시 1.823-2.235)를 측정한 뒤, 새 매개변수 없이 `atlas_fabric.rs`만 고치는 1차 수선(행에서도 세장비 추출, `SNAP` 여유 안에서 2블록 묶음 비교 `prefer_two_pack`, `continue_stem` pi/4 정렬 및 `will_strip` 시 건너뜀)을 적용해 전체 LOTO(217/218 생성, nl_gouda 12 회랑 804 m 거부, `fabric_v2/validation_holdout_18ff0987.json`)와 5×5×2 sweep(47/50 생성, 20° 미만 모서리 1건 10.49°, `fabric_v2/sweep_audit_18ff0987.json`)을 수행했다. gridiron 세장비 ratio는 1.981에서 1.758로 줄었으나(쌍별 log-W1 0.913, 95% CI [0.867, 0.972]; 47.5% 수준 1.745→1.784), 나머지 네 가족이 악화됐고(compact 1.213→1.431 쌍별 1.137 [1.015, 1.184], fine-grain 1.362→1.538, estates 1.336→1.346, mixed 1.086→1.311) 60지표 기하평균이 1.848→1.896으로 올랐으며 fine-grain·mixed에서 `made_over_mixture`(1.108→1.135, 1.119→1.140)와 km²당 블록 수 비(1.537→1.609, 1.830→2.002)가 늘었다(`fabric_v2/elongation_repair_18ff0987.json`, `fabric_v2/block_size_diagnosis_18ff0987.json`). `18ff0987` 내부 하위 변경들은 따로 ablation하지 않았으므로 단일 원인으로 단정하지 않는다. 비회귀 검증 실패에 따라 `3c65f9ab`에서 `atlas_fabric.rs`를 `7a203fc2`로 되돌렸고(`git diff 7a203fc2 -- crates/` 비어 있음), 재빌드 후 flagship `50df3ff7c46f2421`, v1 `933845ebbf0d81f3`, lattice `2cdae6102bd79c46` identity 일치를 확인했다. 규칙 8에 따라 블록 형태 수선은 2회 중 1회 사용(시도 후 철회), 1회 남음으로 기록한다.
- 시험(`3c65f9ab`): Rust `--lib` 531 통과·8 무시(`18ff0987`은 532 통과·8 무시), frontend 42 통과·3 건너뜀, 연구 pytest 26 통과(밀도 분리 5, 블록 수 ablation 14, 세장비 진단 1, 검증 재사용 6). 수치는 raw 쪽 `check_docs_r10.py`로 커밋 JSON과 대조했다. main 병합·release는 하지 않았다.

### 2026-12-08 §10.16·§10.17 독립 검토 반영 (`bf3d541e`)
- 독립 읽기 전용 검토(미검토였던 §10.16 `da9073d1..7573891f` 및 이번 라운드 `7573891f..f926cd64`): blocker 없음, 중요 4건, 경미 6건, nit 4건. `git diff 7a203fc2 -- crates/` 비어 있음, `origin/main`=`01c80b43`, `both_nofork*.diff` 적용 가능, `validation_holdout_18ff0987.json` clean provenance, 주요 JSON 3종 byte-identical 재현, §10.16 엄격 구간 검증 및 §10.17·SSOT 수치 일치를 확인했다. 바로 위 항목을 아래처럼 보완·정정한다(기존 수치 변경 없음).
- 밀도 분해 기준 명시(중요): 6요인 분해의 `own_tile_over_town`은 마스크 면적 가중 블록 면적 기준(`own_mask_weighted_face_over_measured`, 타일 밀도 $1/\mu_{q,t}$의 마스크 면적 가중 평균)이며, 블록 수 가중 기준(`own_block_weighted_face_over_measured` 1.177-1.299, $\mu_{q,t}$의 블록 수 가중 평균의 역수)과의 비가 `tile_spatial_weighting`(가족 중앙값 1.022-1.179)이다. 대안인 3개 등면적 band(각 1/3 가중)·용도 기준 `own_band_use_over_town`의 `both` 가족 기하평균은 1.224-1.502(`heldout_mix_over_own_band_use` 0.902-1.082)다.
- 2블록 묶음 대수 서술 정정(중요): 동일 면적 2블록 묶음이 4배로 바꾸는 것은 방향 있는 길이/폭 비($L/w$)이며, 비방향 세장비 $\max(a,b)/\min(a,b)$는 $L_1/w \ge 1$일 때만 4배, $L_1/w \le 1/4$일 때 1/4배, $1/4 < L_1/w < 1$에서는 중간 배율(0.5에서는 1배)로 바뀐다.
- `18ff0987` 밀도 회귀 가족 누락 보완(중요): `made_over_mixture` 중앙값은 fine-grain(1.108→1.135, 쌍별 1.017 [1.003, 1.032])·mixed(1.119→1.140, 쌍별 1.026 [0.989, 1.047])뿐 아니라 gridiron(1.103→1.123, 쌍별 1.013 [1.000, 1.028])에서도 올랐고, `blocks_per_km2_ratio_median`은 fine-grain·estates(2.607→2.668, 쌍별 0.988 [0.953, 1.059])·gridiron(1.692→1.736, 쌍별 1.004 [0.984, 1.031])·mixed 4개 가족에서 올랐다.
- 경미·검사 보강: `bf3d541e`에서 `test_fabric_block_count_ablation_20261208.py`의 RNG 비이동 테스트를 가족당 2개 도시로 고쳐 비퇴화 `bootstrap_95` 동등성을 검증했다. `both_nofork_dead`의 `area_over_ring` 95% CI는 estates([0.99710, 0.99928])·gridiron([0.99910, 0.99995])에서만 1을 제외하고 나머지 세 가족에서는 1을 걸친다. raw 쪽 새 스크립트 `check_docs_r11.py`로 엄격 구간 §10.16, §10.17 미검사 항목·실패 목록·provenance 시각 순서, §10.18·SSOT 수치를 모두 검증했다(`check_docs_r9.py`, `check_docs_r10.py`도 함께 통과). main 병합·release는 하지 않았다.

### 2026-12-08 수렴 이론 루프 `q06_convergence_20261208` `R01–R10` 완료 (`472c4dd7..bd07e5f9` + `R10`)
*정정: `R02`·`R06`·`R08`·`R09`의 문서 오기 및 `morph_scenarios.py` 해시 서술은 아래 `2026-12-08 수렴 코딩 루프 C01–C10 완료` 항목에서 정정.*
- 범위·규율: 엔진 소스(`crates/metroflow-rust/src/`) 무변경 상태에서 10단계 수리물리·알고리즘 최적화·블로커 해석 정리를 증명하고(`docs/qim/q06_convergence_20261208/R01.md..R10.md`), 매 단계 기계 검증 테스트(`crates/metroflow-rust/tests/q06_theory_checks.rs`, 9/9 통과)와 개별 커밋·푸시를 마쳤다.
- 주요 정리: (1) `R01` 관측 비트 동치 $\mathcal{E}_{\mathrm{QIM}}$ 및 Amdahl–작업 분해(`composite_river_s11` `original_registry_build` 71.658 s·`simulation` 64.686 s / 총 145.544 s, `fabric_compact_river_s11` 8.016 s·37.548 s / 총 46.429 s); (2) `R02` 운동파 원자-구멍 보존 및 흡수 그리드락 유향 순환 필요충분조건·활성 유량 교량 순위(`--flow-receipt`)·최소 저장 순환 둘레(`girth`); (3) `R03` Kahan 체계적 정수화 구간 오차($<1$, 총합 $\le 0.5$) 및 LRU-8 스래싱 하한 대 병렬 목적지 포텐셜 + 병렬 무순환 $k=1$ 탐색·순차 레그 등록 비트 동치; (4) `R04` 구간 고정 비용·폐쇄 대기 FIFO 단조성, 비전환 경로 무할당 슬라이스 게이트 및 병렬 다중 기점 `one_to_all` 동치; (5) `R05` `qim_step` 무할당 SoA 스크래치 동형성 및 신호 경계 캐시 건전성; (6) `R06` Meijster–Roerdink–Hesselink 정확 분리형 $O(WH)$ EDT(Rayon 행·열 병렬, `u32` 144 MiB) 및 평면 로컬가로 몫 존 경계 추출 동치; (7) `R07` 고정 깊이 행 세장비 접힘 $E_k=\exp(|\ln e_1+\ln A_1-\ln(f A_k)|)$·침식 생존 편향 및 2-세그먼트 V-킹크 끝점 각편차 항등식 $\beta(s)=\arccos(1/s)$($s=1.01\Rightarrow 8.069^\circ$, $s=1.02\Rightarrow 11.365^\circ$); (8) `R08–R09` 멀티모달 `no_stop_within_access`(2,440건) 정적 보로노이 분할 및 $O(N+288)$ ULP 정확 버킷 보존(비이진 폭 7.3 s 반례 포함)·`morph_scenarios.py`의 파이썬 `hash(nid)` 비결정성 결함 규명.
- `C01–C10` 계약 동결 완료. main 병합·release 및 `PLAN.json` 변경 없음.

### 2026-12-08 수렴 코딩 루프 `q06_convergence_20261208` `C01–C10` 완료 (`7b5f3c15..122354d5` + `C10`)
- 정정(`R02`·`R06`·`R07`·`R08`·`R09`·`R10` 독립 검토 반영): (1) `C02` 실측에서 `morph_scenarios.py`는 이미 결정적 `hashlib.sha256(node.encode()).digest()[0]`과 개발 블록 무게중심 거리 순위를 썼으며 `fabric_compact_river_s11` `closure0`는 원래 활성 교량 `b833-13394`(1,540.0대)를 택했다(`--flow-receipt`는 일반적인 0-유량 교량 선택 방지용); (2) `R02.1`은 floor 상계, `R02.2`는 $L_e^{\mathrm{stor}} \ge \max_a m_a \ell_a$ 가정; (3) `R06.1` 2단계 팝 조건은 엄격 부등호 $s(v_q, u) < t_q$(구현은 일치), $4 \times 6{,}000^2 = 144.00\text{ MB}$(`137.33 MiB`)이며 `g_cols`를 `u32`로 경량화한 실제 피크 EDT 메모리는 $8 W H$(`288 MB` / `274.7 MiB`), 블록 추출은 4-연결(`4-CC`), 존 정렬키는 `(r2, first_block_id)`, 경계는 무향 변 중복도 `c == 1`; (4) `morph_day_summary.py`와 `qim_day_summary`는 모두 단일 패스 반열린 구간 `floor(entered / 300)`·`floor(exit / 300)`을 사용(`R08.2`/`R09.1`은 일반 닫힌 우측 버킷 정리); (5) `R07.2(2)`는 대칭 부호 $\sigma$ 독립 가정 하 정확 하계 $\max(\beta, |Y|) \ge \beta$로 보완($\eta_{\mathrm{snap}}$ 기하 결합 단서 명시).
- Python 계산 이관(`C01–C05`): `metroflow qim-converge census|diagnose-mm`, `qim-realize`, `qim-scenario signals|closure --flow-receipt`, 스트리밍 `qim-day-summary` / `qim-realization-compare` / `qim-link-volumes`, `qim-zones` + `qim-spatial --zones`(`composite_river_s11` 사전 계산 `city_layer` 88개 구역 + `city_zones` → Python `metroflow_frontend` 무계산 3,056,088 B HTML 표시), `metroflow-morph-city audit|fabric-city|fabric-calibrate|fabric-validate`(Rayon 정확 분리형 $O(WH)$ EDT)를 순수 Rust 백엔드로 이전했다(생성기 `atlas_fabric.rs`·`atlas_grow.rs` 0줄 변경).
- Rust 병렬화·경량화·무할당(`C06–C08`): (1) `V1RoutingGraph::solve_pairs_k1_parallel`로 고유 목적지 포텐셜 및 자동차/화물 `k=1` A*를 병렬화하고 순차 레그 등록을 유지; (2) `QimRouter` 힙 재사용, `route_departure`/`route_after_step` 조기 탈출 차용 슬라이스 검사, Rayon 병렬 `od_origins` 및 `mm_access_due` 자동차 관측자; (3) `v1_qim_road` 영속 SoA `QimStepScratch`(`V1Road` 포인터 바인딩) 및 단조 신호 경계 캐시(`QIMSTAT4`/`QIMSTAT5` 직렬화 무변경).
- 24h 플래그십·블로커 검증(`C09`, `results/q06_convergence_20261208/c09_convergent_campaign.json`, `timeout 7200` + `prlimit --as=8589934592`):
  - `fabric_compact_river_s11`(95,081 legs): 4/4 `state_digests` 100% 비트-동일(`0ba19b5a83f61f97fdb2aa9a965201278f1327230e67390f3fd3ce893d58b0b1`), `wall_s` 46.429 s → 30.108 s(1.54×), `original_registry_build` 8.016 s → 0.697 s(11.50×), `simulation` 37.548 s → 28.638 s(1.31×), `peak_rss_bytes` 241,442,816 B(< 4 GiB). 43,200 s 별도 프로세스 `--save`(16.353 s)/`--resume`(15.199 s) 최종 해시 100% 일치.
  - `composite_river_s11`(2,603,009 legs): 4/4 `state_digests` 100% 비트-동일(`549bca838d47a9684ab348162a0d936f6c23feeeadc83a53419ad6b0cbf01ebe`), `wall_s` 145.544 s → 37.355 s(3.90×), `original_registry_build` 71.658 s → 6.460 s(11.09×), `simulation` 64.686 s → 26.820 s(2.41×), `peak_rss_bytes` 2,063,126,528 B(< 4 GiB).
  - 활성 유량 교량 폐쇄(`--flow-receipt`): `b833-13394`(일 1,540.0대) 선택, 최소 저장 순환 둘레 9링크·912.64 m·177대, `closure0`와 비트-동일하게 출발 368회·경로중 79회 전환(435 동적 경로) 확인.
  - 멀티모달 `2,440`건 미도달 분해(`diagnose-mm`): `bridge_urban_rule=true`(교량 2/2 이미 보행 가능), 642문 중 549문 900 s 이내·0문 교량 장벽·93문 도시 교량 포함에도 900 s 초과(단절 0, 최단 정류장 도보 905.93–1,706.98 s, 중앙값 1,126.73 s), `2 × 1,220 = 2,440` 왕복 쌍 정확 일치.
  - 릴리스 Rust 대 Python 가속: `fabric-city` 0.299 s 대 1.545 s(5.17×), 109개 도시 `fabric-calibrate` 0.148 s 대 0.446 s(3.01×), `audit` 0.043 s 대 0.108 s(2.48×, 100% JSON 일치).
- 검증·종결(`C10`): 독립 읽기 전용 검토(0 blocker, 3 major, 6 minor, 3 nit — 전항 해소), `check_docs_r9..r12.py` 통과, `cargo test --workspace` 1,120 통과·0 실패(외부 Dec-4 경로 부재 기존 1건 제외), 프론트엔드 `unittest` 42 통과(3 건너뜀), `tests/research/test_*202612*.py` 26 통과. main(`01c80b43`)·`PLAN.json` 무변경, 병합·release 없음.

### 2026-12-08 적대적 감사 후속 보정 및 검증 업그레이드 (`U01–U06`, `results/q06_convergence_20261208/u04_verified_ablation_and_readiness.json`)
*정정: `U04`/`U05`의 `ABLATE_C08` 불완전 및 `C07` 귀속 교란(`MAJOR-1`), 얕은 CI 체크아웃(`MAJOR-2`), `diagnose-mm` `destination_choice` 스키마(`MAJOR-3`) 보정 및 재측정 결과는 아래 `2026-12-08 적대적 재감사 보정 및 종결 (U06)` 항목에서 정정.*
- 범위·거버넌스 경계(`P0#1`, `P0#2`): `docs/qim/PLAN.json`(`acceptance_status: "FAILED"`, `release_accepted: false`)·`main`(`01c80b43`)·`atlas_fabric.rs`/`atlas_grow.rs`(`7a203fc2`) 무변경. 블록 밀도 격차(`1.40–2.31×`, §10.17)와 대중교통 완주율(`26,713 / 30,020 = 89.0%`) 및 합성 교통동역학(외부 데이터 학습 배제) 경계를 명시. `R01–R10`은 해석적 수기 유도 + 수치 점검(`q06_theory_checks.rs`)이며 형식증명기(Lean/Coq) 기계증명이 아님을 명시하고 `R02/R06/R07/R08/R09/R10/C03/C04/C09.md` 각 절 제목 아래 정정 포인터를 추가.
- 예산·메모리·스레드 출처 보강(`U01`–`U02`, `P1#4`–`P1#6`): `Router` 선계산을 `byte_budget - router.estimated`로 회계되는 목적지 그룹화 `(u32, u32) -> Box<[u32]>`로 교체하고, `QimRouter::clone_for_observer`를 zero-copy `QimSearchScratch`로 대체. `metroflow-qim-run` 기본 실행을 실제 `1` 스레드로 고정(`PLAN.json` `threads: 1` 준수, 비요청 Rayon 풀 생성 제거)하고 `--threads N`을 `metroflow run`과 `metroflow-qim-run`에 노출해 영수증 `threads`에 실스레드 수를 진실 기록.
- 이식성·경고 제거·CI(`U03`, `P0#3`, `P1#8`): 4개 `q06_*_parity.rs`에서 `/home/cosmosapjw` 하드코딩 및 묵시적 조기 `return` 제거(자급자족 기본 테스트 + `METROFLOW_Q06_RAW_DIR` 미설정 시 명시 실패하는 `#[ignore]` 테스트 분리). 읽기 전용 `metroflow plan validate-repo` 추가(`plan validate`의 외부 Q04 아카이브 fail-closed 유지), `tests/research/conftest.py`로 격리 이전 구 파이썬 테스트 수집 분리, 컴파일러 경고 `128 -> 0`(기본 및 `python-extension` 모두 0건), `.github/workflows/akm3-native.yml`에 통합 테스트·`plan validate-repo`·`tools/research/q06_check_docs.py` 연동. 툴체인 지문 `rustc 1.99.0 (b940084d7 2026-09-28)`, `Cargo.lock` SHA-256 `d7ee04ca3f77da29b69841a41fa87a25d456060b766a7290a9eab480fb4d9049` 기록.
- 동일 세션 `N=5` 교차 A/B 및 `N=3` 개별 ablation(`U04`, `P2#9`, `7200 s / 8 GiB` 제한, 61회 24h 실행 전건 4/4 `state_digests` 비트 동일):
  - `fabric_compact_river_s11`(`0ba19b5a...`): `pre_c06` 중앙값 `48.472 s` (`47.319–49.392 s`, 레지스트리 `8.427 s`, 시뮬레이션 `39.188 s`, RSS `164,376,576` B) → 기본 `threads=1` `28.965 s` (`28.477–38.500 s`, `1.67×`, 레지스트리 `1.192 s` `7.07×`, 시뮬레이션 `26.960 s` `1.45×`, RSS `161,132,544` B — C09 `241,442,816` B에서 기준선 이하로 감소), `threads=8` `28.095 s` (`1.73×`, RSS `161,075,200` B), `threads=24` `28.373 s` (`1.71×`, RSS `173,371,392` B).
  - `composite_river_s11`(`549bca83...`): `pre_c06` 중앙값 `91.890 s` (`89.451–119.413 s`, 레지스트리 `48.713 s`, 시뮬레이션 `39.059 s`, RSS `1,790,443,520` B) → 기본 `threads=1` `40.826 s` (`37.673–53.623 s`, `2.25×`, 레지스트리 `10.202 s` `4.77×`, 시뮬레이션 `25.989 s` `1.50×`, RSS `1,773,088,768` B — C09 `2,063,126,528` B에서 기준선 이하로 감소), `threads=8` `36.125 s` (`2.54×`), `threads=24` `35.157 s` (`2.61×`, RSS `1,799,200,768` B).
  - `C06`~`C08` 개별 ablation(fabric 24h, `N=3`): 단일 스레드 목적지 그룹화 포텐셜 재사용(`C06`)이 레지스트리 `8.165 s` 단축(`9.387 s -> 1.222 s`, 24스레드 추가 이득 `0.346 s`), `C07`이 시뮬레이션 `4.285 s` 단축(`34.373 s -> 30.089 s`), `C08` 스크래치 재사용이 `3.667 s` 단축(`30.089 s -> 26.421 s`). 가속의 주 원인은 병렬화가 아니라 알고리즘 개선임을 ablation으로 확정.
- 신호화·다법칙·`fabric-city`·`diagnose-mm` 정정(`P1#7`, `P2#10`–`P2#12`):
  - 24h 신호화 대표도시(`192`개 활성 신호 링크, `69,120` 스텝): `pre_c06`(`107.157 s`), `threads=1`(`93.424 s`), `threads=8`(`78.625 s`), 43,200 s 저장(`52.266 s`)+재개(`39.531 s`) 전건 역사 SHA-256 `1cd9068f1e38ba912ee180bbcf9531bc227ded9d27b5cf82dc73349378321065` 비트 동일. 4h 첨두 다법칙(`spatial-queue`, `point-queue`, `kinematic-wave;source=weighted`, `v03-bulk`) 역시 `pre_c06` 대비 `threads=1/8` 전건 비트 동일.
  - `fabric-city`(`N=5` 중앙값): Rust 릴리스 CLI `0.259 s` (`0.254–0.275 s`) vs Python 콜드 CLI `1.418 s` (`5.47×`, `numpy`/`scipy` 임포트 `0.259 s` 포함) vs Python 웜 인프로세스 `1.099 s` (`4.24×`). 패리티는 비트 일치가 아니라 허용오차 기반(`face_q` 최대 절대차 `3.64e-12`, `face_elong_q` `2.75e-14`, `1e-6`/`1e-4` 이내).
  - C09 `diagnose-mm` 정정: `mm.walk` 튜플 `[u, v, length_m, walk_time_s]`에서 `walk[2]`(`length_m`)를 순방향 초로 오독해 미도달 문을 `93 / 642`로 과대 계상하던 버그를 대칭 `walk[3]`(`walk_time_s`)으로 수정하고 `--manifest` 체계 표본 귀속을 추가. 실제 `> 900 s` 미도달 문은 **`60 / 642` (`9.3%`)**(`909.43 s` 최소, `1,079.72 s` 중앙값, `1,262.15 s` p90, `1,398.70 s` 최대; 교량 장벽 `0`, 교량 구제 `0`)이며, 이 60개 문(출발 `58`·도착 `2` 블록)이 `30,020`건 버스 요청 중 `1,220`건 출발(`1,061` 출발만 + `144` 도착만 + `15` 양쪽) + `1,220`건 짝 복귀 = **`2,440`건 `no_stop_within_access`**를 100% 정수 일치로 설명함을 검증.

### 2026-12-08 적대적 재감사 보정 및 종결 (`U06`, `results/q06_convergence_20261208/u06_verified_ablation_and_readiness.json`)
- 1차 독립 적대적 재감사(`0 BLOCKER`, `3 MAJOR`, `3 MINOR`, `5 NIT`) 전항 보정:
  - `MAJOR-1`(`P2#9`): `V1Road::qim_step_ablated`를 추가해 `METROFLOW_QIM_ABLATE_C08=1`이 스크래치 재사용·신호 캐시뿐 아니라 빈 창/빈 셀 단축 경로와 `!bulk` 유휴 `Motion` 할당 생략(`black_box` 가드 포함)까지 완전 비활성화하도록 보완(단위 테스트 픽스처도 `ablate_c08()` 반영; 런타임 `--resume`은 U02부터 `QimEngine::new` 경유 반영). `Exp B`를 `pre_c06`과 `c06_c08_t1`(`ABLATE_C07=1` leave-one-out)을 포함한 **8군 `N=5` 교차 실험**으로 재실행.
  - `MAJOR-2`(`P0#3`/`P1#8`): `.github/workflows/akm3-native.yml`에 `fetch-depth: 0`을 추가하고 `tools/research/q06_check_docs.py`가 디스크에서 `atlas_fabric.rs`·`atlas_grow.rs` 고정 SHA-256을 항상 검증(전체 git 이력 존재 시 `git diff 7a203fc2` 병행)하도록 수정 및 비-git 임시 트리 회귀 테스트 추가.
  - `MAJOR-3`+`NIT-2`(`P2#11`): `qim_converge.rs`가 `calendar.choice` 대신 `calendar.destination_choice`(`Vec<(u32, u32, Vec<(u32, f64)>)>`, `v1_calendar.rs` 동일 검증)를 읽고 `v1_qim_mm.rs`와 동일한 `f32` 도보 Dijkstra를 쓰도록 수정 및 회귀 테스트 추가.
  - `MINOR-1`~`3`+`NIT-1,4,5`: `Router` 선계산 `used_bytes = min_map_bytes` 초기화·동적 청크 예산 상한·레그 루프 중 `precomputed_bytes` 합산 회계, `metroflow run --threads 1` 명시 시 `--threads=1` 전달(환경변수 우선권 보장), `C06`/`C07`/`R01`/`R03`/`R04`/`R05`/`U05_READINESS_UPGRADE.md` 인라인 포인터 보강, `#[ignore]` 플래그십 테스트의 실제 `threads=1` 대 `4` CLI 비교 및 `solve_pairs_k1_compact_budgeted` 직접 검증 반영.
- 신규 `U06` 전체 캠페인 실측(`q07_u06`, `7200 s / 8 GiB`, 전건 100% 비트 동일, 기존 `u04` JSON 및 `q07_u04` 보존):
  - `Exp A`(`N=5` 교차): `composite_river_s11`(`549bca83...`, `99%` CPU) `pre_c06` `92.444 s` (`86.006–96.136 s`, 레지스트리 `50.108 s`, 시뮬레이션 `37.656 s`, RSS `1,790,078,976` B) → 기본 `threads=1` `37.631 s` (`35.789–41.366 s`, `2.46×`, 레지스트리 `7.585 s` `6.61×`, 시뮬레이션 `26.026 s` `1.45×`, RSS `1,772,048,384` B), `threads=8` `34.475 s` (`33.238–37.940 s`, `2.68×`, RSS `1,792,503,808` B, `108%`), `threads=24` `34.593 s` (`33.088–38.206 s`, `2.67×`, RSS `1,799,000,064` B, `114%`). `fabric_compact_river_s11`(`0ba19b5a...`, `r0–r2` 일시 호스트 부하 포함) `pre_c06` `61.151 s` (`50.328–141.539 s`, `94%`, RSS `164,507,648` B) → `threads=1` `36.286 s` (`30.324–54.462 s`, `1.69×`, RSS `161,808,384` B, `99%`), `threads=8` `38.162 s` (`1.60×`), `threads=24` `32.988 s` (`1.85×`).
  - `Exp B` 8군 `N=5` 교차 ablation(`fabric` 24h, `99%` CPU, 40/40 비트 동일): `pre_c06` `45.780 s`(시뮬레이션 `36.921 s`) vs `all_ablated_t1` `47.284 s`(시뮬레이션 `38.421 s`, 미비활성화 잔여 `-1.500 s` — 숨은 잔여 가속 0%). `C06` 단일 스레드 목적지 그룹화 포텐셜 재사용이 레지스트리 **`6.996 s`** 단축(`8.104 s -> 1.108 s`, 교차 단계 시뮬레이션 이동 `0.038 s`, 24스레드 추가 `0.648 s`), `C08` 도로 스텝 최적화가 시뮬레이션 **`11.946 s`** 단축(`38.358 s -> 26.413 s`). 비혼잡·비폐쇄 기본 `fabric`에서는 `C07` 효과가 `0.025 s`(누적) / `-1.290 s`(leave-one-out)로 잡음 수준(`~0 s`)임을 확정해 `U04`/`U05`의 교란된 `+4.285 s` 서술을 정정. `C06 + C08 = 18.942 s`가 `all_ablated_t1 -> full_q07_t1` 총 단일 스레드 단축 **`19.086 s`**(`pre_c06` 대비 **`17.582 s`**)의 `99.2%`를 설명(24스레드 추가 `1.441 s`).
  - `Exp C–E`: 24h 신호화(`192`개 링크, `69,120` 스텝) `pre_c06` `88.941 s` → `t1` `67.810 s` / `t8` `70.045 s` 및 43,200 s 저장(`36.503 s`)+재개(`37.014 s`) 역사 SHA-256 `1cd9068f1e38ba912ee180bbcf9531bc227ded9d27b5cf82dc73349378321065` 비트 동일; 4h 다법칙(`spatial-queue` `13.396 -> 4.850/4.350 s`, `point-queue` `13.227 -> 4.653/4.255 s`, `kinematic-wave;source=weighted` `14.307 -> 5.290/4.759 s`, `v03-bulk` `16.760 -> 8.557/7.984 s`) 전건 비트 동일; `fabric-city`(`N=5`) Rust `0.272 s` (`0.265–0.283 s`) vs Python 콜드 `1.377 s` (`5.06×`, 임포트 `0.287 s`) vs 웜 인프로세스 `1.054 s` (`3.88×`, 허용오차 패리티 `3.64e-12`/`2.75e-14`); `diagnose-mm` `60 / 642` (`9.3%`, `909.43–1,398.70 s`, 중앙값 `1,079.72 s`, p90 `1,262.15 s`) → `2,440 / 30,020` 정확 일치 유지. `PLAN.json`(`FAILED`/`false`)·`origin/main`(`01c80b43`)·생성기 2파일 무변경.
- 최종 검증 및 2차 독립 재감사 종결: 기본·`python-extension` 컴파일 경고 `0`건, `cargo test --workspace` `1,122` 통과 / `0` 실패, 외부 플래그십 `--ignored` `4/4` 통과, 프론트엔드 `unittest` `42` 통과(`3` 건너뜀), `pytest tests/research` `36` 통과(`0` 수집 오류), `ci_test_partition` `333`파일 검증, `q06_check_docs.py` `364`건 및 `check_docs_r9..r13.py` 전건 통과, `plan validate-repo` 통과(`plan validate` 외부 Q04 fail-closed 유지). 2차 독립 읽기 전용 재감사 최종 판정 **`PASS`**(`0 BLOCKER, 0 MAJOR, 0 MINOR`; 기존 `P0#1`–`P2#12` 전항 `CLOSED` 또는 `CLOSED_WITH_BOUNDARY`).

### Q08 S2 — 대표도시 대중교통 접근성과 완주

`fabric_compact_river_s11`의 원본 형태와 수요를 보존한 파생 도로망에서 교량 중간 정류장, 지선, 증편 시간표를 함께 검증했다. 도보 900초 이내 출입구는 642/642, 대중교통 완주는 30,020/30,020, 타 수단 재배정은 0건이었다. 운행 횟수도 540회에서 2,160회로 바뀌었으므로 중간 정류장 단독의 효과로 해석하지 않는다. 근거: `results/q08_release_candidate_20261209/s2_transit_validation.json`. 연구 브랜치의 단계 결과이며 릴리스 승인과는 별개다.

### Q08 S3 — 시간 해상도와 경로 정책의 수치 검증

2026-12-12 · [물리 유도와 연구 결과](../research/Q08_TRAFFIC_PHYSICS_KO.md) · [입력과 재현 절차](../../results/q08_release_candidate_20261209/s3/README.md)

Rust 실행 56회 중 29회가 하루에 도달했다. 기존 네 격자 판정은 **13/15**로 실패를 유지한다. 짧은 도로의 전파 시간으로 선택한 1.25초와 0.625초는 폐쇄 없는 두 망의 하루 비교에서 허용 범위 안이었다. 두 방향을 모두 제거하면 원래 교량을 지나는 피크 차량 575대는 주어진 양 끝점 사이를 우회할 수 없다. 별도 간선도로에서는 8,433대가 우회 가능했다. 그곳에서 10초 갱신·최소 절약 300초 정책은 1.25초 실행의 외출 미완료가 0대였고 0.625초에서는 5,148대였다. 같은 망의 고정 정책도 0대에서 9,045대로 달라졌다. 네 폐쇄 정책 모두 미세화 기준을 벗어나 기본 정책 변경과 수용 승격을 보류한다. 다음 비교는 폐쇄 해제 전후 선두 차량의 저장 공간·신호·합류와 서비스 사건을 분리한다. 과거 도시 교통·접근성 연구의 수요와 통행 장부를 유지하며 외부 학습, 계획 변경, UGD-2 결정, main 병합, 릴리스는 수행하지 않았다.

### Q08 · 재개통 뒤의 저장 제약과 사건 시계

2026-12-12 · [수학적 조건과 검증](../research/Q08_QUEUE_DYNAMICS_KO.md) · [재현 입력과 명령](../../results/q08_queue_research_20261212/README.md)

고정 경로 간선 폐쇄 실험에서 인과적 진입과 사건 시각 기준 서비스를 결합하면 1.25초와 0.625초에서 차량 통행 63,884건이 모두 완료되며 288개 재고, 24개 누적 이탈량 및 세 완료 평균이 일치했다. 대중교통은 30,020건 중 26,718건이 완료됐다. 두 조건의 결합 효과만 확인했다. 고정 경로에 저장 길이 1 m를 더한 두 변형에서는 가는 격자의 교착이 지속됐다. 기존 13/15 판정과 운영 기본값을 유지한다. 다음 검증 대상은 서비스 시각 고정과 사건 분할의 분리, 추가 격자와 동적 경로 재현, 정류장 접근 불가와 대체 경로 소진이다.

### Q09 — v1.5.0 프로덕션 승격 및 적대적 감사 완료

2026-12-13 · [승격 계획](../research/Q09_PRODUCTION_PROMOTION_PLAN_KO.md) · [최종 감사 보고서](../research/Q09_PRODUCTION_RELEASE_AUDIT_KO.md) · [재현 스크립트](../../results/q09_production_release_20261213/replay.sh)

`UGD-1`~`UGD-4` 승인 하에 10개 DAG 노드(`N01–N10`)를 완수해 9개 릴리스 블로커(`B01–B09`)를 해소하고 `docs/qim/PLAN.json`을 `v1.5.0`(`APPROVED`, `release_accepted: true`)으로 승격했다. 기존 초기 8시간 실패(`FAILED`) 및 개정 범위(`VERIFIED_SCOPED`)와 v1.4.0 원형(`PLAN_1_4.json`, `2281f749...`), v2.0 생성기(`atlas_fabric.rs` `82513ff8...`, `atlas_grow.rs` `caa5b646...`), `q03_gate.rs`·`q04_gate.rs`·`q05_gate.rs`는 바이트 단위로 보존했다. 핵심 성과: (1) 1스레드 0.625 s `324.399 s`(< 600 s, 교차 피크 RSS `173 MB`, 재개 피크 `190.1 MB`); (2) `cfl=dyadic` 4도시 × 4격자 **15/15** 수렴(`7,440,272` FIFO 0 위반); (3) `route_spillback=causal` 3격자 교착 0·63,884/63,884 완주·평균 외출 통행시간 단축(`7,109.10 s` vs `7,133.56 s`)·Wardrop 일방 후회 감소(`4,655.95 s < 4,667.50 s`); (4) `transit_row=dedicated` 1.25/0.625 s 대중교통 **100.00%**(`30,020/30,020`) 완주; (5) Lean 4.36.0 19개 정리(`5/5` S4 의무, `leanchecker`·`CheckAxioms.lean` 통과) + 14,400/14,400 속성 시험; (6) v2.1 형태학 50/50 스윕·218/218 LOTO 8/8 게이트 통과(`estates` `1.1635`, `gridiron` `1.1723`, `gm60` `1.8476 -> 1.6313`)·24h 플래그십 비트 동일; (7) 호스트 경로 0건 오프호스트 `metroflow plan validate` 종료코드 `0` 및 클린룸 PyO3·프론트엔드 44시험 통과; (8) `N10` 적대적 수렴 감사 2회차(1차 Class-A 6건 수정 → 2차 **0 Class-A / 0 Class-B** `ZERO_DEFECTS_PASS`) 달성 후 `SHA256SUMS` 봉인, `APPROVED`·`release_accepted: true` 승격 완료.



### Q10 — v1.5.1 릴리스 복구 및 적대적 재감사 완료 (2026-12-14)

2026-12-14 · [복구 계획](q10_release_recovery_20261214/README.md) · [릴리스 게이트](../../artifacts/q10_release_recovery_20261214/Q10_RELEASE_GATE.json) · [릴리스 명세](../../artifacts/q10_release_recovery_20261214/Q10_RELEASE_MANIFEST.json)

`Q09`의 `v1.5.0` 태그(`01c80b43`)와 스냅샷(`PLAN_1_5_0.json` `64da13b0...`), `PLAN_1_4.json`(`2281f749...`), v2.0 생성기(`atlas_fabric.rs` `82513ff8...`, `atlas_grow.rs` `caa5b646...`), `q09_gate.rs`(`a9b607b0...`), `Theorems.lean`(`48dcef04...`) 및 과거 `FAILED`/`VERIFIED_SCOPED` 기록을 바이트 단위로 보존한 상태에서 `B00`–`V03` 복구 DAG를 완수해 `docs/qim/PLAN.json`을 `v1.5.1`(`APPROVED`, `release_accepted: true`)으로 승격했다. 핵심 검증 결과: (1) 비FIFO 정확 유리수 오라클(`C01`) 및 구간 인증 TDSP 솔버(`C02/2`, 음수 `t0` 거부·1-ULP 하한 가드)로 `C06/2` 9개 정책군(`outward n=28,613`, `peak n=8,433`, Pass-2 거짓 `Exact` 승격 제거)을 재인증해 `R04` 구간 우세를 판정(`uncontrolled` 대비 `PROVEN_REDUCTION`, `fixed` 대비 `INCONCLUSIVE`); (2) 1152비트 정확 이진 유리수 체계적 정수화(`C03`)와 1-ULP·`!clock_events` 닫힌 끝점 보호 사건 생략(`C04`, `strict_extra_elisions > 0`, `missed_sink_events = 0`); (3) 외부 USB NTFS 플러시 지연 실패(`C05/2`, `888.619 s`)를 보존한 뒤 로컬 NVMe 1스레드 AB-BA-AB 재집계(`C05/3`, `rustc 1.100.1`)로 `coarse 273.081 s`·`fine 323.091 s`·최대 `325.121 s`(< 600 s)·RSS `161.4 MiB`(< 4 GiB)·`uncensored_trips=28,613` 및 `rustc 1.99.0` 대비 86,400초 상태 해시 100% 비트 일치 확인; (4) `C07/2` 15/15 CFL·3격자 경로·2×2 서비스 + `R08` 필수 `;transit_row=dedicated_closed` 폐쇄 대조군(`coarse`/`fine` 모두 `locked_end=0`, `30,020/30,020` `100.00%` 완주) 확인; (5) `C08/2` 109도시×2시드 LOTO에서 `R09` 10,000회(`seed=20261214`) 기하평균 부트스트랩(`gridiron 0.6319`, CI95 `[0.5239, 0.7847] < 1.0`, 시드 순열 비트 불변)과 기존 `Q09` 산술비율(`0.6406`, CI95 `[0.5440, 0.7683]`)을 분리 바인딩; (6) `C09/2` `cfl=dyadic + route_spillback=causal + transit_row=dedicated` 통합·`43,200 s` `save/resume` 전용차로 메타데이터·공간 접기·`python3 -S` 프론트엔드·LUTI 다음 수요 결합 검증; (7) Lean 4.36.0 총 40개 정리(`Q09 19` + `Q10 21`, `0 sorry`, 표준 공리만), `V01/3` 클린룸(중복 제거 Rust `1,332` 시험 + `44` 프론트엔드 시험, `RUSTUP_TOOLCHAIN` 재정의 없음), `V02` 2회 적대적 감사(`V02/1` 8A+1B 결함 시정 → `V02/2` **0 Class-A / 0 Class-B** `PASS`, 505건 독립 검증)를 통과했다. 적용 한계: 100,000명 합성 도시 및 109개 도시 LOTO 검증은 미보정 실도시의 경험적 타당성을 확정하지 않는다. 롤백 시 `v1.5.0` 태그(`01c80b43`) 및 `PLAN_1_5_0.json`으로 복귀하며 `QIMSTAT4`/`QIMSTAT5` 체크포인트 및 `metroflow_native_declaration_v1` 매니페스트 호환성을 유지한다.



### Q11 — v1.5.1 첫 프로덕션 릴리스 후보 정비 (2026-12-15)

2026-12-15 · [사전 등록](q11_first_production_release_20261215/PREREGISTRATION.md) · [v2.2 철회 기록](../../results/q11_first_production_release_20261215/v22_attempt/receipt.json) · [형태 기록 §10.19](../research/CITY_MORPHOLOGY_20261207.md)

사용자 결정(원인 교정 1회, 제품 CI 추가, 후보 봉인까지, `v1.5.0` 태그 보존)에 따라 v1.5.1 후보를 정비했다. (1) Q09-N07 v2.1 생산 보정은 donor 타일의 블록 면적 분위를 가족별 `effective_area_debias_factor` 1.94–2.592배로 늘려 밀도 게이트(중앙값 0.890–1.206)를 맞췄다. 그 대가로 held-out `block_face_m2` 비가 다섯 가족 모두 커졌다(v2.0→v2.1, compact 1.351→3.781, estates 2.280→2.791). 짝지은 v2.1/v2.0 면적 W1 기하비의 95% 신뢰구간은 compact·fine-grain·mixed에서 1보다 크고 estates·gridiron에서는 1을 포함한다. (2) 이 원인을 커밋 `444dddbc`로 사전 등록한 뒤 규칙 8의 예외로 한 번 교정했다. v2.2(`377b2746`)는 K1(218개 중 217개 생성, estates `gb_harlow` 시드 12가 p95 블록 120,000 m² 검사에서 거부)과 K2(밀도 중앙값 estates 1.403, gridiron 1.325 > 1.25)를 넘지 못했다. 등록한 대로 철회했고(`99d105ac`), `crates/`는 `37ef5a76`과 바이트 단위로 같다. K3–K6은 통과했다(60비 기하평균 1.518, v2.1 1.631, v2.0 1.848). 블록 크기와 형태의 수선은 이것으로 닫는다. (3) §10.17의 자기 타일 밀도 인자(가족 기하평균 1.215–1.457)는 109개 도시 모두에서 꼬리의 20분위 절단(1.058–1.139), 타일별 분위 표현(1.078–1.153), 마스크 면적 가중(1.030–1.213)의 곱과 같다(상대 오차 3.3e-16 이하). 셋 다 생성기의 표현 선택이지 도시의 성질이 아니다. Repair 1(`18ff0987`)의 길쭉함 변화는 아래의 짝지은 비교로 판정한다. (4) Q10 V03이 `PLAN.json`을 v1.5.1 승인으로 올린 뒤에도 `cli.rs` 시험은 1.5.0 외 판을 미승인으로 가정했다. 그래서 봉인 후보 `523d4a6c`가 자기 시험에서 실패했다. 이 결함을 `962f238f`에서 고쳤다. 릴리스 프로필 작업공간 시험은 1,332개 통과·0개 실패·22개 무시(시험 바이너리 193개)이고, 프론트엔드 44개(3개 건너뜀)가 네이티브 바이너리로 통과했다. 마지막 작업 이름이 `ci gate`인 제품 CI(`.github/workflows/product-ci.yml`)를 추가했다. (5) 기존 주석 태그 `v1.5.0`(`aefd9ffe`, 2026-12-14 07:59 작성)은 Q09 코드와 `PLAN.json`이 없는 2026-08-24 `main` 병합 커밋 `01c80b43`을 가리킨다. Q09 릴리스 상태는 `46287c81`(`PLAN_1_5_0.json`과 같은 `64da13b0...`)이다. 태그는 옮기지 않는다. Q10 기록의 "롤백 시 `v1.5.0` 태그로 복귀"는 `46287c81`로 복귀한다는 뜻으로 고쳐 읽는다. 첫 프로덕션 릴리스는 `v1.5.1`이며, 병합·태그·GitHub Release는 사용자의 별도 승인 전까지 하지 않는다. 적용 한계: v2.1의 블록은 held-out 도시보다 크다. 블록 면적이 중요하면 `fabric-*`(v2.0)을 쓸 수 있으나 밀도가 1.537–2.607배로 높다.

**Q11 정정 (독립 검토 반영, 2026-12-15).** held-out `block_face_m2` 비는 생성 도시와 held-out 도시의 로그 블록 면적 분위 사이 거리를 도시 간 퍼짐으로 나눈 부호 없는 거리 비다. 이 비는 v2.1이 v2.0보다 도시의 블록 면적 분포에서 멀어졌음을 보일 뿐, 블록이 큰지 작은지는 보이지 않는다. 부호 있는 크기 비교는 커밋된 기록에 없다. 같은 기록의 짝지은 (도시, 시드) 중앙 변화는 compact 0.991, fine-grain 0.995, estates 1.002, gridiron 1.030, mixed 0.997이며, 뚜렷한 상승은 gridiron뿐이다. `effective_area_debias_factor` 1.94–2.592는 도시별 계수(0.85–2.95, 개방 부족 0.20 이상이면 3.20까지 절단)의 가족 기하평균이다. 세 인자 분해의 항등식은 정의상 성립한다. "`crates/`가 `37ef5a76`과 같다"는 `99d105ac` 기준이고, 후보에서는 `cli.rs`가 다르다. 보관용 `ci.yml`의 같은 이름 작업 `ci gate`는 이름을 바꿔 제품 CI만 그 검사를 보고하게 했다. 자세한 내용은 형태 기록 §10.19 8항에 있다.

### Q13 · v1.5.2 경로 비용 인증 복구

v1.5.1의 이진 부동소수점 분 경계 반례에서 합법 최솟값 76.49999999985448초가 130.49999999989814초인 인증에서 제외됐다. 같은 입력의 네 경로를 순차 재생해 확인했다. 탐색은 보수적인 하한과 실제 이진 값에서 검산한 역상만 쓴다. 예산을 소진한 미결 통행은 구간으로 유지한다. Lean 정리는 조건부 순서 관계를 다루며 구현의 모든 반올림을 증명하지 않는다.

[통행별 집계](../../results/q13_route_certification/C06/1/policy.json)에서 새 도시의 고정 정책은 28,613건 중 2,436건이 미결이다. 혼잡 전파 ON과 OFF는 실현 자료가 같고 고정 정책과 구간이 겹친다. 무제어 ON에는 종료 시각에 검열된 24,535건이 있어 평균 후회값 상한을 무한대로 둔다. 혼잡 전파 ON은 무제어 ON과 비교할 때만 전체와 피크 모두에서 엄격한 감소가 확인된다. 합성 반례를 실제 오류 건수로 환산하지 않는다.

[교차 측정](../../results/q13_route_certification/C08/1/README.md)으로 CPU 거리변환을 채택했다. 기존 합산을 유지하며 CUDA를 제품에 포함하지 않는다. [통합 시험](../../results/q13_route_certification/C09/1/combined.json)은 10만 명과 86,400초, 1·8스레드, 43,200초 재개를 다룬다. 폐쇄된 혼용 차로 대조군의 교착은 유지됐다. 86,400초 공간 프레임은 미관측이다. Q13 승인과 GitHub 발행 및 재설치 검증은 별개다.

### Q14 · v1.5.3 네 결함 수리 및 프로덕션 릴리스 후보 승인

2026-12-21 · [계획·DAG](q14_release_20261220/HANDOFF_KO.md) · [릴리스 노트](RELEASE_NOTES_v1.5.3_KO.md) · [승인 기록](../../artifacts/q14_release/approval.json)

`v1.5.2`(`811cdae3`, `PLAN_1_5_2.json` `3716cc3a...`)와 과거 `Q13`/`Q10`/`Q09` 영수증, `docs/v1/PLAN.json`, `v1_qim_traversal_cache.rs`를 바이트 단위로 보존한 상태에서 `B00–B03 → R01–R10 → C01–C10 → V01–V03`을 완료해 4가지 결함을 수리했다. (1) **결함 1(`C02`)**: `CertifiedTdspGraph`와 `ReverseHFree`의 필드 비공개화, 원자적 `rebuild_from_expost`, 교차 세대 캐시/재시작 거부 및 재구축 후 `Exact 62.0 s` 복구. (2) **결함 2(`C03`/`C04`)**: 공통 반열림 폐쇄 반올림 통일(`160.0 s` 3자 `to_bits()` 일치), `54 s`(`76.49999999985448 s`) 회귀·미결 구간 보존, `801,164` 이중 API 및 `228,904` 독립 경로 재생 통과. (3) **결함 3(`C05`/`C06 3`/`C08 2`)**: 기본 `CycleGuard::Causal`(`causal-scc-pigeonhole-v1`) 및 동치 보존 가속 1–8(`CgPosCert` 자기 검증 위반 순환 인증서, `36,000->37,200 s` `232.862 s -> 70.674 s` = `3.295x`, `0..43,200 s` `418.565 s`) 도입. `feeder_2160` 12조합·4배출(`108,000 s`) 모두 교착 0·`30,020/30,020`(`100%`) 완주·`stranded=0`이며 구 `;cycle_guard=off` 대조군은 `locked_end=11,102`로 교착을 유지한다(교차 모드 체크포인트 재개는 비트 12로 차단). (4) **결함 4(`C07`/`C09 1`)**: `observe_state_digest` 공유로 종단 `86,400 s` 포함 **96프레임**(복제·보간 없음) 순수 Rust 감사(`audit_language="rust"`, `unobserved_digest_times_s=[]`, `raw_ledger_mismatches=0`)를 두 화면 모두 통과했다.

`C10` 단일 스레드 quiet `ABBAAB+6P`: `coarse` `A` 중앙값 `285.24 s`, `B` `297.29 s`(`B/A=1.0422`), `6P`(`holds=3,589`, `locked_end=0`, `on_road_end=0`) `249.79 s`(`P/A=0.8757`, RSS `168.6 MB`); `fine` `A` `299.76 s`, `B` `295.61 s`(`B/A=0.9862`), `6P`(`holds=3,779`, `locked_end=0`, `on_road_end=0`) `264.08 s`(`P/A=0.8810`, RSS `178.2 MB`). `V01 2` 클린룸: Rust debug/release 각 `1,389 passed, 0 failed, 22 ignored`, `atlas_fabric_prod` `13 passed`, Lean 4.36.0 `57` 정리(표준 공리만, `0 sorry`), Python 프론트엔드 `45 ran (42 passed, 3 skipped), 0 failed`, 격리 headless Chrome 4뷰포트(`1280×720`, `1920×1080`, `2560×1440`, `390×844`) 96프레임 시각 감사 통과. `V02 1` 독립 감사 및 7면 외부 파쇄 시험: `0 BLOCKER`, `0 MAJOR`(`MINOR` 7건·`NIT` 6건 비차단 후속 기록, `QIMSTAT4/5` 내부 CRC 부재 및 외부 SHA-256 영수증 확인 의존 명시).

**과학적 한계·정직 공시**: (1) `mixed_closure`는 `coarse`·`fine` 모두 교착 0 및 대중교통 `30,020/30,020` 완주를 달성했으나, 평균 대중교통 지연(`6,564.94 s` coarse / `6,570.21 s` fine)은 `dedicated_closed_closure`(`3,689.13 s`) 및 `dedicated_closure`(`2,566.64 s`)보다 여전히 높다. (2) 교착 해소(`locked_end=0`, `on_road_end=0`) 후 `uncontrolled_q08_enroute_on`(`0..86,400 s` 내부 `705.328 s`/외부 `727.16 s`, 외출 주행 중 경로전환 `30,929`건)은 `Q09`/`Q13`의 검열된 무한 상한 대신 유한 외출 후회 `[5,600.820, 5,675.561] s`를 얻었으나, `uncontrolled_q08_enroute_off`(`4,672.352–4,729.843 s`) 대비 **`PROVEN_REGRESSION`**이며 `spillback_enroute_on`(`4,688.401–4,725.229 s`) 대비 열세(`PROVEN_REDUCTION`)다(`fixed` 대조군과는 구간 중첩 `INCONCLUSIVE`). 본 승인은 로컬 후보(`V03`) 완료이며 원격 병합·태그·배포·재설치(`P01–P03`) 결과는 별도 게시 증거 브랜치에 기록한다.

### Q15 · v1.5.4 여섯 제품 결함 및 일곱 감사 항목 수리 · 프로덕션 릴리스 승인

2026-12-27 · [계획·DAG](q15_release_20261221/HANDOFF_KO.md) · [릴리스 노트](RELEASE_NOTES_v1.5.4_KO.md) · [승인 기록](../../artifacts/q15_release/approval.json)

`v1.5.3`(`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`, `PLAN_1_5_3.json` `d29205d2...`)와 `MetroflowQim.lean`(`011809b1...`), `tests/q13_budget.rs`(`dc7f0a89...`)를 바이트 단위로 보존한 상태에서 `B00–B03 → R01–R10 → C01–C10 → V01–V03`을 완수했다.

- **제품 결함 6건 수리**: 오버플로 오인증(`C02`), `TripRestart` 불변 튜플 `Q` 결속(`C03/3`, 일시 경계 8필드 제외), 무정렬 회전 공개 재생 일치(`C03/3`/`C04/2`), 잘못된 시작 정점 ID 무-panic 거부(`C03/3`), 원본 공간 상태 해시 누락 차단 및 표시 집계 검증(`C07/2`). `q14_review` debug/release 각 `1/6 → 7/7`.
- **추가 감사 항목 7건 수리**: `CACHE-SUM`, `CACHE-SET`, `RESTART-TIME`, `TRIP-CSV`, `HTML`, `ZIP-LINK`, `RUST-LEDGER` 전건 수리 및 Rust/Python 경계 검증(Python 과학 라이브러리 임포트 `0`, fallback `0`).
- **과학적 검증·한계**: `R04`/`C05/2`에서 누락된 `12,422`개 사건을 복원해 Q14 단일 사건 `seq=26923` 최초성 주장을 철회했다. `C06/2` 혼용차로 폐쇄 `30,020/30,020`·`locked_end=0`·`on_road_end=6`·배출 `0`을 유지하고, `bus_detour` 및 `route_spillback=causal_upstream`(`C08/2`, `286,130`경로 재인증, `out=[3345.160, 3407.809]`, `pk=[5514.460, 5615.225]`, `maxw` 악화·`cycle_guard` 보류 급증)은 기본값 비승격(`candidate_promoted_to_default=false`)으로 유지한다. `C08/1/report.md` 문구 오기 3건은 이력을 유지한 채 `C08/2/report.md`에서 정정했다.
- **검증 및 승인**: `V01/2` 클린룸(`rust_debug`/`rust_release` 각 `1,415/1,415`, `atlas_fabric_prod` `13/13`, Lean 4 5모듈·`leanchecker`·`*CheckAxioms` `0 sorry`, 24항목 빈 `HOME` 설치, Chrome 4뷰포트 육안 검수, 전체 트리 `ZIP-LINK` 오차 `0`), `V02/1` 독립 재감사(`0 BLOCKER · 0 MAJOR · 4 MINOR`) 및 30건 변조 행렬 통과. 후보 `candidate.sha256` = `8d3dd5670300a0dc3a7186769be6a6e17f173c3d90d421cbf004b8f10e2704d5`, 승인 `approval.json` = `d44d567aea507e7671b8d81284150f838c4860ff6ca643bb39f33fc91f22f516`. 롤백 대상은 `v1.5.3`(`aa040e1f1f1ed56d0d20d559c25b12f7802604a8`)다.

### Q16 · v1.5.5 여덟 추가 결함 수리 및 이중 격자 최소 원인 증명 · 프로덕션 릴리스 승인

2026-12-28 · [계획·DAG](q16_release_20261227/HANDOFF_KO.md) · [릴리스 노트](RELEASE_NOTES_v1.5.5_KO.md) · [승인 기록](../../artifacts/q16_release/approval.json)

`v1.5.4`(`0486d21fcf94148e279e7f0398934113624830c7`, `PLAN_1_5_4.json` `a2e37db2...`) 및 `MetroflowQim.lean`, `tests/q13_budget.rs`, `tests/q14_review.rs`를 바이트 단위로 보존한 상태에서 `B00–B03 → R01–R10 → C01–C10 → V01–V03`을 완료했다.

- **추가 결함 8건 수리(`A01`–`A08`)**: `mm` 보조 입력 결속(`prior_8_recomputed_with_mm_count=8`), `WireBound`·`TripRestart` v3, 2단계 원자적 HTML 게시 및 거부(`rc=2`), `96==96` 원시 셀 보존·일대일 프레임 감사, `StrictVisitor` 중복 키 거부 및 `TRIP-CSV` 적중 일치(`30,297`행), panic 없는 `ExPostGraph::validate`, `u128` 2단계 차량 보존 원장(`3,507 = 1,671 + 109 + 1,663 + 64`), `guest` 이중 계상 제거 순수 Rust 프로파일러(`metroflow-q16-perf`, `python_used=false`).
- **이중 격자 `J01` 증명 및 가설 철회**: `1.25 s`·`0.625 s` 양 격자에서 `12`셀 순환(`113→589` 포함) `2,064` 간선 스냅샷과 `2^8=256` 합법 `HoldUntil(40205.91841669115 s)` 분기를 완전 탐색해 `Y(D)=0 ⇔ prevention_proved(D)=1 ⇔ (u5 ∈ D) ∧ ((u1 ∈ D) ∨ (u7 ∈ D))`(`0/256` 불일치)를 입증했다. `min_breaking = min_preventing = [34, 160]`(크기 `2`), `min_sufficient = [32]`(`{u5=27132}`, 크기 `1`)이며 다중 원인 가설(`|K| >= 2`)은 기각되었다(`multi_cause_hypothesis_supported=false`).
- **복구·검증 및 승인**: `V01/1 FAIL`의 legacy fixture(`q15_c09_reuse_falsify.rs`)·하드코딩된 `C09/1` 경로(`q16_c09_release_gate.rs`)를 최소 3파일 수정으로 수리해 `C09/5`·`C10/3`·`V01/2`·`V02/1`·`V03/1`을 통과했으나, PR #46 `P01/1 FAIL`(run `52170368258`)에서 `PLAN.json`이 `APPROVED`인 상태의 테스트 스테이징 누락(`q16_c09_release_gate.rs:485`)이 검출되었다. `C09/6`(`9503528a`, `+6`줄 테스트 전용 수정, 제품·솔버 변경 `0`줄) 이후 27항목 RC(`5ecec4fe...`) 및 양 `.tar.zst` 바이트 완전 일치를 확인하고 `C09/7` → `C10/4`(`candidate.sha256` = `8f76ec3d0d8e34bee13eb0e865c32e09c2a6a81ba3e10da2a47023244a3f9999`, `199`항목) → `V01/3`(`1,437/0/22` debug·release, `atlas_fabric_prod` `13/0`, Python `45/0/3`·`5/0`, Lean 4.36.0 `6` 모듈 `0 sorry`, `27/27` 재현성, Chrome `24/24`, `14,372` 복원 오차 `0`) → `V02/2`(독립 Rust `36/36` 변조, `frontend/src/**/*.py` `11`파일 `0` 금지 임포트, subagent 델타 `PASS`, `0 BLOCKER · 0 MAJOR · 0 MINOR · 1 NIT`) → `V03/2`(`APPROVED` 상태 로컬 CI 시험 통과 포함)로 재승인했다. 비승격 opt-in 기능(`bus_detour`, `route_spillback=causal_upstream`)과 기존 `MINOR` 7건을 공개한다. 롤백 대상은 `v1.5.4`(`0486d21fcf94148e279e7f0398934113624830c7`)다.

### Q17 · v1.5.6 (`D01`–`D08` 결함 수리, 최초 합법 승인 `J01` 증명, 재귀 증거 닫힘 게이트)

`v1.5.5`(`c5c0d05700439e42a7357c37483432f77e813c29`, `PLAN_1_5_5.json` `20daaa924e22e012dcb90421061a52bddbe1d0bdb0c6acd7ffa5a9ad7bef29b7`) 및 `MetroflowQim.lean`, `tests/q13_budget.rs`, `tests/q14_review.rs`를 바이트 단위로 보존한 상태에서 `B00–B03 → R01–R10 → C01–C10 → V01–V03`을 완료했다.

- **감사 결함 8건 수리(`D01`–`D08`, `89`계약 `17 POS` + `72 NEG`)**: 재귀 증거 닫힘·외부 루트 핀·설치 매니페스트 재해시 게이트(`q17_gate.rs`), 독립 사건 증서 검증기(`q17_causal.rs`), 최초 합법 승자 경계 비예견적 보류(`HoldMode::LawfulQ17`), 외부 관측 앵커·`temporal.json` 검증 및 구조화 `HTML_PENDING_REQUIRED`(`q17_io.rs`/`qim_exec_replay.rs`), 입력 고정·이동표(`30,297`행 `5508d786...`), `u128` 차량 원장·`replica_scale`(`r=1,2,64`) 검증, 순수 Rust 성능 계측·재집계(`q17_perf.rs`, `python_used=false`), 순차 전역 패스 `mutations.tsv` 사유 검증(`M01`–`M36` 포함 `125` 사전 키).
- **형식 증명·이중 격자 `J01`**: `Q17.lean`(`22`정리)을 추가해 `7/7 *CheckAxioms.lean` 총 `103`건 `#print axioms`(`0 sorry`, 표준 공리만)를 통과했다. `1.25 s`·`0.625 s` 양 격자에서 `26702` 조기 보류(`40,191.25 s`, 여유 `4.592083455756747 m < 5.0 m`)를 `40,194.94055087716 s`(`9.592083455756747 m >= 5.0 m`, `contested_holds=266`, `uncontested_holds=0`)로 수리하고, 고정 배포 실행기(`01d60b56...`) 전 분기(`2^8=256`, `unexplored=0`)에서 `|F|=|E|=96`, `min_breaking = min_preventing = [34, 160]`, `min_sufficient = [32]`, `inc_min_sufficient = [32, 130]`(`m=130`은 `fired_mask=2`, `40,500 s` 상태가 `m=2`와 동일하여 `scope=table_only, fired_mask=2`로 귀속) 및 해제 민감도(`40,204/40,208/40,212 s`)를 검증했다.
- **수리·검증 및 승인**: `V02/1 FAIL`(`M06`/`M09`/`M23`/`M31`/`M35`/`M36` 및 `MINOR 1–4`)과 `V01/3 FAIL`(`.git` 없는 클린룸 스테이징 `git archive` 제거)을 수리하고, `C10/5`(`candidate.sha256=4aa5ed095ef425254ffe8810b5d2cf3c0571508ad2ae3af0421ddf75ac8dede2`, `302`항목; `ABBAAB+6P` `coarse` `B/A=1.0069`/`P/A=0.9375`, `fine` `B/A=1.0459`/`P/A=0.9297`, `6P` `63,884/63,884`) → `V01/4`(`1,539/0/22` debug·release, `atlas_fabric_prod` `13/0`, Python `45/0/3`, `30/30` RC `3aafd829...`, `.tar.zst` `2/2`, Lean `103`, Chrome `24/24`, `15,193` 복원 오차 `0`) → `V02/2`(독립 단일 파일 Rust `134/134`, `independent.tsv` `10/10`, 블라인드 델타 `PASS`, `0B/0M/1m/6n`) → `V03/1`로 승인했다. 비승격 opt-in 기능(`bus_detour`, `route_spillback=causal_upstream`) 및 비차단 잔여 `MINOR`(델타 `1`건 + Q16 `#1/#3/#5/#6` 및 `#7` 부분)를 공개한다. 롤백 대상은 `v1.5.5`(`c5c0d05700439e42a7357c37483432f77e813c29`)다.
