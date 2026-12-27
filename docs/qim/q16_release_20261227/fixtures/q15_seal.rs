use metroflow_control::{file_sha, qim_exec_replay::{verify_driver_seal,write_driver_seal}};
use std::{path::{Path,PathBuf},fs};
use serde_json::Value;
fn read(p:&Path)->Value{serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn walk(d:&Path,l:&mut Vec<PathBuf>){
    for f in fs::read_dir(d).unwrap(){
        let p=f.unwrap().path(); if p.is_symlink(){continue;}
        if p.is_dir(){walk(&p,l)} else if p.to_string_lossy().ends_with("seal.json"){l.push(p)}
    }
}
#[test]fn c09_outputs(){
 let root=PathBuf::from(std::env::var_os("C09").unwrap());let mut files=vec![];
 walk(&root,&mut files);files.sort();
 let mut n=0;
 for p in &files{
    let v=read(p);assert_eq!(v["schema"],"metroflow.driver_seal.v1");
    let spec=v["canonical_spec"].as_str().unwrap();
    if spec.contains("mm=")&&v["inputs"].get("mm").is_none(){println!("mm by path only: {}",p.strip_prefix(&root).unwrap().display());}
    for (k,o) in v["outputs"].as_object().unwrap(){
        let stem=p.file_name().unwrap().to_str().unwrap().trim_end_matches(".seal.json");
        let name=match k.as_str(){
        "rec"=>format!("{stem}.json"), "phy"=>format!("{stem}.physics.json"),
        "day.json" if stem.starts_with("rep")=>format!("{stem}.json"),_=>k.clone()};
        let out=p.with_file_name(name);
        assert_eq!(o["bytes"],fs::metadata(&out).unwrap_or_else(|_|panic!("{}",out.display())).len());
        assert_eq!(o["sha256"],file_sha(&out).unwrap(),"{}",out.display()); n+=1;
    }
 }
 println!("seals={} outputs={n}",files.len());assert_eq!(files.len(),71);
 let prod=root.join("product_integration");let one=read(&prod.join("combined_t1/day.json"));
 for leaf in ["combined_t8/day.json","combined_restart_43200/save_43200.json","combined_restart_43200/resume_86400.json"]{
    let other=read(&prod.join(leaf));let rows=other["state_digests"].as_array().unwrap();assert!(!rows.is_empty());
    for row in rows{
        let point=one["state_digests"].as_array().unwrap().iter().find(|e|e["time_s"]==row["time_s"]).unwrap();
        assert_eq!(point["sha256"],row["sha256"]);println!("matched {leaf} t={} sha={}",row["time_s"],row["sha256"]);
    }
 }
}
#[test]fn sidecar_content_change(){
 let d=std::env::temp_dir().join(format!("q15-side-{}",std::process::id()));fs::create_dir(&d).unwrap();
 let sp=d.join("seal");let m=d.join("m");let mm=d.join("mm");let output=d.join("out");
 fs::write(&m,b"{}").unwrap();fs::write(&mm,br#"{"test":1}"#).unwrap();fs::write(&output,b"{}").unwrap();
 let spec=format!("kinematic-wave;mm={}",mm.display());let sha="b".repeat(64);
 let out=[("day.json",output.as_path())];
 let mut same=false;
 for include in [true,false]{
    let mut ins=vec![("manifest",m.as_path())];if include{ins.push(("mm",mm.as_path()));}
    fs::write(&mm,br#"{"test":1}"#).unwrap();
    write_driver_seal(&sp,&sha,&ins,&spec,1,120.,&[120.],&out,None).unwrap();
    let check=||verify_driver_seal(&sp,&sha,&ins,&spec,1,120.,&[120.],&out,None);
    assert!(check().is_ok());
    fs::write(&mm,br#"{"test":2}"#).unwrap();
    let accepted=check().is_ok();println!("include_mm={include} modified_mm_accepted={accepted}");
    if include{assert!(!accepted)}else{same=accepted;}
 }
 fs::remove_dir_all(&d).unwrap();assert!(!same);
}
