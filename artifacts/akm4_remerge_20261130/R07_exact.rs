// Exact finite enumeration of union of two affine progressions.
fn main(){
 let mut cases=0u64;let mut merges=0u64;let mut floors=0u64;
 for n in 1i64..=4{for m in 1i64..=4{for p in 1i64..=7{for r in 1i64..=7{for g in 1i64..=7{for ell in 1i64..=3{
 if (n>1&&p<ell)||(m>1&&r<ell)||g<ell{continue}
 for v in 0..=2{for w in 0..=2{
 let a:Vec<_>=(0..n).map(|i|(-i*p,v)).chain((0..m).map(|j|(-(n-1)*p-g-j*r,w))).collect();
 let exact=a.windows(2).all(|z|z[0].0-z[1].0==g&&z[0].1==z[1].1);
 let rule=v==w&&(n==1||p==g)&&(m==1||r==g);
 assert_eq!(exact,rule);cases+=1;merges+=u64::from(rule);
 }}}}}}}}
 for d in [4i64,8,16,32]{for v in -128i64..=128{let q=v.div_euclid(d);assert!(0<=v-d*q&&v-d*q<d);floors+=1;}}
 println!("{{\"merge_cases\":{cases},\"admitted_merges\":{merges},\"floor_cases\":{floors}}}");
}
