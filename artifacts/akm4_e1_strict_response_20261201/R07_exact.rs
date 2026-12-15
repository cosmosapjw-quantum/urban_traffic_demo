// Independent exact finite audit: first-bin identity then strict lower response.
// Prior unpatched audit is preserved separately. No production imports.
// Rational representation adapted from prior R07_exact.rs; formulas and affine
// enumeration derived afresh from L and its inverse. Overflow checks required.
use std::cmp::Ordering;
use std::ops::{Add, Div, Mul, Sub};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct R(i128, i128);
fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs(); b = b.abs();
    while b != 0 { let t = a % b; a = b; b = t; }
    a
}
impl R {
    fn new(a: i128, b: i128) -> Self {
        assert_ne!(b, 0);
        let g = gcd(a, b); let sign = b.signum();
        Self(sign * a / g, sign * b / g)
    }
}
impl Ord for R {
    fn cmp(&self, b: &Self) -> Ordering {
        (self.0 * b.1).cmp(&(b.0 * self.1))
    }
}
impl PartialOrd for R {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> { Some(self.cmp(b)) }
}
impl Add for R {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        let g = gcd(self.1, b.1);
        Self::new(self.0 * (b.1/g) + b.0 * (self.1/g), (self.1/g)*b.1)
    }
}
impl Sub for R {
    type Output = Self;
    fn sub(self, b: Self) -> Self { self + Self(-b.0, b.1) }
}
impl Mul for R {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let g = gcd(self.0, b.1); let q = gcd(b.0, self.1);
        Self::new((self.0/g)*(b.0/q), (self.1/q)*(b.1/g))
    }
}
impl Div for R {
    type Output = Self;
    fn div(self, b: Self) -> Self { self * Self::new(b.1, b.0) }
}
fn r(n: i128) -> R { R(n, 1) }
fn floor(z: R) -> i128 { z.0.div_euclid(z.1) }
fn lower(z: R, e: R) -> R {
    assert!(z >= r(0) && e >= r(0));
    if e == r(0) || z <= e { return z; }
    let rho = z - r(floor(z/e))*e;
    z - rho.min(e-rho)/r(2)
}
fn inverse(w: R, e: R) -> R {
    assert!(w >= r(0) && e >= r(0));
    if e == r(0) || w <= e { return w; }
    let k = r(floor(w/e))*e; let s = w-k;
    k + if s <= e/r(4) { r(2)*s } else { (r(2)*s+e)/r(3) }
}
fn phi(h: R, u: R, d: R, e: R) -> R {
    lower((lower(h.max(r(0)), d)/r(4)).min(u), e)
}
#[derive(Clone, Copy)]
struct Branch { a: R, b: R, m: R, c: R }
struct Law { u: R, d: R, e: R, sat: R, branches: Vec<Branch> }
impl Law {
    fn new(u: R, d: R, e: R) -> Self {
        assert_eq!(lower(u, e), u); // registered bins divide desired speed
        let sat = inverse(r(4)*u, d);
        let mut knots = vec![r(0), sat];
        if d > r(0) {
            for n in 1..=floor(r(2)*sat/d) {
                let h = r(n)*d/r(2);
                if h < sat { knots.push(h); }
            }
        }
        if e > r(0) {
            for n in 1..=floor(r(2)*u/e) {
                let w = r(n)*e/r(2);
                if w < u { knots.push(inverse(r(4)*w, d)); }
            }
        }
        knots.sort_unstable(); knots.dedup();
        let branches = knots.windows(2).map(|p| {
            let (a,b) = (p[0],p[1]);
            let fa = phi(a,u,d,e); let fb = phi(b,u,d,e);
            let m = (fb-fa)/(b-a); let c = fa-m*a;
            assert!(m >= R::new(1,16) && m <= R::new(9,16));
            for q in [R::new(1,4),R::new(1,2),R::new(3,4)] {
                let h = a+q*(b-a);
                assert_eq!(phi(h,u,d,e),m*h+c);
            }
            Branch{a,b,m,c}
        }).collect();
        Self{u,d,e,sat,branches}
    }
    fn solve(&self, v: R, h: R, dr: R, t: R) -> R {
        let z = r(1)+t/r(2);
        let c = h+dr/r(2); let beta = t/r(2);
        let y0 = v/z; let yu = (v+t*self.u/r(2))/z;
        let root = if c-beta*y0 <= r(0) {
            y0
        } else if c-beta*yu >= self.sat {
            yu
        } else {
            let mut found = None;
            // Independent linear branch enumeration, no search table or solver import.
            for b in &self.branches {
                let y = (v+t*(b.m*c+b.c)/r(2))/(z+t*b.m*beta/r(2));
                let hm = c-beta*y;
                if hm >= b.a && hm <= b.b {
                    assert_eq!(z*y,v+t*phi(hm,self.u,self.d,self.e)/r(2));
                    if let Some(old) = found { assert_eq!(old,y); }
                    found = Some(y);
                }
            }
            found.expect("all exact affine branches enumerated")
        };
        root.min(v+t)
    }
}
fn baseline(v: R, u: R, h: R, dr: R, t: R) -> R {
    let z = r(1)+t/r(2);
    let y0 = v/z; let yu = (v+t*u/r(2))/z;
    let yg = (v+t*(h+dr/r(2))/r(8))/(z+t*t/r(16));
    yg.max(y0).min(yu).min(v+t)
}
fn main() {
    let mut lower_checks=0u64;
    for e in [r(0),R::new(1,2),R::new(1,8),r(1),R::new(1,4)] {
        let mut prev=r(0);
        for n in 0..=1280 {
            let z=R::new(n,64); let w=lower(z,e);
            assert!(w<=z && w>=z/r(2) && z-w<=e/r(4));
            assert_eq!(w==r(0),z==r(0));
            assert_eq!(inverse(w,e),z);
            assert!(w>=prev);
            prev=w;lower_checks+=1;
        }
    }
    let (mut near_checks,mut near_midpoints)=(0u64,0u64);
    let (mut maps,mut branches,mut cases,mut zero,mut positive,
        mut duration,mut duration_moving,mut rear,mut perturb,mut capped) =
        (0u64,0u64,0u64,0u64,0u64,0u64,0u64,0u64,0u64,0u64);
    for uu in [2,3,4] {
        let u=r(uu);
        for d in [r(0),R::new(1,2),R::new(1,8)] {
            for e in [r(0),r(1),R::new(1,4)] {
                let law=Law::new(u,d,e);
                branches+=law.branches.len() as u64;
                let eps=d/r(16)+e/r(4);
                let mut near=r(4)*u;
                if d>r(0) { near=near.min(d); }
                if e>r(0) { near=near.min(r(4)*e); }
                for n in 0..=64 {
                    let h=near*R::new(n,64);
                    assert_eq!(phi(h,u,d,e),h/r(4));near_checks+=1;
                }
                let mut prior=r(0);
                for n in 0..=1280 {
                    let h=R::new(n,64);let p=phi(h,u,d,e);
                    let w=(h/r(4)).min(u);
                    assert!(p<=w && w-p<=eps && p>=prior);
                    assert_eq!(p==r(0),h==r(0));
                    prior=p;maps+=1;
                }
                for vv in 0..=2*uu {
                    let v=R::new(vv,2);
                    for excess in [r(0),R::new(1,16),R::new(1,4),r(1),r(4),r(12)] {
                        let h=r(2)*v+excess;
                        for dr in [r(0),R::new(1,8),r(1),r(4)] {
                            let mut prev_dx=r(0);
                            let mut prev_moving_dx=r(0);
                            for den in [64,16,8,4] {
                                let t=R::new(1,den);
                                let y=law.solve(v,h,dr,t);
                                let dx=t*y;let v1=r(2)*y-v;
                                let hm=h+dr/r(2)-dx/r(2);
                                let a=(v1-v)/t; let target=phi(hm,u,d,e);
                                assert_eq!(a,(target-y).max(r(-4)).min(r(2)));
                                assert!(v1>=r(0) && v1<=u && dx>=r(0) && dx<=t*u && hm>=r(0));
                                if a==r(2) { capped+=1; }
                                let h0=h-r(2)*v;
                                let h1=h+dr-dx-r(2)*v1;
                                assert!((r(1)+t/r(4))*h1 >= (r(1)-t/r(4))*h0+dr);
                                assert!(h1>=r(0));
                                if v==r(0) && h>r(0) { assert!(y>r(0) && v1>r(0));positive+=1; }
                                if v==r(0) && h==r(0) && dr==r(0) { assert_eq!(y,r(0));zero+=1; }
                                assert!(dx>=prev_dx);prev_dx=dx;duration+=1;
                                // Distinct nested endpoint family with nonnegative rear velocity.
                                let moving_dx=t*law.solve(v,h,dr*t,t);
                                assert!(moving_dx>=prev_moving_dx);
                                prev_moving_dx=moving_dx;duration_moving+=1;
                                assert!(law.solve(v,h,dr+R::new(1,8),t)>=y);rear+=1;
                                let exact=baseline(v,u,h,dr,t);
                                assert!(exact>=y);
                                assert!((exact-y)*(r(1)+t/r(2))<=t*eps/r(2));
                                if d==r(0) && e==r(0) { assert_eq!(exact,y); }
                                if hm<=near { assert_eq!(exact,y);near_midpoints+=1; }
                                perturb+=1;cases+=1;
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{{\"status\":\"VERIFIED_SCOPED\",\"response\":\"first-bin identity then triangular lower map\",\"near_stop_map_identity_checks\":{near_checks},\"near_stop_midpoint_identity_checks\":{near_midpoints},\"arithmetic\":\"reduced i128 rationals; overflow checks enabled\",\"source_baseline\":\"f371aebf2c78b120cda6f7da9cd905b5aa662c61\",\"solver\":\"independent affine branch enumeration from gap half knots and inverse speed half knots; no production imports\",\"lower_inverse_checks\":{lower_checks},\"composite_map_checks\":{maps},\"affine_branches\":{branches},\"exact_step_cases\":{cases},\"endpoint_cone_checks\":{cases},\"acceleration_residual_checks\":{cases},\"positive_gap_start_checks\":{positive},\"zero_equilibrium_checks\":{zero},\"fixed_endpoint_duration_checks\":{duration},\"moving_rear_duration_checks\":{duration_moving},\"rear_monotonicity_checks\":{rear},\"local_perturbation_checks\":{perturb},\"active_acceleration_caps\":{capped},\"grid\":{{\"desired_speeds\":[2,3,4],\"initial_velocity\":\"0,1/2,...,u\",\"initial_cone_excess\":[\"0\",\"1/16\",\"1/4\",\"1\",\"4\",\"12\"],\"rear_displacement\":[\"0\",\"1/8\",\"1\",\"4\"],\"gap_bins\":[\"0\",\"1/2\",\"1/8\"],\"response_bins\":[\"0\",\"1\",\"1/4\"],\"step_denominators\":[64,16,8,4],\"map_arguments\":\"n/64 for n=0..1280\"}},\"scope\":\"finite exact checks; no universal theorem, event-network liveness or continuum convergence inferred\"}}");
}
