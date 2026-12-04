//! No-physics fixture: actual native Rule B/prepare_snapshot followed by actual transfer_q04.
#![allow(dead_code)]
use _metroflow_rust::{frozen_city::Matrix,qim_luti::{step,State}};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,path::Path,collections::BTreeMap};
type R<T> = Result<T,Box<dyn std::error::Error>>;
fn require(b:bool,s:&str)->R<()> {if b {Ok(())} else {Err(s.to_owned().into())}}
fn num(v:&Value)->R<f64> {v.as_f64().filter(|x|x.is_finite()&&*x>=0.).ok_or_else(||format!("nonnegative finite number required: {v}").into())}
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs"]
mod response;
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs"]
mod transfer;
const REPO:&str="/home/cosmosapjw/metroflow_q04_entry_closure_20261204";
const RAW:&str="/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204";
fn digest(b:&[u8])->String {format!("{:x}",Sha256::digest(b))}
fn read(path:&Path,consumed:&mut BTreeMap<String,String>)->R<Value> {
    let b=fs::read(path)?; consumed.insert(path.to_str().ok_or("path")?.into(),digest(&b));
    Ok(serde_json::from_slice(&b)?)
}
fn targets(m:&Value)->R<BTreeMap<String,f64>> {
    let mut out=BTreeMap::new();let labels=m["calendar"]["labels"].as_array().ok_or("labels")?;
    for row in m["calendar"]["targets"].as_array().ok_or("targets")? {
        let id=row[0].as_u64().ok_or("target id")? as usize;
        let g:String=serde_json::from_str(labels[id].as_str().ok_or("label")?)?;
        require(out.insert(g,num(&row[3])?).is_none(),"duplicate target")?;
    }
    Ok(out)
}
fn keep(path:&Path,v:&Value)->R<String> {
    use std::io::Write;
    let b=serde_json::to_vec(v)?;
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(&b)?;Ok(digest(&b))
}
fn main()->R<()> {
    let matrix_path=Path::new(REPO).join("scenarios/v1/release_matrix.json");
    let mut consumed=BTreeMap::new();
    read(&matrix_path,&mut consumed)?;
    let (matrix,_)=Matrix::load(&matrix_path).map_err(|e|e.to_string())?;
    let mut rows=Vec::new();
    for (job,id) in [("long_valley","valley_weekday_s7"),("long_river","river_weekday_s17"),("long_coastal","coastal_weekend_s41")] {
        let ep=Path::new(RAW).join("campaign_v1").join(job).join("epoch_0");
        let cp=read(&ep.join("checkpoint.json"),&mut consumed)?;
        let mut state:State=serde_json::from_value(read(&ep.join("state.json"),&mut consumed)?)?;
        let snapshot=read(&ep.join("snapshot.json"),&mut consumed)?;
        let access=read(&ep.join("day/access_0.json"),&mut consumed)?;
        let m=read(&ep.join("balanced/manifest.json"),&mut consumed)?;
        for (f,k) in [("day/access_0.json","access_sha256"),("balanced/manifest.json","manifest_sha256")] {
            let p=ep.join(f); require(cp["source"][k].as_str()==Some(consumed[p.to_str().ok_or("path")?].as_str()),"actual source byte identity")?;
        }
        for (f,k) in [("state.json","state_sha256"),("snapshot.json","snapshot_sha256")] {
            let p=ep.join(f); require(cp[k].as_str()==Some(consumed[p.to_str().ok_or("path")?].as_str()),"actual state/snapshot byte identity")?;
        }
        let p:response::Params=serde_json::from_value(cp["params"].clone())?;
        let prior_rate=num(&cp["latent_rate"])?;
        let service_cost=response::purpose_cost(&access,"service")?;
        let next_rate=response::update_rate(prior_rate,service_cost,&p)?;
        let case=matrix.cases.iter().find(|c|c.id==id).ok_or("case")?;
        // Explicit fixture intervention, not a claimed endogenous-growth outcome.
        state.config.increment=1001;
        let (next,next_snapshot,mut fresh,growth)=step(&matrix,case,&state,snapshot,&access).map_err(|e|e.to_string())?;
        let population:u64=next.stocks.iter().map(|s|s.residents()).sum();
        require(population==104001&&next.pending==0,"fixture must realize odd population104001")?;
        let before=targets(&fresh)?;
        let work=f64::min(if case.day=="weekday" {0.5} else {0.1}*population as f64,40000.);
        let school=if case.day=="weekday" {0.25*f64::min(0.2*population as f64,40000.)} else {0.};
        require((before["work"]-work).abs()<=1e-7,"fresh work continuous")?;
        require((before.get("school").copied().unwrap_or(0.)-school).abs()<=1e-7,"fresh school continuous")?;
        let out=Path::new(RAW).join("odd_population_preparation_check").join(job);
        fs::create_dir(&out)?;
        let fresh_hash=keep(&out.join("fresh_manifest.json"),&fresh)?;
        let state_hash=keep(&out.join("next_state.json"),&serde_json::to_value(&next)?)?;
        let snapshot_hash=keep(&out.join("next_snapshot.json"),&next_snapshot)?;
        let growth_hash=keep(&out.join("growth.json"),&growth)?;
        let tr=transfer::transfer_q04(&m,&mut fresh,&case.day,prior_rate,next_rate)?;
        let after=targets(&fresh)?;
        require(after["work"]==work.round(),"quantized work")?;
        require(after.get("school").copied().unwrap_or(0.)==school.round(),"quantized school")?;
        let moved_hash=keep(&out.join("transferred_manifest.json"),&fresh)?;
        rows.push(json!({"case":id,"day":case.day,"growth_fixture":1001,
          "fixture_override_is_not_calibrated_growth_observation":true,
          "population_before":cp["initial_population"],"population_after":population,
          "placed":growth["placed"],"pending":next.pending,"native_epoch":next.epoch,
          "fresh_targets":before,"continuous_expected":{"work":work,"school":school},
          "transferred_targets":after,"prior_rate":prior_rate,"next_rate":next_rate,
          "transfer":tr,"fresh_manifest_sha256":fresh_hash,"transferred_manifest_sha256":moved_hash,
          "next_state_sha256":state_hash,"next_snapshot_sha256":snapshot_hash,"growth_sha256":growth_hash,
          "passed":true}));
    }
    for f in ["crates/metroflow-rust/src/qim_luti.rs","crates/metroflow-rust/src/v1_prepare_city.rs",
        "crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs",
        "crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs",
        "artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json"] {
        let path=Path::new(REPO).join(f); consumed.insert(path.to_str().ok_or("path")?.into(),digest(&fs::read(path)?));
    }
    let lib="/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps/lib_metroflow_rust.rlib";
    consumed.insert(lib.into(),digest(&fs::read(lib)?));
    for (path,hash) in &consumed {require(digest(&fs::read(path)?)==*hash,"consumed input changed")?;}
    println!("{}",serde_json::to_string_pretty(&json!({"schema":"q04-odd-population-native-preparation-check-v1",
      "physical_days_launched":0,"actual_native_rule_b_and_snapshot_generator":true,
      "actual_transfer_q04":true,"scope":"fresh continuous quota followed by Q04 explicit quantization; not a physical-day result",
      "rows":rows,"consumed_sha256":consumed,"passed":true,"full_q04_completion":false}))?);
    Ok(())
}
