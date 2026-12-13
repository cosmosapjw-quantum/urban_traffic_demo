# Q08 고정 경로 폐쇄의 시계 분리, 승객 원인, 교착 증인 및 세 번째 격자 검증

기준 커밋은 `85ace690a3c457f0dc3a49b41f44d039bea7c5ed`(선행 `4d1aa4faa05908d3c9b355952f2829554db585da`의 후속)이다. `docs/qim/PLAN.json`(`acceptance_status: "FAILED"`, `release_accepted: false`, 개정 범위 `VERIFIED_SCOPED`), `docs/qim/RESEARCH_SSOT_KO.md`, 기존 네 격자 `13/15` 판정과 과거 영수증은 변경하지 않았다. 이 문서의 실험은 10만 명 합성 도시의 `s65-197` [07:00, 10:00) 양방향 폐쇄 한 사례에 한정하며 실제 도시의 경험적 타당성이나 배포 승인을 주장하지 않는다. 모든 물리·전처리·계측·검증 계산은 Rust 1.99.0 release 바이너리, 수송 실행당 1스레드, 7,200초 및 주소 공간·최대 RSS 8 GiB 한도 내에서 수행했다.

## 1. BASE · 기준 재현 및 ARCHIVE · Q04 원자료 목록 대조

- **재현 명령**:
  ```bash
  (cd results/q08_queue_research_20261212 && sha256sum -c SHA256SUMS)
  (cd results/q08_event_cost_20261212 && sha256sum -c SHA256SUMS)
  target/release/metroflow plan validate-repo --root .
  target/release/metroflow-event-compare "$OLD_ANCHORS" "$FAST_ANCHORS" > archived.json
  cmp archived.json results/q08_event_cost_20261212/paired.json
  target/release/metroflow-q04-inventory-gap "$BACKUP_DIR" --all-digests
  ```
- **입력과 소스 해시**:
  - `replay-inputs.tar.zst`: `863f14a903c9f65dc5b325e5eb7101f363d641787147ffabe94cbf32b6eeb423` (내부 12개 파일 `replay-inputs.sha256` 전건 일치)
  - `results/q08_queue_research_20261212/comparison.json`: `ba5a411474d79e22cc2cf5de3caa4ae3b82897bfd066bae3be91820bdb703508`
  - `results/q08_event_cost_20261212/paired.json`: `c77c8fbaeb501a5825fc8aba573903df7c7fd42cb1f49fa1c45a651b2885da2b`
  - `SCIENTIFIC_GATE.json`: `f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca`
  - 근거 JSON: [base_parity.json](../../results/q08_clock_20261213/base_parity.json), [q04_inventory_gap.json](../../results/q08_clock_20261213/q04_inventory_gap.json)
- **수치·비용·실패 분류**:
  - `BASE`: `metroflow-event-compare`의 아카이브 대조 출력이 `paired.json`과 바이트 단위로 일치했다(두 격자 각 4개 상태 해시, 288개 재고, 장부, 작업량 식 $N=3V+R-Z$, $C=V-D$ 일치). `plan validate-repo` 통과(`REPO_ARTIFACTS_VALIDATED`).
  - `ARCHIVE`(차단, UGD-3 대기): `plan validate`는 `C03_binary_receipt.json` 부재로 종료 코드 `2`를 유지한다. `--all-digests` 대조 결과 `raw_verified=false`, 총 경로 3,636개 중 미등재 1,671개, 고유 해시 3,059개 중 미등재 1,410개(`unlisted_sorted_lf_sha256` 기존 `q04-gap.json`과 일치). 보관 목록 등재 여부와 실제 바이트·경로 복원 검증을 분리했다. 이전 백업 번들은 제거하지 않았다.
- **다음에 반증할 한 문장**: 동일 `source=causal` 조건에서 사건 분할만 켜고(`clock=events`) 서비스 기준 시각 고정을 끈 경우 1.25초와 0.625초 양 격자의 23-링크 교착이 해소되지 않는다면, 교착 해소는 사건 분할 단독이 아니라 서비스 기준 시각 고정에 조건부다.

## 2. CLOCK · 서비스 기준 시각 고정과 사건 분할의 분리

- **구현과 시험**: `metroflow-queue-run.rs`·`metroflow-queue-report.rs`에 `events`(`;source=causal;clock=events`) 군과 `METROFLOW_QIM_EVENT_FAST` 잘못된 선택자 거부(비-`anchors` 군 또는 `"1"` 이외 값 거부) 단위 시험을 추가했다. 직렬화 상태(`QIMSTAT5`) 밖의 읽기 전용 유한 버퍼 관측기 `v1_move_trace.rs`(`METROFLOW_QIM_MOVE_TRACE`, `METROFLOW_QIM_TRACE_WINDOW` 상한 4,096)와 Rust 대조기 `metroflow-clock-compare.rs`를 구현했다. 비교군은 모두 `source=causal`이며 `base`(`source=event`)는 대조군에서 제외했다.
- **재현 명령**:
  ```bash
  unset METROFLOW_QIM_EVENT_FAST
  "$BINS/metroflow-queue-run" "$BINS" "$INPUT" "$WORK/events" events
  "$BINS/metroflow-clock-compare" run "$BINS" "$INPUT" "$WORK/clock_obs" --groups causal,events,anchors --verify-events "$WORK/events/events"
  "$BINS/metroflow-clock-compare" analyze "$BINS" "$INPUT" "$WORK/clock_obs" "$WORK/CLOCK" --official-events "$WORK/events/events"
  ```
- **입력과 소스 해시**:
  - `metroflow-qim-run` release SHA-256: `b87cbfb542d3cf8775ef2e7d901d597a347db6ac79f009a4798cfa6e07f76d10`
  - `connected` (1.25초) manifest/mm: `844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e` / `089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff`
  - `fine-standard` (0.625초) manifest/mm: `918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf` / `ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01`
  - 고정 조건: `s65-197` (`3116`, `3117`) [25200, 36000) 양방향 폐쇄, `63,884`대 생성, 경로 변경 `0`건. 관측기(`METROFLOW_QIM_MOVE_TRACE` + `METROFLOW_QIM_TRIP_TABLE`) 활성 시 `causal`·`anchors` 각 4개 상태 해시가 `comparison.json`과, `events` 각 4개 상태 해시가 무관측 공식 `events` 실행과 100% 일치했다.
  - 근거 JSON: [clock_pairs.json](../../results/q08_clock_20261213/clock_pairs.json), [first_divergence.json](../../results/q08_clock_20261213/first_divergence.json)
- **수치·비용·실패 분류** (격자 간 분모 `63,884`, `METROFLOW_QIM_EVENT_FAST` 해제):

| 시계 (`source=causal`) | 격자(s) | 완료 `[승용,화물,버스]` | 종료 도로/대기/교착 | 외출 평균(s) | 귀가 평균(s) | 도로 평균(s) | 격자 곡선 최대차 | 대중교통 완료/중단 | 경과(s) | 최대 RSS(B) |
|---|---:|---|---:|---:|---:|---:|---:|---|---:|---:|
| `causal` (구간) | 1.25 | `[19262,2,1322]` | `12150/15410/12150` | 6365.758 | 314.411 | 5679.491 | 0.033905 (실패) | `2656/0` | 118.012 | 215,232,512 |
| `causal` (구간) | 0.625 | `[21239,2,1511]` | `11595/15245/11595` | 6430.978 | 332.760 | 5583.481 | (11:00/11:05 23-링크 교착) | `2860/0` | 197.091 | 303,865,856 |
| `events` (`clock=events`) | 1.25 | `[57226,448,6210]` | `0/0/0` | 7130.890 | 414.071 | 3562.787 | 0.000000 (통과) | `26729/851` | 993.882* | 160,387,072* |
| `events` (`clock=events`) | 0.625 | `[57226,448,6210]` | `0/0/0` | 7130.890 | 414.071 | 3562.787 | 288 재고 차 0 | `26729/851` | 1092.252* | 171,978,752* |
| `anchors` (`clock=anchors`) | 1.25 | `[57226,448,6210]` | `0/0/0` | 7133.559 | 414.043 | 3564.107 | 0.000000 (통과) | `26718/862` | 1080.344 | 665,079,808 |
| `anchors` (`clock=anchors`) | 0.625 | `[57226,448,6210]` | `0/0/0` | 7133.559 | 414.043 | 3564.107 | 288 재고 차 0 | `26718/862` | 1215.350 | 718,057,472 |

\* `events` 공식 무관측(`metroflow-queue-run`) 기준 시간·RSS; 관측기 부착 `events` 실행은 907.920 s / 665,247,744 B(1.25초), 1010.212 s / 718,991,360 B(0.625초). 도로 구간 계산 수 `events`: 1,174,520 / 1,381,880 (`V=370,212/439,332`, `R=63,884`), `anchors`: 1,174,326 / 1,381,686 (`V=370,148/439,268`, `R=63,882`).

- **동일 차량 표본·최초 분기 분석 및 해석**:
  - `slab -> events`: 두 격자 모두 23-링크 교착(`causal` 실패, 모형의 실제 교착 + 시간 분할 부재)이 완전히 사라지고 63,884대가 완주하며 격자 간 288개 재고 차 0, 곡선 최대차 0.0, 세 평균 차 0.0으로 통과했다. 따라서 **이 사례에서는 사건 분할만으로도 교착 해소와 두 격자 정합에 충분했다**. 단, 구간 시계에서 서비스 기준 시각만 고정한 조건은 없으므로 상호작용은 미식별이다.
  - `events -> anchors` (사건 분할 조건부 효과): 두 시계 모두 완주·통과했으나 상태는 같지 않다. 유한 버퍼 재실행(`t <= 25,500 s`, 상한 2,048)에서 두 격자 모두 `seq=0..3800`까지 물리 이동이 동일하다가 **정확히 `seq=3801` (`t=25343.57341678022` vs `25343.573416780222` s, 1 ULP, 차량 `24783`, `2765->2762`)**의 잔여 부채 재계산 반올림 차로 분기한다. 이로 인해 07:15(`26,100 s`)부터 119/288개 재고 표본(최대 53대), 28,613대 동일 외출 승용차 중 25,521대(중앙값 `-0.189 s`, p95 `+76.190 s`, 최대 절대차 `10,165.668 s`, 평균 `-2.669 s`), 대중교통 중단 `851` 대 `862`건(11건 차)이 달라진다. 반면 격자 간 동일 외출 승용차 28,613대 비교에서 `anchors`는 0건 비영(`max_abs=0.0 s`), `events`는 11건 비영(`max_abs=7.28e-12 s`, 구간 경계 부채 절삭 오차)이었다.
- **다음에 반증할 한 문장**: `anchors`의 1.25초·0.625초 일치(동일 외출 승용차 최대차 `0.0 s`)가 0.3125초 격자(`GRID3`)에서도 유지되지 않거나, 대중교통 미완료 3,302건(`2,440+862`)이 개인 여정 단위로 보존·분리되지 않는다면 이 사례의 정합성을 추가 격자와 승객 층으로 확장할 수 없다.

## 3. TRIP · 대중교통 30,020건 개인 여정 원인 분리

- **구현과 시험**: `v1_qim_mm.rs`·`v1_qim_live_transfer.rs`·`v1_qim_engine.rs`에 직렬화 상태 밖 읽기 전용 측표 `TripCauseObs`(`METROFLOW_QIM_TRIP_CAUSES`)를 추가해 30,020건 전수(미생성 왕복 1,220건 포함)의 도보 접근성·최초 승차 거절·막차 이탈·재탐색 실패를 기록했다. Rust 분석기 `metroflow-trip-causes.rs`가 `qim_converge::command("diagnose-mm", ...)`로 900초 접근 한계를 교차 대조하고 두 격자의 개인별 원인을 결합해 원자료 CSV(비커밋)와 집계 JSON을 출력한다.
- **재현 명령**:
  ```bash
  unset METROFLOW_QIM_EVENT_FAST
  "$BINS_TRIP/metroflow-trip-causes" run "$BINS_TRIP" "$INPUT" "$WORK/trip_runs"
  "$BINS_TRIP/metroflow-trip-causes" analyze "$INPUT" "$WORK/trip_runs" "$CITY_JSON" "$WORK/TRIP"
  ```
- **입력과 소스 해시**:
  - `metroflow-qim-run` release SHA-256: `ae81bf7e6f3399aa7da8508f8e6c30e0228eefc38347ca043a6d51ab6078a880`
  - `city.json` SHA-256: `7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3`
  - 원자료 개인별 테이블 `trip_causes.csv`(저장소 밖 보관, 비커밋) SHA-256: `558467d7fa62d78312e4da64bfd798c0a854e9878805fd5b11db7531fea0d8be`
  - 상태 보존 검증: `1.25 s`·`0.625 s` `anchors` 실행 모두 `state_sha256` 4/4가 `comparison.json`과 비트 단위로 일치했다.
  - 근거 JSON: [transit_balance.json](../../results/q08_clock_20261213/transit_balance.json)
- **수치·비용·실패 분류** (`source=causal;clock=anchors`, 1.25초 경과 `748.264 s` / RSS `497,192,960 B`, 0.625초 경과 `843.613 s` / RSS `506,290,176 B`):
  - **차량·승객 지표 분리**: 도로 버스 차량 운행 완주는 `6,210 / 6,210 (100.00%)`이지만, 개인 대중교통 여정 완료는 `26,718 / 30,020 (89.00%)`다. 두 지표는 대체할 수 없으며, 이 고정 경로 폐쇄의 `862`건 중단을 과거 무폐쇄 기준선(`867`건)이나 공급 개입 정책(`s2_transit_validation`)과 혼동하지 않는다.
  - **30,020건 완전 보존 수지** (`1.25 s`·`0.625 s` 30,020/30,020 전건 일치, 상태 불일치 `0`, 완료 시각·대기 시간 최대 절대차 `0.0 s`, 이중계산 `0`, 잔차 `0`):
    - 완료 `26,718`건 (`outward 13,790` + `return 12,928`; 문전 통행시간 평균 `8,668.124 s`, p50 `6,334.232 s`, p95 `24,074.460 s`, max `35,249.178 s`; 미완료 포함 대기 평균 `6,452.843 s`, p50 `3,790.208 s`, n=`27,580`).
    - 접근 불가 `2,440`건 (`outward 1,220` + 짝지어진 미생성 `return 1,220`): `diagnose-mm` 교차 확인 결과 활성 출입문 `642`개 중 `60`개(단절 `0`개)의 최근접 정류장 도보 시간이 900초를 초과(`min 909.430 s`, `p50 1,079.725 s`, `p90 1,262.146 s`, `max 1,398.697 s`)하여 외출 기준 출발지 초과 `1,061` + 도착지 초과 `144` + 양측 초과 `15` = `1,220`건이 정류장 접근 단계에서 탈락했다.
    - 이후 미완료·고립 `862`건 (전원 `return_home`, `replan_limit=0`, `no_itinerary_left=862`, 기타 미완료 `0`): `862 / 862` 전원이 최소 1회 이상 만차 승차 거절을 겪었다(`never_denied=0`, 중앙값 `28`회, 최대 `72`회; 완료 승객 중 승차 거절 경험 `16,735`명, 합계 `17,597`명). 세부 원인은 **정류장 대기 중 막차 출발로 이탈 `852`건**(`denied_then_queued_when_last_run_left`, 실패 노선 `art-01-f` 852건)과 **선행 거절 지연 후 막차 이후 도착 `10`건**(`denied_earlier_then_arrived_after_last_run`, `art-01-b` 8건, `art-02-b` 2건)으로 나뉜다. 승차 단계는 최초 승차(`k=0`) `673`건·환승(`k=1`) `189`건, 발생 시각은 `17`시(`171`건)·`18`시(`664`건) 출발이 주를 이루고 실패 시각은 `21`시(`542`건)·`22`시(`320`건), 실패 정류장은 노드 `1094`(`320`)·`1210`(`313`)·`1193`(`217`)·`144`(`12`), 최초 거절 노선은 `art-01-f`(`683`)·`art-01-b`(`179`)에 집중됐다.
- **다음에 반증할 한 문장**: `0.625 s` 구간 시계(`base`)의 23-링크 교착이 단일 링크 `+1 m` 저장 용량 증가(`cell 1233`, `cell 1281`)로 해소되지 않고 최초 거절 순서의 국소 이동 차이만 만든다면, 구간 시계 교착은 단일 저장 용량 결핍이 아니라 다수 링크의 동시 포화와 사건 순서 소실에 기인한다.
