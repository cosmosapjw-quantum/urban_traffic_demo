# MetroFlow Q15 로컬 코딩 에이전트 인계문

너는 MetroFlow의 v1.5.3 독립 감사 후속 연구·구현·검증을 맡는다. 목표는 v1.5.4 정식 발행과 재설치 검증이다. 2026-12-22 개정 계획을 사용하라. 이번 작업은 B00에서 P03까지 이어진다. 계획 작성·한 노드·PR·태그·CI 성공에서 멈추지 말고, 결함 재현과 수정, 독립 감사, 영향받는 단계 재실행, 실제 발행물의 원격 재설치와 최종 복원 확인까지 진행하라. 현행 권한과 보호 규칙을 지키고 이미 승인된 작업을 다시 묻지 마라.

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
PLAN_V1=402003ec7bdb7035cf1c7c693a64461daadd16e3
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
test "$(git rev-parse "$PLAN_V1^")" = "$BASE"
test "$PLAN_COMMIT" != "$PLAN_V1"
git merge-base --is-ancestor "$PLAN_V1" "$PLAN_COMMIT"
git cat-file -e "$PLAN_COMMIT:$D/ISSUES.tsv"
git merge-base --is-ancestor "$BASE" origin/main
git diff --exit-code "$BASE" "$PLAN_COMMIT" -- . ":(exclude)$D"
git diff --stat "$BASE" "$PLAN_COMMIT"
cat AGENTS.md docs/qim/PLAN.json docs/qim/RESEARCH_SSOT_KO.md
for x in README.md DAG.tsv NODES_KO.md ACCEPTANCE_KO.md REPLAY_AUDIT_KO.md ISSUES.tsv REPORT_TEMPLATE.md HANDOFF_KO.md; do
  git show "$PLAN_COMMIT:$D/$x"
done
```

- 저장소는 `cosmosapjw-quantum/urban_traffic_demo`다. 계획이 갱신됐거나 원격이 갈라졌으면 커밋과 차이를 먼저 대조한다. 현재 작업 프로세스, 로컬·원격 PATCH/POST, `results/q15_release/events.tsv`와 원시 자료, 기존 PR·태그·릴리스를 찾아 재개 지점을 정한다. 이전 실행의 PASS는 입력과 자료까지 확인한 것만 인정한다. 이미 발행된 버전은 재발행하지 않는다.
- **원래 작업 위치에서 먼저 보존하라.** 감사 당시 `research/metroflow-artifact-dedup-20261221`에는 수정된 AGENTS.md, 번들 도구 두 개, 미추적 .cargo/config.toml, tools/metroflow_exec.py, tests/test_artifact_dedup_runner.py가 있었다. 현재 상태를 다시 읽고 B00에서 실제 바이트와 SHA-256·모드, staged/unstaged 차이를 독립 보존한다. 이 변경들은 계획 브랜치에서 복원되지 않는다. 사용자의 브랜치를 전환하거나 자동 stash·reset·커밋하지 않는다. 원본 변경과 별개로 기존 도구의 격리 재현 위치와 깨끗한 실행 위치를 확보한다. 보존본 전체를 제품 브랜치에 복사하지 않는다.
- 기존 PATCH가 있으면 fetch하고 그 후손에서 재개한다. 새 작업이고 origin/main이 BASE와 같으면 공간 확인 후 `PLAN_COMMIT`에서 별도의 가벼운 작업 트리를 만들어 `PATCH`로 시작한다. 최신 main이 전진했다면 차이를 먼저 검토하고 최신 main과 개정 계획이 모두 포함되도록 한다. 이전 게시 브랜치를 통째로 병합하지 않는다. 작업 경로를 바꾼 뒤 반드시 실행 브랜치와 루트, B00의 지침을 재확인한다. 기존 Q15 결과가 없다면 B00부터 실제로 수행한다.
- `git research status`, `df -B1 /`와 예상 최고 쓰기량을 기록한다. 큰 쓰기 전에 `git research admit <예상_바이트>`를 사용한다. 종료 75이면 호환 캐시·스트리밍·동시성 축소·독립 저장소로 조정한 뒤 다시 확인한다. 실행 중인 작업·모델·사용자 파일을 옮기거나 정리하지 않는다. 현행 stable Rust와 `rustc -vV`, Cargo.lock, 입력·바이너리 해시를 기록한다. 유료 클라우드 작업은 자동으로 시작하지 않는다.

## 실행 방법

먼저 안전한 실행 브랜치 루트에서 README의 Rust 도구를 빌드하고 `"$T/check" check`, `"$T/check" status`, `"$T/trace_plan"`을 실행하라. 새 실행의 정상 상태는 `0/30 ready=B00`이다. 이미 실행된 경우 남아 있는 유효 증거를 재사용하라. `DAG.tsv`의 부모와 `NODES_KO.md`, `ACCEPTANCE_KO.md`, `REPLAY_AUDIT_KO.md` 및 `ISSUES.tsv`의 판정을 함께 적용한다.

1. B00–B03에서 태그 기준선, 7개 Rust 시험과 교통·공간·복구 원자료를 잠근다. 격리한 v1.5.3에서 debug와 release 각각 1 통과·6 실패가 기대된다. 원본 `q14_review.rs`를 보존한다. 컴파일 오류나 임의 오류 반환은 해결 근거가 아니다. B03에서 미커밋 실행기의 추가 실패 6건과 Python 계산 경계 1건을 별도 확인한다. 기존 도구 시험 4건의 성공만으로 통과시키지 않는다.
2. R01–R10에서 수치·재시작·경로 인증, 봉쇄·대기·경로 변경, 관측·복구·실행 비용의 가정·증명·반례와 독립 검산을 먼저 마친다. R07은 시간표·출력, R08은 캐시 동치·원장 보존과 링크 복원 조건을 증명한다. 실제 판단 기준을 R10에 동결한다. 원본 PLAN과 과거 승인·미결 근거를 유지한다.
3. C01–C04에서 버전 이관, 유한 입력 오인증, 도메인 변조, 무정렬 회전 및 범위 밖 ID를 고친다. C03은 Rust가 필수 파일·원자료·보존식·재계산 요약·저장 전후 시각을 검사해야 한다. C05–C06은 캐시를 우회하고 C07은 CSV와 HTML을 실제로 생성해 확인한다. C05–C08에서 사건 공백 12422건과 두 격자의 최초 봉쇄를 재검증하고 서비스 지연, 재탐색 악화 및 공간 검사 두 결함을 다룬다. 12m 버스는 해당 승용차 진입 전부터 공간이 부족했다. 대조 실험 없이 최초 원인을 단정하지 마라. 미진입으로 전가하거나 재탐색 0건으로 개선을 선언하지 마라.
4. C09–C10에서 세 도시·결합 제품·성능과 승인 검사기를 검증한다. C09에서 실제 수요가 있는 사례를 포함해 캐시 적중과 격리 실행을 비교하고 C10·V01에서 Git 링크와 모드까지 복원한다. 모든 계산·스케줄링·집계·캐시 판정·오차 및 독립 검산은 Rust다. Python은 프런트엔드와 그 시험만 담당한다. 임베디드 Python 계산이나 우회 백엔드를 두지 않는다. 원래의 물리·수요·정밀도·제한을 지키고 동일 결과가 실측된 최적화만 채택하라.
5. V01–V03에서 범위 전체를 새로 빌드·설치하고 독립적으로 반증하라. 아래 시험과 기존 Lean·신규 증명 검사, 프런트엔드·실제 브라우저, 후보와 승인 단계별 검사, 복구 연습을 모두 포함한다. 필수 CI에 없는 시험도 수행한다.

```bash
git research cargo test --workspace --locked --offline --no-fail-fast
git research cargo test --release --workspace --locked --offline --no-fail-fast
git research cargo test --release --locked --offline -p metroflow-rust \
  --features native-cli --lib atlas_fabric_prod
```

**추가 증거**　매 노드에서 `"$T/check" required "$ID"`를 확인한다. 일곱 항목은 원장과 요약 불일치, 필수 day.json 누락, 체크포인트 관측 시각 유실, 통행표 미출력, 화면 미출력, Git 링크를 포함하는 ZIP 생성 실패, Python에서의 차량 보존량 계산이다. 해당 노드의 PASS 시도에는 추가 계약에 따라 작은 근거 파일과 audit.tsv, 보고서의 Q15-AUDIT 해시를 결속한다. 특히 V02, V03, P03은 모두 7개 항목이 필요하다. 실제 사용자 캐시와 유일한 백업에 결함을 주입하지 않는다.

**실패와 재개**　`results/q15_release/<ID>/<시도>/report.md`와 `events.tsv`를 README와 양식에 맞춰 누적한다. 실패한 로그부터 보존하고 증거에서 최초 원인 노드를 찾은 뒤 `"$T/check" impact "$ID"`로 그 노드와 모든 자손을 확인한다. FAIL·BLOCKED·REOPEN을 PASS로 처리하지 않는다. 원인 노드를 열고 최소 재현, 정상 대조, 수정, 독립 변이, 자손 재실행, 새 후보 감사까지 반복한다. 같은 실패를 그대로 반복하지 말고 원인을 구별하는 실험을 추가하라.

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

게시 영수증은 병합 커밋에서 분기한 POST에 둔다. P03 push 뒤 최종 게시 SHA를 포함한 bundle·ZIP을 다시 검증하고 독립 외부 ACK에 그 해시를 남겨라. 30/30과 실제 발행·재설치·복원이 모두 확인돼야 완료다. 한국어 최종 보고에는 기존 6개 반례와 추가 감사 7개 항목의 전후 결과, 교착 인과의 식별 범위, 양 격자 대기·재탐색·도시·성능 수치, 미결과 비활성 기능, PR·CI·트리·태그·배포·백업 근거를 분리하라.
