// Integer rank prefix and monotone free-branch Euler comparison; finite domain.
fn main(){
 let mut prefix=0u64;
 for n in 1i64..=12{for k in 1i64..=10{for p in k..=k+9{for z in -5..=n*p+k+5{
  let f=if z<k{0}else{(1+(z-k)/p).min(n)};
  let total=f*k+if f<n{(z-f*p).clamp(0,k)}else{0};
  let brute=(0..n).map(|i|(z-i*p).clamp(0,k)).sum::<i64>();
  assert_eq!(total,brute);assert_eq!(f,(0..n).filter(|&i|z-i*p>=k).count() as i64);prefix+=1;
 }}}}
 let mut compare=0u64;
 // common tau=1, cap A=2,b=4, velocity quarter units, dt=k/16
 for ul in 1i64..=16{for uf in 1..=ul{for vl in 0..=ul{for vf in 0..=uf.min(vl){for k in [1i64,2,4,8,16]{
 let l=16*vl+k*(ul-vl).clamp(-16,8);
 let f=16*vf+k*(uf-vf).clamp(-16,8);
 assert!(l>=f&&l<=16*ul&&f<=16*uf);compare+=1;
 }}}}}
 let mut partitions=0;
 for n in 0u64..=12{for i in 0..=n{for j in 0..=n-i{for k in 0..=n-i-j{
 let l=n-i-j-k; assert_eq!(i+j+k+l,n); partitions+=1;
 }}}}
 let x=f64::from_bits(1);
 let individually=x*0.5+x*0.5;
 let merged=(x+x)*0.5;
 assert_eq!(individually.to_bits(),0);assert_eq!(merged.to_bits(),1);
 println!("{{\"rank_prefix_exact_cases\":{prefix},\"ordered_euler_exact_cases\":{compare},\"partition_exact_cases\":{partitions},\"row_scale_individual_bits\":{},\"row_scale_merged_bits\":{}}}",individually.to_bits(),merged.to_bits());
}
