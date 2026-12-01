// Independent exhaustive single-source integer-rank monotone quota theorem.
fn main(){
 let(mut cases,mut prefix_checks,mut lower)=(0u64,0u64,0u64);
 for n in 1..=5u32{
  for code in 0..6usize.pow(n){
   let mut z=code;let mut heads=vec![];
   for i in 0..n{let k=z%6;z/=6;heads.push((1+k%3,k/3,1+i as usize%2));}
   let total=heads.iter().map(|r|r.0).sum::<usize>();
   let units=heads.iter().flat_map(|&(m,j,l)|std::iter::repeat_n((j,l),m)).collect::<Vec<_>>();
   assert_eq!(units.len(),total);
   for f0 in 0..=5{for f1 in 0..=5{for s0 in [0,3,9]{for s1 in [0,3,9]{
    let caps=[f0,f1];let space=[s0,s1];
    let(mut used,mut occupied,mut x)=([0;2],[0;2],0);
    for &(j,l) in &units{if used[j]==caps[j]||occupied[j]+l>space[j]{break}used[j]+=1;occupied[j]+=l;x+=1;}
    let mut feasible=0;
    for q in 0..=total{
     let mut m=[0;2];let mut w=[0;2];let mut left=q;
     for &(mass,j,l) in &heads{let a=left.min(mass);m[j]+=a;w[j]+=a*l;left-=a;}
     if (0..2).all(|j|m[j]<=caps[j]&&w[j]<=space[j]){feasible=q;}
     prefix_checks+=1;
    }
    assert_eq!(x,feasible);cases+=1;
   }}}}
   let mut t=0;for &(m,_,_) in &heads{let old=t;t+=m;assert!(t>old);lower+=1;}
  }
 }
 println!("{{\"quota_instances\":{cases},\"prefix_checks\":{prefix_checks},\"strict_endpoints\":{lower}}}");
}
