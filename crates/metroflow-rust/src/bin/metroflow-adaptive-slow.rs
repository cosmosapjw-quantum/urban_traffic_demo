//! Bind one completed H0 adaptive day to the original, recovered full Rule-B slow consumer.
//! The historical witness carries zero exogenous increment and pending residents. The native
//! consumer still computes accessibility and its block judgements under the arm's real day.
use _metroflow_rust::{
    frozen_city::Matrix,
    qim_luti::{self, State},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const STATE: &str = "c7fa4dbf730e72c3aa0fc6a5879b346fce1e44020898adf2e021dc872241152e";
const CHECKPOINT: &str = "1ce311e128f9916af41374d885d85e6d07418a0abb9ff4d09b2335db3fb2f061";
const ROAD_BEFORE: &str =
    "artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt5.json";
const ROAD_AFTER: &str = "artifacts/qim_q04_entry_closure_20261204/C05/v2_inputs/road_h0.json";

fn read(path: &Path) -> Result<(String, Value)> {
    let b = fs::read(path)?;
    Ok((
        format!("{:x}", Sha256::digest(&b)),
        serde_json::from_slice(&b)?,
    ))
}
fn require(ok: bool, msg: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn write(path: &Path, value: &Value) -> Result<()> {
    use std::io::Write;
    fs::File::create_new(path)?.write_all(&serde_json::to_vec(value)?)?;
    Ok(())
}
fn consume(
    root: &Path,
    state: &State,
    x: &Value,
    m: &Value,
    access: &Value,
) -> Result<(State, Value)> {
    let (matrix, _) = Matrix::load(&root.join("scenarios/v1/release_matrix.json"))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == state.config.case)
        .ok_or("case")?;
    let (next, snap, fresh, summary) = qim_luti::step(&matrix, case, state, x.clone(), access)?;
    require(
        next.stocks == state.stocks
            && next.pending == 0
            && next.requested_inmigrants == state.requested_inmigrants
            && summary["placed"] == 0
            && summary["projects"] == 0
            && next.epoch == 4
            && next.time_s == state.time_s + 604800.
            && snap == *x
            && fresh["static"]["link_ids"] == m["static"]["link_ids"]
            && fresh["static"]["windows"] == m["static"]["windows"],
        "unexpected nonzero change under zero increment/pending or changed city/topology/shock",
    )?;
    Ok((next, summary))
}
fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        return Err("usage: metroflow-adaptive-slow preflight REPO INPUTS | prepare REPO INPUTS PRIMARY_DIR NEW_OUTPUT".into());
    }
    let root = Path::new(&a[2]);
    let mroot = Path::new(&a[3]);
    let (sh, state_raw) = read(&mroot.join("history/state.json"))?;
    let (ch, checkpoint) = read(&mroot.join("history/checkpoint.json"))?;
    let (mh, m) = read(&mroot.join("baseline/manifest.json"))?;
    let (xh, x) = read(&mroot.join("base_city.json"))?;
    let (mmh, mm) = read(&mroot.join("baseline/mm.json"))?;
    let mut state: State = serde_json::from_value(state_raw)?;
    let frozen = &checkpoint["source"];
    require(
        sh == STATE
            && ch == CHECKPOINT
            && checkpoint["state_sha256"] == sh
            && checkpoint["snapshot_sha256"] == xh
            && frozen["manifest_sha256"] == mh
            && frozen["mm_sha256"] == mmh
            && state.mm_identity == mm["identity"]
            && state.run_city_identity == m["calendar"]["city_identity"]
            && state.city_identity == x["identity"]
            && state.manifest_static_identity == m["static"]["identity"]
            && frozen["schedule_identity"] == m["calendar"]["schedule_identity"],
        "frozen stock/city/calendar/multimodal binding",
    )?;
    require(
        state.epoch == 3
            && state.pending == 0
            && state.config.increment == 0
            && state.config.rule == "B"
            && state.config.adapter == "full"
            && state.config.service == "arterial-high"
            && state.services.len() == 4
            && state.stocks.iter().map(|b| b.residents()).sum::<u64>() == 103000,
        "historical scheduler and stocks",
    )?;
    let rb = root.join(ROAD_BEFORE);
    let ra = root.join(ROAD_AFTER);
    let (rh, before) = read(&rb)?;
    let (ah, after) = read(&ra)?;
    require(
        rh == "aeff65f650c1031eb152ff122e16f00536dd9c6d991ace4741d3a2bae2298848"
            && ah == "daf73a30e758772e8a4b51cd0a05bc96cb3bf906f88f8cab29d2ae7ebb2b72f7"
            && after["static"]["windows"] == m["static"]["windows"]
            && before["static"]["windows"] == json!([]),
        "original H0 road patch",
    )?;
    let mut probe = before.clone();
    let patch = Some((
        rb.to_string_lossy().into_owned(),
        ra.to_string_lossy().into_owned(),
    ));
    qim_luti::apply_road_patch(&mut probe, &patch)?;
    require(
        probe["static"] == after["static"],
        "relocated H0 patch changed static road",
    )?;
    let binding = json!({"state_sha256":sh,"historical_checkpoint_sha256":ch,"snapshot_sha256":xh,
        "epoch0_manifest_sha256":mh,"epoch0_mm_sha256":mmh,"window":m["static"]["windows"],"epoch0_pending":state.pending,
        "epoch0_exogenous_increment":state.config.increment,"baseline_native_epoch":state.epoch,"input_city":state.city_identity,
        "scope":"inherited zero influx and pending make Rule-B placement/stock response identically zero; accessibility remains measured"});
    if a[1] == "historical-check" && a.len() == 5 {
        let (h, archive_access) = read(Path::new(&a[4]))?;
        require(
            frozen["access_sha256"] == h,
            "historical-check expects exact archived accessibility",
        )?;
        state.config.road_patch = patch;
        let (next, summary) = consume(root, &state, &x, &m, &archive_access)?;
        println!(
            "{}",
            json!({"scope":"historical receiver/invariants regression only", "archive_access_sha256":h,
            "registered_adaptive_city_invocations":0,"input":binding,"next_epoch":next.epoch,
            "eligible_blocks":summary["eligible_blocks"],"block_judgements":summary["judgements"].as_array().map(Vec::len),
            "placed":summary["placed"],"projects":summary["projects"],"pending":next.pending})
        );
        return Ok(());
    }
    if a[1] == "preflight" && a.len() == 4 {
        println!("{}", binding);
        return Ok(());
    }
    require(
        a[1] == "prepare" && a.len() == 6,
        "bad operation or argument count",
    )?;
    let src = Path::new(&a[4]);
    let id = src
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid source cell")?;
    let (arm, enroute) = match id {
        "A11_M_H0_B0_PS7_DT5" => ("B0", "enroute=off"),
        "A11_M_H0_B2_PS7_DT5" => ("B2", "enroute=on"),
        _ => return Err("slow input must be primary H0 B0 or B2".into()),
    };
    let (dh, day) = read(&src.join("day.json"))?;
    let (ach, access) = read(&src.join("access_0.json"))?;
    let (_, receipt) = read(&src.join("verified.json"))?;
    let (_, process) = read(&src.join("process.json"))?;
    let (_, launch) = read(&src.join("launch.json"))?;
    require(
        receipt["id"] == id
            && receipt["pass_scoped"] == true
            && receipt["day_sha256"] == dh
            && process["id"] == id
            && process["exit_code"] == 0
            && process["within_caps"] == true
            && process["binary_unchanged"] == true
            && process["inputs_unchanged"] == true
            && launch["id"] == id
            && launch["binary_sha256"] == day["executable_sha256"]
            && process["binary_sha256"] == launch["binary_sha256"],
        "source cell execution receipt, hash or caps",
    )?;
    let b = &access["binding"];
    let spec = day["run_spec"].as_str().ok_or("missing day run_spec")?;
    let keys: Vec<_> = spec.split(';').collect();
    require(
        [
            "adaptive=finite",
            "activity_tau=120",
            "activity_kappa=1",
            "info_latency=60",
            "policy_seed=7",
            enroute,
        ]
        .iter()
        .all(|k| keys.contains(k)),
        "source arm, response or policy seed mismatch",
    )?;
    require(
        dh != frozen["day_sha256"]
            && spec != state.run_spec
            && day["time_s"].as_f64() == Some(86400.)
            && day["step_s"].as_f64() == Some(5.)
            && day["manifest_sha256"] == mh
            && day["multimodal"]["input_identity"] == mm["identity"]
            && day["run_spec"] == b["run_spec"]
            && day["model_identity"]
                .as_str()
                .is_some_and(|v| !v.is_empty())
            && day["model_identity"] == b["model_identity"]
            && b["city_identity"] == x["identity"]
            && b["manifest_static_identity"] == m["static"]["identity"]
            && day["executable_sha256"]
                .as_str()
                .is_some_and(|x| x.len() == 64),
        "completed new arm/day/access binding",
    )?;
    // Rebind the declared engine arm while preserving the recovered slow state and physical input.
    state.run_spec = qim_luti::spec_without_mm(spec);
    state.config.road_patch = patch;
    let (mut next, summary) = consume(root, &state, &x, &m, &access)?;
    // Fresh preparation would replace the evolved choices. A fixed population and road law
    // instead use the same already-sealed evolved OD/calendar and multimodal service for E1.
    next.mm_identity = state.mm_identity.clone();
    next.services.push(state.service());
    next.manifest_static_identity = state.manifest_static_identity.clone();
    let out = Path::new(&a[5]);
    require(!out.exists(), "refusing existing output")?;
    fs::create_dir_all(out.parent().ok_or("missing parent directory")?)?;
    let stage = PathBuf::from(format!("{}.partial.{}", out.display(), std::process::id()));
    fs::create_dir(&stage)?;
    fs::copy(
        mroot.join("baseline/manifest.json"),
        stage.join("manifest.json"),
    )?;
    fs::copy(mroot.join("baseline/mm.json"), stage.join("mm.json"))?;
    write(&stage.join("state.json"), &serde_json::to_value(&next)?)?;
    write(&stage.join("growth.json"), &summary)?;
    let n = summary["judgements"]
        .as_array()
        .ok_or("empty block receiver")?
        .len();
    require(
        n > 0 && summary["access_record_sha256"].is_string(),
        "no bound accessibility",
    )?;
    let ledger = json!({"schema":"metroflow_adaptive_slow_feedback_v1","source_cell":id,"arm":arm,
        "native_day_sha256":dh,"access_file_sha256":ach,"growth_access_canonical_sha256":summary["access_record_sha256"],
        "executable_sha256":day["executable_sha256"],"native_run_spec":spec,"source_model_identity":day["model_identity"],
        "source_binding":binding,"epoch_1_native_epoch":next.epoch,"epoch_1_slow_clock_s":next.time_s,
        "accessibility_block_count":n,"eligible_blocks":summary["eligible_blocks"],"placed":summary["placed"],
        "pending":next.pending,"projects":summary["projects"],"epoch1_manifest_sha256":mh,"epoch1_mm_sha256":mmh,
        "epoch1_status":"INPUT_READY_ONLY","interpretation":"actual accessible-block judgements recorded; same city and no placement, fixed OD and service preserved by byte identity"});
    write(&stage.join("feedback.json"), &ledger)?;
    fs::rename(stage, out)?;
    println!("{}", ledger);
    Ok(())
}
