//! Exact successor-balanced mechanical state reduction on certified finite domains.
//! Immutable identity marks and the actual open hybrid scheduler stay distinct.
use super::*;
fn period(word: &[usize]) -> usize {
    assert!(!word.is_empty());
    let mut pi = vec![0; word.len()];
    for i in 1..word.len() {
        let mut j = pi[i - 1];
        while j > 0 && word[i] != word[j] {
            j = pi[j - 1];
        }
        if word[i] == word[j] {
            j += 1;
        }
        pi[i] = j;
    }
    let p = word.len() - pi[word.len() - 1];
    if word.len() % p == 0 {
        p
    } else {
        word.len()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Frozen,
    Free,
    Fixed(u64),
    Dynamic {
        leader: usize,
        length: u64,
        wall: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Label {
    x: u64,
    v: u64,
    u: u64,
    mode: Mode,
}
#[derive(Default, Serialize)]
struct Audit {
    // Last trial counts, retained for the focused test.
    groups: usize,
    frozen: usize,
    trials: u64,
    present_owner_slots: u64,
    active_owner_slots: u64,
    stationary_owner_slots: u64,
    retired_owner_slots: u64,
    active_group_slots: u64,
    rhs_scalar_evaluations: u64,
    max_groups: usize,
    zero_group_trials: u64,
    nontrivial_live_sharing_trials: u64,
}
fn trial(c: &Context, p: &Points, dt: f64, a: &mut Audit) -> Res<Points> {
    // The original fixture uses canonical positive zero. Do not silently
    // erase a different binary64 zero when proving discrete equivalence.
    need(
        p.iter()
            .flatten()
            .all(|&x| x.is_finite() && x.to_bits() != (-0.0f64).to_bits()),
        "quotient coordinate domain",
    )?;
    let mut frozen: [bool; 8] = std::array::from_fn(|i| matches!(c[i].rear, Rear::Inactive));
    for _ in 0..8 {
        let before = frozen;
        for i in 0..8 {
            if frozen[i] || p[i][1].to_bits() != 0 {
                continue;
            }
            let stationary = match c[i].rear {
                Rear::Inactive => true,
                Rear::Free => c[i].u == 0.,
                Rear::Wall => 0. <= p[i][0],
                Rear::Follow { j, length, wall } => {
                    (wall && p[i][0] >= 0.)
                        || (before[j] && {
                            let r = p[j][0] - length;
                            (if wall { 0f64.min(r) } else { r }) <= p[i][0]
                        })
                }
            };
            if stationary {
                frozen[i] = true;
            }
        }
        if frozen == before {
            break;
        }
    }
    let modes: [Mode; 8] = std::array::from_fn(|i| {
        if frozen[i] {
            Mode::Frozen
        } else {
            match c[i].rear {
                Rear::Inactive => Mode::Frozen,
                Rear::Free => Mode::Free,
                Rear::Wall => Mode::Fixed(0f64.to_bits()),
                Rear::Follow { j, length, wall } => {
                    if frozen[j] {
                        let r = p[j][0] - length;
                        Mode::Fixed((if wall { 0f64.min(r) } else { r }).to_bits())
                    } else {
                        Mode::Dynamic {
                            leader: j,
                            length: length.to_bits(),
                            wall,
                        }
                    }
                }
            }
        }
    });
    let mut colours = [usize::MAX; 8];
    let mut representatives = [0usize; 8];
    let mut k = 0;
    // Each strict refinement increases class count. Initially all dynamic
    // predecessors have the same sentinel colour; frozen anchors already fixed.
    for round in 0..=8 {
        let labels: [Label; 8] = std::array::from_fn(|i| Label {
            x: p[i][0].to_bits(),
            v: p[i][1].to_bits(),
            u: c[i].u.to_bits(),
            mode: match modes[i] {
                Mode::Dynamic {
                    leader,
                    length,
                    wall,
                } => Mode::Dynamic {
                    leader: colours[leader],
                    length,
                    wall,
                },
                m => m,
            },
        });
        let mut next = [usize::MAX; 8];
        let mut count = 0;
        for i in 0..8 {
            if frozen[i] {
                continue;
            }
            let existing = (0..count).find(|&g| labels[representatives[g]] == labels[i]);
            let g = match existing {
                Some(g) => g,
                None => {
                    let g = count;
                    representatives[g] = i;
                    count += 1;
                    g
                }
            };
            next[i] = g;
        }
        if next == colours {
            k = count;
            break;
        }
        need(round < 8 && count >= k, "quotient refinement bound")?;
        colours = next;
        k = count;
    }
    // Verify the actual stable dependency labels before evaluating stages.
    for i in 0..8 {
        if frozen[i] {
            continue;
        }
        let j = representatives[colours[i]];
        let label = |i: usize| match modes[i] {
            Mode::Dynamic {
                leader,
                length,
                wall,
            } => Mode::Dynamic {
                leader: colours[leader],
                length,
                wall,
            },
            m => m,
        };
        need(
            p[i].map(f64::to_bits) == p[j].map(f64::to_bits)
                && c[i].u.to_bits() == c[j].u.to_bits()
                && label(i) == label(j),
            "unstable exact colour",
        )?;
    }
    let mut x = [[0.; 2]; 8];
    let mut u = [0.; 8];
    let mut graph = [Mode::Frozen; 8];
    for g in 0..k {
        let i = representatives[g];
        x[g] = p[i];
        u[g] = c[i].u;
        graph[g] = match modes[i] {
            Mode::Dynamic {
                leader,
                length,
                wall,
            } => Mode::Dynamic {
                leader: colours[leader],
                length,
                wall,
            },
            m => m,
        };
    }
    let rhs = |z: &Points| -> Points {
        let mut y = [[0.; 2]; 8];
        for g in 0..k {
            let [x, v] = z[g];
            let r = match graph[g] {
                Mode::Free => None,
                Mode::Fixed(b) => Some(f64::from_bits(b)),
                Mode::Dynamic {
                    leader,
                    length,
                    wall,
                } => {
                    let r = z[leader][0] - f64::from_bits(length);
                    Some(if wall { 0f64.min(r) } else { r })
                }
                Mode::Frozen => unreachable!(),
            };
            y[g] = [
                v,
                r.map_or_else(
                    || (u[g] - v).clamp(-4., 2.),
                    |r| acceleration(r - x, v, u[g]),
                ),
            ];
        }
        y
    };
    let stage = |q: &Points, h: f64| {
        let mut z = [[0.; 2]; 8];
        for g in 0..k {
            for j in 0..2 {
                z[g][j] = x[g][j] + h * q[g][j];
            }
        }
        z
    };
    let k1 = rhs(&x);
    let k2 = rhs(&stage(&k1, dt / 2.));
    let k3 = rhs(&stage(&k2, dt / 2.));
    let k4 = rhs(&stage(&k3, dt));
    let mut result = [[0.; 2]; 8];
    for g in 0..k {
        for j in 0..2 {
            result[g][j] =
                x[g][j] + dt * (k1[g][j] + 2. * k2[g][j] + 2. * k3[g][j] + k4[g][j]) / 6.;
        }
    }
    let present = c.iter().filter(|m| m.u > 0.).count();
    let active = c
        .iter()
        .filter(|m| !matches!(m.rear, Rear::Inactive))
        .count();
    let stat = (0..8)
        .filter(|&i| frozen[i] && !matches!(c[i].rear, Rear::Inactive))
        .count();
    a.groups = k;
    a.frozen = frozen.iter().filter(|&&f| f).count();
    a.trials += 1;
    a.present_owner_slots += present as u64;
    a.active_owner_slots += active as u64;
    a.stationary_owner_slots += stat as u64;
    a.retired_owner_slots += (present - active) as u64;
    a.active_group_slots += k as u64;
    a.rhs_scalar_evaluations += 4 * k as u64;
    a.max_groups = a.max_groups.max(k);
    a.zero_group_trials += u64::from(k == 0);
    a.nontrivial_live_sharing_trials += u64::from(k < active - stat);
    Ok(std::array::from_fn(|i| {
        if frozen[i] {
            p[i].map(|v| v + dt * 0. / 6.)
        } else {
            result[colours[i]]
        }
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balanced_ring_must_contract_pair_b_period() {
        let w = [0, 0, 0, 1, 0, 1, 1, 1].repeat(4);
        assert_eq!(
            period(&w),
            8,
            "pair_b requires a deeper successor quotient, not singleton states"
        );
    }
    #[test]
    fn balanced_open_must_eliminate_stationary_chain_and_preserve_state() {
        let s = initial(Case::Closed, 256).unwrap();
        let p = s.points();
        let c = context(&s);
        let mut a = Audit::default();
        let x = trial(&c, &p, 1. / 256., &mut a).unwrap();
        assert_eq!(x, rk(&c, &p, 1. / 256.));
        assert_eq!(
            a.groups, 0,
            "contact chain anchored at the wall must allocate no active dynamic group"
        );
        assert_eq!(a.frozen, 8);
    }
}

// Rear-coordinate periodic ring: same E1 acceleration law, not K01's law.
use crate::akm3::pair::{scenarios, Scenario, TYPES};
type Phase = [f64; 3]; // gap, actual velocity, displacement
type Marks = [[[u64; 2]; 4]; 4]; // physical face, birth residue (also route), class
fn class(t: usize) -> usize {
    usize::from(TYPES[t].ell == 8.)
}
fn cap(t: usize) -> f64 {
    if class(t) == 0 {
        4.
    } else {
        3.
    }
}
fn initial_phase(t: usize) -> Phase {
    [TYPES[t].h, TYPES[t].v, 0.]
}
fn acceleration(h: f64, v: f64, u: f64) -> f64 {
    ((h / 4.).clamp(0., u) - v).clamp(-4., 2.)
}
struct Flow {
    z: Vec<Phase>,
    u: Vec<f64>,
    tmp: Vec<Phase>,
    k1: Vec<Phase>,
    k2: Vec<Phase>,
    k3: Vec<Phase>,
    k4: Vec<Phase>,
}
impl Flow {
    fn new(types: &[usize]) -> Self {
        let n = types.len();
        Self {
            z: types.iter().map(|&t| initial_phase(t)).collect(),
            u: types.iter().map(|&t| cap(t)).collect(),
            tmp: vec![[0.; 3]; n],
            k1: vec![[0.; 3]; n],
            k2: vec![[0.; 3]; n],
            k3: vec![[0.; 3]; n],
            k4: vec![[0.; 3]; n],
        }
    }
    fn rhs(z: &[Phase], u: &[f64], k: &mut [Phase]) {
        for i in 0..z.len() {
            let [h, v, _] = z[i];
            let leader = z[(i + 1) % z.len()][1];
            k[i] = [leader - v, acceleration(h, v, u[i]), v];
        }
    }
    fn stage(z: &[Phase], k: &[Phase], h: f64, tmp: &mut [Phase]) {
        for i in 0..z.len() {
            for j in 0..3 {
                tmp[i][j] = z[i][j] + h * k[i][j];
            }
        }
    }
    fn step(&mut self, dt: f64) -> Res<()> {
        Self::rhs(&self.z, &self.u, &mut self.k1);
        Self::stage(&self.z, &self.k1, dt / 2., &mut self.tmp);
        Self::rhs(&self.tmp, &self.u, &mut self.k2);
        Self::stage(&self.z, &self.k2, dt / 2., &mut self.tmp);
        Self::rhs(&self.tmp, &self.u, &mut self.k3);
        Self::stage(&self.z, &self.k3, dt, &mut self.tmp);
        Self::rhs(&self.tmp, &self.u, &mut self.k4);
        for i in 0..self.z.len() {
            let old_d = self.z[i][2];
            for j in 0..3 {
                self.z[i][j] += dt
                    * (self.k1[i][j] + 2. * self.k2[i][j] + 2. * self.k3[i][j] + self.k4[i][j])
                    / 6.;
            }
            let dx = self.z[i][2] - old_d;
            need(
                dx >= -1e-12 && dx <= dt * self.u[i] + 1e-10,
                "ring committed distance increment",
            )?;
        }
        Ok(())
    }
    fn bytes(&self) -> usize {
        self.u.capacity() * std::mem::size_of::<f64>()
            + [&self.z, &self.tmp, &self.k1, &self.k2, &self.k3, &self.k4]
                .into_iter()
                .map(|v| v.capacity() * std::mem::size_of::<Phase>())
                .sum::<usize>()
    }
}
/// Independent expanded reference. No quotient, no reuse of Flow's RHS/stages.
fn reference_step(z: &mut Vec<Phase>, types: &[usize], dt: f64) {
    let n = z.len();
    let derivative = |a: &[Phase]| {
        (0..n)
            .map(|i| {
                let v = a[i][1];
                let target = (a[i][0] / 4.).max(0.).min(cap(types[i]));
                [a[(i + 1) % n][1] - v, (target - v).max(-4.).min(2.), v]
            })
            .collect::<Vec<Phase>>()
    };
    let shift = |k: &[Phase], f: f64| {
        z.iter()
            .zip(k)
            .map(|(r, s)| std::array::from_fn(|j| r[j] + f * s[j]))
            .collect::<Vec<Phase>>()
    };
    let a = derivative(z);
    let b = derivative(&shift(&a, dt / 2.));
    let c = derivative(&shift(&b, dt / 2.));
    let d = derivative(&shift(&c, dt));
    for i in 0..n {
        for j in 0..3 {
            z[i][j] = z[i][j] + dt * (a[i][j] + 2. * b[i][j] + 2. * c[i][j] + d[i][j]) / 6.;
        }
    }
}
fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}
fn front_coords(types: &[usize]) -> Res<(Vec<i64>, i64)> {
    let mut z = 0i64;
    let mut front = Vec::with_capacity(types.len());
    for &t in types {
        let a = TYPES[t];
        need(
            a.h.fract() == 0. && a.ell.fract() == 0.,
            "integer fixture geometry",
        )?;
        front.push(z + a.ell as i64);
        z += a.h as i64 + a.ell as i64;
    }
    Ok((front, z))
}
fn d4(d: f64) -> Res<i64> {
    need(
        d.is_finite() && d >= 0. && d <= 128.00000001,
        "bounded nonnegative ring displacement",
    )?;
    Ok((4. * d).floor() as i64)
}
fn count_cross(front: i64, d: i64, b: i64, period: i64) -> u64 {
    let x = 4 * front - b;
    ((x + d).div_euclid(4 * period) - x.div_euclid(4 * period)) as u64
}
// Actual folded marked cumulative front crossings. The birth residue also
// carries route i%2; its marked period may be longer than the kinetic one.
// No per-owner expansion in this primary consumer.
fn folded_faces(
    word: &[usize],
    front: &[i64],
    period_length: i64,
    total_length: i64,
    z: &[Phase],
) -> Res<Marks> {
    let mut out = [[[0; 2]; 4]; 4];
    for i in 0..front.len() {
        let d = d4(z[i % z.len()][2])?;
        for j in 0..4 {
            out[j][i % 4][class(word[i])] +=
                count_cross(front[i], d, j as i64 * total_length, period_length);
        }
    }
    Ok(out)
}
fn expanded_observers(word: &[usize], front: &[i64], l: i64, z: &[Phase]) -> Res<(Marks, Marks)> {
    let (mut counts, mut stock) = ([[[0; 2]; 4]; 4], [[[0; 2]; 4]; 4]);
    for i in 0..word.len() {
        let d = d4(z[i][2])?;
        let k = class(word[i]);
        let pos = (4 * front[i] + d).rem_euclid(4 * l);
        stock[(pos / l) as usize][i % 4][k] += 1;
        for j in 0..4 {
            // Independently enumerate each original front's wrap counts.
            let a = (4 * front[i] - j as i64 * l).div_euclid(4 * l);
            let b = (4 * front[i] + d - j as i64 * l).div_euclid(4 * l);
            need(b >= a, "negative expanded crossing")?;
            counts[j][i % 4][k] += (b - a) as u64;
        }
    }
    Ok((counts, stock))
}
fn stock_commit(old: &mut Marks, prev: &Marks, next: &Marks) -> Res<()> {
    let mut delta = [[[0; 2]; 4]; 4];
    for j in 0..4 {
        for b in 0..4 {
            for c in 0..2 {
                delta[j][b][c] = next[j][b][c]
                    .checked_sub(prev[j][b][c])
                    .ok_or("negative folded face increment")?;
            }
        }
    }
    for j in 0..4 {
        for b in 0..4 {
            for c in 0..2 {
                let leave = delta[(j + 1) % 4][b][c];
                // At dt<=1/16, displacement<.25m and minimum cell width>1m
                // for these fixtures, so no newly entering front relays in one step.
                old[j][b][c] = old[j][b][c]
                    .checked_sub(leave)
                    .ok_or("ring same-step relay")?
                    .checked_add(delta[j][b][c])
                    .ok_or("ring stock overflow")?;
            }
        }
    }
    Ok(())
}
#[derive(Serialize)]
struct RingResult {
    name: String,
    heldout: bool,
    den: u64,
    owners: usize,
    kinetic_groups: usize,
    marked_groups: usize,
    commits: u64,
    owner_phase_checks: u64,
    marked_face_checks: u64,
    ring_length_m: i64,
    min_cone_m: f64,
    max_speed_excess: f64,
    max_gap_sum_error_m: f64,
    max_distance_gap_error_m: f64,
    final_marked_face_counts: Marks,
    final_marked_cell_stock: Marks,
    owner_mark_state_sha256: String,
    first_passage_ticks: Vec<Option<u64>>,
    samples: Vec<Vec<Phase>>,
}

fn ceil_div(x: i64, y: i64) -> i64 {
    -(-x).div_euclid(y)
}
fn folded_initial_stock(word: &[usize], front: &[i64], lq: i64, l: i64) -> Res<Marks> {
    need(lq > 0 && l % lq == 0, "marked period length")?;
    let r = l / lq;
    let stride = 4 * lq;
    let mut stock = [[[0; 2]; 4]; 4];
    for (i, &z) in front.iter().enumerate() {
        need((0..lq).contains(&z), "initial front in marked period")?;
        for j in 0..4 {
            let lo = ceil_div(j as i64 * l - 4 * z, stride).clamp(0, r);
            let hi = ceil_div((j + 1) as i64 * l - 4 * z, stride).clamp(0, r);
            stock[j][i % 4][class(word[i])] += (hi - lo) as u64;
        }
    }
    Ok(stock)
}
#[derive(Default, Serialize)]
struct RingStats {
    primary_flow_bytes: usize,
    primary_passage_bytes: usize,
    primary_geometry_bytes: usize,
    immutable_word_bytes: usize,
    independent_reference: bool,
    localized_roots: u64,
    independent_root_checks: u64,
    min_crossing_start_speed_mps: Option<f64>,
    min_real_trial_slope_bound_mps: Option<f64>,
    observer_sha256: String,
    expanded_dynamic_states_in_primary: usize,
}
fn record_root_bound(stats: &mut RingStats, v: f64, dt: f64) -> Res<()> {
    // Direct real-arithmetic RK4 trial monotonicity bound in THEORY.md.
    let b = v - 6. * dt;
    need(b > 0., "positive local trial slope not certified")?;
    stats.min_crossing_start_speed_mps =
        Some(stats.min_crossing_start_speed_mps.map_or(v, |x| x.min(v)));
    stats.min_real_trial_slope_bound_mps =
        Some(stats.min_real_trial_slope_bound_mps.map_or(b, |x| x.min(b)));
    Ok(())
}
fn localize(mut evaluate: impl FnMut(u64) -> Res<f64>, quantum: u64) -> Res<u64> {
    let mut lo = 0;
    let mut hi = quantum;
    need(
        evaluate(lo)? < 20. && evaluate(hi)? >= 20.,
        "crossing bracket endpoints",
    )?;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if evaluate(mid)? >= 20. {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    need(
        evaluate(lo)? < 20. && evaluate(hi)? >= 20.,
        "localized adjacent crossing bracket",
    )?;
    Ok(hi)
}
fn mark_hash(w: &[usize], z: &[Phase], passage: &[Option<u64>]) -> String {
    let mut hash = Sha256::new();
    for (i, &t) in w.iter().enumerate() {
        for v in [
            i as u64,
            t as u64,
            (i % 4) as u64,
            (i % 2) as u64,
            TYPES[t].ell.to_bits(),
        ] {
            hash.update(v.to_le_bytes());
        }
        hash.update(passage[i % z.len()].unwrap_or(u64::MAX).to_le_bytes());
        for v in z[i % z.len()] {
            hash.update(v.to_bits().to_le_bytes());
        }
    }
    format!("{:x}", hash.finalize())
}
fn ring(sc: &Scenario, den: u64) -> Res<RingResult> {
    Ok(ring_impl(sc, den, true, false, false, true)?.0)
}
/// Primary ring evolution has only p dynamic states and q marked positions.
/// The independent expanded arrays are allocated only on the audit path.
/// force_full provides the same algorithm without the quotient for cost comparison.
fn ring_impl(
    sc: &Scenario,
    den: u64,
    audit: bool,
    force_full: bool,
    roots: bool,
    save_samples: bool,
) -> Res<(RingResult, RingStats)> {
    let w = &sc.types;
    let n = w.len();
    need(
        n >= 4
            && n % 4 == 0
            && n <= 32768
            && w.iter().all(|&i| i < TYPES.len())
            && (if roots {
                [256, 4096, 16384].contains(&den) && n <= 32
            } else {
                [16, 64, 256].contains(&den)
            }),
        "registered ring domain",
    )?;
    let p = if force_full { n } else { period(w) };
    let q = p / gcd(p, 4) * 4;
    need(
        n % p == 0 && n % q == 0 && (0..n).all(|i| w[i] == w[i % p]),
        "period lift certificate",
    )?;
    let (folded_front, lq) = front_coords(&w[..q])?;
    let l = lq * (n / q) as i64;
    need(l as f64 / 4. > 4. / den as f64, "ring marked geometry")?;
    let mut flow = Flow::new(&w[..p]);
    let mut passage = vec![None; p];
    let mut reference = if audit {
        let (front, ll) = front_coords(w)?;
        need(ll == l, "independent ring geometry")?;
        Some((
            front,
            w.iter().map(|&t| initial_phase(t)).collect::<Vec<_>>(),
            vec![None; n],
        ))
    } else {
        None
    };
    let mut prev = folded_faces(w, &folded_front, lq, l, &flow.z)?;
    let mut stock = folded_initial_stock(w, &folded_front, lq, l)?;
    let g0 = w.iter().map(|&t| TYPES[t].h).sum::<f64>();
    let mut min_cone = f64::INFINITY;
    let mut max_speed_excess = 0f64;
    let mut gap_err = 0f64;
    let mut distance_err = 0f64;
    let mut samples = Vec::new();
    let dt = 1. / den as f64;
    let quantum = MICRO / den;
    let mut stats = RingStats {
        primary_flow_bytes: flow.bytes(),
        primary_passage_bytes: passage.capacity() * std::mem::size_of::<Option<u64>>(),
        primary_geometry_bytes: folded_front.capacity() * std::mem::size_of::<i64>(),
        immutable_word_bytes: w.capacity() * std::mem::size_of::<usize>(),
        independent_reference: audit,
        expanded_dynamic_states_in_primary: p,
        ..RingStats::default()
    };
    let mut observer_hash = Sha256::new();
    let steps = 32 * den;
    let mut prior = if roots { flow.z.clone() } else { vec![] };
    let mut prior_ref = if roots && audit {
        vec![[0.; 3]; n]
    } else {
        vec![]
    };
    let mut trial_flow = roots.then(|| Flow::new(&w[..p]));
    let mut ref_trial = if roots && audit {
        vec![[0.; 3]; n]
    } else {
        vec![]
    };
    for step in 0..=steps {
        if step > 0 {
            if roots {
                prior.copy_from_slice(&flow.z);
            }
            flow.step(dt)?;
            if let Some((_, reference, _)) = reference.as_mut() {
                if roots {
                    prior_ref.copy_from_slice(reference);
                }
                reference_step(reference, w, dt);
            }
        }
        for i in 0..p {
            let [h, v, d] = flow.z[i];
            let t = w[i];
            need(
                h.is_finite()
                    && v.is_finite()
                    && d.is_finite()
                    && v >= -1e-12
                    && v <= cap(t) + 1e-12
                    && h - 2. * v >= -1e-10,
                "ring committed cone/speed",
            )?;
            min_cone = min_cone.min(h - 2. * v);
            max_speed_excess = max_speed_excess.max((v - cap(t)).max(0.));
            let e = (h - TYPES[t].h - (flow.z[(i + 1) % p][2] - d)).abs();
            distance_err = distance_err.max(e);
            need(e < 1e-9, "ring displacement identity")?;
            if d >= 20. && passage[i].is_none() {
                passage[i] = Some(if roots {
                    need(step > 0, "initial crossing")?;
                    record_root_bound(&mut stats, prior[i][1], dt)?;
                    let tf = trial_flow.as_mut().unwrap();
                    let k = localize(
                        |tick| {
                            tf.z.copy_from_slice(&prior);
                            tf.step(tick as f64 / MICRO as f64)?;
                            Ok(tf.z[i][2])
                        },
                        quantum,
                    )?;
                    stats.localized_roots += 1;
                    (step - 1) * quantum + k
                } else {
                    step * quantum
                });
            }
        }
        let err = (flow.z.iter().map(|z| z[0]).sum::<f64>() * (n / p) as f64 - g0).abs();
        gap_err = gap_err.max(err);
        need(err <= 1e-10 * g0.max(1.), "ring total gap")?;
        let now = folded_faces(w, &folded_front, lq, l, &flow.z)?;
        if step > 0 {
            stock_commit(&mut stock, &prev, &now)?;
        }
        if let Some((front, reference, ref_passage)) = reference.as_mut() {
            for i in 0..n {
                need(
                    flow.z[i % p].map(f64::to_bits) == reference[i].map(f64::to_bits),
                    "independent expanded phase differs",
                )?;
                if reference[i][2] >= 20. && ref_passage[i].is_none() {
                    ref_passage[i] = Some(if roots {
                        let k = localize(
                            |tick| {
                                ref_trial.copy_from_slice(&prior_ref);
                                reference_step(&mut ref_trial, w, tick as f64 / MICRO as f64);
                                Ok(ref_trial[i][2])
                            },
                            quantum,
                        )?;
                        stats.independent_root_checks += 1;
                        (step - 1) * quantum + k
                    } else {
                        step * quantum
                    });
                }
                need(
                    passage[i % p] == ref_passage[i],
                    "marked first passage mismatch",
                )?;
            }
            let (full, full_stock) = expanded_observers(w, front, l, reference)?;
            need(now == full, "folded marked crossing mismatch")?;
            need(
                stock == full_stock,
                "actual folded marked cell stock mismatch",
            )?;
        }
        need(
            stock.iter().flatten().flatten().sum::<u64>() == n as u64,
            "marked stock conservation",
        )?;
        // The full exact sequence of boundary and stock observables, not
        // only the final total, is bound by this compact streaming hash.
        for v in now
            .iter()
            .flatten()
            .flatten()
            .chain(stock.iter().flatten().flatten())
        {
            observer_hash.update(v.to_le_bytes());
        }
        prev = now;
        if save_samples && step % den == 0 {
            samples.push(flow.z.clone());
        }
    }
    let hash = mark_hash(w, &flow.z, &passage);
    if let Some((_, reference, ref_passage)) = reference.as_ref() {
        need(
            hash == mark_hash(w, reference, ref_passage),
            "final owner mark digest",
        )?;
    }
    stats.observer_sha256 = format!("{:x}", observer_hash.finalize());
    Ok((
        RingResult {
            name: sc.name.clone(),
            heldout: sc.heldout,
            den,
            owners: n,
            kinetic_groups: p,
            marked_groups: q,
            commits: steps,
            owner_phase_checks: if audit { (steps + 1) * n as u64 } else { 0 },
            marked_face_checks: if audit { (steps + 1) * 32 } else { 0 },
            ring_length_m: l,
            min_cone_m: min_cone,
            max_speed_excess,
            max_gap_sum_error_m: gap_err,
            max_distance_gap_error_m: distance_err,
            final_marked_face_counts: prev,
            final_marked_cell_stock: stock,
            owner_mark_state_sha256: hash,
            first_passage_ticks: passage,
            samples,
        },
        stats,
    ))
}
fn ring_compare(a: &RingResult, b: &RingResult) -> Res<Value> {
    need(
        a.kinetic_groups == b.kinetic_groups && a.samples.len() == b.samples.len(),
        "ring comparison shape",
    )?;
    let mut error = [0f64; 3];
    for (x, y) in a.samples.iter().zip(&b.samples) {
        for (r, s) in x.iter().zip(y) {
            for j in 0..3 {
                error[j] = error[j].max((r[j] - s[j]).abs());
            }
        }
    }
    let mut sup = 0usize;
    let mut time = 0u64;
    let mut unmatched = 0;
    let x = &a.first_passage_ticks;
    let y = &b.first_passage_ticks;
    for t in x.iter().chain(y).flatten() {
        let u = x.iter().filter(|a| a.is_some_and(|a| a <= *t)).count();
        let v = y.iter().filter(|a| a.is_some_and(|a| a <= *t)).count();
        sup = sup.max(u.abs_diff(v));
    }
    for (a, b) in x.iter().zip(y) {
        match (a, b) {
            (Some(a), Some(b)) => time = time.max(a.abs_diff(*b)),
            (None, None) => {}
            _ => unmatched += 1,
        }
    }
    Ok(
        json!({"coarse_den":a.den,"fine_den":b.den,"max_sample_gap_velocity_displacement_error":error,
        "sampled_first_passage_cdf_sup":sup as f64/a.kinetic_groups as f64,"max_matched_first_passage_s":time as f64/MICRO as f64,"unmatched_groups":unmatched}),
    )
}
fn ring_group(sc: &Scenario) -> Res<Value> {
    let runs = [16, 64, 256]
        .into_iter()
        .map(|d| ring(sc, d))
        .collect::<Res<Vec<_>>>()?;
    let comparisons = runs
        .windows(2)
        .map(|x| ring_compare(&x[0], &x[1]))
        .collect::<Res<Vec<_>>>()?;
    Ok(json!({"name":sc.name,"heldout":sc.heldout,"runs":runs,"adjacent":comparisons}))
}
fn open_group(c: Case) -> Res<Value> {
    let mut runs = Vec::new();
    let mut receipts = Vec::new();
    for d in [256, 4096, 16384] {
        let mut audit = Audit::default();
        let (m, cells) = marked_with(c, d, |ctx, p, dt| trial(ctx, p, dt, &mut audit))?;
        let r = ordered(c, d)?;
        need(
            serde_json::to_vec(&m).map_err(|e| e.to_string())?
                == serde_json::to_vec(&r).map_err(|e| e.to_string())?,
            "open same-den exact quotient differs",
        )?;
        need(
            audit.trials == m.work["trials"].as_u64().ok_or("trial receipt")?,
            "quotient trial coverage",
        )?;
        runs.push(json!({"den":d,"receipt_sha256":receipt_digest(&m)?,"same_den_receipt_bytes":true,
            "completed":m.completed,"work":m.work,"quotient":audit,"actual_primary_cells":cells[2]}));
        receipts.push(m);
    }
    Ok(
        json!({"case":c,"runs":runs,"adjacent":receipts.windows(2).map(|p|compare1(&p[0],&p[1])).collect::<Vec<_>>(),"fine_vs_frozen_d256":compare1(&receipts[2],&receipts[0])}),
    )
}
fn finite_period_check() -> Res<Value> {
    let mut cases = 0u64;
    let mut lifted = 0u64;
    for n in 1..=12 {
        for bits in 0..1usize << n {
            let w = (0..n).map(|i| (bits >> i) & 1).collect::<Vec<_>>();
            let p = period(&w);
            let independent = (1..=n)
                .find(|&p| n % p == 0 && (0..n).all(|i| w[i] == w[(i + p) % n]))
                .unwrap();
            need(p == independent, "period brute disagreement")?;
            for i in 0..n {
                for j in 0..n {
                    let equal = (0..n).all(|k| w[(i + k) % n] == w[(j + k) % n]);
                    need(
                        equal == (i % p == j % p),
                        "exact successor word equivalence",
                    )?;
                    lifted += 1;
                }
            }
            cases += 1;
        }
    }
    let pair = |w: &[usize]| {
        let mut m = [0u64; 4];
        let mut d = 0.;
        for i in 0..w.len() {
            let j = (i + 1) % w.len();
            let k = (i + 2) % w.len();
            m[2 * w[i] + w[j]] += 1;
            let a = initial_phase(w[i]);
            let b = initial_phase(w[j]);
            let c = initial_phase(w[k]);
            d += (b[1] - a[1]) * b[0] + a[0] * (c[1] - b[1]);
        }
        (m, d / w.len() as f64)
    };
    let (a, da) = pair(&[0, 0, 1, 1, 0, 0, 1, 1]);
    let (b, db) = pair(&[0, 0, 0, 1, 0, 1, 1, 1]);
    need(a == b && da == 0. && db == 1., "triple witness")?;
    let rates = [acceleration(16., 2., 4.), acceleration(16., 2., 3.)];
    need(rates == [2., 1.], "class mark witness")?;
    Ok(
        json!({"binary_word_cases":cases,"successor_word_equivalence_checks":lifted,"pair_counts":a,"pair_product_derivative_m2_s":[da,db],"class_acceleration_mps2":rates}),
    )
}
pub(super) fn matrix(workers: usize) -> Res<Value> {
    need([1, 4].contains(&workers), "workers 1 or 4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let open = pool.install(|| {
        CASES
            .par_iter()
            .map(|&c| open_group(c))
            .collect::<Res<Vec<_>>>()
    })?;
    let rings = pool.install(|| {
        scenarios()
            .par_iter()
            .map(ring_group)
            .collect::<Res<Vec<_>>>()
    })?;
    let large = ring(
        &Scenario {
            name: "mixed_periodic_32768".into(),
            types: [0, 2, 1, 3].repeat(8192),
            heldout: false,
        },
        16,
    )?;
    Ok(
        json!({"schema":"akm4-e1-balanced-quotient-v0","scope":"same E1 law exact finite successor quotient and actual marked boundary consumers; open trial-state reduction only; no original reference replacement, full-city or release claim","open":open,"rings":rings,"large_ring":large,"finite":finite_period_check()?,"release_accepted":false}),
    )
}

pub(super) fn localized_matrix(workers: usize) -> Res<Value> {
    need([1, 4].contains(&workers), "workers 1 or 4")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let groups=pool.install(||scenarios().par_iter().map(|sc|->Res<Value>{
        let arms=[256,4096,16384].into_iter().map(|d|ring_impl(sc,d,true,false,true,true)).collect::<Res<Vec<_>>>()?;
        let adjacent=arms.windows(2).map(|p|ring_compare(&p[0].0,&p[1].0)).collect::<Res<Vec<_>>>()?;
        Ok(json!({"name":sc.name,"heldout":sc.heldout,"runs":arms.iter().map(|(r,s)|json!({"result":r,"stats":s})).collect::<Vec<_>>(),"adjacent":adjacent}))
    }).collect::<Res<Vec<_>>>())?;
    Ok(
        json!({"schema":"akm4-e1-localized-ring-quotient-v0","scope":"adjacent microtick bracket of actual RK4 substep at distance20m; no change to original open E1 observer or ring dynamics; real trial slope bound and measured binary64 bracket, not exact ODE root theorem","groups":groups}),
    )
}
pub(super) fn standalone(mode: &str) -> Res<Value> {
    need(
        ["compact", "expanded"].contains(&mode),
        "standalone compact or expanded",
    )?;
    let sc = Scenario {
        name: "mixed_periodic_32768".into(),
        types: [0, 2, 1, 3].repeat(8192),
        heldout: false,
    };
    let (r, s) = ring_impl(&sc, 16, false, mode == "expanded", false, false)?;
    Ok(
        json!({"schema":"akm4-e1-ring-standalone-v0","mode":mode,"scope":"same-law primary ring compute and marked face/stock consumer; no expanded audit or sampled state histories; final owner digest streamed","owners":r.owners,"kinetic_groups":r.kinetic_groups,"marked_groups":r.marked_groups,"commits":r.commits,"owner_mark_state_sha256":r.owner_mark_state_sha256,"final_marked_face_counts":r.final_marked_face_counts,"final_marked_cell_stock":r.final_marked_cell_stock,"stats":s}),
    )
}
#[cfg(test)]
mod added_tests {
    use super::*;
    #[test]
    fn exact_folded_initial_stock_and_face_brute() {
        for repeats in 1..=17 {
            let w = [0, 1, 2, 3].repeat(repeats);
            let (base, lq) = front_coords(&w[..4]).unwrap();
            let (front, l) = front_coords(&w).unwrap();
            let mut state = w.iter().map(|&t| initial_phase(t)).collect::<Vec<_>>();
            assert_eq!(
                folded_initial_stock(&w, &base, lq, l).unwrap(),
                expanded_observers(&w, &front, l, &state).unwrap().1
            );
            for tick in 0..=128 {
                for i in 0..state.len() {
                    state[i][2] = (tick + i % 4) as f64 / 4.;
                }
                let q = folded_faces(&w, &base, lq, l, &state[..4]).unwrap();
                assert_eq!(q, expanded_observers(&w, &front, l, &state).unwrap().0);
            }
        }
    }
    #[test]
    fn equal_live_dependencies_share_but_distinct_leaders_split() {
        let inactive = Mark {
            rear: Rear::Inactive,
            u: 0.,
        };
        let mut c = [inactive; 8];
        let mut p = [[0.; 2]; 8];
        for i in 0..2 {
            c[i] = Mark {
                rear: Rear::Free,
                u: 4.,
            };
            p[i] = [10., 2.];
        }
        for i in 2..4 {
            c[i] = Mark {
                rear: Rear::Follow {
                    j: i - 2,
                    length: 5.,
                    wall: false,
                },
                u: 4.,
            };
            p[i] = [-3., 2.];
        }
        let mut a = Audit::default();
        assert_eq!(
            trial(&c, &p, 1. / 16., &mut a).unwrap(),
            rk(&c, &p, 1. / 16.)
        );
        assert_eq!(a.groups, 2);
        p[1][1] = 3.;
        let mut a = Audit::default();
        assert_eq!(
            trial(&c, &p, 1. / 16., &mut a).unwrap(),
            rk(&c, &p, 1. / 16.)
        );
        assert_eq!(a.groups, 4);
    }
    #[test]
    fn localized_trial_on_uniform_constant_velocity() {
        let mut f = Flow::new(&[0]);
        f.z[0] = [8., 2., 19.9];
        let start = f.z.clone();
        let q = MICRO / 16;
        let t = localize(
            |k| {
                f.z.copy_from_slice(&start);
                f.step(k as f64 / MICRO as f64).unwrap();
                Ok(f.z[0][2])
            },
            q,
        )
        .unwrap();
        assert!((t as f64 / MICRO as f64 - 0.05).abs() <= 1. / MICRO as f64);
    }
}
