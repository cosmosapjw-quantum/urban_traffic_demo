// Exact finite verification independent of the runtime auditor.
fn main() {
    let (mut cases,mut edges,mut marks)=(0u64,0u64,0u64);
    // Each rank atom moves only forward, hence nonincreasing route position along rank.
    for m in 1..=5usize {
        for w in 0..=6usize {
            let base=m+2;
            for code in 0..base.pow(w as u32) {
                let mut p=vec![0usize;w];let mut z=code;
                for x in &mut p {*x=z%base;z/=base;}
                if p.windows(2).any(|v|v[0]<v[1]) {continue}
                let mut hist=vec![0usize;base]; for &x in &p {hist[x]+=1;}
                let mut suffix=hist[m+1];let mut a=vec![0;m];let mut b=vec![0;m];
                for k in (1..=m).rev(){b[k-1]=suffix;suffix+=hist[k];a[k-1]=suffix;}
                for k in 1..=m{
                    assert_eq!(a[k-1],p.iter().filter(|&&v|v>=k).count());
                    assert_eq!(b[k-1],p.iter().filter(|&&v|v>k).count());
                    assert_eq!(a[k-1]-b[k-1],hist[k]);
                    if k<m {assert_eq!(b[k-1],a[k]);}
                    edges+=1;
                }
                assert_eq!(a[0],w-hist[0]);assert_eq!(b[m-1],hist[m+1]);
                cases+=1;
            }
        }
    }
    // Same marginals, different marked rank order.
    for w in 1..=8u32 {for a in 0..w {for b in a+1..w {
        let mut labels:Vec<_>=(0..w).collect();let orig=labels.clone();
        labels.swap(a as usize,b as usize);
        assert_ne!(orig,labels);assert_eq!(orig.iter().sum::<u32>(),labels.iter().sum());marks+=1;
    }}}
    println!("{{\"rank_partitions\":{cases},\"edge_prefix_checks\":{edges},\"mark_order_counterexamples\":{marks}}}");
}
