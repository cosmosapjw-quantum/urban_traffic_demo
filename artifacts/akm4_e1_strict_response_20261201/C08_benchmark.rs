// Native measurement orchestration: matched complete outputs, fresh processes.
use serde_json::{json,Value};
use std::{env,fs,path::Path,process::Command,time::Instant};
fn run(root:&Path,name:&str,args:&[String],expected:&[u8],semantic:bool,rep:usize)->Value {
    let rss=env::temp_dir().join(format!("metroflow_strict_rss_{}_{}_{}",std::process::id(),name,rep));
    let start=Instant::now();
    let out=Command::new("/usr/bin/time").args(["-f","%M","-o"]).arg(&rss)
        .args(args).current_dir(root).output().expect("launch benchmark");
    let ns=start.elapsed().as_nanos() as u64;
    assert!(out.status.success(),"{name}: {}",String::from_utf8_lossy(&out.stderr));
    if semantic {
        let actual:Value=serde_json::from_slice(&out.stdout).unwrap();
        let expected:Value=serde_json::from_slice(expected).unwrap();assert_eq!(actual,expected);
    } else {assert_eq!(out.stdout,expected,"matched benchmark output {name}");}
    let peak: u64=fs::read_to_string(&rss).unwrap().trim().parse().unwrap();
    fs::remove_file(&rss).unwrap();
    json!({"mode":name,"rep":rep,"wall_ns":ns,"peak_rss_kib":peak,"output_bytes":out.stdout.len()})
}
fn main(){
    let rootarg=env::args().nth(1).expect("ROOT");let root=Path::new(&rootarg);
    let art=root.join("artifacts/akm4_e1_strict_response_20261201");
    let matrix=fs::read(env::args().nth(2).expect("matrix JSON")).unwrap();
    let audit=fs::read(art.join("C06_K04_NATIVE.json")).unwrap();
    let e1=root.join("target/release/metroflow-akm4-e1").to_str().unwrap().to_string();
    let k04=root.join("target/release/metroflow-akm3-k04").to_str().unwrap().to_string();
    let py="artifacts/akm3_k04_aligned_rank_supply_20261129/R07_exact.py".to_string();
    let mut records=vec![];
    for rep in 1..=3 {
        let workers=if rep%2==1 {[1,2,4]}else{[4,2,1]};
        for w in workers {records.push(run(root,&format!("e1_w{w}"),&[e1.clone(),"strict-matrix".into(),w.to_string()],&matrix,false,rep));}
        let modes=if rep%2==1 {[(1,"scalar"),(1,"auto"),(2,"auto"),(4,"auto")]}else{[(4,"auto"),(2,"auto"),(1,"auto"),(1,"scalar")]};
        for (w,m) in modes {records.push(run(root,&format!("k04_{m}_w{w}"),&[k04.clone(),"audit".into(),w.to_string(),m.into()],&audit,false,rep));}
        records.push(run(root,"k04_python",&["python3".into(),py.clone()],&audit,true,rep));
    }
    let mut medians=vec![];
    for name in ["e1_w1","e1_w2","e1_w4","k04_scalar_w1","k04_auto_w1","k04_auto_w2","k04_auto_w4","k04_python"] {
        let mut ns=records.iter().filter(|r|r["mode"]==name).map(|r|r["wall_ns"].as_u64().unwrap()).collect::<Vec<_>>();
        let mut rss=records.iter().filter(|r|r["mode"]==name).map(|r|r["peak_rss_kib"].as_u64().unwrap()).collect::<Vec<_>>();
        assert_eq!(ns.len(),3);ns.sort_unstable();rss.sort_unstable();
        medians.push(json!({"mode":name,"repeats":3,"median_wall_ns":ns[1],"median_peak_rss_kib":rss[1]}));
    }
    println!("{}",json!({"scope":"fresh complete matched-output processes; time wrapper and process startup included; explicit Python archival oracle only; not city throughput", "matrix_comparison":"BYTE_IDENTITY","native_audit_comparison":"BYTE_IDENTITY","python_audit_comparison":"SEMANTIC_IDENTITY","records":records,"medians":medians}));
}
