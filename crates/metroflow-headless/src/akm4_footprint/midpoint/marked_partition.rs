//! E1 finite marked conditional generator and actual cell-rank consumer.
//! Exact representation on the registered ordered fixture, not a mesoscopic limit.
use super::*;
#[path = "balanced_quotient.rs"]
mod balanced_quotient;
const DENS: [u64; 4] = [16, 64, 256, 1024];
const PARTITIONS: [usize; 3] = [1, 2, 4];

#[derive(Clone, Copy, Debug)]
enum Rear {
    Inactive,
    Free,
    Wall,
    Follow { j: usize, length: f64, wall: bool },
}
#[derive(Clone, Copy, Debug)]
struct Mark {
    rear: Rear,
    u: f64,
}
type Context = [Mark; 8];

fn context(s: &ESim) -> Context {
    std::array::from_fn(|i| {
        let Some(o) = s.owners.get(i) else {
            return Mark {
                rear: Rear::Inactive,
                u: 0.,
            };
        };
        let rear = if o.done.is_some() {
            Rear::Inactive
        } else if o.grant.is_some() {
            match o.leader.filter(|&j| s.owners[j].done.is_none()) {
                Some(j) => Rear::Follow {
                    j,
                    length: s.owners[j].length,
                    wall: false,
                },
                None => Rear::Free,
            }
        } else if i % 4 == 0 {
            Rear::Wall
        } else {
            Rear::Follow {
                j: i - 1,
                length: s.owners[i - 1].length,
                wall: true,
            }
        };
        Mark { rear, u: o.u }
    })
}
fn rear(r: Rear, p: &Points) -> Option<f64> {
    match r {
        Rear::Free | Rear::Inactive => None,
        Rear::Wall => Some(0.),
        Rear::Follow { j, length, wall } => {
            let x = p[j][0] - length;
            Some(if wall { 0f64.min(x) } else { x })
        }
    }
}
fn rhs(c: &Context, p: &Points) -> Points {
    std::array::from_fn(|i| {
        let m = c[i];
        if matches!(m.rear, Rear::Inactive) {
            return [0.; 2];
        }
        let [x, v] = p[i];
        let w = match rear(m.rear, p) {
            Some(r) => ((r - x) / 4.).clamp(0., m.u),
            None => m.u,
        };
        [v, (w - v).clamp(-4., 2.)]
    })
}
fn rk(c: &Context, x: &Points, dt: f64) -> Points {
    let stage = |k: &Points, h: f64| {
        std::array::from_fn(|i| std::array::from_fn(|j| x[i][j] + h * k[i][j]))
    };
    let k1 = rhs(c, x);
    let k2 = rhs(c, &stage(&k1, dt / 2.));
    let k3 = rhs(c, &stage(&k2, dt / 2.));
    let k4 = rhs(c, &stage(&k3, dt));
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            x[i][j] + dt * (k1[i][j] + 2. * k2[i][j] + 2. * k3[i][j] + k4[i][j]) / 6.
        })
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    lo: u64,
    hi: u64,
}
impl Cell {
    fn mass(self) -> u64 {
        self.hi - self.lo
    }
    fn transfer(&mut self, incoming: u64, outgoing: u64) -> Res<()> {
        need(
            self.lo <= self.hi && outgoing <= self.mass(),
            "cell overdraw / same-step relay",
        )?;
        self.lo = self.lo.checked_add(outgoing).ok_or("cell lo overflow")?;
        self.hi = self.hi.checked_add(incoming).ok_or("cell hi overflow")?;
        need(self.lo <= self.hi, "negative cell stock")
    }
}
#[derive(Clone, Debug, Default, Serialize)]
struct CellAudit {
    commits: u64,
    owner_cell_updates: u64,
    face_increments: u64,
    positive_face_transfers: u64,
    transferred_rank: u64,
    internal_transferred_rank: u64,
    stock_checks: u64,
    marked_span_checks: u64,
    peak_cell_rank: u64,
    peak_total_rank: u64,
    peak_velocity_mass_weighted_mps: f64,
    max_velocity_variance_mps2: f64,
    min_live_gap_m: Option<f64>,
}
struct Partition {
    n: usize,
    faces: [[u64; 5]; 8],
    cells: [[Cell; 4]; 8],
    audit: CellAudit,
}
impl Partition {
    fn new(n: usize) -> Self {
        assert!(PARTITIONS.contains(&n));
        Self {
            n,
            faces: [[0; 5]; 8],
            cells: [[Cell::default(); 4]; 8],
            audit: CellAudit::default(),
        }
    }
    fn span(&self, i: usize) -> Option<Span> {
        let lo = self.cells[i][self.n - 1].lo;
        let hi = self.cells[i][0].hi;
        (lo < hi).then_some(Span { owner: i, lo, hi })
    }
    fn project_primary(&self, s: &mut ESim) -> Res<()> {
        for j in 0..2 {
            s.live[j].clear();
            for &i in &s.order[j] {
                if let Some(span) = self.span(i) {
                    s.live[j].push_back(span);
                }
            }
        }
        self.verify_projection(s)
    }
    fn verify_projection(&self, s: &ESim) -> Res<()> {
        for j in 0..2 {
            let expected = s.order[j].iter().filter_map(|&i| self.span(i));
            need(
                expected.eq(s.live[j].iter().copied()),
                "marked partition projection mismatch",
            )?;
        }
        Ok(())
    }
    fn boundary(&self, out: usize, j: usize) -> f64 {
        J + (SINK[out] - J) * j as f64 / self.n as f64
    }
    fn advance(&mut self, s: &ESim, old: &Points) -> Res<()> {
        self.audit.commits += 1;
        for (i, o) in s.owners.iter().enumerate() {
            let mut delta = [0; 5];
            let mut next = [0; 5];
            for j in 0..=self.n {
                let b = self.boundary(o.out, j);
                need(
                    self.faces[i][j] == prefix(old[i][0], b, o.length),
                    "pre-cell face identity",
                )?;
                let r = prefix(o.x, b, o.length);
                next[j] = r;
                delta[j] = r
                    .checked_sub(self.faces[i][j])
                    .ok_or("negative face increment")?;
                self.audit.face_increments += 1;
                self.audit.positive_face_transfers += u64::from(delta[j] > 0);
                self.audit.transferred_rank += delta[j];
                if j > 0 && j < self.n {
                    self.audit.internal_transferred_rank += delta[j];
                }
            }
            need(
                next[0] == o.a && next[self.n] == o.b,
                "boundary rank identity",
            )?;
            for j in 0..self.n {
                let c = &mut self.cells[i][j];
                need(
                    c.lo == self.faces[i][j + 1] && c.hi == self.faces[i][j],
                    "pre-cell mark identity",
                )?;
                let old_mass = c.mass();
                c.transfer(delta[j], delta[j + 1])?;
                need(
                    c.lo == next[j + 1] && c.hi == next[j],
                    "post-cell mark identity",
                )?;
                need(
                    c.mass() == old_mass - delta[j + 1] + delta[j],
                    "local conservation",
                )?;
                self.audit.owner_cell_updates += 1;
            }
            self.faces[i] = next;
        }
        let mut total = 0;
        let (mut mom, mut mom2) = (0., 0.);
        let p = s.points();
        let c = context(s);
        for j in 0..2 {
            let mut stock = [0u64; 4];
            for &i in &s.order[j] {
                let o = &s.owners[i];
                let mut cursor = o.b;
                for k in (0..self.n).rev() {
                    let cell = self.cells[i][k];
                    need(cell.lo == cursor, "ordered marked cell union")?;
                    cursor = cell.hi;
                    stock[k] += cell.mass();
                }
                need(cursor == o.a, "union terminal rank")?;
                if o.a > o.b {
                    let mass = (o.a - o.b) as f64;
                    mom += mass * o.v;
                    mom2 += mass * o.v * o.v;
                    if let Some(r) = rear(c[i].rear, &p) {
                        let h = r - o.x;
                        need(h.is_finite(), "nonfinite live gap")?;
                        self.audit.min_live_gap_m =
                            Some(self.audit.min_live_gap_m.map_or(h, |x| x.min(h)));
                    }
                    self.audit.marked_span_checks += 1;
                }
            }
            for k in 0..self.n {
                let width = self.boundary(j, k + 1) - self.boundary(j, k);
                need(
                    stock[k] <= (width * Q as f64) as u64,
                    "actual cell capacity",
                )?;
                self.audit.peak_cell_rank = self.audit.peak_cell_rank.max(stock[k]);
                self.audit.stock_checks += 1;
                total += stock[k];
            }
        }
        let r = s.rank_totals();
        need(
            total == r[0] + r[1] - r[2] - r[3],
            "whole partition conservation",
        )?;
        self.audit.peak_total_rank = self.audit.peak_total_rank.max(total);
        if total > 0 {
            let mean = mom / total as f64;
            let variance = (mom2 / total as f64 - mean * mean).max(0.);
            need(
                mean.is_finite() && variance.is_finite(),
                "nonfinite marked moments",
            )?;
            self.audit.peak_velocity_mass_weighted_mps =
                self.audit.peak_velocity_mass_weighted_mps.max(mean);
            self.audit.max_velocity_variance_mps2 =
                self.audit.max_velocity_variance_mps2.max(variance);
        }
        Ok(())
    }
}
fn receipt(s: ESim) -> Res<Receipt1> {
    let source = s.owners.len();
    let completed = s.owners.iter().filter(|o| o.done.is_some()).count();
    let expect = match s.case {
        Case::Blocked => 1,
        Case::Closed => 0,
        _ => source,
    };
    need(
        completed == expect && s.common.len() == H as usize * 4 + 1,
        "registered completion or common clock",
    )?;
    let rank = s.rank_totals();
    let total: u64 = s.owners.iter().map(Owner::total).sum();
    need(
        rank[2] + rank[3] <= rank[0] + rank[1] && rank[0] + rank[1] <= total,
        "source partition",
    )?;
    Ok(Receipt1 {
        case: s.case,
        method: "rk4".into(),
        den: s.den,
        source,
        source_rank: total,
        completed,
        drain_s: (completed == source)
            .then(|| s.owners.iter().filter_map(|o| o.done).max().unwrap() as f64 / MICRO as f64),
        owners: s.owners,
        rank_curve: s.curve,
        common_rank: s.common,
        work: value(s.work)?,
    })
}
fn initial(c: Case, d: u64) -> Res<ESim> {
    need(
        DENS.contains(&d) || [4096, 16384].contains(&d),
        "registered E1 diagnostic denominator",
    )?;
    let mut s = ESim::new(c, Method::Rk4, 256, false)?;
    s.den = d;
    Ok(s)
}
fn ordered(c: Case, d: u64) -> Res<Receipt1> {
    let mut s = initial(c, d)?;
    s.advance(H * MICRO, false)?;
    receipt(s)
}
fn marked(c: Case, d: u64) -> Res<(Receipt1, [CellAudit; 3])> {
    marked_with(c, d, |ctx, x, dt| Ok(rk(ctx, x, dt)))
}
fn marked_with<F>(c: Case, d: u64, mut kernel: F) -> Res<(Receipt1, [CellAudit; 3])>
where
    F: FnMut(&Context, &Points, f64) -> Res<Points>,
{
    let mut s = initial(c, d)?;
    let mut partitions = PARTITIONS.map(Partition::new);
    let end = H * MICRO;
    let quantum = MICRO / d;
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
        let ctx = context(&s);
        let old = s.points();
        let mut trial = |s: &mut ESim, dt: u64| {
            s.work.trials += 1;
            kernel(&ctx, &old, dt as f64 / MICRO as f64)
        };
        // Keep the same hybrid predicate and event-localization policy as the
        // ordered reference; trial evaluations use the independent kinetic kernel.
        let mut dt = ((s.t / quantum + 1) * quantum).min(end) - s.t;
        let mut p = trial(&mut s, dt)?;
        if s.event(&p) {
            let (mut lo, mut hi) = (0, dt);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                let z = trial(&mut s, mid)?;
                if s.event(&z) {
                    hi = mid;
                    p = z;
                } else {
                    lo = mid;
                }
            }
            if hi != dt {
                dt = hi;
                p = trial(&mut s, dt)?;
            }
            let l = if dt == 1 { old } else { trial(&mut s, dt - 1)? };
            need(!s.event(&l) && s.event(&p), "marked adjacent event bracket")?;
            s.work.localized += 1;
            s.work.brackets += 1;
        }
        s.commit_with(dt, p, false, |state, _ranks, pre| {
            for part in &mut partitions {
                part.advance(state, pre)?;
            }
            // Four-cell rank state is the actual consumer. Its union supplies
            // ESim's live spans before validation, not after an unsplit update.
            partitions[2].project_primary(state)?;
            partitions[0].verify_projection(state)?;
            partitions[1].verify_projection(state)
        })?;
        need(
            s.work.steps <= H * d + 4 * s.owners.len() as u64 + 2,
            "bounded marked step count",
        )?;
    }
    let count = s.work.steps;
    let audits = partitions.map(|p| p.audit);
    need(
        audits.iter().all(|a| a.commits == count),
        "actual consumer coverage",
    )?;
    Ok((receipt(s)?, audits))
}

// Independent jump-discrepancy lower bound for the unchanged held endpoint observer.
fn jump_bound(a: &Receipt1, b: &Receipt1) -> Res<Value> {
    let (mut i, mut j) = (0, 0);
    let (mut x, mut y) = ([0u64; 2], [0u64; 2]);
    let mut bound = [0u64; 2];
    let mut at = [0u64; 2];
    let mut observed = [0u64; 2];
    while i < a.rank_curve.len() || j < b.rank_curve.len() {
        let t = a
            .rank_curve
            .get(i)
            .map_or(u64::MAX, |r| r[0])
            .min(b.rank_curve.get(j).map_or(u64::MAX, |r| r[0]));
        let ox = x;
        let oy = y;
        if let Some(r) = a.rank_curve.get(i).filter(|r| r[0] == t) {
            x = [r[1] + r[2], r[3] + r[4]];
            i += 1;
        }
        if let Some(r) = b.rank_curve.get(j).filter(|r| r[0] == t) {
            y = [r[1] + r[2], r[3] + r[4]];
            j += 1;
        }
        for k in 0..2 {
            let dx = x[k].checked_sub(ox[k]).ok_or("nonmonotone raw rank A")?;
            let dy = y[k].checked_sub(oy[k]).ok_or("nonmonotone raw rank B")?;
            let diff = dx.abs_diff(dy);
            if diff > bound[k] {
                bound[k] = diff;
                at[k] = t;
            }
            observed[k] = observed[k].max(x[k].abs_diff(y[k]));
        }
    }
    need(observed == raw_flux(a, b), "independent raw sweep")?;
    need(
        (0..2).all(|k| bound[k] <= 2 * observed[k]),
        "jump bound theorem",
    )?;
    Ok(json!({"twice_lower_bound_rank":bound,"witness_tick":at,
      "lower_bound":bound.map(|n|n as f64/(2.*a.source_rank as f64)),
      "original_raw_sup":observed.map(|n|n as f64/a.source_rank as f64)}))
}
fn group(c: Case) -> Res<Value> {
    let mut refs = Vec::with_capacity(4);
    let mut results = Vec::with_capacity(4);
    for d in DENS {
        let r = ordered(c, d)?;
        let (m, a) = marked(c, d)?;
        let rb = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
        let mb = serde_json::to_vec(&m).map_err(|e| e.to_string())?;
        need(rb == mb, "same-den marked/ordered receipt differs")?;
        if d == 256 {
            let frozen_path = one_mode(c, Method::Rk4, 256, false, false)?;
            need(
                serde_json::to_vec(&frozen_path).map_err(|e| e.to_string())? == rb,
                "frozen d256 route differs",
            )?;
        }
        results.push(json!({"den":d,"same_den_receipt_bytes":true,
          "receipt_sha256":format!("{:x}",Sha256::digest(&rb)),
          "completed":m.completed,"owner_done_ticks":m.owners.iter().map(|o|o.done).collect::<Vec<_>>(),
          "owner_grant_ticks":m.owners.iter().map(|o|o.grant.as_ref().map(|g|g.tick)).collect::<Vec<_>>(),
          "work":m.work,"spatial_partitions":PARTITIONS.into_iter().zip(a).map(|(n,a)|json!({"cells":n,"audit":a})).collect::<Vec<_>>() }));
        refs.push(r);
    }
    let mut adjacent = Vec::new();
    for p in refs.windows(2) {
        adjacent.push(json!({"coarse_den":p[0].den,"fine_den":p[1].den,
            "observers":compare1(&p[0],&p[1]),"jump_witness":jump_bound(&p[0],&p[1])?,
            "matched_done_ticks":p[0].owners.iter().zip(&p[1].owners).map(|(a,b)|[a.done,b.done]).collect::<Vec<_>>() }));
    }
    Ok(json!({"case":c,"runs":results,"adjacent_ordered_reference":adjacent}))
}
fn free_probe() -> Res<Value> {
    let mut c = [Mark {
        rear: Rear::Inactive,
        u: 0.,
    }; 8];
    c[0] = Mark {
        rear: Rear::Free,
        u: 4.,
    };
    let mut runs = Vec::new();
    for d in DENS {
        let mut p = [[0.; 2]; 8];
        p[0] = [10., 0.];
        for _ in 0..2 * d {
            p = rk(&c, &p, 1. / d as f64);
        }
        let exact = [13. + 2. * (-1f64).exp(), 4. - 2. * (-1f64).exp()];
        runs.push(json!({"den":d,"x_error_m":(p[0][0]-exact[0]).abs(),
            "v_error_mps":(p[0][1]-exact[1]).abs(),"x_m":p[0][0],"v_mps":p[0][1]}));
    }
    // Identical exact constant-velocity trajectory, distinct sampling grids.
    // Observe raw held-endpoint rank on the union of exact dyadic clocks.
    let mut coarse = 0;
    let mut sup = 0u64;
    for k in 0..=320u64 {
        let fine = prefix(10. + 4. * k as f64 / 256., 10., 5.);
        if k % 64 == 0 {
            coarse = fine;
        }
        sup = sup.max(fine.abs_diff(coarse));
    }
    let lower = 63. / 640.;
    need(
        sup as f64 / (5 * Q) as f64 >= lower && sup * 1000 > 5 * Q,
        "exact free raw observer counterexample",
    )?;
    Ok(
        json!({"accelerating_free_link":runs,"constant_speed_exact_trajectory":{
      "source_rank":5*Q,"coarse_den":4,"fine_den":256,"same_physical_first_passage_s":1.25,
      "raw_rank_sup":sup as f64/(5*Q) as f64,"jump_lower_bound":lower,"raw_rank_gate_pass":false}}),
    )
}
pub(super) fn matrix(workers: usize) -> Res<Value> {
    need([1, 4].contains(&workers), "workers 1 or 4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let groups = pool.install(|| CASES.par_iter().map(|&c| group(c)).collect::<Res<Vec<_>>>())?;
    Ok(
        json!({"schema":"akm4-e1-marked-partition-v0","scope":"finite exact conditional lift and actual partition consumer; independent scalar kinetic kernel, shared hybrid scheduler; unchanged observer gates; no lossy closure or release acceptance",
      "rank_consumer":"partition4_primary_with_1_2_exact_projection_checks","denominators":DENS,"partitions":PARTITIONS,"free":free_probe()?,"groups":groups,"release_accepted":false}),
    )
}

// The original d256 reference was not microtick-stable. A separate bounded
// same-law resolution diagnostic; no candidate adoption or changed gate.
pub(super) fn fine_reference(workers: usize) -> Res<Value> {
    need([1, 4].contains(&workers), "workers 1 or 4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let groups=pool.install(|| CASES.par_iter().map(|&c| -> Res<Value> {
        let mut refs=Vec::new();
        for d in [1024,4096,16384] {
            refs.push(ordered(c,d)?);
        }
        let mut comparisons=Vec::new();
        for p in refs.windows(2) {
            let stamps=p[0].owners.iter().zip(&p[1].owners).map(|(a,b)|json!({
                "owner":a.id, "grant":[a.grant.as_ref().map(|g|g.tick),b.grant.as_ref().map(|g|g.tick)],
                "front":[a.front,b.front],"clear":[a.clear,b.clear],"done":[a.done,b.done]
            })).collect::<Vec<_>>();
            comparisons.push(json!({"coarse_den":p[0].den,"fine_den":p[1].den,"observers":compare1(&p[0],&p[1]),"jump_witness":jump_bound(&p[0],&p[1])?,"stamps":stamps}));
        }
        Ok(json!({"case":c,"runs":refs.iter().map(|r|json!({"den":r.den,"completed":r.completed,"work":r.work,"receipt_sha256":format!("{:x}",Sha256::digest(serde_json::to_vec(r).unwrap()))})).collect::<Vec<_>>(),"adjacent":comparisons}))
    }).collect::<Res<Vec<_>>>())?;
    Ok(
        json!({"schema":"akm4-e1-ordered-reference-stability-v0","scope":"same ordered RK4 algorithm, finer independent-resolution diagnostics, not a new selected reference","denominators":[1024,4096,16384],"groups":groups,"release_accepted":false}),
    )
}

#[derive(Default, Serialize)]
struct ResponseAudit {
    evaluations: u64,
    active_losses: u64,
    max_target_loss_mps: f64,
}
fn response_rhs(c: &Context, p: &Points, dx: f64, eta: f64, a: &mut ResponseAudit) -> Res<Points> {
    let mut out = [[0.; 2]; 8];
    for i in 0..8 {
        let m = c[i];
        if matches!(m.rear, Rear::Inactive) {
            continue;
        }
        let [x, v] = p[i];
        let (w, wc) = match rear(m.rear, p) {
            None => (m.u, m.u),
            Some(r) => {
                let h = r - x;
                let w = (h / 4.).clamp(0., m.u);
                let wc = if h <= 0. || h >= 4. * m.u {
                    w
                } else {
                    strict_kernel::lower((strict_kernel::lower(h, dx) / 4.).clamp(0., m.u), eta)
                };
                (w, wc)
            }
        };
        let loss = w - wc;
        need(
            loss.is_finite() && loss >= -1e-12 && loss <= dx / 16. + eta / 4. + 1e-12,
            "conditional local target bound",
        )?;
        a.evaluations += 1;
        if loss > 0. {
            a.active_losses += 1;
        }
        a.max_target_loss_mps = a.max_target_loss_mps.max(loss);
        out[i] = [v, (wc - v).clamp(-4., 2.)];
    }
    Ok(out)
}
fn response_rk(
    c: &Context,
    x: &Points,
    dt: f64,
    dx: f64,
    eta: f64,
    a: &mut ResponseAudit,
) -> Res<Points> {
    let stage = |k: &Points, h: f64| {
        std::array::from_fn(|i| std::array::from_fn(|j| x[i][j] + h * k[i][j]))
    };
    let k1 = response_rhs(c, x, dx, eta, a)?;
    let k2 = response_rhs(c, &stage(&k1, dt / 2.), dx, eta, a)?;
    let k3 = response_rhs(c, &stage(&k2, dt / 2.), dx, eta, a)?;
    let k4 = response_rhs(c, &stage(&k3, dt), dx, eta, a)?;
    Ok(std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            x[i][j] + dt * (k1[i][j] + 2. * k2[i][j] + 2. * k3[i][j] + k4[i][j]) / 6.
        })
    }))
}
fn receipt_digest(r: &Receipt1) -> Res<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(r).map_err(|e| e.to_string())?)
    ))
}
fn fine_group(c: Case) -> Res<Value> {
    let mut refs = Vec::new();
    let mut marks = Vec::new();
    let mut runs = Vec::new();
    for d in [4096, 16384] {
        let r = ordered(c, d)?;
        let (m, a) = marked(c, d)?;
        let rb = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
        let mb = serde_json::to_vec(&m).map_err(|e| e.to_string())?;
        need(rb == mb, "fine marked/ordered identity")?;
        runs.push(json!({"den":d,"same_den_receipt_bytes":true,"receipt_sha256":receipt_digest(&m)?,
            "completed":m.completed,"work":m.work,"spatial_partitions":PARTITIONS.into_iter().zip(a).map(|(n,a)|json!({"cells":n,"audit":a})).collect::<Vec<_>>() }));
        refs.push(r);
        marks.push(m);
    }
    let mut axes = Vec::new();
    for (dx, eta) in [
        (1. / 8., 0.),
        (1. / 32., 0.),
        (1. / 128., 0.),
        (0., 1. / 4.),
        (0., 1. / 16.),
        (0., 1. / 64.),
    ] {
        let mut audit = ResponseAudit::default();
        let result = marked_with(c, 4096, |ctx, x, dt| {
            response_rk(ctx, x, dt, dx, eta, &mut audit)
        });
        match result {
            Ok((m, a)) => {
                let same = compare1(&m, &marks[0]);
                let combined = compare1(&m, &refs[1]);
                axes.push(json!({"dx_m":dx,"eta_mps":eta,"status":"executed","response_audit":audit,"completed":m.completed,
                    "receipt_sha256":receipt_digest(&m)?,"same_den_closure_error":same,"combined_error":combined,
                    "work":m.work,"spatial_partitions":PARTITIONS.into_iter().zip(a).map(|(n,a)|json!({"cells":n,"audit":a})).collect::<Vec<_>>() }));
            }
            Err(e) => axes.push(
                json!({"dx_m":dx,"eta_mps":eta,"status":"failed","error":e,"response_audit":audit}),
            ),
        }
    }
    Ok(
        json!({"case":c,"exact_runs":runs,"marked_adjacent":compare1(&marks[0],&marks[1]),
        "marked_jump_witness":jump_bound(&marks[0],&marks[1])?,
        "fine_vs_frozen_d256":compare1(&marks[1],&ordered(c,256)?),
        "axes":axes}),
    )
}
pub(super) fn fine_candidate(workers: usize) -> Res<Value> {
    need([1, 4].contains(&workers), "workers 1 or 4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let groups = pool.install(|| {
        CASES
            .par_iter()
            .map(|&c| fine_group(c))
            .collect::<Res<Vec<_>>>()
    })?;
    Ok(
        json!({"schema":"akm4-e1-fine-candidate-v0","scope":"fixed finite marked primary consumer, same law at exact widths; six separate strict lower approximation settings at d4096; not city-scale closure or release acceptance","groups":groups,"release_accepted":false}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cell_overdraw_and_exact_rank_transfer() {
        let mut c = Cell { lo: 10, hi: 30 };
        assert!(c.transfer(4, 21).is_err());
        assert_eq!(c, Cell { lo: 10, hi: 30 });
        c.transfer(5, 7).unwrap();
        assert_eq!(c, Cell { lo: 17, hi: 35 });
        assert_eq!(c.mass(), 18);
    }
    #[test]
    fn finite_exact_cell_conservation() {
        let mut cases = 0;
        for a in 0..=16u64 {
            for b in 0..=a {
                for da in 0..=16 - a {
                    for db in 0..=a - b {
                        let mut c = Cell { lo: b, hi: a };
                        c.transfer(da, db).unwrap();
                        assert_eq!(c.mass(), a - b + da - db);
                        assert_eq!(
                            c,
                            Cell {
                                lo: b + db,
                                hi: a + da
                            }
                        );
                        cases += 1;
                    }
                }
            }
        }
        assert!(cases > 1000);
    }
    #[test]
    fn context_uses_actual_trial_leader() {
        let mut s = initial(Case::Merge, 16).unwrap();
        s.grant().unwrap();
        let ctx = context(&s);
        let mut p = s.points();
        assert_eq!(rhs(&ctx, &p), s.derivative(&p));
        p[0][0] += 0.25;
        p[1][1] = 0.125;
        assert_eq!(rhs(&ctx, &p), s.derivative(&p));
        assert_eq!(rk(&ctx, &s.points(), 0.0625), s.rk4_trial(0.0625));
    }
    #[test]
    fn marked_actual_diverge_and_partitions() {
        let r = ordered(Case::Diverge, 16).unwrap();
        let (m, a) = marked(Case::Diverge, 16).unwrap();
        assert!(
            serde_json::to_vec(&r).unwrap() == serde_json::to_vec(&m).unwrap(),
            "marked/ordered full receipt mismatch"
        );
        assert_eq!(a[0].peak_total_rank, a[2].peak_total_rank);
        assert!(a[2].internal_transferred_rank > 0);
    }
    #[test]
    fn exact_trajectory_observer_discriminator() {
        let r = free_probe().unwrap();
        assert_eq!(
            r["constant_speed_exact_trajectory"]["raw_rank_gate_pass"],
            false
        );
        let runs = r["accelerating_free_link"].as_array().unwrap();
        assert!(runs[3]["x_error_m"].as_f64().unwrap() < runs[0]["x_error_m"].as_f64().unwrap());
    }
}

pub(super) fn balanced_matrix(workers:usize)->Res<Value>{balanced_quotient::matrix(workers)}

pub(super) fn localized_ring_matrix(workers:usize)->Res<Value>{balanced_quotient::localized_matrix(workers)}
pub(super) fn balanced_standalone(mode:&str)->Res<Value>{balanced_quotient::standalone(mode)}
