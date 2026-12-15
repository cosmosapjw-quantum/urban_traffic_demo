use serde_json::{json,Value};
use std::{fs,path::PathBuf,process::Command,time::Instant};
fn hash(path:&str)->String{
    let o=Command::new("sha256sum").arg(path).output().unwrap();
    assert!(o.status.success());
    String::from_utf8(o.stdout).unwrap().split_whitespace().next().unwrap().to_owned()
}
fn main(){
    let a:Vec<String>=std::env::args().collect();assert_eq!(a.len(),3);
    let root=fs::canonicalize(&a[1]).unwrap();
    let new_gold=fs::read(&a[2]).unwrap();
    let old_path="/tmp/metroflow_e1_fallback_baseline.json";
    let old_gold=fs::read(old_path).unwrap();
    let old_bin="/tmp/metroflow_e1_fallback_baseline";
    let new_bin=root.join("target/release/metroflow-akm4-e1").to_string_lossy().into_owned();
    let old_sha=hash(old_bin);let new_sha=hash(&new_bin);
    let gold_hashes=[hash(old_path),hash(&a[2])];
    let out=root.join("artifacts/akm4_e1_fallback_native_20261201/C08_e1_runs");
    fs::create_dir(&out).unwrap();
    let modes=["old_depth0_w4","refined_depth4_w1","refined_depth4_w4"];
    let mut rows:Vec<Value>=Vec::new();
    for repeat in 0..5 { for slot in 0..3 {
        let i=(repeat+slot)%3;let mode=modes[i];
        let file=out.join(format!("r{repeat}_s{slot}_{mode}.time"));
        let (bin,args,expected)=match i {
            0=>(old_bin,vec!["affine-matrix","4"],&old_gold),
            1=>(new_bin.as_str(),vec!["affine-refine-matrix","1","4"],&new_gold),
            _=>(new_bin.as_str(),vec!["affine-refine-matrix","4","4"],&new_gold)
        };
        let started=Instant::now();
        let r=Command::new("/usr/bin/time").current_dir(&root)
            .args(["-f","rss_kib=%M\nexit=%x","-o"]).arg(&file).arg(bin).args(args).output().unwrap();
        let ns=started.elapsed().as_nanos() as u64;
        fs::write(out.join(format!("r{repeat}_s{slot}_{mode}.stderr")), &r.stderr).unwrap();
        let time=fs::read_to_string(&file).unwrap();
        let rss:u64=time.lines().find_map(|l|l.strip_prefix("rss_kib=")).unwrap().parse().unwrap();
        let ok=r.status.success()&&r.stdout==*expected;
        let row=json!({"repeat":repeat,"slot":slot,"mode":mode,"wall_ns":ns,"rss_kib":rss,
            "exit_code":r.status.code(),"matched_own_frozen_output":ok,"stdout_bytes":r.stdout.len()});
        rows.push(row);
        fs::write(out.join("runs.json"),serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
        if !ok{
            fs::write(out.join("FAILED.stdout"),r.stdout).unwrap();
            panic!("E1 same-output timing failed; raw failure retained");
        }
    }}
    assert_eq!(hash(old_bin),old_sha);assert_eq!(hash(&new_bin),new_sha);
    assert_eq!([hash(old_path),hash(&a[2])],gold_hashes);
    let mut results=Vec::new();
    for m in modes {
        let mut wall:Vec<u64>=rows.iter().filter(|r|r["mode"]==m).map(|r|r["wall_ns"].as_u64().unwrap()).collect();
        let mut rss:Vec<u64>=rows.iter().filter(|r|r["mode"]==m).map(|r|r["rss_kib"].as_u64().unwrap()).collect();
        wall.sort_unstable();rss.sort_unstable();
        results.push(json!({"mode":m,"median_wall_ns":wall[2],"median_rss_kib":rss[2],
            "wall_ns_sorted":wall,"rss_kib_sorted":rss}));
    }
    let summary=json!({"schema":"akm4_e1_same_output_cost_v0","processes":15,"all_output_matches":true,
        "scope":"old and refined use their own scientifically compared frozen matrices; not equal trajectories",
        "timing":"Rust Instant around fresh process with GNU time; includes startup and full output",
        "baseline_binary_sha256":old_sha,"new_binary_sha256":new_sha,"gold_sha256":gold_hashes,
        "modes":results,"runs":rows});
    let dest=PathBuf::from("artifacts/akm4_e1_fallback_native_20261201/C08_E1_BENCHMARK.json");
    fs::write(root.join(dest),serde_json::to_vec_pretty(&summary).unwrap()).unwrap();
    println!("{}",json!({"processes":15,"all_output_matches":true,"modes":summary["modes"]}));
}
