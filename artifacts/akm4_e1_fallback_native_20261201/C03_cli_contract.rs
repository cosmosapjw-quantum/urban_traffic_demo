use std::{fs,path::PathBuf,process::{Command,ExitCode}};
fn main()->ExitCode {
    let a:Vec<String>=std::env::args().collect();
    if a.len()!=5 {eprintln!("usage ROOT E1_BIN K06_BIN NEW_OUTPUT_DIR");return ExitCode::from(2)}
    let root=PathBuf::from(&a[1]);let out=PathBuf::from(&a[4]);
    fs::create_dir(&out).unwrap();
    let jobs:Vec<(&str,&str,Vec<&str>,&str)>=vec![
        ("e1",&a[2],vec!["affine-refine-probe"],"akm4-e1-affine-refine-probe-v0"),
        ("k06",&a[3],vec!["audit-receipt",
         "artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json",
         "artifacts/akm2_g06_service_certificate_20261129/C07_service.json",
         "artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json",
         "artifacts/akm3_k06_timetable_20261129/C07_matrix.json","1","scalar"],"VERIFIED_SCOPED")
    ];
    let mut failures=0;
    for (name,bin,args,marker) in jobs {
        let r=Command::new(bin).args(args).current_dir(&root).output().unwrap();
        fs::write(out.join(format!("{name}.stdout")), &r.stdout).unwrap();
        fs::write(out.join(format!("{name}.stderr")), &r.stderr).unwrap();
        let ok=r.status.success() && String::from_utf8_lossy(&r.stdout).contains(marker);
        println!("{name} status={} expected_marker={marker} accepted={ok}",r.status);
        if !ok {failures+=1}
    }
    println!("failures={failures}");
    if failures==0 {ExitCode::SUCCESS} else {ExitCode::from(1)}
}
