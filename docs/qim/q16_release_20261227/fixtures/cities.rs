use std::{env,fs,path::Path};
use serde_json::Value;
fn rows(dir:&Path,name:&str)->Vec<(f64,String)>{
 let v:Value=serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap();
 v["state_digests"].as_array().unwrap().iter().map(|r|(r["time_s"].as_f64().unwrap(),r["sha256"].as_str().unwrap().to_string())).collect()
}
#[test]fn city_repeats(){
 let root=env::var("C09").unwrap();
 for k in ["coastal_weekend_s41","river_weekday_s17","valley_weekday_s7"] {
  let dir=Path::new(&root).join("city_traffic/three_city_contract").join(k);
  let a=rows(&dir,"rep1_86400.json");
  assert_eq!(a.iter().map(|x|x.0).collect::<Vec<_>>(),vec![28800.,43200.,86400.]);
  for n in 2..=3{assert_eq!(a,rows(&dir,&format!("rep{n}_86400.json")));}
  assert_eq!(&a[0..1],&rows(&dir,"save_28800.json"));
  assert_eq!(&a[2..3],&rows(&dir,"resume_28800.json"));
  println!("{k} repeat=3 observations=3 checkpoint=28800 resume=86400");
 }
}
