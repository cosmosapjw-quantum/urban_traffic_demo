# MetroFlow v1.5.3 로컬 실행 지시문

이 문서를 받은 로컬 코딩 에이전트는 Q14의 실험·수정·검증·배포 작업을 이어서 수행하라. 한 단계, 계획 작성, PR, 태그, 바이너리 생성, 게이트 녹색에서 멈추지 말고 P03의 실제 원격 재설치·복원 검증까지 연속 진행하라. 사용자가 이미 제공한 권한을 재요청하지 말고 저장소 보호 규칙과 실제로 허용된 게시 범위를 지켜라.

## 시작과 재개

기본 워크스테이션은 Linux다. 먼저 기존 작업을 보존하고 아래 명령으로 현재 상태를 확인한다. 일반 사용자 권한을 사용한다.

```bash
cd "$HOME/metroflow_city_morphology_20261207" || exit 1
D=docs/qim/q14_release_20261220
SOURCE=research/metroflow-q14-release-plan-20261220
PATCH=research/metroflow-q14-v153
POST=research/metroflow-q14-publication-evidence
BASE=811cdae3f2084e044aea8110673efd529a2d2de2
git research status
df -B1 /
git status --short --branch
git worktree list
git log -3 --oneline
git ls-remote --symref origin HEAD refs/heads/main 'refs/heads/*q14*' 'refs/tags/v1.5.*'
git fetch origin "refs/heads/main:refs/remotes/origin/main" "refs/heads/$SOURCE:refs/remotes/origin/$SOURCE" || exit 1
PLAN_COMMIT=$(git rev-parse "refs/remotes/origin/$SOURCE") || exit 1
git ls-tree "$PLAN_COMMIT:$D"
git merge-base --is-ancestor "$BASE" origin/main || exit 1
cat AGENTS.md docs/qim/PLAN.json docs/qim/RESEARCH_SSOT_KO.md
for f in README.md DAG.tsv NODES_KO.md HANDOFF_KO.md; do
    git show "$PLAN_COMMIT:$D/$f" || exit 1
done
```

1. 저장소는 `cosmosapjw-quantum/urban_traffic_demo`다. 현재 작업 위치 외에도 PATCH·POST의 로컬 및 원격 ref, 작업 프로세스, `results/q14_release/events.tsv`와 최신 원자료를 찾는다. 이미 진행 중이면 중복 실행하지 않는다. 원격과 로컬이 갈라졌다면 양쪽 커밋과 증거를 먼저 보존한다. v1.5.3이 이미 공개됐다면 같은 태그를 다시 만들지 말고 실물과 남은 P 노드부터 검사한다.
2. 신규 실행이면 최신 origin/main과 계획 브랜치의 차이가 계획 폴더뿐인지 확인한다. 둘의 기준이 동일하면 안전한 작업 위치에서 `git switch -c "$PATCH" --no-track "$PLAN_COMMIT"`으로 시작한다. main이 더 앞섰다면 최신 main에서 분기해 해당 계획 폴더만 보존하며 적용한다. 기존 실행을 재개할 때는 이 분기 명령을 다시 쓰지 않는다. 원격 PATCH만 있다면 먼저 fetch 후 그 후손에서 계속한다. 별도 브랜치의 과거 연구 전체를 합치지 않는다.
3. 점검 당시 `AGENTS.md`에 로컬 저장공간 지침 16줄이 추가돼 있었다. 변경을 버리거나 강제 stash·reset·커밋하지 않는다. 안전하게 유지되는 경우 같은 체크아웃을 재사용하고 충돌 시 로컬 `git research checkout` 사용법과 가용량을 확인해 필요한 범위만 격리한다. 새 대규모 쓰기 전 `git research admit <최대 예상 바이트>`를 실행한다. 종료 75이면 공유 캐시·스트리밍·낮은 동시성·별도 저장 위치로 축소하고 독립 작업을 계속한다. 활성 실행이나 원본을 정리하지 않는다.

## 실제 작업

- 루트에서 README의 Rust 검사기를 컴파일하고 `check`와 `status`를 실행한다. 기록과 실제 코드·입력·바이너리·원격 게시의 일치를 확인한다. 신규이면 B00부터 B01·B02·B03을 재현한다. 이후 R01–R10 전체를 먼저 완료하고 C01–C10, V01–V03, P01–P03을 진행한다. 선행이 충족된 노드는 병렬로 검토하되 가용 자원과 동일 파일 충돌을 통제한다. 막힌 노드로 인해 독립적인 작업까지 중단하지 않는다.
- B01은 깨끗한 v1.5.2 시험용 위치에만 `$D/metroflow_q13_audit.rs`를 `crates/metroflow-control/tests/` 아래 동일 파일명으로 넣고 `git research cargo test --locked --offline -p metroflow-control --test metroflow_boundary --test metroflow_q13_audit --no-fail-fast -- --nocapture --test-threads=1`을 실행한다. release도 반복한다. 기존 2건 통과, 추가 1건 통과·2건 실패가 예상된다. 빌드 실패는 재현이 아니다. 로컬 원본을 덮지 말고 의도한 실패의 exit code와 로그를 보존한다.
- C02는 변경 후 62초 경로를 103초로 인증하는 문제를 불변 객체와 정식 재구축으로 막아라. C03은 동일 경로의 60초/160초 차이를 정본 160초로 통일하라. 54초 회귀·미결 구간·검열과 재시작을 유지하라. 필드 비공개화 후에는 직접 변경 불가와 공식 갱신의 수치 결과를 각각 시험하라.
- B02의 두 격자에서 40,500초에 확인된 12셀 순환을 사건 단위로 추적하라. 고정 수요·물리·서비스를 유지하고 진입 전가, 기아, 전용차로 대체 없이 실제 혼용 폐쇄를 해결하라. 0 인증 한 항목으로 통과시키지 마라. R06의 신규 수용 목표와 C08 대조군을 검증하라.
- 종료 시점의 실제 Rust 상태에서 96번째 공간 프레임을 생성하라. 85,500초 복제·가상 보간·물리 step 추가를 금지한다. 두 화면의 5개 원장 열, 해시, 마지막 조작과 렌더링을 시험하라.
- 계산 언어는 Rust다. Python은 프런트엔드 전용이다. q10 제품 시험 안의 Python 계산도 옮겨라. 기존 승인 기록을 동결하고 새 버전의 실제 소비 경로에 신규 검사를 연결하라. 먼저 단순하고 정확한 참조를 만든 뒤 병렬·벡터·메모리 최적화의 비용과 오차를 검증하라.
- 각 시도에서 `REPORT_TEMPLATE.md`와 README 규칙으로 보고서·원자료 해시·events를 기록하고 `status`를 검사한다. 실패 시 근본 원인과 최소 반례를 남기고 `impact ID` 및 실제 소비자에 따라 재개한다. 고친 뒤 관련 시험과 독립 감사를 다시 실행한다. 동일한 결과의 재서술은 새 단계가 아니다.

## 게시 및 종료

각 노드마다 수정한 파일만 stage하고 diff와 검증 결과를 확인한다. 커밋 후 해당 브랜치에 일반 push하고 반환 SHA를 대조한다. 발행 증거는 최종 제품 트리와 분리한다. 아래 명령은 원격으로 보낼 **현재 브랜치 이름을 확인한 뒤** 실행한다.

```bash
target=$(git branch --show-current)
case "$target" in "$PATCH"|"$POST") ;; *) echo "unexpected branch" >&2; exit 1 ;; esac
git diff --cached --check || exit 1
git diff --cached --stat
# 실제 diff 검토와 노드별 커밋을 완료한 뒤 실행한다.
git push origin "HEAD:refs/heads/$target" || exit 1
test "$(git rev-parse HEAD)" = "$(git ls-remote origin "refs/heads/$target" | cut -f1)" || exit 1
```

백업 목록과 원격 확인을 매 단계 갱신한다. Debian 등 독립 위치에 복구 자료를 두고 필요한 Git 객체와 입력까지 새 위치에서 검증한 후에만 소유한 중복본을 정리한다. 이전 v1.5.2 태그와 복원본을 유지한다.

실제 승인 범위에서 보호 PR·필수 CI·main·태그·정식 배포·새 다운로드·무캐시 설치와 복원을 완료한다. 기존 승인이 없는 외부 발행이나 보호 조치가 실제로 막힌 경우에는 RC까지 가능한 일을 완료하고 필요한 결정을 한 번에 제시한다. 원격 게시 이후 실패는 숨기지 말고 복구 가능한 범위에서 계속 수리한다. 태그 재지정·강제 push·이미 공개한 파일의 무단 교체를 하지 않는다.

최종 한국어 보고에 완료·실패·재개된 노드와 수치, 네 결함의 전후 비교, 미결과 과학적 한계, 자원·백업·복구 결과, 커밋/트리·PR·CI·릴리스·재설치 증거 위치를 포함하라. P03 근거가 없으면 배포 검증 완료를 선언하지 마라.
