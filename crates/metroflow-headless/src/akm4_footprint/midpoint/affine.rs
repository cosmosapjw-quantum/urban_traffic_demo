//! Opt-in same-law affine-flow trial with fixed whole-interval selection.
//! Real-arithmetic certificate R5; outward binary64 interval guards, no formal
//! IEEE proof of the resulting polynomial or event bracket.
use super::*;
const DEG: usize = 12;
#[derive(Clone, Copy, Debug)]
enum Row {
    Frozen,
    Cap,
    Relax,
    Gap(Option<usize>),
}
#[derive(Clone, Copy, Debug)]
enum Rear {
    Ghost,
    Live(usize),
    Free,
}
fn up(x: f64) -> f64 {
    x.next_up()
}
fn down(x: f64) -> f64 {
    x.next_down()
}
fn action(rows: &[Row; 8], p: &Points) -> Points {
    std::array::from_fn(|i| match rows[i] {
        Row::Frozen => [0.; 2],
        Row::Cap => [p[i][1], 0.],
        Row::Relax => [p[i][1], -p[i][1]],
        Row::Gap(j) => [
            p[i][1],
            -p[i][1] + (j.map_or(0., |j| p[j][0]) - p[i][0]) / 4.,
        ],
    })
}
#[derive(Debug)]
struct Flow {
    rows: [Row; 8],
    old: Points,
    c: [Points; DEG],
    len: usize,
    f0: Points,
}
impl Flow {
    fn build(s: &ESim, t: f64) -> Option<Self> {
        let old = s.points();
        let mut rows = [Row::Frozen; 8];
        let mut d = [0.; 8];
        for (i, o) in s.owners.iter().enumerate() {
            if o.done.is_some() {
                continue;
            }
            if !(o.v >= 0. && o.v <= o.u && o.u <= 4. && o.x.is_finite()) {
                return None;
            }
            d[i] = up(o.u * t).min(up(up(o.v * t) + up(t * t)));
        }
        // Induct on the actual acyclic leader order. Frozen rows are a
        // proven constant solution, not a near-zero velocity threshold.
        let mut stationary = [false; 8];
        for (i, o) in s.owners.iter().enumerate() {
            stationary[i] = o.done.is_some();
        }
        for &i in &s.motion_order()[..s.owners.len()] {
            let o = &s.owners[i];
            if o.done.is_some() {
                continue;
            }
            let rear = if o.grant.is_some() {
                o.leader
                    .filter(|&j| s.owners[j].done.is_none())
                    .map_or(Rear::Free, Rear::Live)
            } else if i % 4 == 0 {
                Rear::Ghost
            } else {
                let j = i - 1;
                let lead = &s.owners[j];
                if lead.x >= lead.length {
                    Rear::Ghost
                } else if up(up(lead.x - lead.length) + d[j]) <= 0. {
                    Rear::Live(j)
                } else {
                    return None;
                }
            };
            // Integer-coordinate equality within 2^40 ensures exact
            // subtraction in binary64. Do not freeze nonzero small gaps.
            let contact = match rear {
                Rear::Ghost => o.x == 0.,
                Rear::Live(j) => {
                    let lead = &s.owners[j];
                    stationary[j]
                        && [lead.x, lead.length, o.x]
                            .into_iter()
                            .all(|z| z.abs() <= 2f64.powi(40) && z.fract() == 0.)
                        && lead.x - lead.length == o.x
                }
                Rear::Free => false,
            };
            if o.v == 0. && contact {
                stationary[i] = true;
                d[i] = 0.;
                rows[i] = Row::Frozen;
                continue;
            }
            let vlo = down(o.v - 4. * t).max(0.);
            let vhi = up(o.v + 2. * t).min(o.u);
            let (wlo, whi, row) = match rear {
                Rear::Free => (o.u, o.u, Row::Relax),
                Rear::Ghost | Rear::Live(_) => {
                    let (rlo, rhi, dl, j) = match rear {
                        Rear::Ghost => (0., 0., 0., None),
                        Rear::Live(j) => {
                            let r = s.owners[j].x - s.owners[j].length;
                            (down(r), up(r), d[j], Some(j))
                        }
                        Rear::Free => unreachable!(),
                    };
                    let h0lo = down(rlo - o.x);
                    let mut hlo = down(h0lo - d[i]);
                    let hhi = up(up(rhi - o.x) + dl);
                    // Exact cone shortcut only when a conservative initial
                    // bound proves it, or exact static ghost contact.
                    if h0lo >= 2. * o.v || (matches!(rear, Rear::Ghost) && o.x == 0. && o.v == 0.) {
                        hlo = hlo.max(0.);
                    }
                    if hhi <= 0. {
                        (0., 0., Row::Relax)
                    } else if hlo >= 4. * o.u {
                        (o.u, o.u, Row::Relax)
                    } else if hlo >= 0. && hhi <= 4. * o.u {
                        (down(hlo / 4.).max(0.), up(hhi / 4.).min(o.u), Row::Gap(j))
                    } else {
                        return None;
                    }
                }
            };
            let amin = down(wlo - vhi);
            let amax = up(whi - vlo);
            rows[i] = if amin >= 2. {
                Row::Cap
            } else if amax <= 2. {
                row
            } else {
                return None;
            };
        }
        let f0 = s.derivative(&old);
        if stationary
            .iter()
            .enumerate()
            .any(|(i, &flag)| flag && f0[i] != [0.; 2])
        {
            return None;
        }
        let mut c = [[[0.; 2]; 8]; DEG];
        c[0] = f0.map(|p| p.map(|x| t * x));
        let mut len = DEG;
        if c[0].iter().flatten().all(|&x| x == 0.) {
            len = 0;
        } else {
            for k in 1..DEG {
                c[k] = action(&rows, &c[k - 1]).map(|p| p.map(|x| t * x / (k + 1) as f64));
                if c[k].iter().flatten().all(|&x| x == 0.) {
                    len = k;
                    break;
                }
            }
        }
        Some(Self {
            rows,
            old,
            c,
            len,
            f0,
        })
    }
    fn evaluate(&self, f: f64) -> Points {
        if self.len == 0 {
            return self.old;
        }
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let mut z = self.c[self.len - 1][i][j];
                for k in (0..self.len - 1).rev() {
                    z = self.c[k][i][j] + f * z;
                }
                self.old[i][j] + f * z
            })
        })
    }
    fn residual(&self, s: &ESim, p: &Points) -> f64 {
        let delta = std::array::from_fn(|i| std::array::from_fn(|j| p[i][j] - self.old[i][j]));
        let a = action(&self.rows, &delta);
        let f = s.derivative(p);
        let mut e = 0f64;
        for i in 0..8 {
            for j in 0..2 {
                e = e.max((f[i][j] - self.f0[i][j] - a[i][j]).abs());
            }
        }
        e
    }
}
#[derive(Default, Debug, Serialize)]
struct Audit {
    affine_steps: u64,
    fallback_steps: u64,
    affine_trials: u64,
    fallback_trials: u64,
    zero_series_steps: u64,
    independent_rk4_checks: u64,
    max_rk4_difference: f64,
    max_branch_residual: f64,
    max_roundoff_projection: f64,
}
fn trial(s: &mut ESim, flow: &Option<Flow>, ticks: u64, full: u64, a: &mut Audit) -> Res<Points> {
    s.work.trials += 1;
    let t = ticks as f64 / MICRO as f64;
    if let Some(flow) = flow {
        a.affine_trials += 1;
        let mut p = flow.evaluate(ticks as f64 / full as f64);
        for (i, o) in s.owners.iter().enumerate() {
            if o.done.is_some() {
                continue;
            }
            need(
                p[i][0] >= o.x - 1e-12 && p[i][1] >= -1e-12 && p[i][1] <= o.u + 1e-12,
                "affine polynomial roundoff domain",
            )?;
            let raw = p[i];
            p[i][0] = p[i][0].max(o.x);
            p[i][1] = p[i][1].clamp(0., o.u);
            a.max_roundoff_projection = a
                .max_roundoff_projection
                .max((raw[0] - p[i][0]).abs())
                .max((raw[1] - p[i][1]).abs());
        }
        Ok(p)
    } else {
        a.fallback_trials += 1;
        Ok(s.midpoint_trial(t))
    }
}
fn independent_rk4(s: &ESim, t: f64) -> Points {
    let mut p = s.points();
    let dt = t / 16.;
    for _ in 0..16 {
        let k1 = s.derivative(&p);
        let k2 = s.derivative(&add_stage(&p, &k1, dt / 2., false));
        let k3 = s.derivative(&add_stage(&p, &k2, dt / 2., false));
        let k4 = s.derivative(&add_stage(&p, &k3, dt, false));
        p = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                p[i][j] + dt * (k1[i][j] + 2. * k2[i][j] + 2. * k3[i][j] + k4[i][j]) / 6.
            })
        });
    }
    p
}
fn compare_points(x: &Points, y: &Points) -> f64 {
    x.iter()
        .zip(y)
        .flat_map(|(x, y)| x.iter().zip(y).map(|(a, b)| (a - b).abs()))
        .fold(0., f64::max)
}
fn one_affine(c: Case, d: u64, check: bool) -> Res<(Receipt1, Audit)> {
    need(
        [4, 8, 16, 64, 256].contains(&d),
        "registered affine denominator",
    )?;
    let mut s = ESim::new(c, Method::Event, d.min(64), true)?;
    s.den = d;
    let mut a = Audit::default();
    let end = H * MICRO;
    let macrostep = MICRO / d;
    while s.t < end {
        if s.owners.iter().all(|o| o.done.is_some()) {
            let val = s.rank_totals();
            for _ in (s.t / (MICRO / 4) + 1)..=(end / (MICRO / 4)) {
                s.common.push(val);
            }
            s.t = end;
            break;
        }
        s.grant()?;
        let full = ((s.t / macrostep + 1) * macrostep).min(end) - s.t;
        let flow = Flow::build(&s, full as f64 / MICRO as f64);
        let mut dt = full;
        let mut p = trial(&mut s, &flow, dt, full, &mut a)?;
        let mut localized = false;
        if s.event(&p) {
            let (mut lo, mut hi) = (0, dt);
            while hi - lo > 1 {
                let m = (lo + hi) / 2;
                let z = trial(&mut s, &flow, m, full, &mut a)?;
                if s.event(&z) {
                    hi = m;
                    p = z;
                } else {
                    lo = m;
                }
            }
            if hi != dt {
                dt = hi;
                p = trial(&mut s, &flow, dt, full, &mut a)?;
            }
            let l = if dt == 1 {
                s.points()
            } else {
                trial(&mut s, &flow, dt - 1, full, &mut a)?
            };
            need(!s.event(&l) && s.event(&p), "affine adjacent event bracket")?;
            s.work.localized += 1;
            s.work.brackets += 1;
            localized = true;
        }
        if let Some(flow) = &flow {
            a.affine_steps += 1;
            a.zero_series_steps += u64::from(flow.len == 0);
            if check && (localized || s.work.steps % 257 == 0) {
                let e = compare_points(&p, &independent_rk4(&s, dt as f64 / MICRO as f64));
                let residual = flow
                    .residual(&s, &p)
                    .max(flow.residual(&s, &flow.evaluate(0.5 * dt as f64 / full as f64)));
                need(
                    e <= 1e-7 && residual <= 2e-12,
                    "affine independent sampled RK4/branch check",
                )?;
                a.independent_rk4_checks += 1;
                a.max_rk4_difference = a.max_rk4_difference.max(e);
                a.max_branch_residual = a.max_branch_residual.max(residual);
            }
        } else {
            a.fallback_steps += 1;
        }
        s.commit(dt, p, check && flow.is_none())?;
    }
    need(
        s.common.len() == H as usize * 4 + 1,
        "affine common coverage",
    )?;
    let source = s.owners.len();
    let completed = s.owners.iter().filter(|o| o.done.is_some()).count();
    let expected = match c {
        Case::Blocked => 1,
        Case::Closed => 0,
        _ => source,
    };
    need(completed == expected, "affine scoped completion")?;
    let total = s.owners.iter().map(Owner::total).sum::<u64>();
    let r = s.rank_totals();
    need(
        r[2] + r[3] <= r[0] + r[1] && r[0] + r[1] <= total,
        "affine source partition",
    )?;
    need(
        a.affine_steps + a.fallback_steps == s.work.steps
            && a.affine_trials + a.fallback_trials == s.work.trials,
        "affine accounting",
    )?;
    let drain_s = (completed == source)
        .then(|| s.owners.iter().filter_map(|o| o.done).max().unwrap() as f64 / MICRO as f64);
    Ok((
        Receipt1 {
            case: c,
            method: "affine_flow".into(),
            den: d,
            source,
            source_rank: total,
            completed,
            drain_s,
            owners: s.owners,
            rank_curve: s.curve,
            common_rank: s.common,
            work: value(s.work)?,
        },
        a,
    ))
}
fn group(c: Case) -> Res<Value> {
    let reference = one_mode(c, Method::Rk4, 256, false, true)?;
    let mut arms = Vec::new();
    for d in [4, 8, 16, 64, 256] {
        let baseline = if d == 256 {
            None
        } else {
            Some(one_mode(c, Method::Event, d, false, true)?)
        };
        match one_affine(c, d, true) {
            Ok((r, a)) => arms.push(
                json!({"den":d,"status":"executed","against_rk4":compare1(&r,&reference),
                "baseline_against_rk4":baseline.as_ref().map(|b|compare1(b,&reference)),
                "against_midpoint":baseline.as_ref().map(|b|compare1(&r,b)),
                "audit":a,"receipt":r}),
            ),
            Err(e) => arms.push(json!({"den":d,"status":"failed","error":e})),
        }
    }
    Ok(json!({"case":c,"ordered_rk4_reference":reference,"arms":arms}))
}
pub(super) fn matrix(threads: usize) -> Res<Value> {
    need([1, 2, 4].contains(&threads), "threads 1/2/4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let groups = pool.install(|| CASES.par_iter().map(|&c| group(c)).collect::<Res<Vec<_>>>())?;
    Ok(
        json!({"schema":"akm4-e1-affine-flow-v0","microticks_per_s":MICRO,
        "scope":"same exact W law, whole-interval affine branch Taylor or unchanged midpoint; den256 diagnostic; no global hybrid order",
        "groups":groups,"release_accepted":false}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn preview(s: &ESim, t: f64) -> Points {
        Flow::build(s, t)
            .expect("whole interval certified")
            .evaluate(1.)
    }
    #[test]
    fn affine_stationary_obstacle_exact() {
        let mut s = ESim::new(Case::Closed, Method::Event, 4, false).unwrap();
        s.owners.truncate(1);
        s.owners[0].x = -1.;
        s.owners[0].v = 0.;
        let t = 0.25f64;
        let p = preview(&s, t);
        let x = -(1. + t / 2.) * (-t / 2.).exp();
        let v = t / 4. * (-t / 2.).exp();
        let err = (p[0][0] - x).abs().max((p[0][1] - v).abs());
        assert!(
            err <= 2e-14,
            "stationary obstacle exact solution error {err:.17e}"
        );
    }
    #[test]
    fn affine_trial_monotone_and_ambiguous_cap_fallback() {
        let mut s = ESim::new(Case::Closed, Method::Event, 4, false).unwrap();
        s.owners.truncate(1);
        s.owners[0].x = -1.;
        s.owners[0].v = 0.;
        let f = Flow::build(&s, 0.25).unwrap();
        let mut prev = s.owners[0].x;
        for i in 0..=1024 {
            let p = f.evaluate(i as f64 / 1024.);
            assert!(p[0][0] >= prev);
            prev = p[0][0];
            assert!(-p[0][0] >= 2. * p[0][1]);
        }
        s.owners[0].x = -8.;
        s.owners[0].v = 0.;
        assert!(Flow::build(&s, 0.25).is_none());
    }
    #[test]
    fn affine_junction_actual_consumers() {
        let (r, a) = one_affine(Case::Merge, 4, true).unwrap();
        assert_eq!(r.completed, 8);
        assert!(a.affine_steps > 0 && a.fallback_steps > 0 && a.independent_rk4_checks > 0);
        assert!(matrix(3).is_err());
    }
}
#[cfg(test)]
#[test]
fn exact_closed_contact_chain_uses_zero_series() {
    let s = ESim::new(Case::Closed, Method::Event, 4, false).unwrap();
    let f = Flow::build(&s, 0.25).expect("exact stationary contact chain should certify");
    assert_eq!(f.len, 0);
    assert_eq!(f.evaluate(1.), s.points());
}
#[cfg(test)]
#[test]
fn exact_contact_rule_does_not_freeze_positive_gap() {
    let mut s = ESim::new(Case::Closed, Method::Event, 4, false).unwrap();
    s.owners.truncate(2);
    s.owners[1].x -= 1. / 1024.;
    let f = Flow::build(&s, 0.25).expect("positive gap affine branch");
    let p = f.evaluate(1.);
    assert!(p[1][0] > s.owners[1].x && p[1][1] > 0.);
    assert_eq!(p[0], s.points()[0]);
}
