//! Strict lower conditional response with exact first-bin behavior; existing E1 consumers.
use super::strict_kernel as k;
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
    near_stop_checks: u64,
    max_near_stop_error: f64,
    compiled_segments: usize,
}
fn gap(s: &ESim, i: usize, old: &Points, new: &Points) -> Option<(f64, f64)> {
    s.obstacle(i, old)
        .zip(s.obstacle(i, new))
        .map(|(a, z)| (a - s.owners[i].x, z - a))
}
fn kernel<'a>(u: f64, kernels: &'a [k::Kernel; 2]) -> &'a k::Kernel {
    &kernels[usize::from(u == 4.)]
}
fn trial(s: &mut ESim, ticks: u64, b: Bin, kernels: &[k::Kernel; 2]) -> Points {
    s.work.trials += 1;
    let t = ticks as f64 / MICRO as f64;
    if b.dx == 0. && b.eta == 0. {
        return s.midpoint_trial(t);
    }
    let old = s.points();
    let mut new = old;
    for &i in &s.motion_order()[..s.owners.len()] {
        let o = &s.owners[i];
        if o.done.is_some() {
            continue;
        }
        let y = match gap(s, i, &old, &new) {
            Some((h, dr)) => kernel(o.u, kernels).closed(o.v, h, dr, t),
            None => middle(o.v, o.u, None, t),
        };
        let v1 = (2. * y - o.v).clamp(0., o.u);
        new[i] = [o.x + t * (o.v + v1) / 2., v1];
    }
    new
}
fn audit(
    s: &ESim,
    ticks: u64,
    new: &Points,
    b: Bin,
    kernels: &[k::Kernel; 2],
    a: &mut Audit,
) -> Res<()> {
    let old = s.points();
    let t = ticks as f64 / MICRO as f64;
    for (i, o) in s.owners.iter().enumerate() {
        if o.done.is_some() {
            continue;
        }
        let y = (o.v + new[i][1]) / 2.;
        let real = gap(s, i, &old, new);
        let exact = middle(o.v, o.u, real, t);
        let (root, w) = if let Some((h, dr)) = real {
            let hm = h + dr / 2. - t * y / 2.;
            let gh = k::lower(hm.max(0.), b.dx);
            let base = (gh / 4.).clamp(0., o.u);
            let target = k::lower(base, b.eta);
            let loss = hm.max(0.) - gh;
            need(
                loss >= -1e-12 && loss <= b.dx / 4. + 1e-12,
                "strict gap defect",
            )?;
            need(
                base - target >= -1e-12 && base - target <= b.eta / 4. + 1e-12,
                "strict response defect",
            )?;
            a.max_context_loss_m = a.max_context_loss_m.max(loss);
            a.max_response_loss_mps = a.max_response_loss_mps.max(base - target);
            a.active_conditional_steps += u64::from(loss > 0. || base > target);
            let k = kernel(o.u, kernels);
            need(
                (k.target(hm) - target).abs() <= 2e-12,
                "compiled target identity",
            )?;
            if hm >= 0. && hm <= k.near_threshold() {
                a.near_stop_checks += 1;
                let e = (exact - y).abs();
                a.max_near_stop_error = a.max_near_stop_error.max(e);
                need(e <= 2e-12, "exact near-stop midpoint")?;
            }
            (k.audit_root(o.v, h, dr, t), target)
        } else {
            (scalar_root(o.v, o.u, None, t), o.u)
        };
        let err = (y - root).abs();
        let residual = (y - o.v - t * (w - y).clamp(-4., 2.) / 2.).abs();
        let excess = (exact - y) * (1. + t / 2.) - t * (b.dx / 16. + b.eta / 4.) / 2.;
        need(err <= 2e-12 && residual <= 2e-12, "strict independent root")?;
        need(
            exact - y >= -2e-12 && excess <= 2e-12,
            "strict perturbation bound",
        )?;
        a.roots += 1;
        a.max_root_error = a.max_root_error.max(err);
        a.max_residual = a.max_residual.max(residual);
        a.max_local_bound_excess = a.max_local_bound_excess.max(excess);
    }
    Ok(())
}
fn one_strict(c: Case, d: u64, b: Bin, check: bool) -> Res<(Receipt1, Audit)> {
    let kernels = [
        k::Kernel::new(3., b.dx, b.eta),
        k::Kernel::new(4., b.dx, b.eta),
    ];
    let mut a = Audit {
        compiled_segments: kernels.iter().map(k::Kernel::segment_count).sum(),
        ..Audit::default()
    };
    let mut s = ESim::new(c, Method::Event, d, true)?;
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
        let mut dt = ((s.t / macrostep + 1) * macrostep).min(end) - s.t;
        let mut p = trial(&mut s, dt, b, &kernels);
        if s.event(&p) {
            let (mut lo, mut hi) = (0, dt);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                let z = trial(&mut s, mid, b, &kernels);
                if s.event(&z) {
                    hi = mid;
                    p = z;
                } else {
                    lo = mid;
                }
            }
            if hi != dt {
                dt = hi;
                p = trial(&mut s, dt, b, &kernels);
            }
            let l = if dt == 1 {
                s.points()
            } else {
                trial(&mut s, dt - 1, b, &kernels)
            };
            need(!s.event(&l) && s.event(&p), "strict event bracket")?;
            s.work.localized += 1;
            s.work.brackets += 1;
        }
        if check {
            audit(&s, dt, &p, b, &kernels, &mut a)?;
        }
        s.commit(dt, p, false)?;
    }
    need(s.common.len() == H as usize * 4 + 1, "common coverage")?;
    let source = s.owners.len();
    let completed = s.owners.iter().filter(|o| o.done.is_some()).count();
    let expected = match c {
        Case::Blocked => 1,
        Case::Closed => 0,
        _ => source,
    };
    need(completed == expected, "scoped drain or censored count")?;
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
            method: "strict_response".into(),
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
        let row = match one_strict(c, d, b, true) {
            Ok((r, a)) => {
                let same = same_state(&r, &unbinned);
                if b.dx == 0. && b.eta == 0. {
                    need(same, "zero bin ablation")?;
                }
                json!({"case":c,"den":d,"bins":b,"status":"executed","against_rk4":compare1(&r,&reference),
                    "against_ordered64":compare1(&r,&unbinned),"zero_identity":if b.dx==0.&&b.eta==0.{Some(same)}else{None},"audit":a,"receipt":r})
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
        json!({"schema":"akm4-e1-strict-response-v0","response":"first-bin identity then triangular lower gap and speed maps",
        "scope":"actual ordered E1 junction, endpoint cone and local law defect; no general mesoscopic closure", "microticks_per_s":MICRO,"groups":groups,"release_accepted":false}),
    )
}
pub(super) fn analytic() -> Res<Value> {
    let mut rows = vec![];
    let h0 = 1f64 / 128.;
    let end = 8f64;
    let k = k::Kernel::new(4., 1. / 32., 1. / 16.);
    for den in [4, 8, 16, 64] {
        let t = 1. / den as f64;
        let (mut h, mut v) = (h0, 0.);
        let mut worst = 0f64;
        for _ in 0..(end as u64 * den) {
            let y = k.closed(v, h, 0., t);
            worst = worst.max((y - middle(v, 4., Some((h, 0.)), t)).abs());
            h -= t * y;
            v = 2. * y - v;
            need(
                h >= 2. * v - 1e-14 && h <= k.near_threshold(),
                "analytic near-stop cone",
            )?;
        }
        let hr = h0 * (1. + end / 2.) * (-end / 2.).exp();
        let vr = h0 * end / 4. * (-end / 2.).exp();
        rows.push(json!({"den":den,"t_s":end,"h_m":h,"v_mps":v,"exact_h_m":hr,"exact_v_mps":vr,
            "h_error_m":(h-hr).abs(),"v_error_mps":(v-vr).abs(),"max_unbinned_midpoint_error":worst}));
    }
    Ok(
        json!({"scope":"fixed stationary obstacle, exact first-bin linear law, continuous analytic solution","rows":rows}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_junction_preserves_source_and_zero_ablation() {
        let (r, a) = one_strict(Case::Merge, 4, BINS[0].1, true).unwrap();
        assert_eq!(r.completed, 8);
        assert!(a.roots > 0 && a.active_conditional_steps > 0 && a.near_stop_checks > 0);
        let (z, _) = one_strict(Case::Diverge, 64, BINS[12].1, true).unwrap();
        let old = one_mode(Case::Diverge, Method::Event, 64, false, true).unwrap();
        assert!(same_state(&z, &old));
    }
    #[test]
    fn near_stop_continuous_error_is_second_order() {
        let a = analytic().unwrap();
        let r = a["rows"].as_array().unwrap();
        for key in ["h_error_m", "v_error_mps"] {
            let ratio = r[0][key].as_f64().unwrap() / r[1][key].as_f64().unwrap();
            assert!(ratio > 3.8 && ratio < 4.2, "{key}: {ratio}");
        }
        for row in r {
            assert!(row["max_unbinned_midpoint_error"].as_f64().unwrap() <= 2e-12);
        }
    }
    #[test]
    fn worker_domain_is_explicit() {
        assert!(matrix(0).is_err());
        assert!(matrix(3).is_err());
    }
}
