// Independent finite dictionary and economy assertions.
fn main(){
 let mut words=0u64;let mut rows=0u64;let mut bounds=0u64;
 for n in 1..=8u32 {for w in 0..3usize.pow(n){
  let mut x=w;let mut v=vec![];for _ in 0..n{v.push([0u64,1,1u64<<63][x%3]);x/=3;}
  let mut dict=v.clone();dict.sort_unstable();dict.dedup();
  let code=v.iter().map(|a|dict.binary_search(a).unwrap() as u8).collect::<Vec<_>>();
  assert_eq!(code.iter().map(|&k|dict[k as usize]).collect::<Vec<_>>(),v);
  words+=1;rows+=n as u64;
 }}
 for kb in 1..=256u64 {for kd in 1..=256u64{
   let h=288;let raw=28*256;let d=14*256+8*(kb+kd)+h;
   assert_eq!(d<raw,8*(kb+kd)<14*256-h);bounds+=1;
 }}
 let deficit=95601045u64*48-4501882215;
 assert_eq!(deficit,86967945);assert_eq!(deficit.div_ceil(3),28989315);
 println!("{{\"ternary_words\":{words},\"row_checks\":{rows},\"cardinality_checks\":{bounds},\"deficit\":{deficit},\"minimum_per_owner\":{}}}",deficit.div_ceil(3));
}
