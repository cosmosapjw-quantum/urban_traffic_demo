// Exact integer arithmetic for finite seat/residual and piecewise quadratic CDF identities.
fn main(){
 let mut stock=0u64;let mut cap=0u64;let mut integral=0u64;
 for m in 0..=64u64{for b in 0..=m{for a in 0..=m-b{
  assert_eq!(2*m,b+2*a+2*(m-b-a)+b);stock+=1;
 }}}
 for c in 0..=16u64{for a in 0..=16u64{for b in 0..=16u64{for d in 0..=16u64{
  let mut left=c;let mut done=0;
  for q in [a,b,d]{let x=q.min(left);left-=x;done+=x;}
  assert_eq!(done,c.min(a+b+d));cap+=1;
 }}}}
 // Uniform CDF product on all integer breakpoints. Values scaled by
 // interval widths; Simpson's numerator equals the independent polynomial integral.
 for a in 0..=8i64{for b in a+1..=9{for c in 0..=8i64{for d in c+1..=9{
  let mut t=[a,b,c,d];t.sort_unstable();
  let ua=|x:i64|(x-a).clamp(0,b-a);let ub=|x:i64|(x-c).clamp(0,d-c);
  let mut total=0;
  for z in t.windows(2){let l=z[0];let r=z[1];let w=r-l;
   let (x0,x1,y0,y1)=(ua(l),ua(r),ub(l),ub(r));
   let mid=(l+r-2*a).clamp(0,2*(b-a))*(l+r-2*c).clamp(0,2*(d-c));
   let simp=w*(x0*y0+mid+x1*y1);
   let poly=w*(2*x0*y0+x0*y1+x1*y0+2*x1*y1);
   assert_eq!(simp,poly);total+=simp;integral+=1;
  }
  assert!(total>=0&&total<=6*(b-a)*(d-c)*(b.max(d)-a.min(c)));
 }}}}
 println!("{{\"stock_cases\":{stock},\"fixed_capacity_cases\":{cap},\"quadratic_interval_cases\":{integral}}}");
}
