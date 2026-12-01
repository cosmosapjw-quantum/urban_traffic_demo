// Independent exact finite discriminators: no production module imports.
fn main(){
    let(mut partitions,mut rows,mut owners,mut chords)=(0u64,0u64,0u64,0u64);
    for n in 0..=12 {for mask in 0..1u32<<n{
        let original=(0..n).map(|i|(i,(mask>>i)&1)).collect::<Vec<_>>();
        let mut due=Vec::new();let mut future=Vec::new();
        for &x in &original{if x.1==1{due.push(x)}else{future.push(x)}}
        let d=original.iter().filter(|x|x.1==1).copied().collect::<Vec<_>>();
        let f=original.iter().filter(|x|x.1==0).copied().collect::<Vec<_>>();
        assert_eq!(due,d);assert_eq!(future,f);
        assert_eq!(due.len()+future.len(),n);partitions+=1;rows+=n as u64;
    }}
    for a in 0..=20u64 {for b in 0..=20u64 {for c in 0..=20u64{
        for s in 0..=a.min(b).min(c){
            assert_eq!(a.max(b).max(c)-(a-s).max(b-s).max(c-s),s);owners+=1;
        }
    }}}
    // Three positive integer weights on arbitrary interval [0,w], exact mean
    // numerator rsum/M. Verify sum m_i |r_i M-rsum| <= M^2 w/2.
    for w in 0..=8i64 {for x in 0..=w{for y in x..=w{
        for m in 1..=4i64{for n in 1..=4i64{for p in 1..=4i64{
            let mass=m+n+p;let rsum=n*x+p*y;
            let distance=m*rsum.abs()+n*(x*mass-rsum).abs()+p*(y*mass-rsum).abs();
            assert!(2*distance<=mass*mass*w);chords+=1;
        }}}
    }}}
    let b=4533507191u64;let n=95601045u64;let d=48*n-b;let s=d.div_ceil(3);
    assert!(b+3*s>=48*n&&b+3*(s-1)<48*n);
    println!("{{\"stable_partitions\":{partitions},\"row_checks\":{rows},\"owner_max_checks\":{owners},\"chord_checks\":{chords},\"needed_bytes\":{d},\"minimum_per_owner\":{s}}}");
}
