//! rustc --edition=2021 -O tools/research/q08_capacity_probe.rs -o /tmp/capacity
//! Deterministic synthetic substrate at the closure network's dimensions.
//! Measures both loops together. Do not infer a whole-solver or isolated SIMD gain.
#[path = "../../crates/metroflow-rust/src/v1_capacity.rs"]
mod capacity;
use std::{hint::black_box, time::Instant};
type Window = (usize, f64, f64, f64);

struct Buffers {
    groups: Vec<[f64; 6]>,
    factor: Vec<f64>,
    receive: Vec<f64>,
    free: Vec<f64>,
}
impl Buffers {
    fn new(n: usize) -> Self {
        let groups = (0..n)
            .map(|i| {
                [
                    100.,
                    10.,
                    0.45 + ((i * 73) % 151) as f64 / 100.,
                    1.,
                    100.,
                    1.,
                ]
            })
            .collect();
        Self {
            groups,
            factor: vec![0.; n],
            receive: vec![0.; n],
            free: vec![0.; n],
        }
    }
    #[inline(never)]
    fn step(&mut self, windows: &[Window], mid: f64, dt: f64, scale: f64, opt: bool) {
        if opt {
            capacity::factors(&mut self.factor, windows, mid);
            for i in 0..self.groups.len() {
                self.receive[i] = self.groups[i][2] * self.factor[i] * scale;
            }
            if dt == 0. {
                self.free.copy_from_slice(&self.receive);
            } else {
                capacity::budgets(&self.receive, &mut self.free, dt);
            }
        } else {
            if windows.is_empty() {
                self.factor.fill(1.);
            } else {
                for (i, x) in self.factor.iter_mut().enumerate() {
                    *x = windows
                        .iter()
                        .filter(|w| w.0 == i && w.1 <= mid && mid < w.2)
                        .fold(1., |a, w| a * w.3);
                }
            }
            for i in 0..self.groups.len() {
                let r = self.groups[i][2] * self.factor[i] * scale;
                self.receive[i] = r;
                self.free[i] = if dt == 0. { r } else { r * dt };
            }
        }
        black_box((&self.factor, &self.receive, &self.free));
    }
    fn time(&mut self, windows: &[Window], opt: bool, reps: usize) -> u128 {
        let start = Instant::now();
        for i in 0..reps {
            let dt = [0., 0., 0.625, 1.25][i % 4];
            self.step(
                black_box(windows),
                if i % 3 == 0 { 36000. } else { 25200. },
                dt,
                black_box(1.),
                opt,
            );
        }
        start.elapsed().as_nanos()
    }
}
fn main() {
    let mut a = Buffers::new(5432);
    let mut b = Buffers::new(5432);
    #[cfg(target_arch = "x86_64")]
    let avx = std::arch::is_x86_feature_detected!("avx");
    #[cfg(not(target_arch = "x86_64"))]
    let avx = false;
    println!("windows,roads,avx,repetitions,order,baseline_ns,candidate_ns,ratio,bitwise_equal");
    for w in [0, 2, 32] {
        let windows: Vec<Window> = (0..w)
            .map(|j| {
                (
                    1233 + 48 * (j % 7),
                    25200.,
                    36000.,
                    if j < 2 { 0. } else { 0.65 },
                )
            })
            .collect();
        for t in [25000., 25200., 30000., 36000.] {
            for dt in [0., 0.625, 1.25] {
                a.step(&windows, t, dt, 1., false);
                b.step(&windows, t, dt, 1., true);
                for (x, y) in [
                    (&a.factor, &b.factor),
                    (&a.receive, &b.receive),
                    (&a.free, &b.free),
                ] {
                    assert!(x.iter().zip(y).all(|(x, y)| x.to_bits() == y.to_bits()));
                }
            }
        }
        a.time(&windows, false, 64);
        b.time(&windows, true, 64);
        let reps = if w > 2 { 512 } else { 2048 };
        for order in ["AB", "BA", "AB", "BA", "AB", "BA"] {
            let (base, fast) = if order == "AB" {
                (a.time(&windows, false, reps), b.time(&windows, true, reps))
            } else {
                let f = b.time(&windows, true, reps);
                (a.time(&windows, false, reps), f)
            };
            println!(
                "{w},5432,{avx},{reps},{order},{base},{fast},{:.5},true",
                base as f64 / fast as f64
            );
        }
    }
}
