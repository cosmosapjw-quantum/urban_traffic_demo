# C05 3 REOPEN

`V02/1` FAIL에서 식별된 `crates/metroflow-control/src/qim_exec_replay.rs` 결함(`M31`: `--pending-html` 없는 직접 `--render-html` 캐시 미스 시 구조화 JSON `HTML_PENDING_REQUIRED|html_publish|view.html` 미출력)의 최초 원인 노드다. 최소 수정 후 `C05/4`부터 영향받은 자손을 재검증한다.
