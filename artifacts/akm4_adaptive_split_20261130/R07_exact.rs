fn main(){
 let mut cases=0u64;let mut splits=0u64;
 let q=4i64;
 for d in [1i64,2,4,8]{for u in 1..=4*q{for v in 0..=u{for w in 0..=4*q{for h in 2*d*v..=2*d*v+64{
 let target=(h/(4*d)).min(u);
 let vn=v+(target-v).clamp(-4*q,2*q).div_euclid(d);
 assert!((0..=u).contains(&vn));assert!(h+w-v>=2*d*vn);cases+=1;
 }}}}}
 for d in [4i64,8,16]{for n in 2..=8{for p in 5..=20{for ell in 1..p{for v in 0..=4*q{for h in 0..=20{
 let f=|g:i64|v+((g/(4*d)).min(4*q)-v).clamp(-4*q,2*q).div_euclid(d);
 let head=f(h);let inner=f(p-ell);
 let a:Vec<_>=(0..n).map(|i|(-i*p+v,if i==0{head}else{inner})).collect();
 let b:Vec<_>=if head==inner{(0..n).map(|i|(-i*p+v,head)).collect()}else{std::iter::once((v,head)).chain((1..n).map(|i|(-i*p+v,inner))).collect()};
 assert_eq!(a,b);splits+=1;
 }}}}}}
 println!("{{\"cone_cases\":{cases},\"split_cases\":{splits}}}");
}
