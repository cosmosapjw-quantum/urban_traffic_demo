# Q16 로컬 실행 인계문

목표는 MetroFlow v1.5.4 감사에 남은 A01–A08을 수정하고 J01을 증명해 v1.5.5 정식 발행과 공개물 검증을 마치는 것이다. B00부터 P03까지 연속 수행하라. 한 노드·계획·빌드·PR·태그·CI 성공에서 멈추지 마라. 이 문서는 실행 절차다. 사용자 지시와 저장소 보호 규칙에 따라 권한 범위를 확인하라.

## 기존 작업을 유지하며 시작

Linux 워크스테이션에서 아래를 사용하라. 경로가 달라졌으면 같은 origin의 실제 작업 트리를 먼저 찾아라. 외부에서 지정한 PLAN_PIN은 유지하라.

```bash
set -euo pipefail
cd "$HOME/metroflow_q15_v154_20261225"
D=docs/qim/q16_release_20261227
BASE=0486d21fcf94148e279e7f0398934113624830c7
SOURCE=research/metroflow-q16-release-plan-20261227
PATCH=research/metroflow-q16-v155
POST=research/metroflow-q16-publication-evidence
git remote get-url origin
git research status
df -B1 /
git worktree list
git status --short --branch
git branch -avv --list '*q16*'
git ls-remote origin refs/heads/main 'refs/heads/*q16*' 'refs/tags/v1.5.4*' 'refs/tags/v1.5.5*'
git fetch origin "refs/heads/main:refs/remotes/origin/main" \
  "refs/heads/$SOURCE:refs/remotes/origin/$SOURCE" \
  "refs/heads/research/metroflow-q15-publication-evidence:refs/remotes/origin/research/metroflow-q15-publication-evidence"
PLAN_COMMIT=$(git rev-parse "refs/remotes/origin/$SOURCE")
test "$PLAN_COMMIT" = "${PLAN_PIN:-$PLAN_COMMIT}"
test "$(git rev-parse "$PLAN_COMMIT^")" = "$BASE"
git merge-base --is-ancestor "$BASE" origin/main
git diff --exit-code "$BASE" "$PLAN_COMMIT" -- . ":(exclude)$D"
git diff --stat "$BASE" "$PLAN_COMMIT"
cat AGENTS.md
for file in README.md DAG.tsv ISSUES.tsv NODES_KO.md EVIDENCE_KO.md REGRESSION_KO.md fixtures/README_KO.md CAUSAL_KO.md RELEASE_KO.md HANDOFF_KO.md; do
  git show "$PLAN_COMMIT:$D/$file"
done
```

1. 원격은 cosmosapjw-quantum/urban_traffic_demo다. 다르면 중단하고 해당 저장소를 먼저 찾는다. 현재 참조와 지정 핀이 다르면 변경과 연속성을 대조한다. GitHub의 Q16 PR·태그·발행 및 로컬 실행 프로세스·미게시 커밋·별도 장부를 확인한다. Q15의 30/30은 Q16의 진도가 아니다.
2. Q15 작업 트리의 AGENTS.md, 이전 중복 제거 작업 트리의 수정·미추적 파일, 기존 실행 자료와 유일한 실패 증거를 보존한다. 원본 소유자의 체크아웃을 바꾸거나 stash, reset, 강제 정리하지 않는다. 대량 작업 전 `git research status`, `git research admit <증분 최고 바이트>`, `research-backup-root`와 실제 여유를 확인한다. NVMe 200,000,000,000바이트 최소·300,000,000,000 목표를 적용하고 동시 작업은 현행 `git research run` 예산과 지정 HDD를 사용한다. 반환 75이면 쓰기량과 동시성을 줄여 재평가한다. 기존 모델·진행 작업은 건드리지 말고 유료 자원을 자동으로 시작하지 않는다.
3. 기존 PATCH/POST가 있으면 먼저 fetch하여 정확한 최신 실행 브랜치와 작업 위치에서 재개한다. 첫 실행이고 origin/main이 BASE와 같고 PATCH나 작업 위치가 없는 경우에만 다음으로 분리한다. main이 전진했다면 변경을 검토해 최신 main과 계획이 모두 들어간 별도 브랜치에서 영향받은 노드를 재검증한다. 이전 게시 전용 브랜치를 병합하지 않는다.

```bash
test "$(git rev-parse origin/main)" = "$BASE"
WT="$HOME/metroflow_q16_v155_20261227"
test ! -e "$WT"
git worktree add -b "$PATCH" "$WT" "$PLAN_COMMIT"
cd "$WT"
test "$(git branch --show-current)" = "$PATCH"
cat AGENTS.md docs/qim/PLAN.json docs/qim/RESEARCH_SSOT_KO.md
```

## 계속 실행

[README](README.md)의 Rust 명령을 실행하고 `check status`와 마지막 유효 근거를 대조하라. 새 실행에서는 B00부터 시작한다. [DAG](DAG.tsv)와 [노드별 계획](NODES_KO.md)을 따라 준비된 노드를 모두 진행한다. 이론 R01–R10을 먼저 마치고 C01–C10을 수행한다. 의존하지 않는 실험의 원자료를 분리하고 장부 기록은 직렬화한다.

- B00–B03에서 태그·원본·과거 게이트·백업을 보존하고 실제 결함을 재현한다. A01 보조 입력, A02 미확정 경로 상태, A03 HTML, A04 공간 원본, A05 캐시·CSV, A06 그래프 panic, A07 차량군·셀·교착 원장, A08 연구 계측을 모두 포함한다.
- J01은 두 격자의 전체 12간선 직전·직후 상태와 미성숙 반환 파동을 복원한다. 사전 고정한 합법 개입 영역에서 최소 충분 원인과 실제 최소 예방을 각각 증명한다. 누락된 분기·미해결 하한·관측 부족은 승인할 수 없다. 기존 전체 정책 효과로 대체하지 않는다.
- 모든 입력 준비·시뮬레이션·스케줄링·계측·집계·검증·승인 판정은 Rust에서 한다. Python은 프런트엔드 표시와 그 시험 전용이다. shell은 빌드·파일 전달·Git 명령에 쓴다. 과거 Python 계산의 자동 호출이나 우회 실행을 금지한다.
- 검증된 동일 결과를 유지하는 범위에서만 병렬화·벡터화·메모리 개선을 채택한다. 계산량, 시간, 메모리, 결정성, 오차를 같이 보고한다. 물리·수요·법·종료시각·허용오차를 완화하지 않는다. C09에서 설치될 바이트를 먼저 고정하고 실제 세 도시, 혼용차로, 재개와 96장 검증을 수행한다.
- [장부 규약](EVIDENCE_KO.md)에 따라 실패를 보존하고 최초 원인 노드를 수정한다. `check impact ID`로 자손을 무효화한 뒤 직접 자료 의존성까지 추적해 재실행한다. V02에서 독립 반례와 실제 패키지를 다시 점검한다. 루프 중 새 결함은 재현·수정·검증 항목으로 추가한다. 근거 없는 승인과 새 정보 없는 같은 작업 반복을 금지한다.

## 게시·완료

각 노드와 재시도마다 실제 검증한 경로만 선별해 커밋한다. 아래는 커밋 이후의 게시 확인이다. V03까지는 PATCH, 병합 후 P01–P03의 게시 증거는 병합 SHA에서 분기한 POST를 사용한다.

```bash
BR=$(git branch --show-current)
test "$BR" = "$PATCH" || test "$BR" = "$POST" || exit 1
git push origin "HEAD:refs/heads/$BR"
test "$(git rev-parse HEAD)" = "$(git ls-remote origin "refs/heads/$BR" | cut -f1)"
```

매 단계 새 복구본의 무결성과 격리 복원·원격 확인을 마친 뒤 이번 작업 소유의 완전 중복본만 정리한다. 원본 입력·고유 증거·이전 버전 복귀 수단을 보존한다. 모든 권한과 보호 절차가 충족되면 [발행 계획](RELEASE_KO.md)에 따라 P01 실제 PR·병합·필수 CI, P02 v1.5.5 주석 태그·정식 발행, P03 원격 설치·복원까지 진행한다. 이미 승인된 범위를 재질문하지 않는다. 권한·외부 필수 결정·증명 한계가 실제 막으면 독립 가능한 작업을 마치고 차단 사실, 영향, 복구에 필요한 최소 조건을 보고한다. 태그 이동·공개 자산 덮어쓰기·보호 우회는 금지한다.

완료는 30/30, 미해결 필수 결함 0, 두 격자 증명, 활성 V03과 실제 발행 및 최종 게시 SHA를 담은 복구본·외부 ACK까지 확인한 경우다. 최종 한국어 보고에 이슈별 전후 증거, 원인과 예방 개입의 범위, 도시·서비스·성능 수치, 빌드와 설치 해시 및 PR·CI·태그·배포·복구 근거를 제시한다.
