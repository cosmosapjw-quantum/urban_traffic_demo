# R09 3 PASS

## 판정

- 질문과 범위: 셀 V, 회전 E, 활성 대기 간선 A, 확장 X, 프런티어 F, 스레드 p, 관측 링크 N에 따른 시간·메모리·결정성 경계와 직접 실행/캐시 적중/손상 복구/외부 출력 생성/락 경합의 비용 분리를 정리했다(`R09/2 REOPEN`으로 호스트 경로 리터럴 제거 완료).
- 핵심 결과: Tarjan SCC `O(V+A)`, 순차 프레임 감사 `O(96N)`/`O(N)`, 스레드당 scratch `24V + 32F B`, `p=1 == p=8` 결정성, 도시 실행 `wall <= 7200 s`/`RSS,AS <= 8 GiB`, 성능 슬롯 `wall < 600 s`/`RSS < 4 GiB`/`idle >= 0.75`.
- 한계: 비FIFO `SimpleCell` 최악 지수 가능성은 예산 기반 `Unresolved*` 반환으로 격리. 다음 준비 노드: `R10`.

## 재현

- 산출물: `results/q15_release/R09/3/cost.md` (SHA-256 `930f3b14dc3a0f457934805ddf10b182786aa135f2a382d5f83ff8f6fd388231`)
- 구현 대응: `C10`(`profile.json`, `ABBAAB+6P`)

## 의존성과 보존

|부모 ID|활성 시도|부모 report.md SHA-256|사용한 출력과 SHA-256|
|---|---|---|---|
|R03|1|3b39bafe3e560af5b6ba31226526ac42c603c784c3d33dc7c19cfa97672fa00c|certification.md 8cc73cb35b7b332c49cb0fbffcb69ec3317aca31edbc2f0f81a4dc67730b6076|
|R06|1|c0bb33626a470800a812ae9b9664c76addd7e9d1307dceee67fb92c0f5eed6f0|policy.md a21ace69570abe9c4d0dd00eb9079a8fda8dbf79814e5ed9696a1310aff63976|
|R07|1|04a2cd9f2f114555c9a4321712ed2a2f2522f946dd112815c1207b71a04f4448|projection.md 8ce35294f7d875d7f78f035f34a79b086538a54c7c63c6a99d458669d86fa546|
|R08|1|d7d2ac1671fb3df7bf192fd6ac82f9fb48d3dca4874859421cf414f9f4744c53|integrity.md 167f28b57af0532ddc4f85951764a252ab591a014750fb68a78061cb2b7a5f9a|
