// Standalone integer oracle: no MetroFlow imports.
use std::hint::black_box;
fn decoded(bits:u64)->(u128,i32) {
    let e=((bits>>52)&2047) as i32;
    assert!(e<2047);
    let frac=(bits&((1u64<<52)-1)) as u128;
    if e==0 {(frac,-1074)} else {((1u128<<52)|frac,e-1023-52)}
}
fn shift_rne(p:u128,s:i32)->u128 {
    if s<=0 {return p.checked_shl((-s) as u32).unwrap();}
    if s>=128 {return 0;}
    let s=s as u32;
    let q=p>>s;
    let r=p&((1u128<<s)-1);
    let half=1u128<<(s-1);
    q+u128::from(r>half || (r==half && q&1==1))
}
fn soft_mul(a:u64,b:u64)->u64 {
    let sign=(a^b)&(1u64<<63);
    let (ma,ea)=decoded(a); let (mb,eb)=decoded(b);
    let p=ma*mb;
    if p==0 {return sign;}
    let e=ea+eb;
    let top=127-p.leading_zeros() as i32+e;
    if top < -1022 {return sign | shift_rne(p,-1074-e) as u64;}
    let mut t=top;
    let mut q=shift_rne(p,t-52-e);
    if q==(1u128<<53) {q>>=1;t+=1;}
    if t>1023 {return sign|0x7ff0000000000000;}
    assert!((1u128<<52)<=q && q<(1u128<<53));
    sign|(((t+1023) as u64)<<52)|((q-(1u128<<52))as u64)
}
fn native_mul(a:u64,b:u64)->u64 {
    (black_box(f64::from_bits(a))*black_box(f64::from_bits(b))).to_bits()
}
fn row_oracle(d:&[(u64,u64)],codes:&[usize],f:u64)->Vec<(usize,u64,u64)> {
    codes.iter().enumerate().filter_map(|(i,&c)| {
        let m=soft_mul(d[c].0,f);
        (f64::from_bits(m)>0.0).then(||(i,m,soft_mul(d[c].1,f)))
    }).collect()
}
fn cached(d:&[(u64,u64)],codes:&[usize],f:u64)->Vec<(usize,u64,u64)> {
    let table:Vec<_>=d.iter().map(|&(m,b)|{
        let s=native_mul(m,f);
        (s,if f64::from_bits(s)>0.0 {native_mul(b,f)}else{0})
    }).collect();
    codes.iter().enumerate().filter_map(|(i,&c)|{
        let (m,b)=table[c];
        (f64::from_bits(m)>0.).then_some((i,m,b))
    }).collect()
}
fn main() {
    let masses:[u64;23]=[
        0,1,2,3,4,7,15,0x000fffffffffffff,0x0010000000000000,
        0x0010000000000001,0x3cb0000000000000,0x3fd0000000000000,
        0x3fd3333333333333,0x3fe0000000000000,0x3fe6666666666666,
        0x3fefffffffffffff,0x3ff0000000000000,0x3ff0000000000001,
        0x4000000000000000,0x4340000000000000,0x7feffffffffffffe,
        0x7fefffffffffffff,0x8000000000000000];
    let fractions:[u64;12]=[0,0x8000000000000000,1,2,0x0010000000000000,
        0x3ca0000000000000,0x3fd0000000000000,0x3fd3333333333333,
        0x3fe0000000000000,0x3fe6666666666666,0x3fefffffffffffff,
        0x3ff0000000000000];
    let mut products=0u64;
    for &a in &masses {for &b in &fractions {for sign in [0,1u64<<63] {
        let x=a^sign;
        assert_eq!(native_mul(x,b),soft_mul(x,b),"product {x:016x} {b:016x}");
        products+=1;
    }}}
    let mut streams=0u64; let mut rows=0u64;
    // All 3-symbol words of length0..7; subnormal filtering and signedzero.
    let d=[(1,0x8000000000000000),(0x3ff0000000000000,0x8000000000000000),
        (0x3fd3333333333333,0x3fe6666666666666)];
    for n in 0..=7u32 {for word in 0..3usize.pow(n) {
        let mut w=word; let mut codes=Vec::new();
        for _ in 0..n {codes.push(w%3);w/=3;}
        for &f in &fractions {
            let expected=row_oracle(&d,&codes,f);
            let observed=cached(&d,&codes,f);
            assert_eq!(observed,expected);
            rows+=n as u64; streams+=1;
        }
    }}
    // Deterministic wide-exponent mantissa samples; not exhaustive binary64.
    let mut seed=0x4d4554524f464c4fu64;
    let mut sampled=0u64;
    for _ in 0..100_000 {
        seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;
        let a=seed&0x7fefffffffffffff;
        seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;
        let b=seed%0x3ff0000000000001;
        assert_eq!(native_mul(a,b),soft_mul(a,b));
        sampled+=1;
    }
    let half=0x3fe0000000000000;
    assert_eq!(soft_mul(1,half),0);
    assert_eq!(soft_mul(2,half),1);
    assert_eq!(native_mul(0x8000000000000000,half),0x8000000000000000);
    println!("{{\"boundary_product_cases\":{products},\"sampled_product_cases\":{sampled},\"ordered_stream_cases\":{streams},\"visited_ordinals\":{rows},\"wrong_aggregate_counterexample\":true,\"signed_zero_preserved\":true,\"software_rounding\":\"u128_exact_significand_product_round_ties_even\"}}");
}
