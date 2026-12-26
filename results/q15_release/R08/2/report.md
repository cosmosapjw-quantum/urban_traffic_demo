# R08 2 REOPEN

- 사유: `C03` 활성 수요 시험(`closure0`, `t = 26400 s`, `metroflow-qim-run` 릴리스)에서 도로 이탈(`v.exit`, `road_totals[1]`, `state_digests[-1].ledger[k][1]`)과 최종 도착 완료(`Ev::Arrive`, `vehicles.completed[k]`) 사이에 하차 후 보행(`post_exit_in_progress = 109`대) 시차가 존재함을 실측했다.
- 반례 수치: `offered = [3005, 0, 502]` (합 `3507`), `exited = [1291, 0, 489]` (합 `1780`), `completed = [1182, 0, 489]` (합 `1671`), `post_exit_in_progress = [109, 0, 0]` (합 `109`), `on_road = 1663`, `pending_entry = 64`. 기존 `offered == completed + on_road + pending_entry` 식은 `109` 잔차로 유효한 중반 관측을 거짓 거부한다.
- 영향 범위(`check impact R08`): `R08 R09 R10 C01 C02 C03 C04 C05 C06 C07 C08 C09 C10 V01 V02 V03 P01 P02 P03`.
- 조치: `R08/1/`을 역사 기록으로 보존한 채 `R08/3/integrity.md`에서 임의 시각 `t >= 0`에서 성립하는 정확한 2단계 정수 보존식으로 정정한다.
