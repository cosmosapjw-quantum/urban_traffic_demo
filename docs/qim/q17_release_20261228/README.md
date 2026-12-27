# MetroFlow Q17 · v1.5.6 연구 및 발행 계획

2026-12-28 KST. [기준 커밋](https://github.com/cosmosapjw-quantum/urban_traffic_demo/commit/c5c0d05700439e42a7357c37483432f77e813c29)에서 분기했다. **계획 등록 시점은 0/30, 첫 실행은 B00이다.** v1.5.5 공개와 그 표에 대한 독립 검산은 확인했다. v1.5.6의 구현·과학 검증·발행을 지금 승인하는 문서는 아니다.

[인계문](HANDOFF_KO.md) · [30개 노드 계획](NODES_KO.md) · [DAG](DAG.tsv) · [과제별 경로](ISSUES.tsv) · [장부](EVIDENCE_KO.md) · [배포와 복구](RELEASE_KO.md) · [연동](FOUNDRY_KO.md) · [문헌](LITERATURE_KO.md)

## 해결하려는 문제

[Q16의 공식 장부](https://github.com/cosmosapjw-quantum/urban_traffic_demo/tree/3d895b500c0ee739732936fe2c372d1e5de26567/results/q16_release)와 12월 28일 독립 감사가 출발점이다. 현행 [PLAN](../PLAN.json)과 [연구 정본](../RESEARCH_SSOT_KO.md)의 물리·수요·오차·시간·메모리 기준을 유지한다. 과거 승인·실패를 수정하지 않는다. 제품과 연구용 계산은 Rust, Python은 프런트엔드 전용이다.

| 과제 | 실제 반례 또는 증명 의무 | 주 수정 |
|---|---|---|
| D01 | 복원본 V02의 36개 PASS를 전부 FAIL로 바꿔도 승인됨 | R01·C01·V03 |
| D02 | 잘못된 차량, 모순된 발동·판정과 빈 추적 등 7종이 두 격자에서 승인됨 | R02·C02·V02 |
| D03 | 26702가 진입 불가능한 시점에 이미 보류됨 | R07–08·C07 |
| D04 | 공간·원본 동시 해시 치환, 빈 시간표를 재사용함 | R05·C05 |
| D05 | 재봉인한 음수 진입 시각과 다른 여정 구간을 그대로 반출함 | R04·C04 |
| D06 | 무차량 순환·중간 원장·배율 불일치를 통과시킴 | R03·C03 |
| D07 | 빈 관측열·잘못된 실행기에서도 동치, 실험군 누락에도 정상 종료 | R06·C06 |
| D08 | M32·M33에서 의도한 오류보다 먼저 시간 오류 발생. M26–30의 거절 사유 미확정 | R01·C01·V02 |
| J01 | 합법 개입에 대한 포함 극소 충분 원인과 모든 동률 최소 예방 개입을 증명 | R07–09·C07–09·V02 |

[89개 계약](CASES.tsv)은 정상 17·거부 72개다. [회귀 규약](REGRESSION_KO.md)에서 실제 실행군·검증 단계·기대 사유를 확정한다. 89개는 계획된 기본 ID의 수다. 새 제품 시험의 합격 건수가 아니다.

## 실행 흐름

아래 그림은 주요 합류 관계를 요약한다. 정확한 선행 목록은 DAG.tsv의 deps다. 수정 루프는 새 시도를 만들어 처리하므로 DAG에 역방향 간선을 추가하지 않는다.

```mermaid
flowchart TD
  B00 --> B01
  B00 --> B02
  B00 --> B03
  B01 --> R01 --> R02
  B03 --> R02
  B02 --> R03 --> R04 --> R05
  B02 --> R06
  B03 --> R07
  R03 --> R07 --> R08 --> R09
  R02 --> R09
  R06 --> R09
  R05 --> R10
  R09 --> R10
  R10 --> C01 --> C02
  R10 --> C03 --> C04 --> C05
  R10 --> C06
  C02 --> C07
  C04 --> C07
  C06 --> C07 --> C08
  C05 --> C09
  C08 --> C09
  C09 --> C10 --> V01 --> V02 --> V03
  V03 --> P01 --> P02 --> P03
```

## 계획 검산과 실제 실행의 구분

저장소 루트에서 아래 명령을 실행한다. [verify.sh](verify.sh)는 로컬 설치 Rust와 Q16 표만 사용한다. 현재 상태는 체크아웃별로 다르다. 첫 시도는 B00이다.

```bash
set -euo pipefail
D=docs/qim/q17_release_20261228
bash "$D/verify.sh"
tools_dir=$(mktemp -d)
Q="$tools_dir/check"
rustc --edition=2021 "$D/check.rs" -o "$Q"
"$Q" check
"$Q" status
"$Q" required C08
"$Q" impact R08
"$Q" parents B00
```

- [check.rs](check.rs)는 계획, 사례 수, 노드 의존성과 장부의 활성 지문을 확인한다. `status`의 ready는 선행 조건만 뜻한다. `rein`은 REIN의 비저장 장부 입력을 만든다. 도구를 통과해도 제품 발행은 별도다.
- [foundry.rs](foundry.rs)는 cosmo_lab의 국소 대조 두 종류를 Rust로 독립 재현한다. [minima.rs](minima.rs)는 [완전한 표](MINIMA_KO.md)만 검증한다. [교착 증명](CAUSAL_KO.md)에서 사건·개입·인과 범위를 별도로 검증한다. 과거 표에서 충분 규칙의 포함 극소 해 32·130, 최소 예방 34·160이 나와야 한다. 새 합법 개입 실험의 결론은 열려 있다.
- [계획 검증 기록](PREFLIGHT_KO.md)과 각 시도의 실제 근거는 분리한다. [연동 절차](FOUNDRY_KO.md)는 cosmo-wiki·cosmo_lab·REIN의 외부 메타데이터를 읽고 연구 가설과 반례에 연결한다.
