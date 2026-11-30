// Integer/rational oracle for the finite assertions in R05; lengths/positions
// in eighths of a metre for handoff, in thirds of a rank quantum for projection.
fn main(){
 let mut handoff=0u64;
 for len in [4i64,5,6,8] {for u in [3i64,4]{for v in 0..=8*u{
  for x in -256..=0{
   if x+2*v>0{continue}
   let bound=8*(10+len+2*u+1);
   for r in [bound,bound+1,bound+80]{
    assert!(r-x-2*v>=0);
    assert!(r-8*(10+len)>=8*(2*u+1));
    handoff+=1;
   }
  }
 }}}
 let mut cone=0u64;
 for u in [12i64,16]{for v in 0..=u{for w in 0..=16{for slack in 0..=24{
  let h=2*v+slack;
  let a=(h.min(4*u)-4*v).clamp(-64,32);
  for k in [1,2,4,8,16] {
   let vn=64*v+k*a;let hn=64*h+4*k*(w-v);
   assert!((0..=64*u).contains(&vn));
   assert!(hn-2*vn>=64*slack-2*k*slack);cone+=1;
  }
 }}}}
 let mut ranks=0u64;let mut updates=0u64;
 // 2 rods; lengths are integral rank units, positions in thirds of a rank.
 // link [0,10] rank units, both front coordinates from -6 to 48 thirds.
 for l0 in 1i64..=4{for l1 in 1i64..=4{for x0 in -6..=48{for x1 in -18..=48{
  if x1>x0-3*l0{continue}
  let prefix=|x:i64,l:i64,b:i64| (x-b).clamp(0,3*l)/3;
  let a=[prefix(x0,l0,0),prefix(x1,l1,0)];
  let b=[prefix(x0,l0,30),prefix(x1,l1,30)];
  assert!(b[0]<=a[0]&&b[1]<=a[1]);
  for (p,c) in [(a,a[0]+a[1]),(b,b[0]+b[1])]{
    assert_eq!(p,[c.min(l0),(c-l0).clamp(0,l1)]);
  }
  assert!(a.iter().sum::<i64>()-b.iter().sum::<i64>()<=10);
  ranks+=1;
  for d0 in 0..=3 {for d1 in 0..=3{
   if x1+d1>x0+d0-3*l0{continue}
   let na=[prefix(x0+d0,l0,0),prefix(x1+d1,l1,0)];
   let nb=[prefix(x0+d0,l0,30),prefix(x1+d1,l1,30)];
   assert!(na[0]>=a[0]&&na[1]>=a[1]);
   assert!(nb[0]>=b[0]&&nb[1]>=b[1]);
   assert!(nb[0]<=a[0]&&nb[1]<=a[1]);
   updates+=1;
  }}
 }}}}
 println!("{{\"handoff_exact_cases\":{handoff},\"active_cone_exact_cases\":{cone},\"rank_prefix_capacity_cases\":{ranks},\"no_same_tick_relay_cases\":{updates}}}");
}
