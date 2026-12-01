// Fixed physical fixture, whole-process measurements, including rank index construction.
use std::{process::Command,fs,time::Instant};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let a=std::env::args().collect::<Vec<_>>();assert_eq!(a.len(),3);
 let modes=["head-query","macro-query","macro-avx-query","head-full","macro-full","macro-avx-full"];
 for rep in 0..5{
  for k in 0..12{
   let j=(k+rep)%12;let mode=modes[j/2];let w=if j%2==0{"1"}else{"4"};
   let t=Instant::now();
   let o=Command::new(&a[1]).args(["coupled-rank",mode,"large",w]).output()?;
   let ns=t.elapsed().as_nanos();
   if !o.status.success(){return Err(String::from_utf8_lossy(&o.stderr).to_string().into())}
   fs::write(format!("{}/BENCH_{}_{}_{}.json",&a[2],mode,w,rep+1),o.stdout)?;
   println!("{mode}\t{w}\t{}\t{ns}",rep+1);
  }
 }
 Ok(())
}
