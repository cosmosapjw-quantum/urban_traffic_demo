#!/usr/bin/env python3
"""L6 patch: qim_luti module wiring, chain lineage of the multimodal input, metroflow-qim-luti binary."""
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
sub(L, """        .filter(|(i, j)| plan.placed[*i] > 0 || added[*i] > 0 || j.eligible && j.score > 0. && false)
        .map(|(i, j)|""", """        .filter(|(i, _)| plan.placed[*i] > 0 || added[*i] > 0)
        .map(|(i, j)|""")
sub(L, """        let mut stocks = vec![("p", 100, 100), ("q", 100, 100)];
        for k in 0..9 {
            stocks.push((["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"][k], 100, 200));
        }
        let mut st = state(stocks, "A");""", """        let mut stocks: Vec<(&str, u64, u64)> = ["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"].iter().map(|&a| (a, 100, 200)).collect();
        stocks.push(("p", 100, 100));
        stocks.push(("q", 100, 100));
        let mut st = state(stocks, "A");""")
sub(L, """                score: match s.id.as_str() { "p" => sp, "q" => sq, _ => 10. + s.id.len() as f64 * 0. + (s.id.as_bytes()[1] - b'0') as f64 }, se: 0.5 }).collect()""",
    """                score: match s.id.as_str() { "p" => sp, "q" => sq, _ => 10. + (s.id.as_bytes()[1] - b'0') as f64 }, se: 0.5 }).collect()""")

sub("lib.rs", """#[cfg(feature="native-cli")]
pub mod lagged_growth;""", """#[cfg(feature="native-cli")]
pub mod lagged_growth;
#[cfg(feature="native-cli")]
pub mod qim_luti;""")

P = "qim_mm_prepare.rs"
sub(P, """        if growth["status"].as_str() != Some("APPLIED") || growth["next_city_identity"] != st["city_identity"] {
            return Err(bad("lineage: the growth step did not produce this manifest's city"));
        }
        // ... and it started from the frozen city (D08's native snapshot identity of the case)
        let (_, start) = native_snapshot(root, case, matrix)?;
        if growth["city_identity"].as_str() != Some(start.identity.as_str()) {
            return Err(bad("lineage: the growth step did not start from the frozen city"));
        }""", """        // One growth summary, or a multi-epoch chain `{"chain": [epoch 1, ..., epoch n]}` of APPLIED
        // steps, each starting from the city the previous one produced (qim-luti-v1).
        let chain: Vec<&Value> = match growth.get("chain").and_then(|c| c.as_array()) {
            Some(c) if !c.is_empty() => c.iter().collect(),
            Some(_) => return Err(bad("lineage: empty growth chain")),
            None => vec![growth],
        };
        for (k, g) in chain.iter().enumerate() {
            if g["status"].as_str() != Some("APPLIED") || (k > 0 && g["city_identity"] != chain[k - 1]["next_city_identity"]) {
                return Err(bad("lineage: the growth chain is not a sequence of applied steps"));
            }
        }
        let (first, last) = (chain[0], chain[chain.len() - 1]);
        if last["next_city_identity"] != st["city_identity"] {
            return Err(bad("lineage: the growth step did not produce this manifest's city"));
        }
        // ... and it started from the frozen city (D08's native snapshot identity of the case)
        let (_, start) = native_snapshot(root, case, matrix)?;
        if first["city_identity"].as_str() != Some(start.identity.as_str()) {
            return Err(bad("lineage: the growth step did not start from the frozen city"));
        }""")
sub(P, """        lineage_json = json!({"base_city_identity": city.identity, "base_manifest_static_identity": bs["identity"],
            "growth_summary_sha256": frozen_city::hash(&serde_json::to_vec(growth).map_err(je)?),
            "growth_model": growth["growth_model"], "next_city_identity": st["city_identity"]});""", """        lineage_json = if growth.get("chain").is_some() {
            let shas = chain.iter().map(|g| serde_json::to_vec(g).map(|v| frozen_city::hash(&v)).map_err(je)).collect::<CoreResult<Vec<_>>>()?;
            json!({"base_city_identity": city.identity, "base_manifest_static_identity": bs["identity"], "epochs": chain.len(),
                "chain_sha256": shas, "growth_model": last["growth_model"], "next_city_identity": st["city_identity"]})
        } else {
            json!({"base_city_identity": city.identity, "base_manifest_static_identity": bs["identity"],
                "growth_summary_sha256": frozen_city::hash(&serde_json::to_vec(growth).map_err(je)?),
                "growth_model": growth["growth_model"], "next_city_identity": st["city_identity"]})
        };""")

cargo = WT / "crates/metroflow-rust/Cargo.toml"
t = cargo.read_text()
old = """[[bin]]
name = "metroflow-qim-luti-step"
path = "src/bin/metroflow-qim-luti-step.rs"
required-features = ["native-cli"]
"""
assert t.count(old) == 1
t = t.replace(old, old + """
[[bin]]
name = "metroflow-qim-luti"
path = "src/bin/metroflow-qim-luti.rs"
required-features = ["native-cli"]
""")
cargo.write_text(t)

(S / "bin/metroflow-qim-luti.rs").write_text(r'''//! Multi-epoch causal LUTI on QIM-KW multimodal days (`qim-luti-v1`, see `qim_luti`).
//! usage:
//!   metroflow-qim-luti init ROOT MATRIX CONFIG_JSON DIR
//!       epoch 0: DIR/state_0.json, snapshot_0.json, manifest_0.dt5.json, mm_0.json
//!   metroflow-qim-luti step ROOT MATRIX DIR N ACCESS_JSON
//!       reads DIR/state_N.json, snapshot_N.json and the completed day's ACCESS_JSON (run on
//!       manifest_N with mm_N); writes DIR/state_{N+1}.json, snapshot_{N+1}.json,
//!       manifest_{N+1}.dt5.json, mm_{N+1}.json (lineage: the growth chain) and summary_{N+1}.json
//! Every file is created new (never overwritten). The transport day runs in its own process.
use _metroflow_rust::frozen_city::Matrix;
use _metroflow_rust::qim_luti::{init, step, Config, State};
use _metroflow_rust::qim_mm_prepare::{prepare_lineage, Service};
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;
use std::time::Instant;

type R<T> = Result<T, Box<dyn std::error::Error>>;
fn read(p: &Path) -> R<Value> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn write(p: &Path, v: &Value) -> R<()> {
    let f = OpenOptions::new().write(true).create_new(true).open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut w = BufWriter::new(f);
    serde_json::to_writer(&mut w, v)?;
    w.flush()?;
    Ok(())
}

fn main() -> R<()> {
    let a: Vec<String> = std::env::args().collect();
    let t0 = Instant::now();
    match a.get(1).map(|s| s.as_str()) {
        Some("init") if a.len() == 6 => {
            let root = Path::new(&a[2]);
            let (matrix, _) = Matrix::load(Path::new(&a[3]))?;
            let config: Config = serde_json::from_value(read(Path::new(&a[4]))?)?;
            let case = matrix.cases.iter().find(|c| c.id == config.case).ok_or("unknown case")?;
            let dir = Path::new(&a[5]);
            std::fs::create_dir_all(dir)?;
            let (state, snapshot, manifest) = init(root, &matrix, case, config.clone()).map_err(|e| e.to_string())?;
            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&config.service).map_err(|e| e.to_string())?, config.bridge_urban, None)
                .map_err(|e| e.to_string())?;
            write(&dir.join("snapshot_0.json"), &snapshot)?;
            write(&dir.join("manifest_0.dt5.json"), &manifest)?;
            write(&dir.join("mm_0.json"), &mm)?;
            write(&dir.join("state_0.json"), &serde_json::to_value(&state)?)?;
            println!("{}", json!({"epoch": 0, "city_identity": state.city_identity, "manifest_static_identity": state.manifest_static_identity,
                "mm_identity": mm["identity"], "seconds": t0.elapsed().as_secs_f64()}));
        }
        Some("step") if a.len() == 7 => {
            let root = Path::new(&a[2]);
            let (matrix, _) = Matrix::load(Path::new(&a[3]))?;
            let dir = Path::new(&a[4]);
            let n: u32 = a[5].parse()?;
            let state: State = serde_json::from_value(read(&dir.join(format!("state_{n}.json")))?)?;
            if state.epoch != n {
                return Err("state epoch".into());
            }
            let case = matrix.cases.iter().find(|c| c.id == state.config.case).ok_or("unknown case")?;
            let snapshot = read(&dir.join(format!("snapshot_{n}.json")))?;
            let access = read(Path::new(&a[6]))?;
            let (next, snap, manifest, summary) = step(&matrix, case, &state, snapshot, &access).map_err(|e| e.to_string())?;
            let grow_s = t0.elapsed().as_secs_f64();
            let base = read(&dir.join("manifest_0.dt5.json"))?;
            let chain = json!({"chain": next.chain});
            let mm = prepare_lineage(root, &matrix, case, &manifest, Service::parse(&state.config.service).map_err(|e| e.to_string())?,
                state.config.bridge_urban, Some((&chain, &base))).map_err(|e| e.to_string())?;
            let m = n + 1;
            write(&dir.join(format!("snapshot_{m}.json")), &snap)?;
            write(&dir.join(format!("manifest_{m}.dt5.json")), &manifest)?;
            write(&dir.join(format!("mm_{m}.json")), &mm)?;
            let mut summary = summary;
            summary["timing_s"] = json!({"growth_and_demand": grow_s, "total": t0.elapsed().as_secs_f64()});
            summary["mm_identity"] = mm["identity"].clone();
            write(&dir.join(format!("summary_{m}.json")), &summary)?;
            write(&dir.join(format!("state_{m}.json")), &serde_json::to_value(&next)?)?;
            println!("{}", json!({"epoch": m, "placed": summary["placed"], "pending": summary["pending"], "projects": summary["projects"],
                "eligible": summary["eligible_blocks"], "next_city_identity": summary["next_city_identity"], "seconds": t0.elapsed().as_secs_f64()}));
        }
        _ => return Err("usage: metroflow-qim-luti init ROOT MATRIX CONFIG_JSON DIR | step ROOT MATRIX DIR N ACCESS_JSON".into()),
    }
    Ok(())
}
''')
print("patched l6")
