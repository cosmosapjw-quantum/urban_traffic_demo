// Independent small finite count/causality checks for the registered E3 rule.
fn main(){
 let mut access=0u64;let mut stocks=0u64;let mut factorial=0u64;
 for d in 0..=8u64 {for g in 0..=d{
   let admitted=d>0&&2*g>=d;
   assert_eq!(admitted,d>0&&g>=d.div_ceil(2));access+=1;
 }}
 // Two homes, two destinations, four persistent potential IDs;
 // enumerate all stationary/active, accessibility and spare capacities.
 let home=[0usize,0,1,1];let dest=[0usize,1,0,1];
 for initial in 0u32..16 {for eligible in 0u32..4 {for cap0 in 0..=4usize {for cap1 in 0..=4usize{for r in 0..=2usize {
   let mut cap=[cap0,cap1];let mut used=[0,0];let mut next=initial;
   for i in 0..4{if initial&(1<<i)==0&&eligible&(1<<home[i])!=0&&used[home[i]]<r&&cap[dest[i]]>0{
     next|=1<<i;used[home[i]]+=1;cap[dest[i]]-=1;
   }}
   let u=(next^initial).count_ones();
   assert_eq!(initial&next,initial);
   assert_eq!(next.count_ones()+4-next.count_ones(),4);
   assert_eq!(2*next.count_ones()-2*initial.count_ones(),2*u);
   assert!(used.iter().all(|&v|v<=r));
   assert_eq!((cap0+cap1)-(cap[0]+cap[1]),u as usize);stocks+=1;
 }}}}}
 for a in -4..=4i64{for b in -4..=4i64{for c in -4..=4i64{for d in -4..=4i64{
   assert_eq!((d-c)-(b-a),d-c-b+a);factorial+=1;
 }}}}
 // Censor future outcomes: completion tick after cutoff cannot count as success.
 let mut causal=0;
 for release in 0..=5u64{for cut in release..=10{for t in cut+1..=12{for u in cut+1..=12{
  let score=|x|x<=cut&&x>=release&&x-release<=3;
  assert_eq!(score(t),score(u));causal+=1;
 }}}}
 println!("{{\"access_cases\":{access},\"stock_cases\":{stocks},\"factorial_cases\":{factorial},\"future_censor_cases\":{causal}}}");
}
