use _metroflow_rust::akm_d07::{self, g07};
use _metroflow_rust::akm_d08;
use serde_json::json;
use sha2::{Digest, Sha256};
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build()?;
    let value=pool.install(||->Result<serde_json::Value,Box<dyn std::error::Error+Send+Sync>>{
        match args.as_slice(){
            []=>Ok(g07::execute()?),
            [flag,path] if flag=="--summary"=>Ok(g07::summarize(&std::fs::read(path)?)?),
            [x] if x=="--legacy"=>{
                let (a,r)=akm_d07::execute(akm_d07::Config{interarrival_s:4,bypass:true,reroute:true,seed:7},1800,None)?;
                let (b,s)=akm_d08::execute(akm_d08::Config{bypass:true,endogenous:true,seed:7},3,None)?;
                Ok(json!({"d07_checkpoint_sha256":sha(&a),"d08_checkpoint_sha256":sha(&b),"d07":r,"d08":s}))
            }
            _=>Err("usage: metroflow-akm2-g07 [--legacy | --summary RECEIPT]".into())
        }
    }).map_err(|e|e.to_string())?;
    println!("{}", serde_json::to_string(&value)?);
    Ok(())
}
