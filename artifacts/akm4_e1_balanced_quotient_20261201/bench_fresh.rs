// High resolution, startup-inclusive native standalone measurement.
// Output files retain every actual child result. No scientific calculation in harness.
use std::{env,fs,process::Command,time::Instant};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<String>=env::args().collect();assert_eq!(args.len(),3);
    for rep in 0..5{
        let modes=if rep%2==0{["compact","expanded"]}else{["expanded","compact"]};
        for mode in modes {
            let t=Instant::now();
            let out=Command::new(&args[1]).args(["balanced-ring-standalone",mode]).output()?;
            let ns=t.elapsed().as_nanos();
            if !out.status.success(){eprintln!("{}",String::from_utf8_lossy(&out.stderr));return Err("child failed".into())}
            fs::write(format!("{}/PRECISE_{}_{}.json",&args[2],mode,rep+1),&out.stdout)?;
            println!("{mode}\t{}\t{ns}",rep+1);
        }
    }
    Ok(())
}
