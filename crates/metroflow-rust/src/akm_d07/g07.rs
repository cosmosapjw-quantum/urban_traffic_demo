//! G07 finite-information and realized accessibility, reusing D07 physics.
use super::*;
use crate::lagged_growth::{
    compile_accessibility, Accessibility, Block, Entry, Growth, GrowthState, Site,
};

const SCALE: f64 = 120.;
const CUTOFF: u32 = 600;
const END: u32 = 1800;
const SLOW: f64 = 3600.;
const CITY: &str = "AKM2-G07-authored-one-way-activity-v0";
const JOBS: u64 = 300;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccessScore {
    pub requested: usize,
    pub supported: usize,
    pub unavailable: usize,
    pub completed: usize,
    pub unfinished_supported: usize,
    pub cutoff_s: u32,
    pub conditional_mean_s: Option<f64>,
    pub realized: f64,
    pub eventual_upper: f64,
    pub effective_cost_s: Option<f64>,
    pub restricted_exposure_veh_s: f64,
}
pub fn access_score(
    requested: usize,
    births: &[u32],
    done: &[Option<f64>],
    h: u32,
) -> CoreResult<AccessScore> {
    if requested == 0
        || births.len() > requested
        || births.len() != done.len()
        || births.iter().any(|&b| b >= h)
    {
        return Err(bad("invalid activity score population or cutoff"));
    }
    let (mut completed, mut age, mut realized, mut tail, mut exposure) = (0usize, 0., 0., 0., 0.);
    for (&b, &d) in births.iter().zip(done) {
        let b = b as f64;
        if d.is_some_and(|t| !t.is_finite() || t < b) {
            return Err(bad("invalid completion time"));
        }
        match d.filter(|&t| t <= h as f64) {
            Some(t) => {
                let a = t - b;
                completed += 1;
                age += a;
                exposure += a;
                realized += (-a / SCALE).exp();
            }
            None => {
                let a = h as f64 - b;
                exposure += a;
                tail += (-a / SCALE).exp();
            }
        }
    }
    let n = requested as f64;
    let a = realized / n;
    let upper = (realized + tail) / n;
    let fraction = completed as f64 / n;
    let mean = (completed > 0).then(|| age / completed as f64);
    if a > fraction + 1e-12
        || upper > births.len() as f64 / n + 1e-12
        || mean.is_some_and(|m| a + 1e-12 < fraction * (-m / SCALE).exp())
    {
        return Err(bad("access score bound"));
    }
    Ok(AccessScore {
        requested,
        supported: births.len(),
        unavailable: requested - births.len(),
        completed,
        unfinished_supported: births.len() - completed,
        cutoff_s: h,
        conditional_mean_s: mean,
        realized: a,
        eventual_upper: upper,
        effective_cost_s: (a > 0.).then(|| -SCALE * a.ln()),
        restricted_exposure_veh_s: exposure,
    })
}
#[cfg(test)]
mod access_tests {
    use super::*;
    #[test]
    fn completion_conditioning_reverses_ranking() {
        let a = access_score(2, &[0, 0], &[Some(30.), None], 100).unwrap();
        let b = access_score(2, &[0, 0], &[Some(80.), Some(80.)], 100).unwrap();
        assert!(a.conditional_mean_s.unwrap() < b.conditional_mean_s.unwrap());
        assert!(a.realized < b.realized);
        assert!(a.effective_cost_s.unwrap() > b.effective_cost_s.unwrap());
        assert_eq!(a.restricted_exposure_veh_s, 130.);
    }
}
