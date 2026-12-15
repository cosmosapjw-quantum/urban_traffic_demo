// Exact integer checks of the finite assertions in cycle02 R05.
// v,w,h in quarter units, acceleration in sixteenths, dt=k/16.
fn main() {
    let mut cone=0u64;
    for v in 0i64..=16 { for w in 0i64..=16 { for z1 in 0i64..=12 { for z2 in 0i64..=12 {
        let h1=2*v+z1; let h2=2*v+z2;
        let a=(h1.min(h2).min(64)-4*v).clamp(-64,32);
        for k in [1,2,4,8,16] {
            let vn=64*v+k*a;
            let hn1=64*h1+4*k*(w-v);
            let hn2=64*h2-4*k*v;
            assert!((0..=1024).contains(&vn));
            assert!(hn1-2*vn>=64*z1-2*k*z1);
            assert!(hn2-2*vn>=64*z2-2*k*z2);
            cone+=1;
        }
    }}}}
    let mut grants=0;
    // Independent finite combinatorial model: each lane head is absent or requests output 0/1.
    for a in 0..3 {for b in 0..3 {for lm in 0..4 {for om in 0..4 {for locks in 0u32..4 {for rr in 0..2 {for token in [false,true] {
        let h=[a,b];
        let eligible=|i:usize| h[i]<2 && lm&(1<<i)!=0 && om&(1<<h[i])!=0 && locks&(1<<h[i])==0;
        let selected=if token {None} else {[rr,1-rr].into_iter().find(|&i|eligible(i))};
        assert_eq!(selected.is_some(),!token&&(eligible(0)||eligible(1)));
        if let Some(i)=selected{
            assert!(eligible(i)); assert!(!token);
            let new=locks|(1<<h[i]); assert_eq!((new^locks).count_ones(),1);
            if i!=rr {assert!(!eligible(rr));}
        }
        grants+=1;
    }}}}}}}
    fn sample(mut n:usize)->[i64;3]{let mut a=[0;3];for x in &mut a{*x=(n%5) as i64;n/=5;}a}
    let mut metric=0;
    for i in 0..125{for j in 0..125{
        let a=sample(i);let b=sample(j);
        let mut s=a;let mut t=b;s.sort();t.sort();
        let sorted=s.iter().zip(t).map(|(x,y)|(x-y).abs()).sum::<i64>();
        let area=(0..4).map(|x|(a.iter().filter(|&&y|y<=x).count() as i64-b.iter().filter(|&&y|y<=x).count() as i64).abs()).sum::<i64>();
        assert_eq!(sorted,area);
        let best=[[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]].into_iter().map(|p|(0..3).map(|k|(a[k]-b[p[k]]).abs()).sum::<i64>()).min().unwrap();
        assert_eq!(sorted,best);metric+=1;
    }}
    println!("{{\"multi_cone_exact_cases\":{cone},\"grant_abstract_cases\":{grants},\"empirical_metric_exact_pairs\":{metric},\"scope\":\"finite exact integer assertion; not general proof or implementation test\"}}");
}
