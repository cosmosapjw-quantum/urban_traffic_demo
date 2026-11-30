// Integer/rational verification independent of road runtime.
fn main(){
 let mut cases=0u64;let mut equal=0u64;let mut unequal=0u64;
 // Two heads of 2 commodities, integer mass and birth moments.
 // Check vector-prefix equality at first head, plus every integer interior point.
 for a in 1..=6i64{for b in 1..=6i64{for c in 1..=6i64{for d in 1..=6i64{
  let m=a+b;let n=c+d;
  for e in 0..=3i64{for f in 0..=3i64{for g in 0..=3i64{for h in 0..=3i64{
   let x=[a,b,e,f];let y=[c,d,g,h];
   let proportional=(0..4).all(|i|x[i]*c==y[i]*a);
   let head_equal=(0..4).all(|i|x[i]*(m+n)==(x[i]+y[i])*m);
   assert_eq!(proportional,head_equal);
   let mut prefix_equal=true;
   for q in 0..=m+n{
    for i in 0..4{
     // Common denominator m*n*(m+n).
     let separate=if q<=m{x[i]*q*n*(m+n)}else{(x[i]*n+y[i]*(q-m))*m*(m+n)};
     let merged=(x[i]+y[i])*q*m*n;
     prefix_equal &= separate==merged;
    }
   }
   assert_eq!(prefix_equal,proportional);
   cases+=1;if proportional{equal+=1}else{unequal+=1}
  }}}}
 }}}}
 let z=f64::from_bits(1);
 assert_eq!((z*0.5).to_bits(),0);assert_eq!(((z+z)*0.5).to_bits(),1);
 println!("{{\"exact_prefix_cases\":{cases},\"proportional\":{equal},\"nonproportional\":{unequal},\"ieee_subnormal_counterexample\":true}}");
}
