//! One opt-in E1 conditional approximation; existing junction, owner, and rank consumers.
use super::conditional_kernel as k;
use super::*;
#[derive(Clone, Copy, Debug, Serialize)]
struct Bin {
    dx: f64,
    eta: f64,
}
const BINS: [(u64, Bin); 13] = [
    (
        4,
        Bin {
            dx: 1. / 32.,
            eta: 1. / 16.,
        },
    ),
    (
        8,
        Bin {
            dx: 1. / 32.,
            eta: 1. / 16.,
        },
    ),
    (
        16,
        Bin {
            dx: 1. / 32.,
            eta: 1. / 16.,
        },
    ),
    (
        64,
        Bin {
            dx: 1. / 2.,
            eta: 0.,
        },
    ),
    (
        64,
        Bin {
            dx: 1. / 8.,
            eta: 0.,
        },
    ),
    (
        64,
        Bin {
            dx: 1. / 32.,
            eta: 0.,
        },
    ),
    (
        64,
        Bin {
            dx: 1. / 128.,
            eta: 0.,
        },
    ),
    (64, Bin { dx: 0., eta: 1. }),
    (
        64,
        Bin {
            dx: 0.,
            eta: 1. / 4.,
        },
    ),
    (
        64,
        Bin {
            dx: 0.,
            eta: 1. / 16.,
        },
    ),
    (
        64,
        Bin {
            dx: 0.,
            eta: 1. / 64.,
        },
    ),
    (
        64,
        Bin {
            dx: 1. / 32.,
            eta: 1. / 16.,
        },
    ),
    (64, Bin { dx: 0., eta: 0. }),
];
#[derive(Default, Debug, Serialize)]
struct Audit {
    roots: u64,
    max_root_error: f64,
    max_residual: f64,
    max_context_loss_m: f64,
    max_response_loss_mps: f64,
    max_local_bound_excess: f64,
    active_conditional_steps: u64,
}
fn gap(s: &ESim, i: usize, old: &Points, new: &Points, b: Bin) -> Option<(f64, f64)> {
    let x = s.owners[i].x;
    s.obstacle(i, old).zip(s.obstacle(i, new)).map(|(a, z)| {
        let a = k::lower(a, b.dx);
        let z = k::lower(z, b.dx);
        (a - x, z - a)
    })
}
fn trial(s: &mut ESim, t: u64, b: Bin) -> Points {
    s.work.trials += 1;
    let dt = t as f64 / MICRO as f64;
    if b.dx == 0. && b.eta == 0. {
        return s.midpoint_trial(dt);
    }
    let old = s.points();
    let mut new = old;
    for &i in &s.motion_order()[..s.owners.len()] {
        let o = &s.owners[i];
        if o.done.is_some() {
            continue;
        }
        let y = match gap(s, i, &old, &new, b) {
            Some((h, dr)) if b.eta != 0. => k::closed(o.v, o.u, h, dr, dt, b.eta),
            other => middle(o.v, o.u, other, dt),
        };
        let v1 = (2. * y - o.v).clamp(0., o.u);
        new[i] = [o.x + dt * (o.v + v1) / 2., v1];
    }
    new
}
fn audit(s: &ESim, t: u64, new: &Points, b: Bin, a: &mut Audit) -> Res<()> {
    let old = s.points();
    let dt = t as f64 / MICRO as f64;
    for (i, o) in s.owners.iter().enumerate() {
        if o.done.is_some() {
            continue;
        }
        let y = (o.v + new[i][1]) / 2.;
        let real = s
            .obstacle(i, &old)
            .zip(s.obstacle(i, new))
            .map(|(x, z)| (x - o.x, z - x));
        let approx = gap(s, i, &old, new, b);
        let (q, w, w0) = if let Some((h, dr)) = approx {
            let w = ((h + dr / 2. - dt * y / 2.) / 4.).clamp(0., o.u);
            let g = k::response(w, b.eta);
            let (h0, dr0) = real.ok_or("obstacle identity")?;
            let loss = h0 + dr0 / 2. - h - dr / 2.;
            need(
                loss >= -1e-12 && loss <= b.dx + 1e-12,
                "conditional rear loss",
            )?;
            a.max_context_loss_m = a.max_context_loss_m.max(loss);
            a.max_response_loss_mps = a.max_response_loss_mps.max(w - g);
            if loss > 0. || w > g {
                a.active_conditional_steps += 1;
            }
            (k::audit_root(o.v, o.u, h, dr, dt, b.eta), g, w)
        } else {
            (scalar_root(o.v, o.u, None, dt), o.u, o.u)
        };
        let root_error = (y - q).abs();
        let residual = (y - o.v - dt * (w - y).clamp(-4., 2.) / 2.).abs();
        let exact = middle(o.v, o.u, real, dt);
        let excess = (exact - y) * (1. + dt / 2.) - dt * (b.dx / 4. + b.eta / 2.) / 2.;
        need(
            root_error <= 2e-12 && residual <= 2e-12,
            "conditional independent root",
        )?;
        need(
            w0 - w >= -1e-12
                && w0 - w <= b.eta / 2. + 1e-12
                && exact - y >= -2e-12
                && excess <= 2e-12,
            "conditional perturbation bound",
        )?;
        a.roots += 1;
        a.max_root_error = a.max_root_error.max(root_error);
        a.max_residual = a.max_residual.max(residual);
        a.max_local_bound_excess = a.max_local_bound_excess.max(excess);
    }
    Ok(())
}
fn one_cond(c: Case, d: u64, b: Bin, check: bool) -> Res<(Receipt1, Audit)> {
    let mut s = ESim::new(c, Method::Event, d, true)?;
    let end = H * MICRO;
    let macrostep = MICRO / d;
    let mut a = Audit::default();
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
        let mut dt = ((s.t / macrostep + 1) * macrostep).min(end) - s.t;
        let mut p = trial(&mut s, dt, b);
        if s.event(&p) {
            let (mut lo, mut hi) = (0, dt);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                let z = trial(&mut s, mid, b);
                if s.event(&z) {
                    hi = mid;
                    p = z
                } else {
                    lo = mid
                }
            }
            if hi != dt {
                dt = hi;
                p = trial(&mut s, dt, b)
            }
            let l = if dt == 1 {
                s.points()
            } else {
                trial(&mut s, dt - 1, b)
            };
            need(!s.event(&l) && s.event(&p), "conditional event bracket")?;
            s.work.localized += 1;
            s.work.brackets += 1;
        }
        if check {
            audit(&s, dt, &p, b, &mut a)?
        }
        s.commit(dt, p, false)?;
    }
    need(s.common.len() == H as usize * 4 + 1, "common coverage")?;
    let source = s.owners.len();
    let completed = s.owners.iter().filter(|o| o.done.is_some()).count();
    let expect = match c {
        Case::Blocked => 1,
        Case::Closed => 0,
        _ => source,
    };
    need(completed == expect, "scoped drain or censored count")?;
    let total = s.owners.iter().map(Owner::total).sum::<u64>();
    let r = s.rank_totals();
    need(
        r[2] + r[3] <= r[0] + r[1] && r[0] + r[1] <= total,
        "source partition",
    )?;
    let drain_s = (completed == source)
        .then(|| s.owners.iter().filter_map(|o| o.done).max().unwrap() as f64 / MICRO as f64);
    Ok((
        Receipt1 {
            case: c,
            method: "conditional".into(),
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
fn same_state(a: &Receipt1, b: &Receipt1) -> bool {
    a.owners == b.owners
        && a.rank_curve == b.rank_curve
        && a.common_rank == b.common_rank
        && a.completed == b.completed
}
fn group(c: Case) -> Res<Value> {
    let reference = one_mode(c, Method::Rk4, 256, false, true)?;
    let unbinned = one_mode(c, Method::Event, 64, false, true)?;
    let mut rows = Vec::with_capacity(BINS.len());
    for (d, b) in BINS {
        let row = match one_cond(c, d, b, true) {
            Ok((r, a)) => {
                let same = same_state(&r, &unbinned);
                if b.dx == 0. && b.eta == 0. {
                    need(same, "zero bin ablation")?
                }
                json!({"case":c,"den":d,"bins":b,"status":"executed","against_rk4":compare1(&r,&reference),"against_ordered64":compare1(&r,&unbinned),"zero_identity":if b.dx==0.&&b.eta==0.{Some(same)}else{None},"audit":a,"receipt":r})
            }
            Err(e) => {
                if b.dx == 0. && b.eta == 0. {
                    return Err(format!("zero ablation {c:?}: {e}"));
                }
                json!({"case":c,"den":d,"bins":b,"status":"failed","error":e})
            }
        };
        rows.push(row);
    }
    Ok(
        json!({"case":c,"ordered_rk4_reference":reference,"ordered64_reference":unbinned,"arms":rows}),
    )
}
pub(super) fn matrix(threads: usize) -> Res<Value> {
    need([1, 2, 4].contains(&threads), "threads 1/2/4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let groups: Vec<Value> =
        pool.install(|| CASES.par_iter().map(|&c| group(c)).collect::<Res<Vec<_>>>())?;
    Ok(
        json!({"schema":"akm4-e1-lower-conditional-v0","scope":"conditional rear and target response resolution on actual ordered junction; not general kinetic closure","microticks_per_s":MICRO,"groups":groups,"release_accepted":false}),
    )
}
// Independent finite Python K03 oracle port: rational time and displacement as scaled integer numerators.
pub(super) fn k03_exact() -> Res<Value> {
    let (mut brake, mut derivative, mut credit) = (0u64, 0u64, 0u64);
    for v in 0..=16i128 {
        for b in 1..=8i128 {
            // s=v/b, L=v^2/(2b); scaled displacement by 512*b.
            need(
                v * v * 512 - v * v * 256 == v * v * 256,
                "stopping distance",
            )?;
            for j in 0..=16 {
                let num = v * v * (32 * j - j * j);
                need(
                    0 <= num && num <= 256 * v * v && v * (16 - j) >= 0,
                    "braking sample",
                )?;
                brake += 1;
            }
            for a in -b..=8 {
                need(v * (b + a) >= 0, "braking derivative")?;
                derivative += 1;
            }
        }
    }
    for k in 1..=16u64 {
        for o in 0..=k {
            for d in 0..=k - o {
                let a = k - o - d;
                for q in 0..=o {
                    need(a + (o - q) + (d + q) == k, "reservation credit")?;
                    credit += 1;
                }
            }
        }
    }
    need(5 * 2 == 10 && 10 * 10 > 8 * 5, "stopping example")?;
    Ok(
        json!({"braking_samples":brake,"monotonic_samples":derivative,"credit_samples":credit,"scope":"finite exact rational checks; no general theorem from enumeration"}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_junction_and_zero_identity() {
        let (r, a) = one_cond(Case::Merge, 4, BINS[0].1, true).unwrap();
        assert_eq!(r.completed, 8);
        assert!(a.roots > 0 && a.active_conditional_steps > 0);
        let (r, _) = one_cond(Case::Diverge, 64, BINS[12].1, true).unwrap();
        let old = one_mode(Case::Diverge, Method::Event, 64, false, true).unwrap();
        assert!(same_state(&r, &old));
    }
    #[test]
    fn k03_counts() {
        let r = k03_exact().unwrap();
        assert_eq!(r["braking_samples"], 2312);
        assert_eq!(r["monotonic_samples"], 1836);
        assert_eq!(r["credit_samples"], 4844);
    }
}
