use metroflow_headless::akm3::dynamic_carriers::connected_scale as k09;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::{BufWriter, Write},
    path::Path,
};
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn pin(path: &str) -> Result<(), String> {
    let h = format!("{:x}", Sha256::digest(read(path)?));
    if h != "7b96562f67c1ee615363debf116b08ed034077d75b2ccf8006e5a994ac068e76" {
        return Err("K08 matrix identity".into());
    }
    Ok(())
}
fn config(n: &str, step: &str, stress: &str) -> Result<k09::Config, String> {
    Ok(k09::Config {
        population: n.parse().map_err(|_| "bad population")?,
        step: step.parse().map_err(|_| "bad step")?,
        stress: stress.parse().map_err(|_| "bad stress")?,
    })
}
fn raw(e: &k09::Execution, path: &str) -> Result<(), String> {
    let f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    serde_json::to_writer(&mut w, e).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    w.get_ref().sync_all().map_err(|e| e.to_string())?;
    Ok(())
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let value:Value=match a.as_slice(){
 [m,manifest,k08,n,step,stress,out,cp] if m=="run"||m=="resume"=>{
  pin(k08)?;let p=k09::build(config(n,step,stress)?,&read(manifest)?)?;
  let c=if cp=="-"{None}else{Some(Path::new(cp))};
  let e=k09::execute_window(p,true,if m=="run"{c}else{None},if m=="resume"{c}else{None})?;
  if out!="-"{raw(&e,out)?;}
  k09::receipt(&e)?
 },
 [m,manifest,k08] if m=="bench"=>{
  pin(k08)?;let bytes=read(manifest)?;let mut rows=vec![];let mut reference=None;
  for pair in 0..3{
   for indexed in if pair%2==0{[false,true]}else{[true,false]}{
    let p=k09::build(k09::Config{population:1000,step:4,stress:false},&bytes)?;
    let e=k09::execute_window(p,indexed,None,None)?;
    let h=e.physical.state_sha.clone();if reference.as_ref().is_some_and(|x|x!=&h){return Err("same physical state mismatch".into());}reference=Some(h.clone());
    rows.push(json!({"pair":pair,"indexed":indexed,"wall_s":e.wall_s,"physical_sha256":h,"index_work":e.index_work,"road_work":e.work}));
   }
  }
  json!({"schema":"metroflow_akm3_k09_bench_v0","status":"EXACT_SAME_PHYSICS","same_physics":true,"scope":"1000 linked residents 06:00–20:00, includes state init, actual physical window, three validation snapshots; excludes plan generation/output","trials":rows})
 },
 _=>return Err("usage: metroflow-akm3-k09 run|resume MANIFEST K08_MATRIX POPULATION STEP STRESS RAW_OR_- CHECKPOINT_OR_- | bench MANIFEST K08_MATRIX".into())
 };
    println!(
        "{}",
        serde_json::to_string(&value).map_err(|e| e.to_string())?
    );
    Ok(())
}
