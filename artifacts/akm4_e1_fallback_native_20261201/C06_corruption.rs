// External behavioral regression: altered claims must be rejected by the native CLI.
use serde_json::{json,Value};
use std::{fs,path::PathBuf,process::{Command,ExitCode}};
fn main()->ExitCode{
 let args:Vec<String>=std::env::args().collect();assert_eq!(args.len(),2);
 let out=PathBuf::from(&args[1]);fs::create_dir(&out).unwrap();
 let source="artifacts/akm3_k06_timetable_20261129/C07_matrix.json";
 let original:Value=serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
 let mut rows=Vec::new();let mut erroneously_accepted=0;
 for kind in ["release_claim","source_claim","phantom_unselected_cargo"]{
  let mut value=original.clone();
  match kind{
   "release_claim"=>value["release_accepted"]=json!(true),
   "source_claim"=>value["source_sha256"]=json!("0".repeat(64)),
   _=>{
    let row=value["arms"][0]["receipt"]["freight"]["rows"].as_array_mut().unwrap()
      .iter_mut().find(|r|r["assigned_g"]==0).unwrap();
    row["loaded_run"]=json!("phantom-load");row["arrival_tick"]=json!(1);
   }
  }
  let path=out.join(format!("{kind}.json"));fs::write(&path,serde_json::to_vec(&value).unwrap()).unwrap();
  let r=Command::new("target/release/metroflow-akm3-k06").args(["audit-receipt",
   "artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json",
   "artifacts/akm2_g06_service_certificate_20261129/C07_service.json",
   "artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json"])
   .arg(&path).args(["1","scalar"]).output().unwrap();
  fs::write(out.join(format!("{kind}.stdout")), &r.stdout).unwrap();
  fs::write(out.join(format!("{kind}.stderr")), &r.stderr).unwrap();
  if r.status.success(){erroneously_accepted+=1;}
  rows.push(json!({"mutation":kind,"exit_code":r.status.code(),"rejected":!r.status.success()}));
 }
 let report=json!({"expected":"reject all three mutated targets","erroneously_accepted":erroneously_accepted,"rows":rows});
 fs::write(out.join("RESULT.json"),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
 println!("{report}");
 if erroneously_accepted==0 {ExitCode::SUCCESS}else{ExitCode::from(1)}
}
