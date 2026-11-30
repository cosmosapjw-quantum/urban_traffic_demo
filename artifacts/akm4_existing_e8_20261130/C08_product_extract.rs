fn dyadic(v: f64) -> (u64, i32) {
    debug_assert!(v.is_finite() && v >= 0.);
    let b = v.to_bits();
    let exp = ((b >> 52) & 2047) as i32;
    let sig = b & ((1u64 << 52) - 1);
    if exp == 0 {
        (sig, -1074)
    } else {
        (sig | (1 << 52), exp - 1075)
    }
}
fn product(a: f64, b: f64) -> (u128, i32) {
    let (x, e) = dyadic(a);
    let (y, f) = dyadic(b);
    let p = x as u128 * y as u128;
    if p == 0 {
        (0, 0)
    } else {
        let z = p.trailing_zeros();
        (p >> z, e + f + z as i32)
    }
}
fn same_product(a: f64, b: f64, c: f64, d: f64) -> bool {
    product(a, b) == product(c, d)
}
