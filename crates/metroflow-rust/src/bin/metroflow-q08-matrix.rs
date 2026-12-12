//! Run one native Q08 cell in four isolated processes, retaining failed evidence.
//! Example: metroflow-q08-matrix --bin ... --manifest ... --spec ... --out ... [--end-s 86400]
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "metroflow-q08-matrix --bin RUNNER --manifest JSON --spec LAW --out NEW_DIR [--end-s EVEN_SECONDS]";

struct Cell {
    bin: PathBuf,
    manifest: PathBuf,
    spec: String,
    out: PathBuf,
    end: u32,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Cell> {
    let mut fields = BTreeMap::new();
    while let Some(arg) = args.next() {
        let (key, value) = match arg.split_once('=') {
            Some((k, v)) => (k, v.to_owned()),
            None => (arg.as_str(), args.next().ok_or(USAGE)?),
        };
        if !matches!(key, "--bin" | "--manifest" | "--spec" | "--out" | "--end-s")
            || value.is_empty()
            || fields.insert(key.to_string(), value).is_some()
        {
            return Err(USAGE.into());
        }
    }
    let end = fields
        .remove("--end-s")
        .as_deref()
        .unwrap_or("86400")
        .parse::<u32>()?;
    if end < 2 || end % 2 != 0 {
        return Err("--end-s must be positive and divisible by two".into());
    }
    Ok(Cell {
        bin: fields.remove("--bin").ok_or(USAGE)?.into(),
        manifest: fields.remove("--manifest").ok_or(USAGE)?.into(),
        spec: fields.remove("--spec").ok_or(USAGE)?,
        out: fields.remove("--out").ok_or(USAGE)?.into(),
        end,
    })
}

fn hash(path: &Path) -> Result<String> {
    let mut h = Sha256::new();
    io::copy(&mut File::open(path)?, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}

fn state_hash(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|h| h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("invalid state SHA-256".into())
}

fn digests(v: &Value, times: &[u32]) -> Result<Vec<(u32, String)>> {
    let states = v["state_digests"]
        .as_array()
        .ok_or("missing state digests")?;
    if states.len() != times.len() {
        return Err("wrong number of state digests".into());
    }
    states
        .iter()
        .zip(times)
        .map(|(row, &t)| {
            if row["time_s"].as_f64() != Some(f64::from(t)) {
                return Err("wrong state time".into());
            }
            Ok((t, state_hash(&row["sha256"])?.to_owned()))
        })
        .collect()
}

fn check_budget(v: &Value, threads: u32, end: u32) -> Result<()> {
    if v["threads"] != threads
        || v["time_s"].as_f64() != Some(f64::from(end))
        || !v["peak_rss_bytes"]
            .as_u64()
            .is_some_and(|n| n > 0 && n < 1u64 << 32)
        || !v["wall_s"].as_f64().is_some_and(|t| t > 0. && t <= 7200.)
        || v.get("ablation_flags").is_some()
    {
        return Err("unexpected clock, threads, resource usage or ablation".into());
    }
    Ok(())
}

impl Cell {
    fn execute(self) -> Result<()> {
        let manifest_sha = hash(&self.manifest)?;
        let binary_sha = hash(&self.bin)?;
        if let Some(parent) = self.out.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir(&self.out)?;
        let mid = self.end / 2;
        let checkpoint = self.out.join("mid.qim");
        let magic = if self.spec.split(';').any(|s| s == "transfers=live") {
            "QIMSTAT5"
        } else {
            "QIMSTAT4"
        };
        let mut runs = json!({});
        let mut reference = Vec::new();
        for (label, threads) in [("t1", 1), ("t8", 8), ("save", 1), ("resume", 8)] {
            let receipt = self.out.join(format!("{label}.json"));
            let mut cmd = Command::new("/usr/bin/timeout");
            cmd.env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("LC_ALL", "C")
                .args([
                    "--kill-after=5s",
                    "7200",
                    "/usr/bin/prlimit",
                    "--as=8589934592",
                    "--",
                ])
                .arg(&self.bin)
                .arg(format!("--threads={threads}"));
            let end = if label == "save" { mid } else { self.end };
            match label {
                "save" => cmd
                    .arg("--save")
                    .arg(&self.manifest)
                    .arg(mid.to_string())
                    .arg(&self.spec)
                    .arg(&checkpoint)
                    .arg(&receipt),
                "resume" => cmd
                    .arg("--resume")
                    .arg(&self.manifest)
                    .arg(&checkpoint)
                    .arg(self.end.to_string())
                    .arg(&self.spec)
                    .arg(&receipt),
                _ => cmd
                    .arg(&self.manifest)
                    .arg(self.end.to_string())
                    .arg(&receipt)
                    .arg(format!("{mid},{}", self.end))
                    .arg(&self.spec),
            };
            let status = cmd
                .stdout(Stdio::from(File::create_new(
                    self.out.join(format!("{label}.stdout")),
                )?))
                .status()?;
            if !status.success() {
                return Err(format!("{label}: solver exited {status}").into());
            }
            let data: Value = serde_json::from_reader(BufReader::new(File::open(&receipt)?))?;
            check_budget(&data, threads, end)?;
            let restart = matches!(label, "save" | "resume");
            let schema = if restart {
                "metroflow_qim_restart_receipt_v1"
            } else {
                "metroflow_qim_receipt_v1"
            };
            if data["schema"] != schema
                || (restart && data["mode"] != format!("--{label}"))
                || (!restart && data["python_runtime_dependency"] != "none")
                || data["manifest_sha256"] != manifest_sha
                || data["executable_sha256"] != binary_sha
                || hash(&self.manifest)? != manifest_sha
                || hash(&self.bin)? != binary_sha
            {
                return Err(format!("{label}: wrong schema, mode or input identity").into());
            }
            for field in ["run_spec", "model_identity"] {
                if !data[field].as_str().is_some_and(|v| !v.is_empty())
                    || (label != "t1" && data[field] != runs["t1"][field])
                {
                    return Err(format!("{label}: missing or inconsistent {field}").into());
                }
            }
            match label {
                "t1" => reference = digests(&data, &[mid, self.end])?,
                "t8" => {
                    if digests(&data, &[mid, self.end])? != reference {
                        return Err("parallel state mismatch".into());
                    }
                }
                "save" => {
                    let mut header = [0; 8];
                    File::open(&checkpoint)?.read_exact(&mut header)?;
                    if header != magic.as_bytes()
                        || state_hash(&data["sha256"])? != reference[0].1
                        || hash(&checkpoint)? != reference[0].1
                    {
                        return Err("checkpoint format or saved state mismatch".into());
                    }
                }
                "resume" => {
                    if data["resumed_from_s"].as_f64() != Some(f64::from(mid))
                        || state_hash(&data["resumed_state_sha256"])? != reference[0].1
                        || hash(&checkpoint)? != reference[0].1
                        || digests(&data, &[self.end])? != reference[1..]
                    {
                        return Err("resumed state or clock mismatch".into());
                    }
                }
                _ => unreachable!(),
            }
            for field in [
                "time_s",
                "threads",
                "peak_rss_bytes",
                "wall_s",
                "manifest_sha256",
                "executable_sha256",
                "run_spec",
                "model_identity",
            ] {
                runs[label][field] = data[field].clone();
            }
        }
        let result = json!({"state_digests":reference,"checkpoint_format":magic,"runs":runs});
        let mut file = File::create_new(self.out.join("parity.json"))?;
        serde_json::to_writer_pretty(&mut file, &result)?;
        writeln!(file)?;
        Ok(())
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).peekable();
    if matches!(args.peek().map(String::as_str), Some("-h" | "--help")) {
        println!("{USAGE}");
        return Ok(());
    }
    parse(args)?.execute()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_incomplete_or_folded_horizons() {
        let base = "--bin runner --manifest a --spec law --out dir";
        for tail in [
            " --end-s=3",
            " --end-s 0",
            " --end-s 2 --end-s=4",
            " --bin=bad",
        ] {
            assert!(parse(
                format!("{base}{tail}")
                    .split_whitespace()
                    .map(str::to_owned)
            )
            .is_err());
        }
        assert_eq!(
            parse(base.split_whitespace().map(str::to_owned))
                .unwrap()
                .end,
            86400
        );
    }
    #[test]
    fn threshold_strict_and_clock_ordered() {
        let mut r = json!({"threads":8,"time_s":180,"peak_rss_bytes":4294967295u64,"wall_s":1.,
            "state_digests":[{"time_s":90,"sha256":"a".repeat(64)},{"time_s":180,"sha256":"b".repeat(64)}]});
        check_budget(&r, 8, 180).unwrap();
        assert!(check_budget(&r, 1, 180).is_err());
        assert!(digests(&r, &[90, 180]).is_ok());
        assert!(digests(&r, &[180, 90]).is_err());
        assert!(digests(&r, &[180]).is_err());
        r["peak_rss_bytes"] = json!(1u64 << 32);
        assert!(check_budget(&r, 8, 180).is_err());
        r["state_digests"][0]["sha256"] = json!("short");
        assert!(digests(&r, &[90, 180]).is_err());
    }
}
