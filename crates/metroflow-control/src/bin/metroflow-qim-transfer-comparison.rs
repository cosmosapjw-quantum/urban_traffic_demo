//! Compare completed full-day old/new transfer-policy receipts using the same city and timetable.
//! The intrinsic accessibility comparison uses the companion native access-audit 'pair' command.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{env, error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Receipt {
    day: Value,
    hash: String,
}
impl Receipt {
    fn load(path: &Path, end_s: f64, step_s: f64) -> Result<Self> {
        let bytes = fs::read(path)?;
        let day: Value = serde_json::from_slice(&bytes)?;
        for (field, value) in [("time_s", end_s), ("step_s", step_s), ("threads", 1.)] {
            if day[field].as_f64() != Some(value) {
                return Err(format!("{}: invalid {field}", path.display()).into());
            }
        }
        if day["schema"] != "metroflow_qim_receipt_v1"
            || day["multimodal"]["service"] != "arterial-high"
        {
            return Err("unexpected product or transit policy".into());
        }
        Ok(Self {
            day,
            hash: format!("{:x}", Sha256::digest(bytes)),
        })
    }
    fn get(&self, ptr: &str) -> Result<&Value> {
        self.day
            .pointer(ptr)
            .filter(|x| !x.is_null())
            .ok_or_else(|| format!("missing {ptr}").into())
    }
    fn num(&self, ptr: &str) -> Result<f64> {
        self.get(ptr)?
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| format!("invalid {ptr}").into())
    }
    fn digest_rows(&self) -> Result<Vec<(f64, &str)>> {
        self.get("/state_digests")?
            .as_array()
            .ok_or("invalid state_digests")?
            .iter()
            .map(|e| {
                Ok((
                    e["time_s"].as_f64().ok_or("missing state time")?,
                    e["sha256"].as_str().ok_or("missing state digest")?,
                ))
            })
            .collect()
    }
}

fn same(a: &Receipt, b: &Receipt, fields: &[&str]) -> Result<()> {
    for field in fields {
        if a.get(field)? != b.get(field)? {
            return Err(format!("matched control differs at {field}").into());
        }
    }
    Ok(())
}

fn compare(before: &Receipt, after: &Receipt, compatibility: &Receipt) -> Result<Value> {
    same(
        before,
        after,
        &[
            "/manifest_sha256",
            "/multimodal/input_identity",
            "/calendar_legs",
            "/calendar_totals_fluid",
            "/integerization",
            "/multimodal/runs",
            "/persons/requested",
        ],
    )?;
    let base_spec = before
        .get("/run_spec")?
        .as_str()
        .ok_or("invalid baseline spec")?;
    let new_spec = after
        .get("/run_spec")?
        .as_str()
        .ok_or("invalid candidate spec")?;
    let old: Vec<_> = base_spec.split(';').collect();
    let tokens: Vec<_> = new_spec.split(';').collect();
    if old.contains(&"transfers=live")
        || !old.contains(&"wait_clock=offer")
        || tokens.iter().filter(|t| **t == "transfers=live").count() != 1
        || tokens
            .iter()
            .copied()
            .filter(|t| *t != "transfers=live")
            .collect::<Vec<_>>()
            != old
    {
        return Err("unexpected transfer-spec contrast".into());
    }
    same(
        before,
        compatibility,
        &[
            "/manifest_sha256",
            "/run_spec",
            "/model_identity",
            "/multimodal",
            "/persons",
            "/vehicles",
            "/cargo_kg",
            "/road_ledger_by_class",
        ],
    )?;
    same(after, compatibility, &["/executable_sha256"])?;
    let old_digests = before.digest_rows()?;
    let compatibility_digests = compatibility.digest_rows()?;
    if old_digests.iter().map(|s| s.0).collect::<Vec<_>>() != [28800., 43200., 86400.]
        || old_digests != compatibility_digests
    {
        return Err("legacy replay physical digest mismatch".into());
    }
    let mut metrics = serde_json::Map::new();
    for (key, ptr) in [
        (
            "requested_transit_legs",
            "/multimodal/by_mode/transit/requested",
        ),
        (
            "completed_transit_legs",
            "/multimodal/by_mode/transit/completed",
        ),
        (
            "unreachable_transit_legs",
            "/multimodal/by_mode/transit/unreachable",
        ),
        (
            "unfinished_transit_legs",
            "/multimodal/by_mode/transit/unfinished",
        ),
        (
            "transit_completed_mean_wait_s",
            "/multimodal/by_mode/transit/wait_s/mean",
        ),
        (
            "transit_completed_wait_p95_s",
            "/multimodal/by_mode/transit/wait_s/p95",
        ),
        (
            "transit_completed_mean_door_to_door_s",
            "/multimodal/by_mode/transit/door_to_door_s/mean",
        ),
        ("boardings", "/multimodal/counters/boardings"),
        ("denied_boardings", "/multimodal/counters/denied_boardings"),
        (
            "transit_legs_denied_at_least_once",
            "/multimodal/by_mode/transit/persons_denied_at_least_once",
        ),
        ("replans", "/multimodal/counters/replans"),
    ] {
        let (a, b) = (before.num(ptr)?, after.num(ptr)?);
        metrics.insert(
            key.into(),
            json!({"legacy":a,"live":b,"live_minus_legacy":b-a}),
        );
    }
    Ok(
        json!({"schema":"qim_matched_transfer_contrast_v1","manifest_sha256":before.get("/manifest_sha256")?,
        "mm_identity":before.get("/multimodal/input_identity")?,
        "day_sha256":{"legacy":before.hash,"live":after.hash,"compatibility":compatibility.hash},
        "binary_sha256":{"legacy":before.get("/executable_sha256")?,"candidate":after.get("/executable_sha256")?},
        "legacy_digests_with_new_binary":compatibility_digests,"live_transfer_counter":after.get("/multimodal/counters/live_transfers")?,"metrics":metrics}),
    )
}

/// At eight hours, only already completed transit legs supply these timing moments.
fn transit_grid(paths: &[std::ffi::OsString]) -> Result<Value> {
    let mut rows = Vec::with_capacity(3);
    let mut expected_calendar = None;
    let mut expected_binary = None;
    for (path, dt) in paths.iter().zip([10., 5., 2.5]) {
        let r = Receipt::load(Path::new(path), 28800., dt)?;
        if !r
            .get("/run_spec")?
            .as_str()
            .ok_or("missing run spec")?
            .split(';')
            .any(|t| t == "transfers=live")
        {
            return Err("live transfer law required".into());
        }
        let calendar = r.get("/calendar_totals_fluid")?;
        let binary = r.get("/executable_sha256")?;
        if expected_calendar.as_ref().is_some_and(|v| v != calendar)
            || expected_binary.as_ref().is_some_and(|v| v != binary)
        {
            return Err("mixed grid experiment".into());
        }
        expected_calendar = Some(calendar.clone());
        expected_binary = Some(binary.clone());
        let mean = |metric: &str| -> Result<Option<f64>> {
            let pct = r.get(metric)?;
            if pct["n"]
                .as_u64()
                .ok_or("missing transit observation count")?
                == 0
            {
                if !pct["mean"].is_null() {
                    return Err("zero-count transit mean".into());
                }
                Ok(None)
            } else {
                Ok(Some(r.num(&format!("{metric}/mean"))?))
            }
        };
        rows.push(json!({"step_s":dt,"day_sha256":r.hash,
             "manifest_sha256":r.get("/manifest_sha256")?,
             "requested":r.num("/multimodal/by_mode/transit/requested")?,
             "completed_by_8h":r.num("/multimodal/by_mode/transit/completed")?,
             "wait_s_mean_completed":mean("/multimodal/by_mode/transit/wait_s")?,
             "door_to_door_s_mean_completed":mean("/multimodal/by_mode/transit/door_to_door_s")?,
             "denied_boardings":r.num("/multimodal/counters/denied_boardings")?}));
    }
    Ok(
        json!({"schema":"qim_transit_grid_descriptive_v1","end_s":28800,"binary_sha256":expected_binary,"rows":rows}),
    )
}

fn main() -> Result<()> {
    let paths: Vec<_> = env::args_os().skip(1).collect();
    if paths.first().is_some_and(|s| s == "--grid") && paths.len() == 4 {
        let grid = transit_grid(&paths[1..])?;
        serde_json::to_writer_pretty(std::io::stdout().lock(), &grid)?;
        println!();
        return Ok(());
    }
    if paths.len() != 3 {
        return Err("usage: metroflow-qim-transfer-comparison LEGACY_DAY LIVE_DAY LEGACY_DAY_WITH_NEW_BINARY".into());
    }
    let result = compare(
        &Receipt::load(Path::new(&paths[0]), 86400., 5.)?,
        &Receipt::load(Path::new(&paths[1]), 86400., 5.)?,
        &Receipt::load(Path::new(&paths[2]), 86400., 5.)?,
    )?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &result)?;
    println!();
    Ok(())
}
