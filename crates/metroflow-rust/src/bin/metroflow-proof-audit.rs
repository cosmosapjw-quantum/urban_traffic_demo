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

    let cl = res["clusters"].as_array().ok_or("clusters")?;
    let stat = |idx: usize| -> String {
        let tr = cl[idx]["trials"].as_u64().unwrap_or(0);
        let fl = cl[idx]["failures"].as_u64().unwrap_or(0);
        format!("{}/{} 통과", tr.saturating_sub(fl), tr)
    };
    let scope_md = format!(
        "# Q08 PROOF 범위 및 형식 증명 경계\n\n\
         - **실행 범위**: 10개 정리 군(`R01`~`R07`, `R09`, `R10_Z`, `R10_D`)은 Rust 프로덕션 커널(`V1Road::qim_step`, `qim_check`, `qim_no_sink_before`, `v1_capacity::{{factors,budgets}}`, `v1_lock_graph::Graph`, `PhaseWindow`, `v1_journey::fsum`)을 직접 실행하며, `R08`은 독립 도보·좌석 장부 참조 모델을 검증한다.\n\
         - **무작위 속성 검증**: {}개 정리 군 × {}회 결정론적 시드 시행 = **{}회 시행**, 유효 전제 하 실패 **{}건**.\n\
         - **축소 반례(counterexamples)**: 커널 실행 반례 3건(`C01`~`C03`)과 부동소수점·CFL 해석 반례 2건(`C04`~`C05`) 총 5건을 `counterexamples.json`에 보존.\n\
         - **형식 증명(S4 Lean 4) 경계**: 기계 검증된 형식 정리는 **0 / 5**건이며, 아래 5개 의무 정리는 모두 `UNVERIFIED_FORMAL_PROOF` 상태다. 속성 시험 통과를 형식 증명으로 치환하지 않는다.\n\n\
         | 정리 ID | 대상 명제 | 속성 검증 | Lean 4 형식 증명 |\n\
         | --- | --- | --- | --- |\n\
         | `R02.1` | 원자-홀 보존 법칙 (`R02`) | {} | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R03.1` | Kahan/Shewchuk 구간 합산 오차 경계 (`R09`) | {} | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R04.1` | FIFO 폐쇄-대기 단조성 (`R03`/`R04`) | {} / {} | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R05.2` | 신호 경계 지평선 건전성 (`R04`) | {} | `UNVERIFIED_FORMAL_PROOF` |\n\
         | `R08.2/R09.1` | 버킷 분할 보존 법칙 (`R02`/`R08`) | {} / {} | `UNVERIFIED_FORMAL_PROOF` |\n",
        res["cluster_count"],
        res["trials_per_cluster"],
        res["total_trials"],
        res["total_failures"],
        stat(1),
        stat(8),
        stat(2),
        stat(3),
        stat(3),
        stat(1),
        stat(7),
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
