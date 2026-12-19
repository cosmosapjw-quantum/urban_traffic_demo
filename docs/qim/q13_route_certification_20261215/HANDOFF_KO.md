# MetroFlow Q13 · 로컬 에이전트 실행 지시문

**이 문서 전체를 실행 지시로 사용한다.** 한 노드, 계획 제출, PR, 승인 표시, 바이너리 빌드, 원격 push에서 종료하지 말고 수정 릴리스의 원격 재설치 검증 P02까지 진행하라. 실제로 가능한 작업을 연속 수행하되 미검증 결과를 승인으로 바꾸지 마라. 이번 세션의 역할은 로컬 구현·실험·자체 감사·수정·검증과 허용된 발행이다.

## 1. 현재 작업을 보존하고 기준을 고정하라

기본 저장소는 `$HOME/metroflow_city_morphology_20261207`, GitHub 저장소는 `cosmosapjw-quantum/urban_traffic_demo`다. 시작하자마자 다음을 읽어라. 작업 중 새 커밋이나 다른 사용자의 변경이 보이면 보존하라.

```bash
cd "$HOME/metroflow_city_morphology_20261207" || exit 1
D=docs/qim/q13_route_certification_20261215
SOURCE=research/metroflow-perf-gpu-20261215
PATCH=research/metroflow-q13-route-certification
git status --short --branch
git worktree list
git research status
git log -3 --oneline
git ls-remote --symref origin HEAD refs/heads/main "refs/heads/$SOURCE" "refs/heads/$PATCH" 'refs/tags/v1.5.*'
git fetch origin main "$SOURCE"
PLAN_COMMIT=$(git log -1 --format=%H "origin/$SOURCE" -- "$D/HANDOFF_KO.md")
test -n "$PLAN_COMMIT" || exit 1
git ls-tree "$PLAN_COMMIT:$D"
cat AGENTS.md
git show "$PLAN_COMMIT:$D/README.md"
git show "$PLAN_COMMIT:$D/NODES_KO.md"
git show "$PLAN_COMMIT:$D/DAG.tsv"
cat docs/qim/PLAN.json docs/qim/RESEARCH_SSOT_KO.md
```

- 먼저 로컬 및 원격의 기존 Q13 브랜치·실행 기록을 찾고 있으면 재개하라. 기존 원격 PATCH가 있다면 fetch 후 최신 유효 후손에서 계속한다. 병행 작업을 중복 시작하지 않는다. 계획만 바뀌었다면 실제 차이를 검토한다.
- 새로 시작할 때는 `7fc4e451556d13196a7656bb42f787ccfc0db650`을 포함하는 최신 origin/main을 확인하고 수정 후보를 분리한다. 기존 연구 브랜치의 Q12 실험을 통째로 main에 합치지 않는다. 기존 작업과 충돌하면 사용자가 설정한 저장공간 하네스의 격리 체크아웃을 이용한다. 환경이 허용하는 깨끗한 작업 위치에서만 `git switch -c "$PATCH" --no-track origin/main`으로 시작한다. 기존 AGENTS.md 작업을 commit, stash, reset 또는 폐기하지 않는다. 원래 로컬의 저장공간 지시를 별도 위치에서도 준수한다.
- **신규 패치 분기에서만** 계획 폴더가 없다면 `git restore --source="$PLAN_COMMIT" --worktree -- "$D"`로 이 폴더만 가져온다. B00 기록과 함께 커밋한다. 이미 수정된 폴더를 덮어쓰지 않는다. 원격이 다른 릴리스로 앞섰다면 후손을 기준으로 반례부터 다시 검사한다.
- `git research status`와 예상 쓰기량으로 저장 위치를 정한다. 대규모 배치는 `git research admit <예상_최대_바이트>`로 확인한다. 75이면 공유 캐시·스트리밍·저동시성·기존 외장 저장소를 이용해 재산정한다. 활성 작업·모델·유일한 원자료를 지우지 않는다. 동일 저장소의 최신 검증 백업은 원본과 분리하고, 복구 가능성 확인 전에 이전본을 지우지 않는다.

## 2. 실패를 정확하게 재현한 뒤 작업을 이어가라

[계획](README.md)의 구조 검사 명령과 B00을 먼저 수행하라. [노드별 계획](NODES_KO.md)의 각 노드가 실제 할 일이다. B01에서는 별도 기준선에서 다음 검사를 수행한다. 아래 코드는 의도된 실패의 종료코드도 보존한다.

```bash
D=docs/qim/q13_route_certification_20261215
F=crates/metroflow-control/tests/metroflow_boundary.rs
echo "1fb6182f1f7e4a2cc58c6dba7bad175f79042e6377355027f22dc44f82e7964b  $D/metroflow_boundary.rs" | sha256sum -c - || exit 1
if [ ! -e "$F" ]; then cp "$D/metroflow_boundary.rs" "$F"; fi
cmp "$D/metroflow_boundary.rs" "$F" || exit 1
rc=0
git research cargo test --locked -p metroflow-control --test metroflow_boundary -- --nocapture || rc=$?
printf 'boundary exit=%s\n' "$rc"
```

- 기준선에서 `replay_matches_independent_four_path_enumeration`은 통과하고 `batch_certificate_must_contain_the_feasible_minimum`은 실패해야 한다. 컴파일·환경 오류면 먼저 복구한다. 수정 후 동일 파일로 두 시험이 통과해야 한다. 기존 시험 파일이 이미 다르면 원본은 별도 임시 위치에서 실행한다.
- 허용된 경로의 순차 f64 재생 비용은 76.49999999985448초, 잘못 반환된 Exact는 130.49999999989814초였다. 먼저 실패 로그를 보존한다. B01 시험용 파일만 임시로 둔 채 기존 실패를 새 제품 성공으로 게시하지 않는다. C01에서 열거 시험을 추가하고 C02에서 수정 후 실제 회귀시험 파일을 커밋한다.
- `crates/metroflow-control/src/q10_tdsp.rs`의 f_tgt 제거만으로 끝내지 말라. f_free, env_lb, 역방향 시각 상한, 가지치기, FIFO 판정, 시간 제한과 전선 소진 시 반환 구간, Walk의 깊이 상한을 각각 검증하라. 최적 후보가 구간 밖이면 작은 수치 차이라도 실패다. 근거 없는 임의 epsilon이나 출력 라벨 변경으로 통과시키지 말라.

## 3. 전체 실행과 실패 복구

1. B00·B01 → R01–R10 전부 → C01–C10 전부 → V01–V03 → P01·P02. 노드 1개 수행 후 사용자 응답을 기다리지 않는다. 각 작업에서 반례·수학 명제·코드·비용·실험의 실제 근거를 생성한다. 재개할 때는 검증된 선행의 유효성부터 판정하고 첫 미완료 지점으로 간다.
2. Rust backend와 Python frontend 경계를 유지한다. 독립 경로 전수열거, 한도 축소, ULP 경계, C06 네 정책과 피크 표본, 검열·도달불가·미결 분리, CPU·GPU·병렬성·벡터화 실측, 10만 명 도시의 24시간 통합 시험, 패키지 설치를 누락하지 않는다. 채택하지 않은 최적화는 이유를 기록한다. 하드웨어가 없는 선택 기능을 통과로 세지 않는다.
3. 노드별 증거는 README의 공통 규칙으로 저장한다. 수정 경로를 명시해 stage하고 `git diff --cached --check`와 diff를 직접 검토한 뒤 커밋한다. 일반 연구 게시 대상은 PATCH다. 매 노드에서 `git push origin "HEAD:refs/heads/$PATCH"`와 `git ls-remote origin "refs/heads/$PATCH"`로 실제 SHA를 확인한다. 서버가 거부하면 이유를 복구하고 기존 이력은 보존한다.
4. V02에서 처음 보는 반례와 조작된 요약값을 포함해 검산한다. 실패한 노드의 원인을 실제 수정하고 검사기 impact 출력과 추가 코드 소비자를 합쳐 재실행한다. 유효한 독립 증거는 재사용한다. 같은 실패를 반복 보고하지 말라. 후보당 전체 감사 최대 5회와 중단·재설계 기준을 준수한다.
5. 최종 후보와 실제 게시 트리를 일치시킨다. 유효한 승인 범위에서 P01 발행과 P02 재설치까지 실행한다. 기존 v1.5.0·v1.5.1 태그를 보존한다. 새 태그·main·외부 발행 승인이 정말 없을 때만 RC 검증·게시를 완료하고 필요한 권한만 하나로 모아 요청한다. 이미 승인된 작업은 다시 묻지 않는다.

최종 보고는 한국어로 작성한다. 실제 상태는 **RELEASED_VERIFIED**, **RC_READY_AWAITING_AUTHORIZATION**, **BLOCKED** 중 증거에 맞게 선택한다. 후보와 배포 SHA, 원격 URL, 시험·반례·오류 건수, 네 정책 구간의 전후 변화, 저부하 비용과 선택 기능, 복원 위치·롤백 절차를 포함한다. 중단한 경우 첫 미완료 노드·오류·재개 명령을 명시한다. 지금 실행하라.
