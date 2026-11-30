// Independent finite search: exact clock grid and acyclic event recurrence.
fn main(){
 let mut n=0u64;let mut feasible=0u64;let mut idle=0u64;
 for step in [1u64,2,4,8]{for v in 0u64..=16{for a in 0..=16{for b in 0..=16{for h in 0..=24{
 let t=v.max(a).max(b).div_ceil(step)*step;
 let brute=(0..=h).step_by(step as usize).find(|&x|x>=v&&x>=a&&x>=b);
 assert_eq!(brute,(t<=h).then_some(t));n+=1;feasible+=u64::from(brute.is_some());
 }}}}}
 // Earliest next event from independent finite clocks, including unknown gates.
 for step in [1u64,2,4]{for t in (0..=8).step_by(step as usize){for b in 0u64..=12{for e in 0..=12{for g in 0..=12{
 let h=16;
 let clocks=[b,e,g].map(|x|if x==0{h}else{x.div_ceil(step)*step});
 if clocks.iter().any(|&x|x<=t){continue}
 let next=clocks.into_iter().min().unwrap().min(h);
 assert_eq!(Some(next),((t+step)..=h).step_by(step as usize).find(|x|*x==h||clocks.contains(x)));
 idle+=1;
 }}}}}
 println!("{{\"earliest_grid_cases\":{n},\"feasible\":{feasible},\"idle_clock_cases\":{idle}}}");
}
