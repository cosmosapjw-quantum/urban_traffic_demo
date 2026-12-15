// Finite integer assertions; not a substitute for the induction in R5.
fn main(){
 let(mut stock,mut rings,mut cdf,mut cut)=(0u64,0u64,0u64,0u64);
 for n in [1000u64,10000,30000,100000]{
  let r=n.div_ceil(1600);
  for u in 0..=16*r{for v in 0..=16*r{
   if u+v>2*n/5{continue}
   let active=3*n/5+u+v;let stationary=2*n/5-u-v;
   assert_eq!(active+stationary,n);
   assert_eq!(2*active-6*n/5,2*(u+v));
   assert!(2*(u+v)<=64*r);
   stock+=1;
  }}
 }
 for len in 2usize..=17{for n in 0..=3*len{for m in 0..=3*len{
  // arbitrary old ring (monotonic history, equal current A/B)
  let mut a=(0..len).map(|i|i as u64).collect::<Vec<_>>();
  let now=a[n%len];let mut b=a.clone();
  for j in 1..=m{a[(n+j)%len]=now;}
  if m>=len{b.fill(now)}else{for j in 1..=m{b[(n+j)%len]=now;}}
  assert_eq!(a,b);rings+=1;
 }}}
 for width in 1i64..=8{for a in 0..=width{for b in a..=width{for c in b..=width{
  let xs=[a,b,c];let n=3;
  let exact=xs.iter().enumerate().map(|(i,&x)|((i as i64+1)*width-n*x).abs().max((n*x-i as i64*width).abs())).max().unwrap();
  let mut brute=0;
  for t in 0..=width{
   let l=xs.iter().filter(|&&x|x<t).count() as i64;
   let r=xs.iter().filter(|&&x|x<=t).count() as i64;
   brute=brute.max((l*width-n*t).abs()).max((r*width-n*t).abs());
  }
  assert_eq!(exact,brute);cdf+=1;
 }}}}
 // Short finite cut words; independent of traffic convergence.
 for mask in 0u64..256{let open=mask.count_ones() as u64;for cap in 1..=4u64{
  let actual=(0..8).map(|i|if (mask>>i)&1==1{(i as u64+1).min(cap)}else{0}).sum::<u64>();
  assert!(actual<=cap*open);cut+=1;
 }}
 println!("{{\"stock_cases\":{stock},\"ring_cases\":{rings},\"cdf_cases\":{cdf},\"cut_cases\":{cut}}}");
}
