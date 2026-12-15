// Finite independent integer rank telescoping and BFS tree-vs-early-exit audit.
use std::collections::VecDeque;
fn prefix(x:i64,b:i64,l:i64)->u64{(x-b).clamp(0,l) as u64}
fn bfs(a:&[Vec<usize>],starts:&[usize],ban:usize,target:Option<usize>)->(Vec<usize>,Option<usize>){
 let mut pred=vec![usize::MAX;a.len()];let mut q=VecDeque::new();
 for &i in starts{if i!=ban{pred[i]=usize::MAX-1;q.push_back(i);}}
 while let Some(i)=q.pop_front(){
  if target==Some(i){return (pred,Some(i))}
  for &j in &a[i]{if j!=ban&&pred[j]==usize::MAX{pred[j]=i;q.push_back(j);}}
 }
 (pred,None)
}
fn path(p:&[usize],mut i:usize)->Option<Vec<usize>>{
 if p[i]==usize::MAX{return None}
 let mut out=vec![i];
 while p[i]!=usize::MAX-1{i=p[i];out.push(i);}
 out.reverse();Some(out)
}
fn main(){
 let mut rank_cases=0;let mut paths=0;
 for l1 in 1..=6{for l2 in 1..=6{for x1 in -6..=20{for x2 in -6..=20{
  let b=[0,4,8,12,16];let r=b.map(|b|prefix(x1,b,l1)+prefix(x2,b,l2));
  for (i,j) in [(0,4),(0,2),(2,4),(0,1),(1,2),(2,3),(3,4)]{
   let old=prefix(x1,b[i],l1)-prefix(x1,b[j],l1)+prefix(x2,b[i],l2)-prefix(x2,b[j],l2);
   assert_eq!(old,r[i]-r[j]);rank_cases+=1;
  }
 }}}}
 // all 4-node directed graphs without self loops, nonempty sorted source sets,
 // each single forbidden node or none; exact predecessor chains vs early stop.
 let edges=(0..4).flat_map(|i|(0..4).filter(move|&j|i!=j).map(move|j|(i,j))).collect::<Vec<_>>();
 for mask in 0..(1<<edges.len()){
  let mut a=vec![vec![];4];for (k,&(i,j))in edges.iter().enumerate(){if mask>>k&1==1{a[i].push(j)}}
  for s in 1..16{let starts=(0..4).filter(|i|s>>i&1==1).collect::<Vec<_>>();
   for ban in 0..=4{
    let(t,_)=bfs(&a,&starts,ban,None);
    for d in 0..4{let(p,found)=bfs(&a,&starts,ban,Some(d));assert_eq!(path(&t,d),found.and_then(|i|path(&p,i)));paths+=1;}
   }
  }
 }
 let a=1.+2f64.powi(-27);let b=1.-2f64.powi(-27);
 assert_eq!(a*b-1.,0.);assert_eq!(a.mul_add(b,-1.),-2f64.powi(-54));
 println!("{{\"integer_partition_checks\":{rank_cases},\"bfs_early_exit_path_checks\":{paths},\"fma_counterexample\":true}}");
}
