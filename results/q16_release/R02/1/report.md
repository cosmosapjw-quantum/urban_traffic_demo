# R02 1 PASS

- `Finite`/`UnboundedUpper`/`Unreachable`/`ArithFailure` 서로소 와이어 상태 공간(`metroflow.trip_restart.v3`)과 왕복 항등성을 증명하고, 모호한 구판 `null` 및 모순 상태 거부 규칙을 확정했다.
- Lean 4: `r02_wire_tag_separates_unbounded_from_finite`, `r02_roundtrip_id` (`0 sorry`). 구현 대응: `q10_tdsp.rs`.

Q16-PARENTS R01@1@8c2944bf907f204dc995d1254e68e7a44502626248a6e2fbb5cfa6ebc9cdfb31
Q16-AUDIT 64f2d3effa33eb3b4a144b7140fb2afd59ef04be618e235f60104708743209bb
