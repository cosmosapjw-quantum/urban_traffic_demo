# C03 1 PASS

- `qim_exec_replay.rs::validate_day_receipt`에 `vehicles.modes == ["car","freight","bus"]`, 양의 정수 `replica_scale`, `road_ledger_by_class` 일치, 전 관측 시각 셀 단위 `u64` 정수·`entered - exited == mass`·단조 증가, 말단 `sum(mass)==on_road` / `sum(pending)==pending_entry`, 전체 스키마 `stuck_census` 검증(빈 `{}` 및 모순 거부)을 구현했다.
- `q15_c03_restart_ledger` 4/4(스텁 JSON에 필수 필드 추가, 기존 단언 보존 + `upper != replay_cost` 거부 추가), `q16_c03_vehicle_ledger` 2/2 디버그·릴리스 통과.
- 실자료 `diamond9` 7,200초(1.91 ms), `Q09 closure0` 120초 무수요·26,400초 활성(`3507 = 1671 + 109 + 1663 + 64`, 25,200초 재개 해시 일치) 통과, 직접 CLI 및 재봉인 캐시 변이 8/8 `rc=2` 거부.
- 선행 커밋: `b5c42d5a34dad995ae4e6ee50a597814e9a9bf57`, `qim_exec_replay.rs` diff SHA-256: `0d84c6916474d09d3a0e43fe200ea288808ef47ce49f063c3be22ba67790d362`.

Q16-PARENTS R10@1@782f46e7460ad7cd1f7a6fda830be245a513ddf86506ba222517fce9d0d3566f
Q16-AUDIT 35f340c0452c43dfeac08715fafefa7ae3b459ecc57ce523b8e4e3a4bb73e654
