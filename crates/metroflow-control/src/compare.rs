use crate::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::path::Path;
pub const ABS: f64 = 2e-9;
pub const REL: f64 = 2e-10;
#[derive(Default, Debug, serde::Serialize)]
pub struct Counts {
    pub numeric_leaves: u64,
    pub exact_other_leaves: u64,
    pub max_absolute_delta: f64,
    pub max_relative_delta: f64,
    pub failures: Vec<String>,
    pub total_failures: u64,
}
impl Counts {
    fn fail(&mut self, p: &str) {
        self.total_failures += 1;
        if self.failures.len() < 20 {
            self.failures.push(p.into());
        }
    }
    pub fn compare(&mut self, a: &Value, b: &Value, p: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                self.numeric_leaves += 1;
                let (u, v) = (
                    x.as_f64().unwrap_or(f64::NAN),
                    y.as_f64().unwrap_or(f64::NAN),
                );
                if !u.is_finite() || !v.is_finite() {
                    self.fail(p);
                    return;
                }
                // The historical Python comparator permits tolerance for numeric leaves.
                // If two huge exact integers have identical rounded f64, avoid masking
                // a difference in the stored integer values when counting residuals.
                let d = match (x.as_i64(), y.as_i64(), x.as_u64(), y.as_u64()) {
                    (Some(i), Some(j), _, _) => i.abs_diff(j) as f64,
                    (_, _, Some(i), Some(j)) => i.abs_diff(j) as f64,
                    _ => (u - v).abs(),
                };
                self.max_absolute_delta = self.max_absolute_delta.max(d);
                self.max_relative_delta = self
                    .max_relative_delta
                    .max(d / u.abs().max(v.abs()).max(1.));
                if d > ABS.max(REL * u.abs().max(v.abs())) {
                    self.fail(p);
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                if x.keys().ne(y.keys()) {
                    self.fail(&format!("{p}.keys"));
                    return;
                }
                for (k, v) in x {
                    self.compare(v, &y[k], &format!("{p}.{k}"));
                }
            }
            (Value::Array(x), Value::Array(y)) => {
                if x.len() != y.len() {
                    self.fail(&format!("{p}.length"));
                    return;
                }
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    self.compare(u, v, &format!("{p}[{i}]"));
                }
            }
            _ => {
                self.exact_other_leaves += 1;
                if a != b {
                    self.fail(p);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_tolerance_and_shape_as_historical_comparator() {
        let mut c = Counts::default();
        c.compare(
            &json!({"v":[1.,true,"x",1e8]}),
            &json!({"v":[1.+1e-10,false,"x",1e8+0.01]}),
            "root",
        );
        assert_eq!(c.numeric_leaves, 2);
        assert_eq!(c.exact_other_leaves, 2);
        assert_eq!(c.failures, vec!["root.v[1]"]);
        let mut c = Counts::default();
        c.compare(&json!({"a":1}), &json!({"b":1}), "root");
        assert_eq!(c.failures, vec!["root.keys"]);
    }
}
/// Port of tools/compare_v1_native_measurements.py. Missing historical
/// checkpoints remain explicitly unavailable; only actually compared leaves count.
pub fn matched_report(dir: &Path) -> Result<Value> {
    let p = dir.join("matched-prefix-python_oracle.json");
    let q = dir.join("matched-prefix-rust.json");
    let x = read_json(&p)?;
    let y = read_json(&q)?;
    for k in [
        "city_identity",
        "schedule_identity",
        "source_archive_sha256",
        "activated_legs",
        "unactivated_legs",
        "step_s",
        "horizon_s",
        "start_s",
        "record_budget",
    ] {
        require(
            !x[k].is_null() && x[k] == y[k],
            &format!("matched input {k}"),
        )?;
    }
    require(
        x["status"] == "PASS_SCOPED"
            && y["status"] == "PASS_SCOPED"
            && x["report"].is_object()
            && y["report"].is_object(),
        "matched scoped reports required",
    )?;
    let mut counts = Counts::default();
    counts.compare(&x["report"], &y["report"], "report");
    let pc = p.with_extension("checkpoint.json");
    let qc = q.with_extension("checkpoint.json");
    let cold = dir.join("final-prefix-rust.checkpoint.json");
    let ck = if pc.is_file() && qc.is_file() {
        let ph = file_sha(&pc)?;
        let qh = file_sha(&qc)?;
        require(
            x["checkpoint_sha256"] == ph && y["checkpoint_sha256"] == qh,
            "checkpoint hash differs",
        )?;
        counts.compare(&read_json(&pc)?, &read_json(&qc)?, "checkpoint");
        json!({"status":"COMPARED","oracle_sha256":ph,"native_sha256":qh,"native_vacuum_warm_start_byte_identical":if cold.is_file(){Some(file_sha(&cold)?==qh)}else{None}})
    } else {
        json!({"status":"NOT_AVAILABLE","oracle_exists":pc.is_file(),"native_exists":qc.is_file(),"historical_receipt_hashes_not_revalidated":[x["checkpoint_sha256"],y["checkpoint_sha256"]]})
    };
    let speed = |v: &Value| {
        v["evolution_s"]
            .as_f64()
            .filter(|v| v.is_finite() && *v > 0.)
            .ok_or("bad archived timing")
    };
    let (px, ry) = (speed(&x)?, speed(&y)?);
    Ok(
        json!({"schema":"metroflow_native_matched_report_v1","status":if counts.total_failures>0{"FAILED"}else if ck["status"]=="COMPARED"{"PASS_SCOPED"}else{"REPORT_MATCH_SCOPED"},
        "scope":"archived matched 256-leg prefix; report comparison and checkpoint only when bytes actually available; not new performance or full-day evidence",
        "relative_tolerance":REL,"absolute_tolerance":ABS,"counts":counts,"checkpoint":ck,
        "sources":[{"path":p,"sha256":file_sha(&p)?},{"path":q,"sha256":file_sha(&q)?}],
        "historical_python_evolution_s":px,"historical_rust_evolution_s":ry,"historical_speedup":px/ry,
        "full_campaign":"NOT_RUN","python_runtime_dependency":"none"}),
    )
}
