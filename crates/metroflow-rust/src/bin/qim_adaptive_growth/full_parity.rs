//! Full frozen-input equivalence and measured cost for a pure backend optimization.
//! Cross-binary equivalence is distinct from the required same-binary replays.
use super::*;
const CONTRACT_SHA: &str = "8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a";

pub(super) fn run(a: &[String]) -> R<()> {
    if a.len() != 4 {
        return Err(
            "full-q04-parity ORIGINAL_BIN_DIR CANDIDATE_BIN_DIR ACTUAL_SOURCE_EPOCH NEW_DIR".into(),
        );
    }
    let before = Runner::new(Path::new(&a[0]))?;
    let after = Runner::new(Path::new(&a[1]))?;
    let src = Path::new(&a[2]).canonicalize()?;
    let out = Path::new(&a[3]);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let result = (|| -> R<Value> {
        let env = read(&src.parent().ok_or("source job parent")?.join("job.json"))?;
        let contract_p = PathBuf::from(string(&env["root"])?)
            .join("artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json");
        require(
            file_sha(&contract_p)? == CONTRACT_SHA,
            "parity frozen full contract",
        )?;
        let contract = read(&contract_p)?;
        let kind = string(&env["job"]["kind"])?;
        require(
            ["long", "sensitivity", "witness"].contains(&kind),
            "parity source kind",
        )?;
        let spec = string(
            &contract["laws"][if kind == "witness" {
                "infrastructure"
            } else {
                "growth"
            }],
        )?;
        let case = string(&env["source_case"])?;
        let old = Source::read_spec(&src, &before, case, spec, 5.)?;
        let original_execution = read(&src.join("day/run.execution.json"))?;
        require(
            original_execution["bin"] == ENGINE
                && original_execution["sha256"] == before.hashes[ENGINE]
                && original_execution["exit"] == 0
                && num(&original_execution["wall_s"])? > 0.
                && num(&original_execution["wall_s"])? <= 7200.
                && num(&original_execution["peak_rss_bytes"])? <= CAP as f64,
            "parity requires a successful actually executed original input",
        )?;
        fs::create_dir(out.join("balanced"))?;
        for f in ["manifest.json", "mm.json"] {
            copy_new(&src.join("balanced").join(f), &out.join("balanced").join(f))?;
        }
        let execution = after.day_spec(
            &out.join("balanced/manifest.json"),
            &out.join("balanced/mm.json"),
            &out.join("day"),
            86400,
            true,
            spec,
        )?;
        let new = Source::read_spec(&out, &after, case, spec, 5.)?;
        require(
            old.hash["manifest_sha256"] == new.hash["manifest_sha256"]
                && old.hash["mm_sha256"] == new.hash["mm_sha256"],
            "parity exact inputs",
        )?;
        let mut left = old.day.clone();
        let mut right = new.day.clone();
        // This one provenance difference is explicit; scientific and retained
        // routing/clock/state fields still reach the shared exact comparator.
        left["executable_sha256"] = Value::Null;
        right["executable_sha256"] = Value::Null;
        super::full_verify::scientific_equal(&left, &right)?;
        require(
            old.hash["access_sha256"] == new.hash["access_sha256"],
            "parity exact access bytes",
        )?;
        require(
            !old.day["state_digests"].is_null()
                && old.day["state_digests"] == new.day["state_digests"],
            "parity all saved physical state snapshots",
        )?;
        if kind == "witness" {
            require(
                file_sha(&src.join("day/trips.csv"))? == file_sha(&out.join("day/trips.csv"))?,
                "parity exact dynamic-routing trip evidence",
            )?;
        }
        old.unchanged()?;
        new.unchanged()?;
        let ratio = num(&original_execution["wall_s"])? / num(&execution["wall_s"])?;
        Ok(
            json!({"schema":"full_q04_native_optimizer_equivalence_v1","contract_sha256":CONTRACT_SHA,
            "original_epoch":src,"candidate_epoch":out,"original_source":old.hash,"candidate_source":new.hash,
            "original_binaries":before.hashes,"candidate_binaries":after.hashes,
            "original_execution":original_execution,"candidate_execution":execution,
            "gates":{"exact_manifest_and_mm":true,"complete_science_bit_equality":true,
                "exact_access_bytes":true,"exact_saved_state_snapshots":true},
            "observed_wall_ratio_original_over_candidate":ratio,
            "timing_scope":"two actual frozen-input executions under measured host conditions; no general speedup theorem",
            "provenance_difference":"explicit top-level executable_sha256 only; timing fields use shared comparison policy",
            "passed":true,"full_q04_completion":false}),
        )
    })();
    match result {
        Ok(v) => {
            write(&out.join("parity.json"), &v)?;
            println!(
                "{}",
                json!({"passed":true,
            "observed_wall_ratio_original_over_candidate":v["observed_wall_ratio_original_over_candidate"]})
            );
            Ok(())
        }
        Err(e) => {
            write(
                &out.join("parity_failed.json"),
                &json!({"passed":false,"error":e.to_string(),
            "original_source":src,"candidate_output":out}),
            )?;
            Err(e)
        }
    }
}
