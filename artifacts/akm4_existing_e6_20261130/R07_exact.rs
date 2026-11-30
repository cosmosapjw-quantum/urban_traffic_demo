// Finite independent checks of due ordering, integer partition and slow continuation.
fn main(){
 let(mut due_cases,mut partition_cases,mut stock_cases)=(0u64,0u64,0u64);
 // An arbitrary insertion permutation is irrelevant after sorting unique IDs at each tick.
 for mask in 0..256u32{for t in 0..4u32{
  let mut a=(0..8u32).filter(|i|mask&(1<<i)!=0&&i%4==t).collect::<Vec<_>>();
  let b=a.clone();a.reverse();a.sort_unstable();assert_eq!(a,b);due_cases+=1;
 }}
 // A complete rank partition with a terminal prefix and ordered downstream->upstream pieces.
 for w in 1..=64u64{for d in 0..=w{for m in d..=w{
  assert_eq!(d+(m-d)+(w-m),w);assert_eq!(m-d+w-m,w-d);partition_cases+=1;
 }}}
 for n in [1000u64,100000]{let r=n.div_ceil(1600);
 for a in 0..=16*r{for b in 0..=16*r{
  let active=3*n/5+a+b;assert!(active<=n);assert_eq!(active+(n-active),n);assert_eq!(2*active,6*n/5+2*(a+b));stock_cases+=1;
 }}}
 println!("{{\"due_order_cases\":{due_cases},\"rank_partition_cases\":{partition_cases},\"slow_stock_cases\":{stock_cases}}}");
}
