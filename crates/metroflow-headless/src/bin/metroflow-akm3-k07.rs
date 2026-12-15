use metroflow_headless::akm3::dynamic_carriers as k07;
use std::path::Path;
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let v=match a.as_slice(){
 [m,manifest,k06,dir] if m=="matrix"=>k07::matrix(&read(manifest)?,&read(k06)?,Path::new(dir))?,
 [m,manifest,k06] if m=="bench"=>k07::bench(&read(manifest)?,&read(k06)?)?,
 [m,raw] if m=="summary"=>k07::summary(&read(raw)?)?,
 [m,input,tick,cp] if m=="checkpoint"=>{let x:k07::Input=serde_json::from_slice(&read(input)?).map_err(|e|e.to_string())?;let t=tick.parse::<u64>().map_err(|_|"invalid checkpoint tick")?;serde_json::to_value(k07::execute(&x,k07::CalendarMode::Indexed,Some((Path::new(cp),t)),None)?).map_err(|e|e.to_string())?},
 [m,input,cp] if m=="resume"=>{let x:k07::Input=serde_json::from_slice(&read(input)?).map_err(|e|e.to_string())?;serde_json::to_value(k07::execute(&x,k07::CalendarMode::Indexed,None,Some(Path::new(cp)))?).map_err(|e|e.to_string())?},
 [m,name,step] if m=="small"=>serde_json::to_value(k07::execute(&k07::small(name,step.parse::<u64>().map_err(|_|"bad step")?)?,k07::CalendarMode::Indexed,None,None)?).map_err(|e|e.to_string())?,
 _=>return Err("usage: metroflow-akm3-k07 matrix MANIFEST K06 CPDIR | bench MANIFEST K06 | summary MATRIX | resume INPUT CP | checkpoint INPUT TICK CP | small NAME STEP".into())
 };
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
