// Independent free-front characteristic for U=4, A=2, tau=1, red release at 4 s.
fn distance(t:f64)->f64 {
    if t<=1. { t*t } else { 1.+4.*(t-1.)-2.*(1.-(-(t-1.)).exp()) }
}
fn main(){
    let mut lo=1.; let mut hi=180.;
    for _ in 0..80 {
        let m=(lo+hi)/2.;
        if distance(m)<65. {lo=m;} else {hi=m;}
    }
    let root=(lo+hi)/2.;
    let a=4.+root;
    let err=(21.5625-a).abs();
    // Theorem T3 conservative sum of individual worst-case clearance bounds.
    let b=4.+2./1.+1.*2_f64.ln();
    let drain_bound=4.+4.*(b-4.)+(65.+70.+75.+80.)*2./4.;
    assert!((distance(root)-65.).abs()<1e-10);
    assert!(err<0.0625+0.08611062143929882/3.99);
    assert!(37.25<=drain_bound && drain_bound<180.);
    println!("analytic_first_arrival_s={a:.12}\nfine_first_arrival_abs_error_s={err:.12}\nconditional_drain_bound_s={drain_bound:.12}");
}
