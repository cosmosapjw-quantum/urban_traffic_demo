# 로컬 코딩 에이전트 인계 프롬프트

아래 요청 전체를 로컬 에이전트에 전달한다.

---

MetroFlow의 고정 경로 폐쇄 실험을 이어서 진행해 줘. 첫 과제는 **서비스 기준 시각의 효과와 사건 분할의 효과를 구별**하는 것이다. 같은 수요의 다른 정책을 성공 사례로 바꿔 끼우지 마. 10만 명 합성 도시의 한 실험이 실제 도시의 경험적 타당성을 확정하지 않는다.

## 시작점과 작업 경계

저장소는 `cosmosapjw-quantum/urban_traffic_demo`, 로컬은 `$HOME/metroflow_city_morphology_20261207`, 연구 브랜치는 `research/city-generator-v2-20261207`이다. 이 문서를 처음 추가한 커밋이 이번 회차의 끝이다. 이후 작업이 있으면 최신 원격과 로컬을 먼저 비교하고 다른 사람의 변경을 보존해. 아래는 Bash 명령이다.

```bash
set -euo pipefail
cd "$HOME/metroflow_city_morphology_20261207"
branch=research/city-generator-v2-20261207
git status --short --branch
git remote get-url origin
git fetch origin "$branch"
base=$(git log -1 --diff-filter=A --format=%H -- docs/research/METROFLOW_LOCAL_AGENT_HANDOFF_KO.md)
test -n "$base"
git merge-base --is-ancestor "$base" HEAD
git log --left-right --oneline HEAD...FETCH_HEAD
git log --reverse --format='%h %s' 4d1aa4faa05908d3c9b355952f2829554db585da.."$base"
cargo --version
rustc --version
df -h .
free -h
```

`AGENTS.md`, `docs/qim/RESEARCH_SSOT_KO.md`, `docs/qim/PLAN.json`, [비용 정리와 실험](Q08_EVENT_COST_KO.md), [수렴 계획](METROFLOW_CONVERGENCE_DAG_KO.md), [기계 판독 계획](../../results/q08_event_cost_20261212/convergence.json)을 읽어. 기존 과학 판정은 `FAILED`, 개정 범위만 `VERIFIED_SCOPED`, 배포 승인 없음이다. 16개 노드는 후속 연구 제안이다. 정본·임계값·과거 영수증을 바꾸지 마. 작업한 과제 단위로 시험, 변경 검토, 지정 파일만 커밋, 연구 브랜치에 일반 push, 원격 SHA 확인을 해. 작업이 갈라졌거나 다른 연구자의 변경과 충돌하면 강제 갱신하지 말고 격리해. main, 태그, 릴리스는 건드리지 마.

Rust가 물리·전처리·배치·검증·계측을 모두 담당한다. Python은 호출·직렬화·표시만 사용해. 과거 Python 원자료 처리기나 oracle은 켜지 마. 각 수송 실행은 1스레드, 7,200초와 주소 공간 및 최대 RSS 8 GiB 이내다. 600초·4 GiB는 별도 설계 목표다. 시간과 메모리는 각 작업별로 남겨. 새 실험은 고유 디렉터리에서 시작해.

## 1. BASE를 재확인

```bash
q="$PWD/results/q08_queue_research_20261212"
e="$PWD/results/q08_event_cost_20261212"
raw="$HOME/metroflow_city_morphology_raw_20261207"
old="$raw/q08_queue_research_20261212/anchors-pair/anchors"
fast="$raw/q08_event_cost_20261212/fast-pair/anchors"
work=$(mktemp -d "$raw/clock.XXXXXXXX")
mkdir "$work/input"
(cd "$q" && sha256sum -c SHA256SUMS)
(cd "$e" && sha256sum -c SHA256SUMS)
tar --zstd -xf "$q/replay-inputs.tar.zst" -C "$work/input"
(cd "$work/input" && sha256sum -c "$q/replay-inputs.sha256")
cargo test --offline --locked -j3 -p metroflow-rust --lib -- event_fast q08_capacity
cargo test --offline --locked -j3 -p metroflow-control --test q08_convergence_dag --test q08_event_record --test q08_event_baseline --bin metroflow-event-compare --bin metroflow-queue-run --bin metroflow-queue-report --bin metroflow-event-abba
cargo build --offline --locked -j3 --release -p metroflow-control -p metroflow-rust \
  --bin metroflow --bin metroflow-queue-run --bin metroflow-queue-report \
  --bin metroflow-event-compare --bin metroflow-event-abba --bin metroflow-qim-run \
  --bin metroflow-frozen-prepare --bin metroflow-qim-mm-prepare --bin metroflow-qim-access-audit \
  --bin metroflow-fabric-report --bin metroflow-morph-city --bin metroflow-q04-inventory-gap
bin="$PWD/target/release"
"$bin/metroflow" plan validate-repo --root . > "$work/repo.json"
if "$bin/metroflow" plan validate --root . > "$work/full.log" 2>&1; then
  echo 'full validation returned success'
else
  rc=$?
  cat "$work/full.log"
  test "$rc" = 2 && grep -q 'Q04 external raw archive' "$work/full.log" || exit "$rc"
fi
unset METROFLOW_QIM_EVENT_FAST
if test -s "$old/fine/summary.json" && test -s "$fast/fine/summary.json"; then
  "$bin/metroflow-event-compare" "$old" "$fast" > "$work/archived.json"
  cmp "$work/archived.json" "$e/paired.json"
fi
printf '%s\n' "$work"
```

원자료가 없으면 최신 통합 백업에서 복원해. 복원이 어려우면 같은 바이너리로 먼저 대조군, 이어서 최적화 후보를 새로 실행해. 비교기의 기본 모드는 과거 영수증을 고정한다. 새 대조 실행에는 `--fresh-control`이 필요하다.

```bash
"$bin/metroflow-queue-run" "$bin" "$work/input" "$work/plain" anchors
METROFLOW_QIM_EVENT_FAST=1 "$bin/metroflow-queue-run" "$bin" "$work/input" "$work/fast" anchors
"$bin/metroflow-event-compare" "$work/plain/anchors" "$work/fast/anchors" --fresh-control > "$work/new.json"
```

두 격자에서 8·12·18·24시의 각 상태 해시, 288개 재고, 장부·교착·승객·화물과 작업 수식을 비교해. 선택자가 켜져도 경로 변경이 없어야 하며 관측용 라우터는 허용한다. 체크포인트의 논리 카운터를 실비용으로 해석하지 마. 재현 실패 시 첫 차이와 환경을 보존하고 같은 조건에서 파생 실험을 멈춰.

## 2. CLOCK부터 실행

1. `crates/metroflow-control/src/bin/metroflow-queue-{run,report}.rs`에서 새 군 `events`의 명세·출력 결합·잘못된 선택자 거부 시험을 먼저 작성해. 비교군은 모두 `source=causal`이다. 기존 `causal` 군이 구간 시계, `events`는 `clock=events`, `anchors`는 `clock=anchors`다. `base`는 유입 규칙도 달라서 이 두 효과를 나누는 대조군으로 쓰지 마.
2. `METROFLOW_QIM_EVENT_FAST`를 해제해. 기존 끝점의 동일 자료가 있으면 `events` 두 격자부터 돌려. 새 명령은 구현 후 `"$bin/metroflow-queue-run" "$bin" "$work/input" "$work/events" events`다. 단건 확인은 수렴 계획의 명령을 사용해. `s65-197`의 07–10시 양방향 폐쇄, 시각표, 수요, 경로를 고정하고 해시를 남겨.
3. 두 격자마다 세 시계의 시간별 누적 이탈, 완료 수와 세 평균, 5분 재고, 최초 거절 순서, 종료 대기, 승객 미완료 이유를 Rust에서 대조해. 관측 불가능한 최초 분기는 상한이 있는 이동 기록 버퍼로 조사해. 격자 간 분모는 63,884다. 동일 차량 표본을 별도 대조해. `CLOCK/clock_pairs.json`과 `CLOCK/first_divergence.json`을 만들고 실패도 기록해.
4. 두 사건 시계가 모두 성공하면 이번 사례에서 사건 분할이 충분했는지 검토해. `events`만 실패하면 서비스 기준 시각을 고정한 효과를 사건 분할 조건부로 한정해. 같은 조건의 반복에서 장부가 다르거나 시계 외 변수가 바뀌면 인과 결론을 유보해.
5. 다음 수치 실험은 `GRID3`의 0.3125초 격자 한 번이다. 독립적으로 `TRIP`에서 대중교통 30,020건 중 26,718건 완료, 접근 불가 2,440건과 이후 여정을 마치지 못한 862건을 개인 여정 단위로 분리해. 도로 차량 완주와 승객 완주를 서로 대체하지 마. 원자료 이관은 `PORT`, 시계·경로·지연된 토지 이용 결합과 과학 수용은 DAG의 해당 선행 결과에 따라 진행해.

## 3. 종료와 복구

각 단계에서 재현 명령, 입력과 소스 해시, 수치·비용·실패 분류, 다음에 반증할 한 문장을 남겨. 저장소 밖 원시 지오메트리와 개인별 경로는 커밋하지 마. `git push origin HEAD:refs/heads/"$branch"` 후 `git ls-remote --heads origin "refs/heads/$branch"`로 원격 일치를 확인해.

Q04는 `metroflow-q04-inventory-gap "$HOME/MetroFlow_compact_backup_20261205" --all-digests`로 목록부터 확인해. 빠진 해시와 검증된 바이트는 구별해야 한다. 최신 백업 경로는 `$HOME/MetroFlow_compact_backup_20261205/q08_event_cost_20261212`다. 독립 복원, 모든 이전 참조 및 객체 포함, 새 결과 해시 및 실제 읽기 검증을 마치기 전에는 이전 번들을 제거하지 마. 고유한 원자료와 실패 사례는 유지해.
