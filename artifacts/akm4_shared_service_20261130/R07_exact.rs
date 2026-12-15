// Exhaustive small integral domain for the schedule theorem and interval load identities.
fn main(){
 let mut nc=0u64;let mut feasible=0;let mut cap_checks=0;
 for m in 1i64..=2 {
 let intervals:Vec<_>=(0..m).flat_map(|i|(i+1..=m).map(move|j|(i,j))).collect();
 let r=2;let sig=r+5;let w=1;
 for &(i,j) in &intervals{for &(k,l) in &intervals{
 for o in 0..=2{for h in 0..=3{for a in 0..=1{for b in 0..=1{
 for oo in 0..=2{for hh in 0..=3{for aa in 0..=1{for bb in 0..=1{
 let z=[(i,j,o,h,a,b),(k,l,oo,hh,aa,bb)];
 let d=z.iter().map(|&(i,_,o,_,a,_)|o+a-i*sig).max().unwrap().max(0);
 let e=z.iter().map(|&(_,j,_,h,_,b)|h.max(d+(j-1)*sig+r+b+w)+b-(m-j)*sig).max().unwrap().max(d+m*sig);
 for day in [12,18,24,30]{
 let l=z.iter().map(|&(i,_,_,_,a,_)|day-(m-i-1)*sig-r-a).min().unwrap().min(day-(m-1)*sig-r);
 let yes=e<=l;
 let brute=(0..=day).any(|dd|(0..=day).any(|ee|ee>=dd+m*sig&&ee+(m-1)*sig+r<=day&&z.iter().all(|&(i,j,o,h,a,b)|dd+i*sig>=o+a&&ee+(m-j)*sig>=h.max(dd+(j-1)*sig+r+b+w)+b&&ee+(m-i-1)*sig+r+a<=day)));
 assert_eq!(yes,brute);nc+=1;feasible+=u64::from(yes);
 }
 }}}}}}}}
 for q in 1..=6{for qq in 1..=6{for c in 1..=8{
 let out:Vec<_>=(0..m).map(|x|q*i64::from(i<=x&&x<j)+qq*i64::from(k<=x&&x<l)).collect();
 let back:Vec<_>=(0..m).map(|x|q*i64::from(m-j<=x&&x<m-i)+qq*i64::from(m-l<=x&&x<m-k)).collect();
 assert!(out.iter().eq(back.iter().rev()));
 assert_eq!(out.iter().sum::<i64>(),q*(j-i)+qq*(l-k));
 if out.iter().all(|&x|x<=c){assert!(2*(q+qq)<=2*m*c)}
 cap_checks+=1;
 }}}
 }}
 }
 println!("{{\"schedule_exact_cases\":{nc},\"feasible_cases\":{feasible},\"interval_capacity_exact_cases\":{cap_checks}}}");
}
