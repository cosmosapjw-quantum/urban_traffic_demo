# 네 시간 간격과 도로 폐쇄 실험의 재현

[이론 및 수치 결과](../../../docs/research/Q08_TRAFFIC_PHYSICS_KO.md) · [전체 기록](inventory.json) · [고정 비교](physics_audit.json) · [폐쇄 후 차이](closure.svg)

## 어떤 증거가 남았는가

- `inventory.json`은 56회 Rust 계산의 실행 기록과 결과 해시, 정책 간 비용 차이, 폐쇄 시 시간 간격 민감도를 담는다. 이 중 29회가 86,400초에 도달했다. 24시간 경과와 전원 도착은 별개다. 준비용 프로세스는 계산 횟수에서 제외했다. 한 계산당 7,200초, 8 GiB, 한 스레드를 적용했다. 기본 격자에서는 독립 프로세스를 최대 네 개씩 병렬 실행했다.
- `physics_audit.json`의 `pass=false`와 종료 코드 2는 네 시간 간격의 원 기준이 두 쌍에서 충족되지 않았음을 뜻한다. 추가 관측 `probe_pass=true`를 전체 통과로 쓰지 않는다. `confirmation.json`은 별도 0.15625초 실험, `feeder.json`은 지선 교통망의 별도 네 간격, `resolved.json`은 길이·속도 기반 두 망의 추가 하루 실험이다.
- `bridge_paths.json`과 `closure_pair.json`은 교량, `connected_design.json`과 `connected_pair.json`은 별도 간선도로의 선택과 대조다. `departure`는 출발 시만 변경, `fast`는 10초 갱신, `gainN`은 10초 갱신과 최소 절약 N초, `fine-`은 0.625초다. 동적 정책이 동일한 격자의 고정 경로 자료를 공유한다. `*.physics.json`은 5분 창 관측이다. 피크 집단은 변경 전 경로와 출발 시각으로 정의했다.
- 기준 코드는 `e293351fd5dbab0cbc3ad8476f87a1d4b63f394f`다. 최초 격자와 지선은 관측기 도입 전 바이너리를 썼다. 뒤의 실험은 관측 기능을 포함한 바이너리를 썼다. 각각의 해시는 `inventory.json`에 남아 있다. 초기 교량 자료의 해시는 분석 전후 대조이고, 간선도로는 각 실행 직후 별도 해시도 기록했다. 다른 경로 또는 빌드로 재실행할 때는 물리 상태 해시, 입력과 관측값을 비교한다. 실행 시간·절대경로·빌드 해시를 포함한 파일 전체는 달라질 수 있다.
- 신규 과학 계산, 준비, 분석, 도표는 Rust다. 이전 실행 도구의 내용은 `docs/archive/q08_physics_convergence_campaign.py.txt`에 보존하며 자동 대체 경로가 없다. 이전 연구 전체의 Python 파일을 일괄 변환하지 않았다.
- `metroflow plan validate-repo --root .`는 성공했다. 별도 외부 검사 `metroflow plan validate --root .`는 과거 Q04 C03 원본 `C03_binary_receipt.json` 부재로 코드 2였다. 과거 수용 판정과 외부 검증 범위를 변경하지 않았다.

## 재실행

저장소 최상위에서 Linux Bash로 실행한다. Rust와 Cargo 1.99.0, GNU time, timeout, prlimit, tar, zstd, sha256sum을 사용했다. 오프라인 빌드는 잠금 파일의 의존성이 캐시에 있어야 한다. 첫 빌드에 네트워크가 필요하면 `--offline`만 제거한다. 각 출력 디렉터리는 새로 만든다. 모든 모형 계산과 수치 비교는 아래 Rust 명령이 수행한다.

```bash
set -euo pipefail
s="$PWD/results/q08_release_candidate_20261209/s3"
w=$(mktemp -d)
raw="$w/inputs"
r="$w/runs"
p="$w/reports"
mkdir "$raw" "$r" "$p"
tar --zstd -xf "$s/inputs.tar.zst" -C "$raw"
(cd "$raw" && sha256sum -c "$s/inputs.sha256")
d="$raw/sim/fabric_compact_river_s11"
q="$raw/q08_s2_platform.GFbdv7"
cargo build --offline --locked --release -j4 -p metroflow-rust \
  --bin metroflow-qim-run --bin metroflow-frozen-prepare --bin metroflow-native-city \
  --bin metroflow-qim-mm-prepare --bin metroflow-qim-access-audit
cargo build --offline --locked --release -j4 -p metroflow-control \
  --bin metroflow --bin metroflow-grid --bin metroflow-feeder-grid \
  --bin metroflow-observe --bin metroflow-physics-figure --bin metroflow-closure-figure \
  --bin metroflow-bridge-paths --bin metroflow-connected-control \
  --bin metroflow-closure-pair --bin metroflow-campaign-summary
bins="$PWD/target/release"
export PATH="$bins:$PATH"
metroflow-grid baseline "$bins" "$d/city.json" "$r/grid"
metroflow-grid feeder "$bins" "$q/city.json" "$r/feeder"
metroflow-observe "$bins" "$raw" "$r/grid" "$r/probe"
metroflow-grid resolved "$bins" "$r/grid" "$r/feeder" "$r/resolved"
metroflow-grid confirm "$bins" "$r/grid" "$r/probe" "$r/confirm"
metroflow-feeder-grid "$r/feeder" "$q/final/t1.json" > "$p/feeder.json"
rc=0
metroflow qim-converge physics-audit "$r/grid" "$r/probe" > "$p/physics_audit.json" || rc=$?
test "$rc" -eq 2
test -s "$p/physics_audit.json"
metroflow-physics-figure "$r" "$p/sensitivity.svg"
metroflow-bridge-paths "$d/closure0.manifest.sparse.json" "$r/probe/static.csv" > "$p/bridge_paths.json"
metroflow-closure-pair "$r/probe" > "$p/closure_pair.json"
metroflow-connected-control "$bins" "$d" "$r/probe/static.csv" "$r/connected"
metroflow-closure-pair "$r/connected" --connected "$d" > "$p/connected_pair.json"
for mode in departure fast fast-departure gain300 gain900 gain1800
do
  metroflow-connected-control "$bins" "$d" "$r/probe/static.csv" "$r/$mode" "$mode"
  metroflow-closure-pair "$r/$mode" --connected "$d" "$r/connected" > "$p/$mode.json"
done
metroflow-connected-control "$bins" "$d" "$r/probe/static.csv" "$r/fine-standard" fine-standard
metroflow-closure-pair "$r/fine-standard" --connected "$d" > "$p/fine-standard.json"
for mode in fine-fast fine-gain300
do
  metroflow-connected-control "$bins" "$d" "$r/probe/static.csv" "$r/$mode" "$mode"
  metroflow-closure-pair "$r/$mode" --connected "$d" "$r/fine-standard" > "$p/$mode.json"
done
metroflow-campaign-summary "$r" "$p" > "$p/inventory.json"
metroflow-closure-figure "$p" "$p/closure.svg"
export METROFLOW_Q08_ROOT="$r" METROFLOW_Q08_GRID="$r/grid"
cargo test --offline --locked -j4 -p metroflow-control -p metroflow-rust --lib
cargo test --offline --locked -j4 -p metroflow-control --bin metroflow-closure-pair \
  --bin metroflow-campaign-summary --bin metroflow-bridge-paths --bin metroflow-connected-control \
  --bin metroflow-grid --bin metroflow-feeder-grid --bin metroflow-observe \
  --bin metroflow-physics-figure --bin metroflow-closure-figure --test q08_physics_audit_cli -- --include-ignored
cargo test --offline --locked -p metroflow-control --lib qim_grid::tests::evaluate_external_grid -- --ignored
printf '%s\n' "$w"
```

원자료는 독립 실행별로 보관했다. 저장소에는 합성 입력 5개를 압축한 `inputs.tar.zst`, 그 파일별 해시, 결과 요약과 재현 도구를 포함한다. 초기 네 시간 간격의 검증은 수치 실패를 보존하는 회귀 시험으로 확인한다. 테스트 자체의 성공은 시뮬레이션의 수렴 판정과 구별한다.
