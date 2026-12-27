# 문헌 조사에서 검증 규칙으로

2026-12-28 KST 계획 시점의 조사다. 개별 원전은 해당 출판사·학회·기관의 서지와 공개 초록 또는 제공된 원문을 확인한 범위에서만 썼다. MetroFlow의 정리, 수치와 개입 정의는 별도의 검증 대상이다.

## 로컬 조사 기록

cosmo-wiki의 문서 576개, 색인 지문 `c1f406bda0ff`를 확인했다. [60개 검색 기록](WIKI_COUNTS.tsv)은 [노드별 두 질의](QUERIES.tsv)의 BM25 반환 행 수(k=8)다. 여러 단어에 대한 검색 결과에는 한 단어만 관련된 타 분야 자료도 들어온다. 동일 검색어의 반복과 8개 상한을 포함한 값이다. 관련 논문의 개수로 해석하지 않는다.

- MetroFlow, traffic gridlock, Daganzo, Tampere, spillback gridlock에 대한 직접 적중이 없었다. cosmo_lab 문헌 선반의 traffic, gridlock, deadlock, Daganzo에서도 직접 자료를 얻지 못했다.
- counterfactual 검색의 Wager 인과추론 자료 카드는 잠재결과와 개입의 구별을 검토할 후보다. 다른 과제의 집합론 카드도 포함관계의 용어 정리 후보에 그친다. 카드의 T2·T3 등급이나 키워드 일치만으로 정리를 인용하지 않는다. 비공개 노트의 본문은 저장소에 싣지 않는다.
- 로컬 검색 공백은 아래 일차 자료와 원문 추적 과제로 보완했다. 원전의 가정과 현 코드가 다르면 코드에 맞는 정리를 직접 도출한다. [FOUNDRY_KO](FOUNDRY_KO.md)의 조회를 실행 시점에 갱신한다.

## 읽어야 할 명제와 반례

| 노드 | 출처와 관련 명제 | 반증·적용 한계 |
|---|---|---|
| R03·R07 | C. F. Daganzo, [The Cell Transmission Model, Part II: Network Traffic](https://its.berkeley.edu/publications/cell-transmission-model-part-ii-network-traffic). 운동파에 정합적인 거시적 네트워크 유량과 연결부의 제약을 검토한다. | 거시적 보존만으로 이산 차체·진입 예약·서비스 부채·반환 지연이 결정되지 않는다. B 상한을 실제 도로 갱신으로 증명한다. |
| R07·R08·C07 | C. M. J. Tampere 외, [A generic class of first order node models](https://www.sciencedirect.com/science/article/pii/S0191261510000846). 공급 제약을 배분하는 경합 규칙 자체가 교차로 모형을 구성한다. | 같은 저장 공간에서도 우선권에 따라 승자가 달라지는 작은 합류를 만든다. 공간 충분과 최초 합법 승인, 경합 전 제외와 승인 직전 보류를 분리한다. |
| B03·R07 | [단일 격자 도로망의 교착 억제 연구](https://www.jstage.jst.go.jp/article/jscejipm/74/3/74_165/_article/-char/en). 고리의 대기행렬과 처리량 회복을 비교한다. | 출구가 열린 고리와 고정 회전 고리에서 같은 결론을 요구하지 않는다. 네트워크 용량 회복과 특정 12셀의 탈출 불능을 별도 관측한다. |
| R08·R09 | J. Y. Halpern, [A Modification of the Halpern-Pearl Definition of Causality](https://ijcai.org/proceedings/2015/427). 인과 정의에 따라 허용하는 반사실과 결론이 달라진다. | Q17의 원인은 고정된 규칙과 개입족에 대한 조건부 충분성이다. 구조적 인과모형의 실제 원인과 같다고 부르려면 변수·방정식·우발 조건과 동치 증명이 필요하다. |
| R09·C08 | K. Murakami·T. Uno, [Efficient Algorithms for Dualizing Large-Scale Hypergraphs](https://epubs.siam.org/doi/abs/10.1137/1.9781611972931.1). 모든 변과 만나는 포함 극소 집합의 열거를 검토한다. | 깨기 F와 장기 예방 E를 교환하지 않는다. 과거 130을 누락한 목록을 거절하고 작은 표 전수 정의로 구현을 비교한다. |
| R09·V02 | R. Reiter, [A theory of diagnosis from first principles](https://www.sciencedirect.com/science/article/abs/pii/0004370287900622). 관측과 모형이 충돌할 때 대안 설명을 분리하고 추가 관측으로 구별하는 방법을 검토한다. | 모형 진단과 실제 교통 인과를 혼동하지 않는다. 경합 순서·공간·발동 시점 중 최초 차이를 실험한다. |
| R01·C01·V03 | S. Torres-Arias 외, [in-toto](https://www.usenix.org/conference/usenixsecurity19/presentation/torres-arias). 생성부터 배포까지 단계별 입력과 결과의 연결을 검토한다. | 지문 일치만으로 시험의 의미를 알 수 없다. 외부 기준과 내부 재봉인, 실제 전행 FAIL을 각각 구별한다. |
| R01·R02·V02 | E. T. Barr 외, [The Oracle Problem in Software Testing](https://discovery.ucl.ac.uk/id/eprint/1471263/). 명세·계약·변형 관계를 이용한 시험 판정 방법을 검토한다. | 먼저 발생한 시간 오류와 목표한 원장 오류를 분리한다. 정상 대조·오류 필드·검사 단계·반출 부작용을 함께 검증한다. |

## 채택 규칙

노드마다 지지 후보와 가장 강한 반례 후보를 함께 탐색한다. 원문 판본·쪽/절·식·조건·측정 단위·증거 등급·코드 경로·실험 변화·결과를 연결한다. 검색 결과가 없거나 접근할 수 없는 원전은 미확정으로 남긴다. 같은 논문의 다른 저장처를 독립 근거로 중복 합산하지 않는다. 원문에서 얻은 조건이 반례나 통과 기준을 바꾸면 영향을 받는 노드와 소비자를 재개방하고 근거를 설명한다. 관측 후 기대 코드를 맞추는 식의 변경은 허용하지 않는다.
