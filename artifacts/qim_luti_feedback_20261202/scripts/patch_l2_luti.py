#!/usr/bin/env python3
"""L2 patch (LUTI side): prior-day transit rule as the campaign service (`prior:<rule>`)."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

L = "qim_luti.rs"
sub(L, '''        crate::qim_mm_prepare::Service::parse(&self.service)?;
        Ok(())''', '''        match self.service.strip_prefix("prior:") {
            Some(r) if ["load", "denied", "delay", "marginal"].contains(&r) => {}
            Some(_) => return Err(bad("LUTI config: prior:load|denied|delay|marginal")),
            None => {
                crate::qim_mm_prepare::Service::parse(&self.service)?;
            }
        }
        Ok(())''')
sub(L, '''    /// Bus service of every epoch (`metroflow-qim-mm-prepare` SERVICE).
    pub service: String,''', '''    /// Bus service of every epoch (`metroflow-qim-mm-prepare` SERVICE), or `prior:<rule>`: the
    /// arterial-base lines on day 0, then each epoch's upgrade chosen by the transit-plan rule
    /// from the previous epoch's completed day.
    pub service: String,''')
sub(L, '''    pub doors: BTreeMap<String, String>,
}

impl State {''', '''    pub doors: BTreeMap<String, String>,
    /// Bus service of each epoch's day (index = epoch).
    #[serde(default)]
    pub services: Vec<String>,
}

impl State {
    /// Service of the day of this epoch.
    pub fn service(&self) -> String {
        self.services.get(self.epoch as usize).cloned().unwrap_or_else(|| self.config.service.clone())
    }''')
sub(L, '''        last_projects: Vec::new(),
        doors: city.doors,
    };
    s.check()?;''', '''        last_projects: Vec::new(),
        doors: city.doors,
        services: vec![if config_prior(&s_cfg_service) { "arterial-base".to_string() } else { s_cfg_service.clone() }],
    };
    s.check()?;''')
sub(L, '''pub fn init(root: &Path, matrix: &Matrix, case: &Case, config: Config) -> CoreResult<(State, Value, Value)> {
    config.check()?;''', '''fn config_prior(s: &str) -> bool {
    s.starts_with("prior:")
}

pub fn init(root: &Path, matrix: &Matrix, case: &Case, config: Config) -> CoreResult<(State, Value, Value)> {
    config.check()?;
    let s_cfg_service = config.service.clone();''')
sub(L, '''        Some(_) => return Err(bad("LUTI config: prior:load|denied|delay|marginal")),''', '''        Some(_) => return Err(bad("LUTI config: prior:load|denied|delay|marginal")),''')

B = "bin/metroflow-qim-luti.rs"
sub(B, '''            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&config.service).map_err(|e| e.to_string())?, config.bridge_urban, None)
                .map_err(|e| e.to_string())?;''', '''            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&state.service()).map_err(|e| e.to_string())?, config.bridge_urban, None)
                .map_err(|e| e.to_string())?;''')
sub(B, '''        Some("step") if a.len() == 7 => {''', '''        Some("step") if a.len() == 7 || a.len() == 8 => {''')
sub(B, '''            let (next, snap, manifest, summary) = step(&matrix, case, &state, snapshot, &access).map_err(|e| e.to_string())?;
            let grow_s = t0.elapsed().as_secs_f64();
            let base = read(&dir.join("manifest_0.dt5.json"))?;
            let chain = json!({"chain": next.chain});
            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&state.config.service).map_err(|e| e.to_string())?,
                state.config.bridge_urban, Some((&chain, &base))).map_err(|e| e.to_string())?;''', '''            let (mut next, snap, manifest, summary) = step(&matrix, case, &state, snapshot, &access).map_err(|e| e.to_string())?;
            let grow_s = t0.elapsed().as_secs_f64();
            // Transit plan of the next day: fixed service, or the prior-day rule on day N's report.
            let mut summary = summary;
            let service = match state.config.service.strip_prefix("prior:") {
                Some(rule) => {
                    let report = read(Path::new(a.get(7).ok_or("prior:<rule> needs the day report of epoch N")?))?;
                    let mm_n = read(&dir.join(format!("mm_{n}.json")))?;
                    let periods: Vec<(f64, f64, f64)> = serde_json::from_value(mm_n["service"]["design"]["periods"].clone())?;
                    let stats = chain_stats(&report).map_err(|e| e.to_string())?;
                    let (chains, rec) = select(rule, &stats, mean_headway(&periods)).map_err(|e| e.to_string())?;
                    summary["transit_plan"] = rec;
                    service_id(&chains)
                }
                None => state.config.service.clone(),
            };
            summary["next_service"] = json!(service);
            next.services.push(service.clone());
            if let Some(last) = next.chain.last_mut() {
                *last = summary.clone();
            }
            let base = read(&dir.join("manifest_0.dt5.json"))?;
            let chain = json!({"chain": next.chain});
            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&service).map_err(|e| e.to_string())?,
                state.config.bridge_urban, Some((&chain, &base))).map_err(|e| e.to_string())?;''')
sub(B, '''            let mut summary = summary;
            summary["timing_s"]''', '''            summary["timing_s"]''')
sub(B, '''use _metroflow_rust::qim_mm_prepare::{prepare_lineage, Service};''', '''use _metroflow_rust::qim_mm_prepare::{prepare_lineage, Service};
use _metroflow_rust::transit_plan::{chain_stats, mean_headway, select, service_id};''')
sub(B, '''//!   metroflow-qim-luti step ROOT MATRIX DIR N ACCESS_JSON''', '''//!   metroflow-qim-luti step ROOT MATRIX DIR N ACCESS_JSON [DAY_REPORT_JSON]''')

# standalone planner
(S / "bin/metroflow-qim-transit-plan.rs").write_text(r'''//! Prior-day transit plan (`transit_plan`): chains to upgrade on the next day from a completed
//! day's run report and its multimodal input. usage: metroflow-qim-transit-plan REPORT MM_INPUT RULE
use _metroflow_rust::transit_plan::{chain_stats, mean_headway, select, service_id};
use serde_json::Value;
use std::fs::File;
use std::io::BufReader;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 4 {
        return Err("usage: metroflow-qim-transit-plan REPORT MM_INPUT RULE".into());
    }
    let report: Value = serde_json::from_reader(BufReader::new(File::open(&a[1])?))?;
    let mm: Value = serde_json::from_reader(BufReader::new(File::open(&a[2])?))?;
    let periods: Vec<(f64, f64, f64)> = serde_json::from_value(mm["service"]["design"]["periods"].clone())?;
    let stats = chain_stats(&report).map_err(|e| e.to_string())?;
    let (chains, mut rec) = select(&a[3], &stats, mean_headway(&periods)).map_err(|e| e.to_string())?;
    rec["service"] = serde_json::json!(service_id(&chains));
    println!("{}", serde_json::to_string(&rec)?);
    Ok(())
}
''')
cargo = WT / "crates/metroflow-rust/Cargo.toml"
t = cargo.read_text()
old = """[[bin]]
name = "metroflow-qim-luti"
path = "src/bin/metroflow-qim-luti.rs"
required-features = ["native-cli"]
"""
assert t.count(old) == 1
t = t.replace(old, old + """
[[bin]]
name = "metroflow-qim-transit-plan"
path = "src/bin/metroflow-qim-transit-plan.rs"
required-features = ["native-cli"]
""")
cargo.write_text(t)
print("patched l2 luti")
