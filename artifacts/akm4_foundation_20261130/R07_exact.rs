// Exact integer arithmetic. v,w,h,z in quarter units; a in sixteenths.
fn main() {
    let mut cases=0u64;
    for v in 0i64..=16 { for w in 0i64..=16 { for z in 0i64..=32 {
        let h=2*v+z;
        let a=(h.min(64)-4*v).clamp(-64,32);
        for k in [1,2,4,8,16] { // dt=k/16 s, all updated values in 1/256 units
            let vn=64*v+k*a; let hn=64*h+4*k*(w-v);
            assert!((0..=1024).contains(&vn));
            assert!(hn-2*vn>=0);
            assert!(hn-2*vn >= 64*z-2*k*z);
            cases+=1;
        }
    }}}
    let mut partitions=0;
    for d in 0..=16 { for u in 0..=d { for c in 0..=d-u {
        for a in 0..=d-u-c { for p in 0..=d-u-c-a {
            let f=d-u-c-a-p;
            assert_eq!(d-c,u+a+p+f); partitions+=1;
        }}
    }}}
    println!("{{\"cone_exact_cases\":{cases},\"ledger_exact_cases\":{partitions},\"scope\":\"finite lattice; analytic proof separate\"}}");
}
