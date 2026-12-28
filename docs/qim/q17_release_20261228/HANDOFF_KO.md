# Q17 실행 인계문 · B00에서 v1.5.6 공개 검증까지

이 계획을 실행하라. A01–A08은 Q16 과거 과제다. 이번에는 D01–D08과 J01이 모두 대상이다. 과거 30/30, 사이트의 같은 이름 노드나 단순 대조를 Q17 진도로 옮기지 마라. B00부터 연속 수행하되 유효한 기존 실행이 있으면 실제 진척을 검증하고 다음 노드에서 이어가라. 한 노드나 계획·PR·태그에서 종료하지 마라.

## 출발점 확인

Linux 워크스테이션의 같은 origin을 갖는 실제 저장소를 사용한다. 이미 지정된 PLAN_PIN을 유지한다. 실행 전 기존 프로세스·작업 트리·변경 사항·백업과 실제 GitHub 발행을 조회한다. 다음 예시는 기존 Q16 작업 트리를 읽기 위한 시작점이다.

```bash
set -euo pipefail
cd "$HOME/metroflow_q16_v155_20261227"
BASE=c5c0d05700439e42a7357c37483432f77e813c29
PRIOR=3d895b500c0ee739732936fe2c372d1e5de26567
SOURCE=research/metroflow-q17-release-plan-20261228
PATCH=research/metroflow-q17-v156
POST=research/metroflow-q17-publication-evidence
D=docs/qim/q17_release_20261228
WT="$HOME/metroflow_q17_v156_20261228"
git remote get-url origin
git status --short --branch
git worktree list
git branch -avv --list '*q17*'
git research status
research-backup-root
git ls-remote origin refs/heads/main 'refs/heads/*q17*' 'refs/tags/v1.5.5*' 'refs/tags/v1.5.6*'
git fetch --no-tags origin refs/heads/main:refs/remotes/origin/main \
 "refs/heads/$SOURCE:refs/remotes/origin/$SOURCE" \
 refs/heads/research/metroflow-q16-publication-evidence:refs/remotes/origin/research/metroflow-q16-publication-evidence
PLAN_COMMIT=$(git rev-parse "origin/$SOURCE")
test "$PLAN_COMMIT" = "${PLAN_PIN:-$PLAN_COMMIT}"
test "$(git rev-parse "$PLAN_COMMIT^")" = "$BASE"
git merge-base --is-ancestor "$BASE" origin/main
git merge-base --is-ancestor "$PRIOR" origin/research/metroflow-q16-publication-evidence
git diff --exit-code "$BASE" "$PLAN_COMMIT" -- . ":(exclude)$D"
git show "$PLAN_COMMIT:$D/README.md"
git show "$PLAN_COMMIT:$D/HANDOFF_KO.md"
```

원격은 `cosmosapjw-quantum/urban_traffic_demo`다. 핀·권위가 달라지면 먼저 계보와 차이를 조사하라. 기존 PATCH 또는 POST가 있으면 실제 원격 브랜치를 fetch하고 기존 작업자와 중복되지 않게 재개한다. 태그가 이미 있으면 새로 만들지 않는다. 같은 버전·다른 내용은 충돌로 보류한다. **아래 분리는 최초 실행이고 PATCH·POST·작업 폴더·발행이 없고 main이 그대로일 때만** 적용한다.

```bash
test "$(git rev-parse origin/main)" = "$BASE"
test ! -e "$WT"
git worktree add -b "$PATCH" "$WT" "$PLAN_COMMIT"
cd "$WT"
git status --short --branch
```

main이 전진했으면 신규 작업 브랜치에 검토한 최신 main과 계획을 함께 포함하고 영향받은 근거를 재검증한다. 기존 Q16 게시 전용 브랜치를 병합하지 않는다. 원래 체크아웃을 전환하거나 reset·stash·force push하지 않는다.

## 실행 루프

1. 작업 루트에서 AGENTS.md, docs/qim/PLAN.json, docs/qim/RESEARCH_SSOT_KO.md와 계획 디렉터리의 Markdown·TSV 전부를 읽는다. `bash "$D/verify.sh"`와 README의 check를 실행한다. Q17 장부와 REIN 상태를 교차 확인한다.
2. B00–B03에서 복구본·실제 기준 입력·실패 재현을 동결한다. 이론 R01–R10의 정의·엄밀한 증명·반례·독립 심사와 사전 규약을 먼저 완결한다. 다음에 C01–C10으로 Rust 수정·계측·최적화와 실제 도시 검증을 수행한다. Python은 UI 전용이다. 외부 서비스는 메타데이터 인터페이스로 분리한다.
3. 노드별 `context.sh`, QUERIES.tsv와 FOUNDRY_KO.md에 따라 cosmo-wiki·원전, cosmo_lab p32 및 REIN을 실제로 이용한다. 문헌이 바꾼 가설과 반례, 기각 사유, 원시 출처를 적는다. 실제 독립 검토자에게 시험을 분리하고 후보·검증·승인을 구별한다. 서비스 자료만으로 노드를 통과시키지 않는다.
4. D01–D08의 89개 기본 계약, Q16 M01–M36 및 기존 회귀를 하위 조건마다 검사한다. V02의 전행 FAIL, 잘못된 오류 사유, 증거 교체·재봉인·누락을 모두 음성 대조로 시험한다. J01은 최초 합법 승자의 확정 직전 보류와 실제 상태 갱신을 분리한다. 양 격자 전체 표, 미발동과 배출, 모든 포함 극소·크기 최소 해 및 원소별 반례를 보존한다. 130을 강제하지 않는다.
5. 각 단계에서 정상 대조, 반증, 교정, 재시험을 순환한다. 과거 시도 수정 없이 장부에 새 사건을 추가한다. 실패 원인을 찾고 최초 원인 노드와 실제 소비자·자손을 철회한 뒤 다시 실행한다. 새로운 결함도 같은 범위의 추가 시험으로 등록한다. 변경 없이 같은 실패를 반복하지 않는다.
6. 노드마다 해당 경로만 검토·커밋한 뒤 다음 원격 대조를 수행한다. 미게시 커밋이 있으면 먼저 확인한다. 일반 push 후 별도 백업과 격리 복원까지 확인한다. 다른 프로젝트·진행 중 작업·고유 백업은 보존한다.

```bash
BR=$(git branch --show-current)
test "$BR" = "$PATCH" || test "$BR" = "$POST"
git push origin "HEAD:refs/heads/$BR"
test "$(git rev-parse HEAD)" = "$(git ls-remote origin "refs/heads/$BR" | cut -f1)"
```

## 발행과 중단 조건

V01 클린룸, V02 독립 감사, V03 근거 재구성과 복귀가 모두 성립한 동일 후보만 현행 보호 규칙과 권한 안에서 P01 실제 병합, P02 정식 발행, P03 원격 자산 설치·최종 복원으로 진행한다. 병합 뒤 POST에서 게시 근거를 쌓는다. 외부 필수 승인이나 증명 한계가 실제로 막으면 해당 출력만 보류하고 독립 경로를 모두 수행한다. 이미 승인된 범위를 다시 묻지 않는다. 강제 병합·태그 이동·자산 덮어쓰기·검증 생략은 금지한다.

완료는 30/30, 필수 미결 0, 실제 배포·복원과 최종 POST SHA를 포함한 외부 ACK까지다. 단계별 한국어 요약과 최종 보고에 실제 근거, 지문, 비용, 독립성, 문헌 기여, 인과 범위, 원격 주소와 아직 전송되지 않은 연동 상태를 구분한다.
