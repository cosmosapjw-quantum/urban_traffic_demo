// Independent exact integer finite proof discriminator; no engine imports.
fn main() {
    let mut groups=0u64;let mut checks=0u64;let mut equal=0u64;let mut max_num=0i64;
    // Three nonempty two-mark homogeneous heads, every integer weight 0..4.
    for a in 1..25i64 {for b in 1..25i64 {for c in 1..25i64 {
        let heads=[[a/5,a%5],[b/5,b%5],[c/5,c%5]];
        let m=heads.iter().map(|p|p[0]).sum::<i64>();
        let total=heads.iter().flatten().sum::<i64>();
        let(mut q,mut v,mut max)=(0,0,0);
        for h in heads{
            q+=h[0]+h[1];v+=h[0];
            let d=(total*v-q*m).abs();
            assert!(d<=m*(total-m));
            assert!(4*d<=total*total);
            max=max.max(d);checks+=1;
        }
        assert_eq!(q,total);assert_eq!(v,m);equal+=u64::from(max==0);max_num=max_num.max(max);groups+=1;
    }}}
    // Same positive two-key support, unequal proportions. Equal mass heads
    // [99,1] and [1,99], receive capacities 1 and 1/100.
    // First head min(1/.99,.01/.01)=1, homogeneous min(1/.5,.01/.5)=.02.
    let original_rate=1.;let merged_rate=0.02;
    assert!(original_rate>merged_rate);
    println!("{{\"groups\":{groups},\"prefix_boundary_checks\":{checks},\"zero_prefix_loss_groups\":{equal},\"max_integer_numerator\":{max_num},\"same_positive_support_rate_witness\":[{original_rate},{merged_rate}]}}");
}
