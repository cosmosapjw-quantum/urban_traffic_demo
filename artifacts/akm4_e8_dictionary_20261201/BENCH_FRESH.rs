// Fresh-process timing, fixed scientific output and rotating order.
use std::{process::Command,fs,time::Instant};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let a=std::env::args().collect::<Vec<_>>();assert_eq!(a.len(),4);
 let modes=["packed","dict","dict-avx","census1","census4"];
 for rep in 0..5{
  for j in 0..5{
   let m=modes[(j+rep)%5];let t=Instant::now();
   let mut c=Command::new(&a[1]);
   if let Some(w)=m.strip_prefix("census"){c.args(["census",&a[3],w]);}
   else{c.args(["stage",m]);}
   let out=c.output()?;let ns=t.elapsed().as_nanos();
   if !out.status.success(){return Err(String::from_utf8_lossy(&out.stderr).to_string().into())}
   fs::write(format!("{}/BENCH_{}_{}.json",&a[2],m,rep+1),out.stdout)?;
   println!("{m}\t{}\t{ns}",rep+1);
  }
 }
 Ok(())
}
