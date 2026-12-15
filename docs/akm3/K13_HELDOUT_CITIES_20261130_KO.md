# K13 독립 도시 24시간 연구 검증

## 판정
VERIFIED_SCOPED, attempt 1/2. K11 rank law와 K06 시간표 생성 규칙은 재조정하지 않았다. K12 Valley에 이어 River weekday17, Coastal weekend41의 원본 입력 기반 가중 연구 모형을 실제 0→86400초 실행했다. 원래 V03 제품 실행과는 구분하며 원본 제품 0/9 day 및 0/3 refinement 불변.

## 이론 및 구현
R01–R10은 원본 입력/법칙/제약, 문헌 적용 범위, factorized OD, integer supply, ledger 보존, 저장 표현과 재현성, 유리수 검산, 동결 실험을 기록했다. 원본 수요 D=U+S, 완료 C≤S, C/D=(S/D)(C/S) for S>0; S=0 조건부 완료율은 미정의. Carrier rank는 전달/이동/대기 disjoint partition이다. Road 법칙 f=ceil(L/(v dt)), b=ceil(L/(5dt)), C=min(floor(5 min(a,b)dt Q),floor(MQ)/(f+b)의 정수 내림), K=C(f+b)≤MQ. Q=16e9. 합법 turn BFS는 최소 hop이지 최소 시간 보장 아님. 기존 K10 fused/indexed/empty jump만 사용. MFK13SZ1 streaming zstd level3, SHA-256 canonical stream, 512MiB encoded/2GiB decoded, atomic fsync/rename, RLIMIT_AS 6GiB. 기존 K11/K12 raw codec 유지. Rust source parser/timetable/worker/codec; Python frontend read-only, Python streaming 독립 oracle만. C02/C04 RED→GREEN, C03/C05 focused tests after implementation.

## 실제 결과
| 도시 | wall(s) | RSS(B) | AS(B) | owner cohorts | carrier runs | completed person-leg equivalent | all-source fraction |
|---|---:|---:|---:|---:|---:|---:|---:|
| river_weekday_s17 | 154.995871 | 2030911488 | 2534707200 | 847041 | 1694642 | 71737.804212 | 0.5978150351 |
| coastal_weekend_s41 | 73.606448 | 958263296 | 1238532096 | 407158 | 814817 | 59766.873330 | 0.5976687333 |

River 12개 G06 선택 후보 중 10개 공통 hub 통과, 2개 제외, 40개 alternate bus runs+24 empty original; bus 62.88387/30000 완료. Coastal 203679 time-window inadmissible, 0 alternate, 24 empty original, bus 0/25000. 자동차 River 71674.920342/72000, Coastal 59766.87333/60000; noncar 18000/15000 전량 unsupported. Cargo 999.85/999.6kg, 나머지 0.15/0.4kg 미지원. All supported legs and cargo completed; zero terminal active/pending/unreleased; all unassessed source mass retained. Cohort counts != number of distinct people.

두 도시 실제 691200 logical steps; River executed292265/skipped398935, Coastal executed231895/skipped459305. Sampled 09:00 River 48065 active carriers; Coastal 08:00 0, 11:00 10420, 18:00 10496 active. Sampling maxima not continuous-day maxima. Different topology AND weekday/weekend; cannot causally isolate network effect. Single timed full run per city, no repeat speed claim or universal scaling. Full canonical bytes River846042671 and Coastal419368412; compressed98763249/47232682 bytes, two exact River part streams for GitHub. Same-run cut20 and fresh suffix replay byte exact, terminal recovered independently. Actual whole campaign232.713/111.587s incl replay/recovery. Original V03 internal accounting not equated with external AS.

## 정밀화 및 독립 감사
Actual dt1/8 and 1/16 0→8h research prefix. River 111327 common completed leg records, 9433.900746→9435.11508 person-leg equivalents, common weighted mean absolute time difference .62078067s, p95 1.25s, max19s; coarse-only 0, fine-only1.214334. Coastal 0 common completed passenger legs, no time statistic, no convergence claim. Independent 1254199 owners,2509459 routes,12546298 events,1809052 ring entries; all source/registry/law/plan/terminal/cargo and actual free-delay lower bounds, not independent dynamics. Person elapsed incl access/wait/egress: completed car weighted mean River756.746s Coastal715.255s; River supported bus mean13120.080s includes waits and tiny selected support, no general bus service quality claim. Rust headless/control147, frontend14; rebuilt K07 matrix+4 checkpoints, K08 matrix, K09 1k raw, K10 selected physics/snapshot, K11 recovery, K12 suffix & terminal exact. Original executed binary retained separate from multi-package rebuild. R07 Fraction failure fixed, no CAS proof of symbolic floor expression, direct finite proof and exact enumeration. No native subagents exposed, no full workspace CI.

## 후속
K14 원본 제품 계약 검토만 READY. No automatic K14 run, release, merge, tag, model promotion. Original V03 3×3 actual day, 3 original 10s/5s refinement, replay/limits, original service/behavior/accounting remain separate; scope and incompatibility must be explicit. Detailed per-case records and proof pins: artifacts/akm3_k13_heldout_cities_20261130/C10_DISPOSITION.json.
