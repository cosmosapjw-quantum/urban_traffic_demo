//! Independent finite constructions for the projection contract. Units are seconds, metres, m/s.
fn base(t: f64) -> f64 {
    60.0_f64.max(0.15 * t)
}
fn guard(old: f64, new: f64, a: f64, k: f64) -> f64 {
    old - new - base(old) * (1.0 + k * (1.0 - a))
}
fn advance(a: f64, u: f64, h: f64, tau: f64) -> f64 {
    a + (u - a) * -(-h / tau).exp_m1()
}
#[test]
fn equal_activity_mean_distinct_switch_counts_and_zero_coupling() {
    let decisions = |states: [f64; 2], k| states.map(|a| guard(400., 315., a, k) >= 0.);
    assert_eq!(decisions([0., 1.], 1.), [false, true]);
    assert_eq!(decisions([0.5, 0.5], 1.), [false, false]);
    assert_eq!(decisions([0., 1.], 0.), decisions([0.5, 0.5], 0.));
    // Same mean post-state: P(0)=P(1)=1/2 vs a deterministic delta at 1/2.
    // A threshold receiver distinguishes the full jump laws.
    assert_eq!([0., 1.].iter().filter(|&&x| x > 0.75).count(), 1);
    assert_eq!([0.5, 0.5].iter().filter(|&&x| x > 0.75).count(), 0);
}
#[test]
fn driver_memory_tail_and_context_change() {
    let h = 120.0;
    let tau = 120.0;
    let a = advance(0., 1., h, tau);
    let b = advance(0., 0., h, tau);
    let future_a = advance(a, 0., h, tau);
    let future_b = advance(b, 0., h, tau);
    assert!((future_a - future_b - (a - b) * (-h / tau).exp()).abs() < 4e-16);
    assert!(guard(400., 306., a, 1.) > 0.);
    assert!(guard(400., 306., b, 1.) < 0.);
    assert!((advance(a, 1., 0., tau) - a).abs() < f64::EPSILON);
}
#[test]
fn guard_bound_straddles_absolute_relative_kink() {
    for old in [0., 399.9, 400., 400.1, 900.] {
        for new in [0., 123., 312., 500.] {
            for a in [0., 0.5, 1.] {
                for k in [0., 1., 4.] {
                    let pert_old: f64 = old + 0.3;
                    let pert_new: f64 = new + 0.4;
                    let pert_a: f64 = a * 0.9;
                    let bound = (1. + (1. + k) * 0.15) * (pert_old - old).abs()
                        + (pert_new - new).abs()
                        + k * base(pert_old) * (a - pert_a).abs();
                    let g = guard(old, new, a, k);
                    let gt = guard(pert_old, pert_new, pert_a, k);
                    assert!((gt - g).abs() <= bound + 1e-12);
                    if g.abs() > bound {
                        assert_eq!(g >= 0., gt >= 0.);
                    }
                }
            }
        }
    }
    let equality = guard(400., 310., 0.5, 1.);
    assert_eq!(equality, 0.);
    assert!(guard(400., 310.0000001, 0.5, 1.) < 0.);
}
#[test]
fn material_mode_and_gap_obstruct_the_projected_flow() {
    // Freeze jump rates at zero. Both copies start at rest with identical routing preparation.
    let tau = 10.;
    let u = 10.;
    let t = tau * 2.0_f64.ln();
    let on_v = advance(0., u, t, tau);
    let on_s = u * t - tau * on_v;
    let off_s = 0.;
    assert!((on_v - 5.).abs() < 1e-13);
    assert!((on_s - 19.31471805599453).abs() < 1e-12);
    assert!(on_s >= 19. && off_s < 19.);
    // Same speed and gap marginals. Conditional brake triggers if gap < stopping distance.
    let braking_count = |states: [(f64, f64); 2]| {
        states
            .iter()
            .filter(|&&(v, gap)| gap < v * v / (2. * 4.))
            .count()
    };
    assert_eq!(braking_count([(10., 8.), (2., 20.)]), 1);
    assert_eq!(braking_count([(10., 20.), (2., 8.)]), 0);
}
#[test]
fn birth_velocity_coupling_controls_counted_arrivals() {
    // Positive mass 1 atoms, gap-unconstrained road with length 30 m.
    let completed = |states: [(f64, f64); 2]| {
        states
            .iter()
            .filter(|&&(birth, speed)| birth + 30. / speed <= 3.)
            .count()
    };
    assert_eq!(completed([(0., 15.), (4., 5.)]), 1);
    assert_eq!(completed([(0., 5.), (4., 15.)]), 0);
}
#[test]
fn delayed_message_and_review_bounds_require_all_attempts() {
    // Same released information at t=0, one pending report due at t=60 in only one world.
    // A release boundary changes the driver on (60,180], even with identical physical paths.
    let at_180 = advance(0., 1., 120., 120.);
    assert!(guard(400., 306., at_180, 1.) > 0.);
    assert!(guard(400., 306., 0., 1.) < 0.);
    let attempts = |t_end: u64, cap: usize| {
        let mut next = 0;
        let mut count = 0;
        for t in 0..=t_end {
            if t >= next && count < cap {
                count += 1;
                next = t + 300; // Applies to no-path, rejected and accepted.
            }
        }
        count
    };
    for h in [0, 299, 300, 1200, 86400] {
        assert_eq!(attempts(h, 32), 32.min(1 + (h / 300) as usize));
    }
}
