# R03 2 REOPEN

R10 독립 이론 반증 검토에서 B1/B5/m1 결함 발견: conservation.md가 totals.len() >= 2로 기재해 D06_N03 및 엔진 실제 totals: [f64; 7]과 모순되었고, units.md가 diamond9 특수(car만 증대/bus=2) 배율 규칙을 엔진 전체로 과일반화함(실제는 freight 복제, int_out 승객 증대, storage/capacity 증대, realization은 replica=1 강제). Q17.lean에 r03_empty_road_cycle_precedes_dup를 추가했고 attempt 1은 보존한 채 R03/3에서 교정한다.
