// Finite exact arithmetic and causal boundary checks, independent of MetroFlow.
fn main(){
 let(mut sizes,mut causal,mut rank,mut quant)=(0u64,0u64,0u64,0u64);
 for a in 1..=16u64{for b in 1..=16u64{for c in 1..=16u64{
  // Double the weighted length to avoid fractions.
  let x=2*a+c;let y=2*b+c;let da=2*(a+c);let db=2*(b+c);
  assert!(x>0&&y>0&&2*x>=da&&2*y>=db&&x<da&&y<db);
  assert_eq!((y*da).cmp(&(x*db)),b.cmp(&a));sizes+=1;
 }}}
 for t in 0..=16u64{for s in 0..=16u64{for d in 0..=8u64{for r in 0..=8u64{for l in 0..=4u64{for age in 0..=8u64{
  let admit=s<=t&&d<=r&&s+l+d<=t&&t-s<=age;
  let brute=(0..=t).any(|k|k==s&&d<=r&&k+l+d<=t&&t-k<=age);
  assert_eq!(admit,brute);causal+=1;
 }}}}}}
 for w in 1..=16u64{for lo in 0..=w{for hi in lo..=w{for delivered in 0..=lo{
  let full=lo==0&&hi==w&&delivered==0;
  if full{assert_eq!(hi-lo,w);assert_eq!(delivered,0);}
  if hi-lo<w{assert!(!full);}
  rank+=1;
 }}}}
 let mut seen=vec![false;65536];
 for i in 0..65536u64{let j=(i*2654435761%65536)as usize;assert!(!seen[j]);seen[j]=true;quant+=1;}
 assert!(seen.iter().all(|x|*x));
 println!("{{\"path_size_cases\":{sizes},\"visibility_cases\":{causal},\"rank_cases\":{rank},\"quantile_cases\":{quant}}}");
}
