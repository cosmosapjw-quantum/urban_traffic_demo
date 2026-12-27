# MetroFlow Q16 · v1.5.5 연구 및 출시 계획

2026-12-27 KST. [v1.5.4 태그](https://github.com/cosmosapjw-quantum/urban_traffic_demo/releases/tag/v1.5.4)와 같은 main에서 분기한 계획이다. **시작 상태는 미실행 0/30, 첫 노드는 B00이다.** 이 디렉터리에는 새 제품이나 발행 승인이 없다. 실행 중에는 현재 체크아웃의 장부로 상태를 읽는다.

- [로컬 인계문](HANDOFF_KO.md) · [기계 판독 DAG](DAG.tsv) · [30개 노드별 질문·방법·산출물·통과 조건](NODES_KO.md)
- [이슈별 필수 경로](ISSUES.tsv) · [반례 및 정상 대조](REGRESSION_KO.md) · [재현 자료](fixtures/README_KO.md) · [교착 증명](CAUSAL_KO.md)
- [시도·해시·재개 규약](EVIDENCE_KO.md) · [실제 도시·성능·배포·복원](RELEASE_KO.md)

과학적 정본은 [PLAN.json](../PLAN.json)과 [QIM-KW 연구 규약](../RESEARCH_SSOT_KO.md)이다. Q16은 이 범위에서 [Q15](../q15_release_20261221/README.md)의 미해결 사항을 검증한다. 과거 모델의 실패나 승인 범위를 바꾸지 않는다. 실험은 Rust에서 준비·실행·검증하고 Python은 프런트엔드만 맡는다.

## 감사 항목과 판정

|의무|근거가 필요한 질문|재현 → 이론 → 수정|
|---|---|---|
|A01|같은 이름·길이의 mm 파일을 바꿔도 과거 결과가 적중하는가|B02 → R04 → C04|
|A02|미확정 상한의 경로 탐색을 파일에서 제대로 재개하는가|B01 → R02 → C02|
|A03|요청한 화면이 없는데 직접 CLI가 성공하는가|B02 → R05 → C05|
|A04|상충하는 원본 중복과 접기 전 셀 보존·정수 위반을 잡는가|B02 → R05 → C05|
|A05|중복 키와 인덱스까지 함께 바꾼 불완전 이동표를 거부하는가|B02 → R04 → C04|
|A06|잘못된 그래프를 공개 API가 panic 없이 거부하는가|B01 → R01 → C01|
|A07|차량군·원자 재고·교착 미상을 독립 판정하는가|B02 → R03 → C03|
|A08|표본 채택·폐기와 성능 판정을 Rust만으로 재현하는가|B02 → R06 → C06|
|J01|두 격자에서 어떤 결정들이 함께 봉쇄를 보장하며 무엇을 최소한 바꾸면 실제 예방되는가|B03 → R07–R09 → C07–C08|

각 경로는 R10에서 가정과 반례를 동결한다. C09부터 P03까지는 아홉 의무가 모두 필요하다. 두 그림의 R10은 같은 노드다. 수정과 재검증은 장부에서 새 시도로 처리해 의존 그래프에 순환을 만들지 않는다.

```mermaid
flowchart TD
  B00 --> B01 & B02 & B03
  B01 --> R01 --> R02
  B02 --> R03 & R06
  R03 --> R04 & R05
  R04 --> R05
  B03 & R03 --> R07
  R07 --> R08
  R08 & R06 --> R09
  R02 & R04 & R05 & R06 & R09 --> R10
```

```mermaid
flowchart TD
  R10 --> C01 & C03 & C06
  C01 --> C02
  C03 --> C04 --> C05
  C03 & C04 & C06 --> C07 --> C08
  C02 & C05 & C06 & C08 --> C09
  C09 --> C10 --> V01 --> V02 --> V03
  V03 --> P01 --> P02 --> P03
```

## 계획 자체를 검증하는 법

Linux 저장소 루트에서 Bash로 실행한다. 아래 Rust 도구는 외부 크레이트가 필요 없다. check.rs의 파일 대조에 sha256sum을 쓴다. 계획 변경 후에는 반드시 다시 컴파일한다.

```bash
set -euo pipefail
D=docs/qim/q16_release_20261227
T=$(mktemp -d)
for tool in check small_domain; do
  rustc --edition=2021 -D warnings "$D/$tool.rs" -o "$T/$tool"
  rustc --edition=2021 -D warnings --test "$D/$tool.rs" -o "$T/$tool-tests"
  "$T/$tool-tests"
done
"$T/check" check
"$T/check" status
"$T/check" required C04
"$T/check" impact C04
"$T/check" parents B00
"$T/small_domain" 3 "$D/fixtures/example.tsv"
```

계획 검사의 정상값은 nodes=30, issues=9다. 새 실행의 ready는 B00, C04 필수 항목은 A01 A05 NODE다. 마지막 예제는 비단조 합성 표다. 봉쇄 조건을 깨는 최소 마스크 [1], 실제 예방 [6], 조건부 최소 충분 원인 [3,5]를 구별해야 한다. 이 예제는 교통 모형의 결론에 쓰지 않는다.

## 기준점

|객체|식별자|
|---|---|
|v1.5.4와 일치하는 부모 커밋|0486d21fcf94148e279e7f0398934113624830c7|
|부모 트리|0b53bb3267e6c62f1f44d822876157fef2711e4a|
|[Q15 게시 근거](https://github.com/cosmosapjw-quantum/urban_traffic_demo/tree/7f12728c67dceff70a9e02f5eb1fd4a1dcfd9d2d/results/q15_release) 전용 커밋|7f12728c67dceff70a9e02f5eb1fd4a1dcfd9d2d|
|Q15 게시 장부 SHA-256|5c43a834331972383cce330b3ef500947b3914664a65add0ffe010f9a8308e11|
|기준 QIM PLAN SHA-256|a2e37db2cba753c408517027639b0e2511ea6691a5ee5b67d8681928f3cf685c|
|Q15 C05/2 전이 기록 SHA-256|f4a7d72dadd099d925f391e90740bb31fd48c3c9b4eaf5fa43bcffe042f4b370|

종료 기준은 유효한 30개 노드, 변경 후 독립 감사, 실제 병합·CI, 정식 발행, 원격 재설치 검증과 게시 커밋을 포함한 복구 확인서다. 권한·과학적 근거·예산이 막힌 상태는 해당 원인과 남은 작업을 명시한다.
