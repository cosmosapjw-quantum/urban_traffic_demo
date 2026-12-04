//! No-physics audit: imports the production response and transfer kernels unchanged.
#![allow(dead_code)]
use serde_json::{json, Value};
use sha2::{Digest,Sha256};
use std::{fs,path::Path,collections::BTreeMap};
type R<T> = Result<T,Box<dyn std::error::Error>>;
fn require(b:bool,s:&str)->R<()> { if b {Ok(())} else {Err(s.to_owned().into())} }
fn num(v:&Value)->R<f64> { v.as_f64().filter(|x|x.is_finite()&&*x>=0.).ok_or_else(||format!("nonnegative finite number required: {v}").into()) }
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs"]
mod response;
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs"]
mod transfer;
const REPO:&str="/home/cosmosapjw/metroflow_q04_entry_closure_20261204";
const RAW:&str="/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204";
fn digest(b:&[u8])->String {format!("{:x}",Sha256::digest(b))}
fn read(path:&Path, consumed:&mut BTreeMap<String,String>)->R<Value> {
    let b=fs::read(path)?;
    consumed.insert(path.to_str().ok_or("path")?.into(),digest(&b));
    Ok(serde_json::from_slice(&b)?)
}
fn projection(mm:&Value)->Value {
    let mut v=serde_json::Map::new();
    for k in ["manifest_static_identity","rules","nodes","xy","walk","bike","doors","service"] {
        v.insert(k.into(),mm[k].clone());
    }
    v.insert("closures".into(),mm.get("closures").cloned().unwrap_or(json!([])));
    Value::Object(v)
}
fn main()->R<()> {
    let mut consumed=BTreeMap::new();
    let anchor_ep=Path::new(RAW).join("campaign_v1/witness_h0a0/epoch_0");
    let anchor_cp=read(&anchor_ep.join("checkpoint.json"),&mut consumed)?;
    let p:response::Params=serde_json::from_value(anchor_cp["params"].clone())?;
    require(p.alpha==0.5&&p.r0==0.15,"frozen params")?;
    let mut reports=Vec::new();
    for arm in ["witness_h0a0","witness_h1a0"] {
        let ep=Path::new(RAW).join("campaign_v1").join(arm).join("epoch_0");
        let cp=read(&ep.join("checkpoint.json"),&mut consumed)?;
        let rec=read(&ep.join("receipt.json"),&mut consumed)?;
        let m=read(&ep.join("balanced/manifest.json"),&mut consumed)?;
        let mm=read(&ep.join("balanced/mm.json"),&mut consumed)?;
        let access=read(&ep.join("day/access_0.json"),&mut consumed)?;
        let _day=read(&ep.join("day/day.json"),&mut consumed)?;
        for (f,k) in [("balanced/manifest.json","manifest_sha256"),("balanced/mm.json","mm_sha256"),("day/access_0.json","access_sha256"),("day/day.json","day_sha256")] {
            let path=ep.join(f); let key=path.to_str().ok_or("path")?;
            require(cp["source"][k].as_str()==Some(consumed[key].as_str()),"checkpoint source byte binding")?;
            require(rec["source"][k]==cp["source"][k],"receipt source binding")?;
        }
        require(cp["params"]==anchor_cp["params"]&&num(&cp["latent_rate"])?==p.r0,"common params/r0")?;
        let c=response::purpose_cost(&access,"service")?.ok_or("missing service")?;
        require(rec["metrics"]["service_cost_s"].as_f64()==Some(c),"actual cost readback")?;
        let pop=num(&m["calendar"]["config"][0])?;
        require(pop==103000.,"fixed population")?;
        let phi=response::service_propensity(c,&p)?;
        let lo=p.r0.min(phi); let hi=p.r0.max(phi);
        let q0=(pop*p.r0).round();
        let qlo=(pop*lo).round(); let qhi=(pop*hi).round();
        let strict_lower=pop*lo>q0-0.5; let strict_upper=pop*hi<q0+0.5;
        let mut rate=p.r0; let mut initial12=Vec::new(); let mut fixedpoint=None;
        let mut all_integer=true; let mut all_interval=true; let mut physical_equal=true;
        let mut current=m.clone(); let mut first_transfer=Value::Null;
        for n in 1..=10000 {
            let prior=rate;
            rate=response::update_rate(prior,Some(c),&p)?;
            all_integer &= (pop*rate).round()==q0;
            all_interval &= rate>=lo&&rate<=hi;
            if fixedpoint.is_none()&&rate.to_bits()==prior.to_bits() {fixedpoint=Some(n);}
            if n<=12 {
                let mut next=current.clone();
                let tr=transfer::transfer_q04(&current,&mut next,"weekday",prior,rate)?;
                let equal=next==m;
                physical_equal &= equal;
                if n==1 {first_transfer=tr.clone();}
                initial12.push(json!({"n":n,"rate":rate,"rate_bits":format!("{:016x}",rate.to_bits()),
                    "continuous_requested":pop*rate,"integer_requested":(pop*rate).round(),
                    "manifest_exactly_unchanged":equal,"transfer":tr}));
                current=next;
            }
        }
        // The MM parser's complete declared input fields are unchanged by the
        // response metadata write. Identity is an output/restart binding only.
        let mut meta=mm.clone();
        meta["full_q04_response"]=json!({"schema":"full_q04_response_application_v1","prior_rate":p.r0,"next_rate":rate});
        meta["identity"]=json!("");
        meta["identity"]=json!(digest(&serde_json::to_vec(&meta)?));
        let physics_equal=projection(&meta)==projection(&mm);
        let id_changed=meta["identity"]!=mm["identity"];
        let mut profiles=Vec::new();
        let labels=m["calendar"]["labels"].as_array().ok_or("labels")?;
        for t in m["calendar"]["targets"].as_array().ok_or("targets")? {
            let g=t[0].as_u64().ok_or("purpose")? as usize;
            let outward=t[1].as_u64().ok_or("profile")? as usize;
            let inward=t[2].as_u64().ok_or("profile")? as usize;
            profiles.push(json!({"purpose":labels[g],"quota":t[3],
               "outward":m["calendar"]["profiles"][outward],"return":m["calendar"]["profiles"][inward]}));
        }
        reports.push(json!({"arm":arm,"service_cost_s":c,"anchor_s":p.service_anchor_s,
            "cost_relief_s":p.service_anchor_s-c,"theta_s":p.theta_s,"target_rate":phi,
            "population":pop,"r0":p.r0,"alpha":p.alpha,"target_continuous_requested":pop*phi,
            "stationary_request_shift":pop*(phi-p.r0),
            "lipschitz_request_shift_upper":pop*p.r0*(c-p.service_anchor_s).abs()/(4.*p.theta_s),
            "interval_rate":[lo,hi],"interval_product":[pop*lo,pop*hi],
            "rounding_cell":[q0-0.5,q0+0.5],"endpoint_rounded":[qlo,qhi],
            "strict_cell_containment":strict_lower&&strict_upper,"all_10000_updates_round_same":all_integer,
            "all_10000_updates_in_interval":all_interval,"first_float_fixed_point_update":fixedpoint,
            "first12_manifest_exactly_unchanged":physical_equal,"mm_physical_projection_unchanged":physics_equal,
            "metadata_changes_identity":id_changed,"first12":initial12,
            "targets_and_profiles":profiles,"windows":m["static"]["windows"],
            "passed":strict_lower&&strict_upper&&all_integer&&all_interval&&physical_equal&&physics_equal&&id_changed}));
    }
    for f in ["crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs",
      "crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs",
      "crates/metroflow-rust/src/bin/qim_adaptive_growth/full_q04.rs",
      "crates/metroflow-rust/src/bin/qim_adaptive_growth/mod.rs",
      "crates/metroflow-rust/src/v1_qim_mm.rs","crates/metroflow-rust/src/v1_qim_engine.rs",
      "artifacts/qim_q04_entry_closure_20261204/full_q04_contract.json"] {
        let path=Path::new(REPO).join(f);consumed.insert(path.to_str().ok_or("path")?.into(),digest(&fs::read(&path)?));
    }
    for (p,h) in &consumed {require(digest(&fs::read(p)?)==*h,"consumed file changed during check")?;}
    let base=103000.*p.r0;
    let threshold=|n:i32| {
        let gain=if n<0 {1.} else {1.-0.5f64.powi(n)};
        let x=1./(base*gain);
        p.theta_s*((1.+x)/(1.-x)).ln()
    };
    let pass=reports.iter().all(|x|x["passed"]==true);
    println!("{}",serde_json::to_string_pretty(&json!({
      "schema":"metroflow-full-q04-v1-native-deadzone-check-v1","scientific_runtime":"Rust",
      "physical_days_launched":0,"uses_actual_response_and_transfer_source":true,
      "passed_arithmetic_and_manifest_checks":pass,"full_q04_completion":false,
      "authority":"v1 failure analysis; not an alternative acceptance criterion",
      "exact_real_first_half_person_threshold_cost_relief_s":{
        "stationary":threshold(-1),"n10":threshold(10),"n12":threshold(12)},
      "arms":reports,"consumed_sha256":consumed
    }))?);
    require(pass,"deadzone check failed")
}
