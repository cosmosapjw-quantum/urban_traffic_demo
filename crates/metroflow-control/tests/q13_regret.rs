use metroflow_control::q10_theory::{
    compare_policy_intervals, outward_mean_regret, trip_regret_interval, PolicyDominanceVerdict::*,
};

#[test]
fn censored_completion_has_no_finite_upper() {
    let r = trip_regret_interval(7, 6400., 6400., 900., 1000., false, true).unwrap();
    assert!(r.lower_s <= 5400. && r.lower_s > 5399.);
    assert_eq!(r.upper_s, f64::INFINITY);
    let (lo, hi, n) = outward_mean_regret(&[r], &[7]).unwrap();
    assert_eq!((hi, n), (f64::INFINITY, 1));
    assert_eq!(
        compare_policy_intervals((0., 5000.), (lo, hi)),
        ProvenReduction
    );
    assert_eq!(compare_policy_intervals((0., lo), (lo, hi)), Inconclusive);
    assert_eq!(
        compare_policy_intervals((lo, hi), (0., 5000.)),
        ProvenRegression
    );
    assert_eq!(
        compare_policy_intervals((0., f64::NAN), (lo, hi)),
        InvalidOrIncomplete
    );
}

#[test]
fn one_ulp_inversion_is_invalid() {
    assert!(trip_regret_interval(1, 10., 10., 1f64.next_up(), 1., false, false).is_err());
    assert!(outward_mean_regret(&[], &[]).is_err());
}
