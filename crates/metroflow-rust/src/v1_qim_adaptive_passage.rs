//! Same-characteristic arrival and terminal speed for the adaptive road and predictor.
use super::{traversal_cache, CoreError, CoreResult, Motion};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Passage {
    pub elapsed_s: f64,
    pub exit_speed_m_s: f64,
}

pub(crate) fn free_passage(
    distance_m: f64,
    entry_m_s: f64,
    target_m_s: f64,
    tau_s: f64,
    accel_m_s2: f64,
    brake_m_s2: f64,
) -> CoreResult<Option<Passage>> {
    let input = [
        distance_m, entry_m_s, target_m_s, tau_s, accel_m_s2, brake_m_s2,
    ];
    if !input.iter().all(|x| x.is_finite() && *x >= 0.)
        || tau_s == 0.
        || accel_m_s2 == 0.
        || brake_m_s2 == 0.
    {
        return Err(CoreError::value("invalid free characteristic inputs"));
    }
    let m = Motion {
        dx: 0.,
        speed: 0.,
        v0: entry_m_s,
        target: target_m_s,
        tau: tau_s,
        accel: accel_m_s2,
        brake: brake_m_s2,
        latent: BTreeMap::new(),
        initial: BTreeMap::new(),
        hazards: BTreeMap::new(),
    };
    let elapsed_s = traversal_cache::exact(input, || m.passage(distance_m))?;
    if elapsed_s == f64::INFINITY {
        return Ok(None);
    }
    let exit_speed_m_s = m.sample(elapsed_s).1;
    if !elapsed_s.is_finite() || !exit_speed_m_s.is_finite() {
        return Err(CoreError::arithmetic("nonfinite free passage result"));
    }
    Ok(Some(Passage {
        elapsed_s,
        exit_speed_m_s,
    }))
}

/// Coarse boundary receiver. During the excess residence time a limited speed
/// mark decays at the class braking bound. Position within that layer is unresolved.
pub(crate) fn boundary_speed(free_exit: f64, brake: f64, extra_wait: f64) -> f64 {
    (free_exit - brake * extra_wait.max(0.)).max(0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};
    #[test]
    fn adaptive_passage_split_rank_and_wait() {
        let len = 100. * (2f64.ln() - 0.5);
        let step = |l, v| free_passage(l, v, 10., 10., 1., 2.).unwrap().unwrap();
        let a = step(len, 0.);
        let b = step(len, a.exit_speed_m_s);
        let c = step(2. * len, 0.);
        assert!((a.exit_speed_m_s - 5.).abs() < 2e-12);
        assert!((a.elapsed_s + b.elapsed_s - c.elapsed_s).abs() < 4e-13);
        assert!((b.exit_speed_m_s - c.exit_speed_m_s).abs() < 4e-13);
        assert!((c.elapsed_s - a.elapsed_s - len / 10. - 1.425970438186111).abs() < 3e-13);
        assert_eq!(step(0., 4.).exit_speed_m_s, 4.);
        assert!((step(1e-8, 10.).elapsed_s - 1e-9).abs() < 1e-20);
        let tiny = step(1e-8, 0.);
        assert!((tiny.elapsed_s - (2e-8f64).sqrt()).abs() < 1e-8 && tiny.exit_speed_m_s > 0.);
        let fast = free_passage(30., 0., 10., 2., 2., 2.).unwrap().unwrap();
        let slow = free_passage(6.2, 0., 2., 2., 2., 2.).unwrap().unwrap();
        assert!((fast.elapsed_s - 5.691750593543107).abs() < 3e-13);
        assert!((slow.elapsed_s - 4.929980672216126).abs() < 3e-13);
        assert!(fast.elapsed_s > slow.elapsed_s && 30. / 10. < 6.2 / 2.);
        assert!(free_passage(1., 0., 0., 2., 2., 2.).unwrap().is_none());
        assert!(free_passage(1., 0., 0., -1., 2., 2.).is_err());
        let br = free_passage(5., 10., 2., 2., 1., 1.).unwrap().unwrap();
        assert!((10. - br.exit_speed_m_s) / br.elapsed_s <= 1. + 1e-12);
        for w in [0., 1.999999, 2., 2.000001, 6.] {
            let v = boundary_speed(5., 1., w);
            assert_eq!(v, (5. - w).max(0.));
        }
        println!(
            "A03 split_s={} whole_s={} v1={} rank_s={}/{}",
            a.elapsed_s + b.elapsed_s,
            c.elapsed_s,
            a.exit_speed_m_s,
            fast.elapsed_s,
            slow.elapsed_s
        );
    }
    #[test]
    fn adaptive_passage_exact_cache_cost() {
        let n = 2048u32;
        let t = Instant::now();
        for i in 0..n {
            black_box(free_passage(20. + f64::from(i) * 0.001, 0., 10., 2., 2., 2.).unwrap());
        }
        let cold = t.elapsed();
        let v = free_passage(20., 0., 10., 2., 2., 2.).unwrap().unwrap();
        let t = Instant::now();
        for _ in 0..n {
            let hit = black_box(
                free_passage(black_box(20.), 0., 10., 2., 2., 2.)
                    .unwrap()
                    .unwrap(),
            );
            assert_eq!(hit.elapsed_s.to_bits(), v.elapsed_s.to_bits());
            assert_eq!(hit.exit_speed_m_s.to_bits(), v.exit_speed_m_s.to_bits());
        }
        println!(
            "A03 per_call_ns distinct_keys={} repeated_key={} n={n}",
            cold.as_nanos() / u128::from(n),
            t.elapsed().as_nanos() / u128::from(n)
        );
    }
}
