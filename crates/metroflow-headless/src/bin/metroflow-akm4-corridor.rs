//! AKM4 bounded ordered corridor reference; not the production network solver.
use std::fmt::Write;
const N: usize = 4;
const U: f64 = 4.;
const LENGTH: f64 = 5.;
const LINE: f64 = 20.;
const EXIT: f64 = 80.;
const OPEN_S: u64 = 4;
const HORIZON_S: u64 = 180;
#[derive(Clone, Debug, PartialEq)]
struct State {
    x: [f64; N],
    v: [f64; N],
    tick: u64,
    head: usize,
    arrivals: [Option<u64>; N],
    junction: [Option<u64>; N],
    min_cone: f64,
    max_front_x_error: f64,
    max_front_v_error: f64,
    max_speed: f64,
}
#[derive(Clone, Debug, PartialEq)]
struct Run {
    den: u64,
    open: bool,
    physical: State,
    observed_splits: usize,
}
impl State {
    fn new() -> Self {
        Self {
            x: [20., 15., 10., 5.],
            v: [0.; N],
            tick: 0,
            head: 0,
            arrivals: [None; N],
            junction: [None; N],
            min_cone: 0.,
            max_front_x_error: 0.,
            max_front_v_error: 0.,
            max_speed: 0.,
        }
    }
    fn step(&mut self, den: u64, open: bool) -> Result<(), String> {
        let old = self.clone();
        let green = open && old.tick >= OPEN_S * den;
        let dt = 1. / den as f64;
        for i in old.head..N {
            let gap = if i > old.head {
                Some(old.x[i - 1] - LENGTH - old.x[i])
            } else if !green {
                Some(LINE - old.x[i])
            } else {
                None
            };
            let target = gap.map_or(U, |h| (h / 4.).clamp(0., U));
            let a = (target - old.v[i]).clamp(-4., 2.);
            self.x[i] = old.x[i] + dt * old.v[i];
            self.v[i] = old.v[i] + dt * a;
        }
        self.tick += 1;
        for i in old.head..N {
            let v = self.v[i];
            if !self.x[i].is_finite()
                || !v.is_finite()
                || !(-1e-12..=U + 1e-12).contains(&v)
                || self.x[i] < old.x[i]
            {
                return Err("invalid state".into());
            }
            self.max_speed = self.max_speed.max(v);
            let gap = if i > old.head {
                Some(self.x[i - 1] - LENGTH - self.x[i])
            } else if !green {
                Some(LINE - self.x[i])
            } else {
                None
            };
            if let Some(h) = gap {
                let cone = h - 2. * v;
                self.min_cone = self.min_cone.min(cone);
                if cone < -1e-10 {
                    return Err(format!("cone violation {cone}"));
                }
            }
            if self.x[i] > LINE && self.junction[i].is_none() {
                if !green {
                    return Err("red crossing".into());
                }
                self.junction[i] = Some(self.tick);
            }
        }
        // Analytic free-front reference independent of time stepping.
        if old.head == 0 && green {
            let t = (self.tick - OPEN_S * den) as f64 / den as f64;
            let (d, v) = free_front(t);
            self.max_front_x_error = self.max_front_x_error.max((self.x[0] - LINE - d).abs());
            self.max_front_v_error = self.max_front_v_error.max((self.v[0] - v).abs());
        }
        while self.head < N && self.x[self.head] - LENGTH >= EXIT {
            if self.junction[self.head].is_none() {
                return Err("arrival without crossing".into());
            }
            self.arrivals[self.head] = Some(self.tick);
            self.head += 1;
        }
        if self.arrivals.iter().filter(|a| a.is_some()).count() != self.head {
            return Err("owner partition violation".into());
        }
        Ok(())
    }
}
fn free_front(t: f64) -> (f64, f64) {
    if t <= 1. {
        (t * t, 2. * t)
    } else {
        let r = t - 1.;
        (1. + 4. * r + 2. * (-r).exp_m1(), 4. - 2. * (-r).exp())
    }
}
fn run(den: u64, open: bool, split: bool) -> Result<Run, String> {
    if ![4, 8, 16].contains(&den) {
        return Err("unsupported time denominator".into());
    }
    let mut s = State::new();
    let mut observed_splits = 0;
    while s.tick < HORIZON_S * den {
        let old_x = s.x;
        let old_head = s.head;
        s.step(den, open)?;
        if split {
            for (i, x) in old_x.iter().enumerate().skip(old_head) {
                for edge in [40., 60.] {
                    if *x <= edge && s.x[i] > edge {
                        observed_splits += 1;
                    }
                }
            }
        }
    }
    Ok(Run {
        den,
        open,
        physical: s,
        observed_splits,
    })
}
fn time_array(a: [Option<u64>; N], den: u64) -> String {
    format!(
        "[{}]",
        a.iter()
            .map(|x| x.map_or("null".into(), |t| (t as f64 / den as f64).to_string()))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn render(r: &Run) -> String {
    let s = &r.physical;
    format!(
        r#"{{"den":{},"dt_s":{},"open":{},"source":{},"completed":{},"censored":{},"steps":{},"arrival_s":{},"junction_s":{},"final_x_m":{:?},"final_v_mps":{:?},"min_cone_m":{},"max_speed_mps":{},"front_max_x_error_m":{},"front_max_v_error_mps":{},"observed_splits":{}}}"#,
        r.den,
        1. / r.den as f64,
        r.open,
        N,
        s.head,
        N - s.head,
        s.tick,
        time_array(s.arrivals, r.den),
        time_array(s.junction, r.den),
        s.x,
        s.v,
        s.min_cone,
        s.max_speed,
        s.max_front_x_error,
        s.max_front_v_error,
        r.observed_splits
    )
}
fn compare(a: &Run, b: &Run) -> Result<(f64, f64, f64), String> {
    if a.physical.head != N || b.physical.head != N {
        return Err("unmatched arrivals".into());
    }
    let aa = a.physical.arrivals.map(|x| x.unwrap() * 16 / a.den);
    let bb = b.physical.arrivals.map(|x| x.unwrap() * 16 / b.den);
    let sup = aa
        .iter()
        .chain(bb.iter())
        .map(|t| {
            let ca = aa.iter().filter(|x| *x <= t).count() as i64;
            let cb = bb.iter().filter(|x| *x <= t).count() as i64;
            (ca - cb).unsigned_abs()
        })
        .max()
        .unwrap() as f64
        / N as f64;
    let maxerr = aa
        .iter()
        .zip(bb.iter())
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap() as f64
        / 16.;
    let threshold = (bb.iter().max().unwrap().to_owned() as f64 / 16. * 0.01).max(1.);
    Ok((sup, maxerr, threshold))
}
fn matrix() -> Result<String, String> {
    let runs = [
        run(4, true, false)?,
        run(8, true, false)?,
        run(16, true, false)?,
    ];
    let split = run(16, true, true)?;
    let closed = run(16, false, false)?;
    let mut out = String::from(
        r#"{"schema":"akm4_ordered_corridor_v0","model_identity":"akm4-open-ordered-corridor-v0","status":"REFERENCE_ONLY","scope":"4 ordered rods; reserved corridor","original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"runs":["#,
    );
    for (i, r) in runs.iter().chain([&split, &closed]).enumerate() {
        if i != 0 {
            out.push(',');
        }
        out.push_str(&render(r));
    }
    write!(
        out,
        r#"],"split_physical_equal":{},"temporal_comparisons":["#,
        split.physical == runs[2].physical
    )
    .unwrap();
    for i in 0..2 {
        let (sup, err, lim) = compare(&runs[i], &runs[2])?;
        if i != 0 {
            out.push(',');
        }
        write!(out,r#"{{"coarse_den":{},"fine_den":16,"cdf_sup":{},"matched_p95_error_s":{},"p95_limit_s":{},"cdf_pass":{},"p95_pass":{}}}"#,runs[i].den,sup,err,lim,sup<=0.001,err<=lim).unwrap();
    }
    out.push_str("]}");
    Ok(out)
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [cmd] if cmd == "matrix" => matrix(),
        [cmd, den, gate, split]
            if cmd == "run"
                && ["open", "closed"].contains(&gate.as_str())
                && ["split", "unsplit"].contains(&split.as_str()) =>
        {
            den.parse::<u64>()
                .map_err(|_| "invalid denominator".to_owned())
                .and_then(|d| run(d, gate == "open", split == "split").map(|r| render(&r)))
        }
        _ => Err(
            "usage: metroflow-akm4-corridor matrix | run {4|8|16} {open|closed} {split|unsplit}"
                .into(),
        ),
    };
    match result {
        Ok(x) => println!("{x}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_open_drains_closed_does_not() {
        let o = run(16, true, false).unwrap();
        let c = run(16, false, false).unwrap();
        assert_eq!(o.physical.head, 4);
        assert_eq!(c.physical.head, 0);
        assert!(o.physical.arrivals.windows(2).all(|a| a[0] < a[1]));
        assert!(o.physical.junction.iter().all(|t| t.unwrap() > 4 * 16));
        assert_eq!(c.physical.x, [20., 15., 10., 5.]);
        assert_eq!(c.physical.v, [0.; 4]);
    }
}
#[cfg(test)]
mod additional {
    use super::*;
    #[test]
    fn partition_observation_is_not_physics() {
        let a = run(16, true, false).unwrap();
        let b = run(16, true, true).unwrap();
        assert_eq!(a.physical, b.physical);
        assert_eq!(b.observed_splits, 8);
    }
    #[test]
    fn refine_front_vs_analytic() {
        let a = run(4, true, false).unwrap();
        let b = run(8, true, false).unwrap();
        let c = run(16, true, false).unwrap();
        assert!(a.physical.max_front_x_error > b.physical.max_front_x_error);
        assert!(b.physical.max_front_x_error > c.physical.max_front_x_error);
        assert!(a.physical.max_front_v_error > b.physical.max_front_v_error);
        assert!(b.physical.max_front_v_error > c.physical.max_front_v_error);
        for r in [a, b, c] {
            assert!(r.physical.min_cone >= -1e-10);
            assert_eq!(r.physical.head, N);
        }
    }
    #[test]
    fn invalid_and_replay() {
        assert!(run(0, true, false).is_err());
        assert!(run(32, true, false).is_err());
        let mut s = State::new();
        for _ in 0..333 {
            s.step(16, true).unwrap();
        }
        let mut t = s.clone();
        for _ in 333..2880 {
            t.step(16, true).unwrap();
        }
        assert_eq!(t, run(16, true, false).unwrap().physical);
        assert_eq!(matrix().unwrap(), matrix().unwrap());
    }
}
