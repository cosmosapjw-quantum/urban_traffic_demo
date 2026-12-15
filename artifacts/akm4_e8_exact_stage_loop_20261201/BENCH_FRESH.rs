// Startup-inclusive benchmark for the exact same logical observation workload.
// Only run after the city campaign has stopped. No science in timing harness.
use std::{process::Command,fs,time::Instant};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let args=std::env::args().collect::<Vec<_>>();assert_eq!(args.len(),3);
    let bin=&args[1];let dir=&args[2];
    let modes=[("oracle","1"),("oracle","4"),("stage","wide"),("stage","packed"),("stage","avx")];
    for rep in 0..5{
        for k in 0..modes.len(){
            let (cmd,mode)=modes[(k+rep)%modes.len()];
            let start=Instant::now();
            let out=Command::new(bin).args([cmd,mode]).output()?;
            let ns=start.elapsed().as_nanos();
            if !out.status.success(){eprintln!("{}",String::from_utf8_lossy(&out.stderr));return Err("child failed".into())}
            fs::write(format!("{dir}/BENCH_{cmd}_{mode}_{}.json",rep+1),out.stdout)?;
            println!("{cmd}\t{mode}\t{}\t{ns}",rep+1);
        }
    }
    Ok(())
}
