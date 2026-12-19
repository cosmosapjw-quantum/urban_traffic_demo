//! Q12 point-queue reproduction. No proposal runtime or external dataset.
//! Demand and service in eighths of a vehicle per 1.25 s step.
fn check((a, c, delay, pulse, steps): (i64, i64, i64, i64, i64)) {
    let mut departed = 0i64;
    let mut minimum = 0f64;
    let mut recurrence = 0f64;
    let capacity = c as f64 / 8.;
    for t in 0..=steps {
        let arrivals = a * (t - delay).clamp(0, pulse);
        let before = departed;
        departed = arrivals.min(departed + c);
        assert!((0..=c).contains(&(departed - before)));
        assert_eq!(departed + (arrivals - departed).max(0), arrivals);
        let demand = a as f64 / 8. * ((t - delay).max(0).min(pulse) as f64);
        let service = capacity * t as f64;
        minimum = minimum.min(demand - service);
        recurrence = (recurrence + capacity).min(demand);
        let truth = departed as f64 / 8.;
        assert_eq!(
            recurrence.to_bits(),
            truth.to_bits(),
            "t={t}, delay={delay}"
        );
        assert_eq!((service + minimum).to_bits(), truth.to_bits(), "t={t}");
        if steps <= 1000 {
            let direct = (0..=t)
                .map(|s| a * (s - delay).clamp(0, pulse) + c * (t - s))
                .min()
                .unwrap();
            assert_eq!(direct, departed);
        }
    }
    if steps >= delay + pulse && c > 0 && (steps - delay - pulse) * c >= a * pulse {
        assert_eq!(departed, a * pulse);
    }
}

#[test]
fn original_nine_pulses() {
    for (a, c, d, p) in [
        (6, 5, 24, 240),
        (8, 5, 8, 120),
        (4, 3, 40, 300),
        (7, 4, 16, 200),
        (8, 3, 32, 360),
        (5, 4, 12, 400),
        (3, 2, 64, 180),
        (10, 5, 48, 320),
        (2, 5, 20, 240),
    ] {
        check((a, c, d, p, 480));
    }
}

#[test]
fn five_independent_judge_cases() {
    for case in [
        (12, 10, 96, 600, 960),
        (0, 5, 10, 100, 700),
        (4, 7, 5, 900, 960),
        (16, 1, 0, 50, 800),
        (6, 6, 33, 333, 900),
    ] {
        check(case);
    }
}

#[test]
fn zero_capacity_empty_and_long_drain() {
    check((8, 0, 3, 25, 100));
    check((8, 4, 100, 0, 100));
    check((11, 3, 1, 200000, 1000000));
}
