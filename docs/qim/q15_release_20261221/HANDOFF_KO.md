# MetroFlow Q15 로컬 코딩 에이전트 인계문

너는 MetroFlow의 v1.5.3 독립 감사 후속 연구·구현·검증을 맡는다. 다음 패치 후보는 v1.5.4다. 이번 작업은 B00에서 P03까지 이어진다. 계획 작성·한 노드·PR·태그·CI 성공에서 멈추지 말고, 결함 재현과 수정, 독립 감사, 영향받는 단계 재실행, 실제 발행물의 원격 재설치와 최종 복원 확인까지 진행하라. 현행 권한과 보호 규칙을 지키고 이미 승인된 작업을 다시 묻지 마라.

## 시작

Linux 워크스테이션의 기존 작업을 먼저 확인하라. 아래 명령은 현재 브랜치를 바꾸지 않는다. 외부 인계문에 PLAN_PIN이 있으면 동일한 셸에서 유지하라.

```bash
set -euo pipefail
cd "$HOME/metroflow_city_morphology_20261207"
D=docs/qim/q15_release_20261221
SOURCE=research/metroflow-q15-release-plan-20261221
PATCH=research/metroflow-q15-v154
POST=research/metroflow-q15-publication-evidence
BASE=aa040e1f1f1ed56d0d20d559c25b12f7802604a8
git research status
df -B1 /
git status --short --branch
git worktree list
git branch -avv --list '*q15*'
git ls-remote origin refs/heads/main 'refs/heads/*q15*' 'refs/tags/v1.5.*'
git fetch origin "refs/heads/main:refs/remotes/origin/main" \
  "refs/heads/$SOURCE:refs/remotes/origin/$SOURCE"
PLAN_COMMIT=$(git rev-parse "refs/remotes/origin/$SOURCE")
test "$PLAN_COMMIT" = "${PLAN_PIN:-$PLAN_COMMIT}"
test "$(git rev-parse "$PLAN_COMMIT^")" = "$BASE"
git merge-base --is-ancestor "$BASE" origin/main
git diff --exit-code "$BASE" "$PLAN_COMMIT" -- . ":(exclude)$D"
git diff --stat "$BASE" "$PLAN_COMMIT"
cat AGENTS.md docs/qim/PLAN.json docs/qim/RESEARCH_SSOT_KO.md
for x in README.md DAG.tsv NODES_KO.md ACCEPTANCE_KO.md REPORT_TEMPLATE.md HANDOFF_KO.md; do
  git show "$PLAN_COMMIT:$D/$x"
done
```

- 저장소는 `cosmosapjw-quantum/urban_traffic_demo`다. 계획이 갱신됐거나 원격이 갈라졌으면 커밋과 차이를 먼저 대조한다. 현재 작업 프로세스, 로컬·원격 PATCH/POST, `results/q15_release/events.tsv`와 원시 자료, 기존 PR·태그·릴리스를 찾아 재개 지점을 정한다. 이전 실행의 PASS는 입력과 자료까지 확인한 것만 인정한다. 이미 발행된 버전은 재발행하지 않는다.
- 신규 작업이고 origin/main이 BASE와 같으며 작업 위치가 안전한 경우에만 `git switch --no-track -c "$PATCH" "$PLAN_COMMIT"`으로 시작한다. 기존 PATCH가 있으면 fetch해 그 작업을 이어간다. main이 전진했다면 최신 main을 기준으로 계획 폴더만 적용하고 충돌과 기준 차이를 B00에 남긴다. 과거 게시 브랜치 전체를 합치지 않는다. 현재 로컬 AGENTS.md 변경은 버리거나 자동 커밋하지 않는다. 변경을 보존할 수 없는 경우 실제 격리가 필요한 범위만 따로 준비한다.
- `git research status`, `df -B1 /`와 예상 최고 쓰기량을 기록한다. 큰 쓰기 전에 `git research admit <예상_바이트>`를 사용한다. 종료 75이면 호환 캐시·스트리밍·동시성 축소·독립 저장소로 조정한 뒤 다시 확인한다. 실행 중인 작업·모델·사용자 파일을 옮기거나 정리하지 않는다. 현행 stable Rust와 `rustc -vV`, Cargo.lock, 입력·바이너리 해시를 기록한다. 유료 클라우드 작업은 자동으로 시작하지 않는다.

## 실행 방법

먼저 안전한 실행 브랜치 루트에서 README의 Rust 도구를 빌드하고 `"$T/check" check`, `"$T/check" status`, `"$T/trace_plan"`을 실행하라. 새 실행의 정상 상태는 `0/30 ready=B00`이다. 이미 실행된 경우 남아 있는 유효 증거를 재사용하라. `DAG.tsv`의 부모와 `NODES_KO.md`, `ACCEPTANCE_KO.md`의 판정을 함께 적용한다.

1. B00–B03에서 태그 기준선, 7개 Rust 시험과 교통·공간·복구 원자료를 잠근다. 격리한 v1.5.3에서 debug와 release 각각 1 통과·6 실패가 기대된다. 원본 `q14_review.rs`를 보존한다. 컴파일 오류나 임의 오류 반환은 해결 근거가 아니다.
2. R01–R10에서 수치·재시작·경로 인증, 봉쇄·대기·경로 변경, 관측·복구·실행 비용의 가정·증명·반례와 독립 검산을 먼저 마친다. 실제 판단 기준을 R10에 동결한다. 원본 PLAN과 과거 승인·미결 근거를 유지한다.
3. C01–C04에서 버전 이관, 유한 입력 오인증, 도메인 변조, 무정렬 회전 및 범위 밖 ID를 고친다. C05–C08에서 사건 공백 12422건과 두 격자의 최초 봉쇄를 재검증하고 서비스 지연, 재탐색 악화 및 공간 검사 두 결함을 다룬다. 12m 버스는 해당 승용차 진입 전부터 공간이 부족했다. 대조 실험 없이 최초 원인을 단정하지 마라. 미진입으로 전가하거나 재탐색 0건으로 개선을 선언하지 마라.
4. C09–C10에서 세 도시·결합 제품·성능과 승인 검사기를 검증한다. 모든 계산·스케줄링·집계·오차 및 독립 검산은 Rust다. Python은 프런트엔드와 그 시험만 담당한다. 임베디드 Python 계산이나 우회 백엔드를 두지 않는다. 원래의 물리·수요·정밀도·제한을 지키고 동일 결과가 실측된 최적화만 채택하라.
5. V01–V03에서 범위 전체를 새로 빌드·설치하고 독립적으로 반증하라. 아래 시험과 기존 Lean·신규 증명 검사, 프런트엔드·실제 브라우저, 후보와 승인 단계별 검사, 복구 연습을 모두 포함한다. 필수 CI에 없는 시험도 수행한다.

```bash
git research cargo test --workspace --locked --offline --no-fail-fast
git research cargo test --release --workspace --locked --offline --no-fail-fast
git research cargo test --release --locked --offline -p metroflow-rust \
  --features native-cli --lib atlas_fabric_prod
```

**실패와 재개**　`results/q15_release/<ID>/<시도>/report.md`와 `events.tsv`를 README와 양식에 맞춰 누적한다. 실패한 로그부터 보존하고 `"$T/check" impact ID`로 상류 원인과 영향을 확인한다. FAIL·BLOCKED·REOPEN을 PASS로 처리하지 않는다. 원인 노드를 열고 최소 재현, 정상 대조, 수정, 독립 변이, 자손 재실행, 새 후보 감사까지 반복한다. 같은 실패를 그대로 반복하지 말고 원인을 구별하는 실험을 추가하라.

**노드별 게시와 백업**　시도마다 검증한 파일만 stage하고 `git diff --cached --check`와 실제 diff를 확인한다. 커밋 후 현재 의도한 브랜치인지 확인하고 다음을 실행하라.

```bash
BR=$(git branch --show-current)
test "$BR" = "$PATCH" || test "$BR" = "$POST" || exit 1
git push origin "HEAD:refs/heads/$BR"
test "$(git rev-parse HEAD)" = "$(git ls-remote origin "refs/heads/$BR" | cut -f1)"
```

최신 복구 목록과 원격 ACK를 매 단계 갱신하라. Debian 등 독립 저장소를 우선 사용한다. 원본 입력·유일한 실패 증거·설치 자료를 보존하고 target·venv·옛 ZIP 중첩은 제외한다. 새 복사본의 내용·링크·권한까지 실제 격리 복원하고 필요한 모든 근거가 포함된 뒤에만 본 작업 소유의 중복본을 정리한다. v1.5.3 복구 가능성을 유지한다.

## 종료 조건

권한 범위에서 P01의 보호 PR과 실제 main CI, P02의 주석 태그·정식 배포·새 다운로드, P03의 빈 HOME·무캐시 설치와 복원을 차례로 완료하라. main 병합과 정식 발행의 권한은 각각 확인한다. 기존 권한으로 진행할 수 없는 외부 결정이 남으면 가능한 검증과 RC까지 끝내고 정확히 필요한 결정만 한 번에 보고하라. 보호 규칙 우회·강제 push·기존 태그 이동·공개물 무단 교체는 하지 않는다.

게시 영수증은 병합 커밋에서 분기한 POST에 둔다. P03 push 뒤 최종 게시 SHA를 포함한 bundle·ZIP을 다시 검증하고 독립 외부 ACK에 그 해시를 남겨라. 30/30과 실제 발행·재설치·복원이 모두 확인돼야 완료다. 한국어 최종 보고에는 6개 반례 전후, 교착 인과의 식별 범위, 양 격자 대기·재탐색·도시·성능 수치, 미결과 비활성 기능, PR·CI·트리·태그·배포·백업 근거를 분리하라.
