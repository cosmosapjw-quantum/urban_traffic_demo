// Exhaustive integer comparison of earliest common schedule against feasibility search.
fn main(){
 let mut cases=0u64;let mut feasible=0u64;let mut guard=0u64;
 for o1 in 0i64..=3{for o2 in 0..=3{for h1 in 0..=4{for h2 in 0..=4{
 for a1 in 0..=2{for a2 in 0..=2{for b1 in 0..=2{for b2 in 0..=2{for horizon in 4..=12{
 let w=1;let r=2;let c=1;
 let d=(o1+a1).max(o2+a2);
 let f=|d:i64| (d+r+c).max(h1.max(d+r+b1+w)+b1).max(h2.max(d+r+b2+w)+b2);
 let e=f(d);let l=horizon-r-a1.max(a2);
 let analytic=e<=l;
 let brute=(0..=horizon).any(|x|(0..=horizon).any(|y|x>=o1+a1&&x>=o2+a2&&y>=f(x)&&y<=l));
 assert_eq!(analytic,brute);cases+=1;if analytic{feasible+=1;}
 }}}}}}}}}
 // finite guard lower bound, integer velocity and duration
 for g in 0i64..=32{for u in 1..=4{for t in 0..=16{for vl in 0..=4{for vf in 0..=u{
 assert!(g+(vl-vf)*t>=g-u*t);
 if g>=u*t{assert!(g+(vl-vf)*t>=0);}
 guard+=1;
 }}}}}
 println!("{{\"schedule_cases\":{cases},\"feasible_cases\":{feasible},\"guard_cases\":{guard}}}");
}
