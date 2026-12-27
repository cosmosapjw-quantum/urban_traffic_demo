# R04 입력 동치와 캐시 재사용의 충분조건

- **정의 (입력 완전성)**: 실행 사양 `spec`으로부터 파생되는 모든 보조 입력 파일 집합을 $I(\text{spec})$로 정의한다(예: `mm=<path>`). 확인서 작성자와 검증자가 각자 별도 목록을 넘길 때 발생하는 차이를 차단하기 위해, **검증기가 `spec`을 직접 파싱해 $I(\text{spec})$ 전부가 `inputs`에 길이·SHA-256으로 결속됐음을 요구**한다.
- **정리 R04.1 (결정적 재사용 충분조건)**: 고정 스냅숏, 결정적 실행기 `exe`, 관측 요청 `obs`, 출력 계약 `out`에 대해 아래 4항이 모두 참일 때만 재사용이 정당하다:
  1. $I(\text{req}) \cup I(\text{spec}) \subseteq \text{inputs}$이며 읽기 시점 파일 디스크립터에서 해시한 바이트가 검증 해시와 동일(TOCTOU 방지).
  2. 원시 JSON 바이트 수준에서 최상위·중첩·순서 변경·`\uXXXX` 이스케이프 동치 중복 키 `0`건.
  3. 요청으로부터 독립 도출한 필수 산출물 집합 $R(\text{req})$가 `index.json` 및 디렉터리 실파일 집합과 정확히 일치.
  4. `trip_table.csv` 같은 부가 산출물은 **별도 신뢰 원본**(`manifest.json` + `mm.json` → `id,mode,leg,orig_tag,first_cell,last_cell,release,orig_mask,orig_free_s` 및 행 수 `trips_created`)과 `day.json` 실현 집계(`offered/exited/completed`)를 교차검산.
- **최소 반례 (자체 봉인 위조)**: `index.json`과 `trip_table.csv`를 동시에 1줄 헤더로 절단하고 `bytes`·`sha256`을 재계산하면, 자체 목록 해시 검사만으로는 절대 차단되지 않는다(`A05`). 따라서 외부 원본(`manifest`/`mm`/`day.json`)에서 독립 도출한 행 집합·정적 열·집계 검산이 필수다.
- **소급 8건 처리 규칙**: `B02`에서 식별된 `product_integration` `mm` 미결속 확인서 8건은 과거 원본을 덮어쓰지 않고 개별 추적(`prior_8.tsv`)하며, 독립 해시로 완전히 연결되지 않는 항목은 `C09`에서 새 확인서로 재실행한다.
- **복잡도**: 중복 키 파서 $O(|\text{JSON}|)$, `trip_table.csv` 검증 $O(|\text{trips}| + |\text{manifest}|)$.
- **구현 대응·유효 범위**: `crates/metroflow-control/src/{lib.rs,qim_exec_replay.rs}` 및 모든 드라이버(`metroflow-q10-product-integration.rs` 등).
