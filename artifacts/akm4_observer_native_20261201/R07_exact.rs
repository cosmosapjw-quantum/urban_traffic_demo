// Independent finite proof check, no simulator or diagnostic imports.
// H=3 ticks; 4 is censored sentinel. Three paired owners, all ordered inputs.
fn main() {
 let mut pairs=0u64; let mut points=0u64; let mut strict=0u64; let mut endpoint_only=0u64;
 for k in 0..5usize.pow(6) {
  let mut v=[0i64;6]; let mut z=k;
  for x in &mut v{*x=(z%5)as i64;z/=5;}
  let (a,b)=v.split_at(3); let mut raw=[0i64;4]; let mut sum=0;
  for (&x,&y) in a.iter().zip(b){sum+=(x.min(3)-y.min(3)).abs();}
  for t in 0..=3 {
   let direct=a.iter().filter(|&&x|x<=t).count()as i64-b.iter().filter(|&&x|x<=t).count()as i64;
   let signed:i64=a.iter().zip(b).map(|(&x,&y)|if x.min(y)<=t&&t<x.max(y){(y-x).signum()}else{0}).sum();
   assert_eq!(direct,signed);raw[t as usize]=direct;points+=1;
  }
  let integral:i64=raw[..3].iter().map(|x|x.abs()).sum();
  assert!(integral<=sum);strict+=u64::from(integral<sum);
  endpoint_only+=u64::from(integral==0&&raw[3]!=0);
  pairs+=1;
 }
 let mut envelopes=0;let mut linear=0;
 for l in 0i64..=5{for u in l..=5{for m in 0i64..=5{for n in m..=5{
  let vals=(l..=u).flat_map(|x|(m..=n).map(move |y|(x-y).abs())).collect::<Vec<_>>();
  assert_eq!(*vals.iter().min().unwrap(),0.max(l-n).max(m-u));
  assert_eq!(*vals.iter().max().unwrap(),(u-m).max(n-l));envelopes+=1;
 }}}}
 for a in -5i64..=5{for b in -5i64..=5{for t in 0..=16{
  assert!(((16-t)*a+t*b).abs()<=16*a.abs().max(b.abs()));linear+=1;
 }}}
 println!("{{\"event_pair_cases\":{pairs},\"event_points\":{points},\"strict_cancellation_cases\":{strict},\"endpoint_only_cases\":{endpoint_only},\"interval_envelopes\":{envelopes},\"affine_convexity_checks\":{linear}}}");
}
