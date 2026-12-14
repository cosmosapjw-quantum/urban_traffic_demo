# 로컬 코딩 에이전트에게 전달할 실행 지시문

MetroFlow의 검증된 프로덕션 릴리스까지 아래 계획을 연속 실행하라. 한 노드 완료, 계획 제출, 테스트 하나 성공, 메타데이터 APPROVED, 후보 빌드, push 중 어느 것도 작업 종료 조건이 아니다. **원격에서 다시 받은 배포본의 P02 검증**이 목표다. 실제 결함을 고치고 검증한 뒤 명시된 권한 안에서 발행까지 진행한다. 시작할 때 설명만 반환하지 말고 다음 명령부터 실행하라.

## 기준선과 첫 실행

기본 작업 위치는 Linux의 `$HOME/metroflow_city_morphology_20261207`, 원격은 `cosmosapjw-quantum/urban_traffic_demo`, 연구 브랜치는 `research/city-generator-v2-20261207`이다. 저장소가 다르면 올바른 기존 clone을 찾는다. 사용자의 미커밋 작업을 덮어쓰지 않는다.

```bash
cd "$HOME/metroflow_city_morphology_20261207" || exit 1
git status --short --branch
git worktree list
git log -3 --format='%H %s'
git ls-remote --symref origin HEAD refs/heads/main refs/heads/research/city-generator-v2-20261207 'refs/tags/v1.5*'
df -h .
```

연구 브랜치와 원격을 비교한다. 뒤처진 깨끗한 연구 브랜치는 fetch 후 fast-forward만 한다. 다른 작업이 있으면 별도 worktree에서 진행한다. 분기한 이력의 원인을 확인하고 기존 커밋을 보존한다. 아래 경로는 저장소 루트 기준이다.

```bash
set -eu
D=docs/qim/q10_release_recovery_20261214
git merge-base --is-ancestor 46287c815894a3511b5bf8897d40b0e3c6b4f822 HEAD
cat AGENTS.md docs/qim/PLAN.json docs/qim/RESEARCH_SSOT_KO.md
cat docs/research/Q09_PRODUCTION_PROMOTION_PLAN_KO.md "$D/README.md" "$D/DAG.tsv"
T=$(mktemp -d)
rustc --edition=2021 -D warnings --test "$D/check.rs" -o "$T/check"
"$T/check"
rustc --edition=2021 -D warnings "$D/check.rs" -o "$T/graph"
"$T/graph"
"$T/graph" C02
```

마지막 명령은 C02가 바뀌었을 때 무효화할 노드의 예시다. 이 검사기는 구조만 검사하므로 첫 노드는 항상 B00으로 인쇄한다. **실제 재개 지점은 영수증과 실행 증거로 정한다.** 현재 PLAN이 v1.5.0이고 next가 비어 있어도 아래 후속 교정 연구는 진행한다. 과거의 보호 계약과 실험 기록은 변경하지 않는다.

## 실행 규칙

1. [상세 계획](README.md)의 B00에서 백업 복원과 디스크 여유를 먼저 확인한다. B01에서 다음 고정 재현기를 실행한다. 이 스크립트는 기존 구현의 결함을 재현한다. 현재 후보 검증에는 C01–C06에서 만든 신규 Rust 시험도 필요하다.

   ```bash
   bash "$D/reproduce_q09.sh" "$HOME/metroflow_city_morphology_raw_20261207/q09_prod.3k0VVuDW"
   ```

2. 최초 실행은 B00·B01 → R01–R10 전부 → C01–C10 전부 → V01–V03 → P01·P02 순서다. [DAG.tsv](DAG.tsv)의 선행 조건에 따라 독립 작업만 병행한다. 중단 후에는 마지막 검증 상태에서 재개한다. 실패한 노드를 완료로 넘기지 말고 최초 실패를 보존하고 원인 수정과 회귀시험을 반복한다. 재실행할 때 동일 실패가 이미 수정됐으면 최신 자료로 확인하고 다음 작업으로 넘어간다.
3. 경로에 대해서 셀 2750 도착 순서 역전, 통행 13, 네 조건의 기존 평균과 다른 합법 경로를 반드시 재현한다. 비FIFO에서 단일 도착 라벨로 최적성을 주장하지 않는다. 정확한 최적해와 계산 도중의 경계, 정책 비교, 실제 완주를 구분한다. 거짓 Exact, 반올림 한계 위반, 재봉인된 920초 사례, 잘못된 신뢰구간 표기를 회귀시험에 포함한다.
4. 모든 수치·과학 연산, 경로 검색, 자료 준비·검증과 계측은 Rust이다. Python은 프런트엔드만 맡는다. Lean은 증명에 사용한다. Rayon·SIMD·경량화 전후의 실제 성능과 상태 동등성을 비교한다. 수요, 해상도, 정확성 요구, 실패 분모, 자원 한도를 통과 목적으로 바꾸지 않는다.
5. 각 노드의 명제·코드·실측값·부정 시험·실패 시드를 해당 영수증에 남긴다. 관련 파일만 stage하고 `git diff --cached --check`와 변경 내용을 검토한 뒤 의미 있는 노드별 커밋을 만든다. 연구 ref를 다시 확인하고 `git push origin HEAD:refs/heads/research/city-generator-v2-20261207` 후 원격 SHA가 일치하는지 확인한다. 하나 끝날 때마다 다음 실행 가능한 노드로 바로 이동한다. 결과가 중복되는 대형 번들은 올리지 않는다.
6. V01 검증에는 아래 명령을 포함한다. 고정 시험은 교체된 계약과 구분해 원래 기준에서도 실행한다. 이 목록은 전체 배포 시험의 일부다. 새 후보의 Rust 검사기·원시 실험·배포 패키지 시험도 실제로 실행한다.

   ```bash
   cargo test --locked -p metroflow-control --test q08_convergence_dag --test q09_physics_route_service --test q09_plan_v1_5_gate --test q09_production_dag
   cargo test --locked -p metroflow-rust --test q09_lean_and_property_v2 --test q09_morphology_prod_invariants
   (cd formal/metroflow_qim_theorems && lake build && lake env leanchecker MetroflowQim.Theorems && lake env lean MetroflowQim/CheckAxioms.lean)
   ```

7. V02에서 반례 중심의 독립 감사를 수행한다. 결함이 있으면 원인과 수정 SHA를 기록하고 `"$T/graph" <원인ID>`로 영향 범위를 확인하여 선행부터 재실행한다. 원자료·공용 코드가 변하면 추가 소비자도 검증한다. 기존 5회 감사 한도와 실패 기록을 지킨다. 모든 필수 판정이 실증되고 미해결 A·B 결함이 모두 0일 때만 후보를 확정한다.
8. 기존 v1.5.0 태그를 이동하거나 삭제하지 않는다. 기존 사용자 승인과 지금 전달된 지시의 실제 범위를 확인한다. 승인된 범위는 재확인 없이 P01과 P02까지 진행한다. 별도 버전·main 발행 권한이 실제로 부족하면 검증·복원·RC 게시까지 마치고 버전, 후보 SHA, 필요한 권한만 한 번에 제시한다. 무단 강제 push, 미검증 후보 배포, 기존 고유 백업 삭제는 금지한다.
9. 제품 설치와 필수 확인이 성공할 때까지 실행한다. 진행 가능한 일이 남아 있으면 단순 진행 보고로 종료하지 않는다. 실제 외부 차단 시 마지막 안전 상태, 오류, 확보한 근거, 재개 명령과 첫 미완료 노드를 남긴다. 세션이 바뀌어도 이 파일과 최신 영수증으로 계속한다.

최종 답변은 한국어로 작성하고 **RELEASED_VERIFIED / RC_READY_AWAITING_AUTHORIZATION / BLOCKED** 중 증거와 맞는 상태를 고른다. 원격 ref·SHA·릴리스 URL, 무결성 해시, 전후 수치, 통과 및 실패 내역, 남은 범위, 복원 가능성과 롤백 절차를 포함한다.
