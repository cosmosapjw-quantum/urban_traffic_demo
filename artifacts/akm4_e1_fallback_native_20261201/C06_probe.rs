use serde_json::{json,Value};
use std::{fs,process::Command};
fn main(){
 let p="artifacts/akm4_e1_fallback_native_20261201/C05_candidate/e1.stdout.gz";
 let o=Command::new("gzip").args(["-dc",p]).output().unwrap();assert!(o.status.success());
 let probe:Value=serde_json::from_slice(&o.stdout).unwrap();
 let old:Value=serde_json::from_slice(&fs::read("/tmp/metroflow_e1_fallback_baseline.json").unwrap()).unwrap();
 let groups=probe["groups"].as_array().unwrap();assert_eq!(groups.len(),2);
 let mut rows=Vec::new();
 for group in groups{
  for a in group["arms"].as_array().unwrap(){
   assert_eq!(a["status"],"executed","{a}");
   let r=&a["refinement"];
   assert!(r["actual_steps"].as_u64().unwrap()<=r["step_bound"].as_u64().unwrap());
   assert_eq!(a["den"],16);
   assert_eq!(a["against_rk4"]["unmatched"],0);
   if group["case"]=="diverge" && r["max_depth"]==0 {
    let g=old["groups"].as_array().unwrap().iter().find(|g|g["case"]=="diverge").unwrap();
    let b=g["arms"].as_array().unwrap().iter().find(|b|b["den"]==16).unwrap();
    assert_eq!(a["receipt"],b["receipt"]);assert_eq!(a["audit"],b["audit"]);
   }
   rows.push(json!({"case":group["case"],"den":a["den"],"depth":r["max_depth"],
    "cdf_pass":a["against_rk4"]["cdf_pass"],"raw_pass":a["against_rk4"]["raw_rank_flux_pass"],
    "p95_s":a["against_rk4"]["matched_p95_s"],"steps":r["actual_steps"],
    "fallback_steps":a["audit"]["fallback_steps"],"shortened_steps":r["shortened_steps"],
    "fallback_max_duration_s":r["fallback_max_duration_s"],
    "fallback_rk4_checks":r["fallback_independent_rk4_checks"],
    "max_fallback_rk4_difference":r["max_fallback_rk4_difference"]}));
  }
 }
 assert_eq!(rows.len(),4);
 println!("{}",json!({"status":"PROBE_EXECUTED","all_four_arms_succeeded":true,
  "depth0_receipt_and_audit_equal_frozen":true,"all_steps_bounded":true,"rows":rows}));
}
