use std::time::Instant;
#[derive(Clone, Debug, PartialEq, Eq)]
struct C { id: u64, q: u64, selected: bool }
fn main() {
    let start=Instant::now();
    let mut lattice=0u64; let mut walk_steps=0u64;
    const M:u64=4096; const END:u64=4*M;
    for d in [4,8,16,64,256] {
        for b in [0u32,2,4] {
            let fine=M/d/(1<<b);
            assert!(fine>0);
            for t in 0..END {
                let mut prev=M/d;
                for j in 0..=b {
                    let q=M/d/(1<<j);
                    let full=((t/q+1)*q).min(END)-t;
                    assert!(full>=1 && full<=prev);
                    assert_eq!((t+full)%fine,0);
                    prev=full; lattice+=1;
                }
            }
            // Forced off-grid events plus variable restart depths.
            for seed in 0..32u64 {
                let events=[31+seed, 4001+seed, 12001+seed];
                let(mut t,mut n,mut ev)=(0,0,0);
                while t<END {
                    let j=((t+seed)%(b as u64+1)) as u32;
                    let q=M/d/(1<<j);
                    let mut end=((t/q+1)*q).min(END);
                    if let Some(&e)=events.iter().find(|&&e| e>t && e<=end) {
                        end=e; ev+=1;
                    }
                    assert!(end>t);t=end;n+=1;
                }
                assert!(n<=END/fine+ev && ev<=3);
                walk_steps+=n;
            }
        }
    }
    let mut stream=0u64;
    for code in 0..4096u64 {
        let q:Vec<u64>=(0..6).map(|i|(code>>(2*i))&3).collect();
        for mask in 0..64u64 {
            let mut all=Vec::new();let mut next=0u64;
            for i in 0..6 {
                if q[i]!=0 { all.push(C{id:next+1,q:q[i],selected:mask&(1<<i)!=0});next+=3; }
                if i==2 || i==5 { next+=i as u64+1; }
            }
            let expected:Vec<C>=all.iter().filter(|x|x.selected).cloned().collect();
            let mass:u64=all.iter().map(|x|x.q).sum();
            let mut kept=Vec::new();let(mut id,mut n,mut sum)=(0u64,0usize,0u64);
            for (i,&v) in q.iter().enumerate() {
                if v>0 {
                    let x=C{id:id.checked_add(1).unwrap(),q:v,selected:mask&(1<<i)!=0};
                    id=id.checked_add(3).unwrap();n+=1;sum+=v;
                    if x.selected {kept.push(x)}
                }
                if i%3==2 {id+=i as u64+1}
            }
            assert_eq!(kept,expected);assert_eq!(sum,mass);assert_eq!(n,all.len());assert_eq!(id,next);
            stream+=1;
        }
    }
    let mut pairs=0u64;
    let mut state=0x12345678abcddcbau64;
    let vector=avx2_available();
    for _ in 0..16384 {
        state=state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a=state as u32 as u64;
        let b:[u64;4]=std::array::from_fn(|_| {
            state=state.wrapping_mul(6364136223846793005).wrapping_add(1);
            state as u32 as u64
        });
        let scalar=b.map(|x|u64::try_from((a as u128)*(x as u128)).unwrap());
        if vector {assert_eq!(product4(a,b),scalar);}
        pairs+=4;
    }
    for a in [0,u32::MAX as u64] {
        for b in [0,1,u32::MAX as u64] {
            assert_eq!((a as u128)*(b as u128),a.checked_mul(b).unwrap() as u128);
            if vector {assert_eq!(product4(a,[b;4]),[a*b;4]);}
            pairs+=1;
        }
    }
    assert!(u64::MAX.checked_mul(2).is_none());
    let numerator=3u128.pow(12)*112;
    let denominator=8u128.pow(12)*6_227_020_800*109;
    assert!(numerator*10u128.pow(18)<denominator*1277);
    let cdf_a=[10u64,20,30,40];let cdf_b=[10u64,20,30,41];
    let jump=(0..=42).map(|t| {
        let a=cdf_a.iter().filter(|&&x|x<=t).count() as i64;
        let b=cdf_b.iter().filter(|&&x|x<=t).count() as i64;
        (a-b).unsigned_abs()
    }).max().unwrap();
    assert_eq!(jump,1);
    assert_eq!(600*256*16+4*8+1+1,2_457_634);
    println!("{{\"status\":\"FINITE_EXACT_CHECKS_PASSED\",\"lattice_queries\":{},\"walk_commits\":{},\"stream_states\":{},\"exact_product_pairs\":{},\"avx2_executed\":{},\"cdf_shift_ticks\":1,\"cdf_sup\":0.25,\"tail_bound_exact_rational\":[\"{}\",\"{}\"],\"registered_step_bound\":2457634,\"elapsed_ms\":{}}}",
        lattice,walk_steps,stream,pairs,vector,numerator,denominator,start.elapsed().as_secs_f64()*1000.);
}
fn avx2_available()->bool{
    #[cfg(target_arch="x86_64")] {std::is_x86_feature_detected!("avx2")}
    #[cfg(not(target_arch="x86_64"))] {false}
}
fn product4(a:u64,b:[u64;4])->[u64;4]{
    assert!(a<=u32::MAX as u64 && b.iter().all(|&x|x<=u32::MAX as u64));
    #[cfg(target_arch="x86_64")] { unsafe {avx(a,b)} }
    #[cfg(not(target_arch="x86_64"))] {b.map(|x|a*x)}
}
#[cfg(target_arch="x86_64")]
#[target_feature(enable="avx2")]
unsafe fn avx(a:u64,b:[u64;4])->[u64;4]{
    use std::arch::x86_64::*;
    let aa=[a;4]; let mut out=[0u64;4];
    _mm256_storeu_si256(out.as_mut_ptr().cast(),_mm256_mul_epu32(
        _mm256_loadu_si256(aa.as_ptr().cast()),_mm256_loadu_si256(b.as_ptr().cast())));
    out
}
