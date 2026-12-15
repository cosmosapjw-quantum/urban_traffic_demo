// Actual fresh-process comparison. Build of rank index is included in child.
use std::{process::Command,fs,time::Instant};
fn main()->Result<(),Box<dyn std::error::Error>>{
 let a=std::env::args().collect::<Vec<_>>();assert_eq!(a.len(),3);
 let modes=[("scan","1"),("scan","4"),("prefix","1"),("prefix","4"),("prefix-avx","1"),("prefix-avx","4")];
 for rep in 0..5{
  for k in 0..modes.len(){
   let (m,w)=modes[(k+rep)%modes.len()];
   let t=Instant::now();
   let o=Command::new(&a[1]).args(["junction-rank",m,w]).output()?;
   let ns=t.elapsed().as_nanos();
   if !o.status.success(){return Err(String::from_utf8_lossy(&o.stderr).to_string().into())}
   fs::write(format!("{}/BENCH_{}_{}_{}.json",&a[2],m,w,rep+1),o.stdout)?;
   println!("{m}\t{w}\t{}\t{ns}",rep+1);
  }
 }
 Ok(())
}
