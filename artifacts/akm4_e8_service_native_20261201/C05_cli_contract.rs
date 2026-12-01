// Public CLI acceptance example; executed on old and new native binary.
use std::process::Command;
fn main() {
    let bin=std::env::args().nth(1).expect("binary path");
    let r=Command::new(&bin).args(["audit","1","scalar"]).output().unwrap();
    assert!(r.status.success(),"K06 native audit missing: status={:?} stderr={}",r.status.code(),String::from_utf8_lossy(&r.stderr));
    let text=String::from_utf8(r.stdout).unwrap();
    for field in ["\"chain_exhaustive_cases\":131072","\"top_k_exhaustive_cases\":6144","\"strict_lag\":true","\"tight_clear_true_red_false\":true"] { assert!(text.contains(field),"missing {field}: {text}"); }
    let c=Command::new(&bin).args(["audit-coverage","1","scalar"]).output().unwrap();
    assert!(c.status.success(),"native counted coverage missing");
    let coverage=String::from_utf8(c.stdout).unwrap();
    assert!(coverage.contains("65536"),"strict-lag input coverage missing");
    assert!(coverage.contains("2744"),"independent allocation coverage missing");
    for args in [["audit","0","auto"],["audit","1","bogus"]] {
        let x=Command::new(&bin).args(args).output().unwrap();
        assert!(!x.status.success(),"invalid audit arguments accepted");
    }
    println!("K06_PUBLIC_CLI_CONTRACT_VERIFIED");
}
