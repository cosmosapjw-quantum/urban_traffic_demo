// RED: prior midpoint behavior through the candidate seam.
use super::*;
fn preview(s:&ESim,t:f64)->Points {s.midpoint_trial(t)}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn affine_stationary_obstacle_exact() {
        let mut s=ESim::new(Case::Closed,Method::Event,4,false).unwrap();
        s.owners.truncate(1);
        s.owners[0].x=-1.;s.owners[0].v=0.;
        let t=0.25f64;let p=preview(&s,t);
        let x=-(1.+t/2.)*(-t/2.).exp();let v=t/4.*(-t/2.).exp();
        let err=(p[0][0]-x).abs().max((p[0][1]-v).abs());
        assert!(err<=2e-14,"stationary obstacle exact solution error {err:.17e}");
    }
}
