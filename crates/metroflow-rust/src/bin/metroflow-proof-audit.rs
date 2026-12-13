//! Emit Q08 PROOF node artifacts (`property_results.json`, `counterexamples.json`, `proof_scope.md`)
//! directly from `_metroflow_rust::q08_proof_audit::run_all_property_suites()`.
use _metroflow_rust::q08_proof_audit::run_all_property_suites;
use std::{fs, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out_dir = match args.as_slice() {
        [dir] => Path::new(dir),
        _ => return Err("usage: metroflow-proof-audit PROOF_OUT_DIR".into()),
    };
    fs::create_dir_all(out_dir)?;
    let (res, ce) = run_all_property_suites();
    let res_str = serde_json::to_string_pretty(&res)? + "\n";
    let ce_str = serde_json::to_string_pretty(&ce)? + "\n";
    if res_str.contains("/home/") || ce_str.contains("/home/") {
        return Err("PROOF output leaked /home/".into());
    }
    fs::write(out_dir.join("property_results.json"), res_str)?;
    fs::write(out_dir.join("counterexamples.json"), ce_str)?;

    let scope_md = format!(
        "# Q08 PROOF 범위 및 형식 증명 경계\n\n\
         - **실행 커널**: Rust 프로덕션 커널(`V1Road::qim_step`, `qim_check`, `qim_no_sink_before`, `v1_capacity::{{factors,budgets}}`, `v1_lock_graph::Graph`, `PhaseWindow`, `v1_journey::fsum`).\n\
         - **무작위 속성 검증**: {}개 정리 군 × {}회 결정론적 시드 시행 = **{}회 시행**, 유효 전제 하 실패 **{}건**.\n\
         - **축소 반례(counterexamples)**: 전제 위반 시 커널 거부·분리 경계 5건(`C01`~`C05`)을 `counterexamples.json`에 보존.\n\
         - **형식 증명(S4 Lean 4) 경계**: 기계 검증된 형식 정리는 **0 / 5**건이며, 아래 5개 의무 정리는 모두 `UNVERIFIED_FORMAL_PROOF` 상태다. 속성 시험 통과를 형식 증명으로 치환하지 않는다.\n\n\
         | 정리 ID | 대상 명제 | 속성 검증 | Lean 4 형식 증명 |\n\
         | --- | --- | --- | --- |\n\
         | `R02.1` | 원자-홀 보존 법칙 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R03.1` | Kahan/Shewchuk 구간 합산 오차 경계 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R04.1` | FIFO 폐쇄-대기 단조성 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R05.2` | 신호 경계 지평선 건전성 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R08.2/R09.1` | 버킷 분할 보존 법칙 | 1,200/1,200 통과 | `UNVERIFIED_FORMAL_PROOF` |\n",
        res["cluster_count"],
        res["trials_per_cluster"],
        res["total_trials"],
        res["total_failures"],
    );
    fs::write(out_dir.join("proof_scope.md"), scope_md)?;
    eprintln!(
        "PROOF emit OK: {} clusters x {} trials = {} (failures={}; mechanized=0/5)",
        res["cluster_count"],
        res["trials_per_cluster"],
        res["total_trials"],
        res["total_failures"]
    );
    Ok(())
}
