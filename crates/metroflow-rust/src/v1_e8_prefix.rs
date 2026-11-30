//! Existing E8: read-only ideal FIFO prefix certificate and actual IEEE witness.
//! Never alters the original candidate, record budget, event law or checkpoint.
use super::*;
use serde::Serialize;
use serde_json::{json, Value};

fn dyadic(v: f64) -> (u64, i32) {
    debug_assert!(v.is_finite() && v >= 0.);
    let b = v.to_bits();
    let exp = ((b >> 52) & 2047) as i32;
    let sig = b & ((1u64 << 52) - 1);
    if exp == 0 {
        (sig, -1074)
    } else {
        (sig | (1 << 52), exp - 1075)
    }
}
fn product(a: f64, b: f64) -> (u128, i32) {
    let (x, e) = dyadic(a);
    let (y, f) = dyadic(b);
    let p = x as u128 * y as u128;
    if p == 0 {
        (0, 0)
    } else {
        let z = p.trailing_zeros();
        (p >> z, e + f + z as i32)
    }
}
fn same_product(a: f64, b: f64, c: f64, d: f64) -> bool {
    product(a, b) == product(c, d)
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Pair {
    Readiness,
    Keys,
    Mass,
    Birth,
    Proportional,
}
#[derive(Debug, Clone, Copy)]
struct Match {
    kind: Pair,
    raw_target: bool,
    route_equal: bool,
    full_key_equal: bool,
}
fn classify(a: &Packet, b: &Packet, position: Option<f64>) -> CoreResult<Match> {
    if !a.target.is_finite() || !b.target.is_finite() || position.is_some_and(|x| !x.is_finite()) {
        return Err(val("E8 invalid target"));
    }
    let raw = a.target == b.target;
    let same_ready = raw || position.is_some_and(|x| a.target <= x && b.target <= x);
    let keys = a.parts.len() == b.parts.len()
        && a.parts
            .iter()
            .zip(b.parts.iter())
            .all(|(p, q)| (p.tag, p.offset) == (q.tag, q.offset));
    let full = keys
        && a.parts
            .iter()
            .zip(b.parts.iter())
            .all(|(p, q)| (p.a.0, p.b.0) == (q.a.0, q.b.0));
    let kind = if !same_ready {
        Pair::Readiness
    } else if !keys {
        Pair::Keys
    } else {
        let p0 = a.parts.iter().next().ok_or_else(|| val("E8 empty head"))?;
        let q0 = b.parts.iter().next().ok_or_else(|| val("E8 empty head"))?;
        let mut mass_ok = true;
        let mut birth_ok = true;
        for (p, q) in a.parts.iter().zip(b.parts.iter()) {
            if !p.mass.is_finite()
                || p.mass <= 0.
                || !q.mass.is_finite()
                || q.mass <= 0.
                || !finite_nonnegative(p.birth)
                || !finite_nonnegative(q.birth)
            {
                return Err(val("E8 invalid moment"));
            }
            mass_ok &= same_product(p.mass, q0.mass, q.mass, p0.mass);
            birth_ok &= same_product(p.birth, q0.mass, q.birth, p0.mass);
        }
        if !mass_ok {
            Pair::Mass
        } else if !birth_ok {
            Pair::Birth
        } else {
            Pair::Proportional
        }
    };
    Ok(Match {
        kind,
        raw_target: raw,
        route_equal: keys,
        full_key_equal: full,
    })
}
#[derive(Default, Debug, Serialize, Clone, Copy)]
struct Counts {
    packets: u64,
    rows: u64,
    nonempty_queues: u64,
    adjacent: u64,
    raw_equal_target: u64,
    effective_ready_equal: u64,
    overdue_distinct_target: u64,
    route_equal_pairs: u64,
    route_equal_rows: u64,
    full_key_equal_pairs: u64,
    readiness_mismatch: u64,
    key_mismatch: u64,
    mass_mismatch: u64,
    birth_mismatch: u64,
    proportional_pairs: u64,
    ideal_removable_rows: u64,
    max_run_packets: u64,
}
impl Counts {
    fn pair(&mut self, m: Match, n: u64) {
        self.adjacent += 1;
        self.raw_equal_target += u64::from(m.raw_target);
        self.effective_ready_equal += u64::from(m.kind != Pair::Readiness);
        self.overdue_distinct_target += u64::from(!m.raw_target && m.kind != Pair::Readiness);
        if m.route_equal {
            self.route_equal_pairs += 1;
            self.route_equal_rows += n;
        }
        self.full_key_equal_pairs += u64::from(m.full_key_equal);
        match m.kind {
            Pair::Readiness => self.readiness_mismatch += 1,
            Pair::Keys => self.key_mismatch += 1,
            Pair::Mass => self.mass_mismatch += 1,
            Pair::Birth => self.birth_mismatch += 1,
            Pair::Proportional => {
                self.proportional_pairs += 1;
                self.ideal_removable_rows += n
            }
        }
    }
    fn check(&self) -> CoreResult<()> {
        if self.adjacent != self.packets - self.nonempty_queues
            || self.adjacent
                != self.readiness_mismatch
                    + self.key_mismatch
                    + self.mass_mismatch
                    + self.birth_mismatch
                    + self.proportional_pairs
            || self.effective_ready_equal != self.adjacent - self.readiness_mismatch
            || self.effective_ready_equal != self.raw_equal_target + self.overdue_distinct_target
            || self.ideal_removable_rows > self.route_equal_rows
            || self.ideal_removable_rows > self.rows
        {
            return Err(arithmetic("E8 census partition"));
        }
        Ok(())
    }
}
fn bits(p: Part) -> [u64; 6] {
    [
        p.tag as u64,
        p.offset as u64,
        p.mass.to_bits(),
        p.birth.to_bits(),
        p.a.0,
        p.b.0,
    ]
}
fn witness(
    a: &Packet,
    b: &Packet,
    i: usize,
    pending: bool,
    j: usize,
    m: Match,
) -> CoreResult<Value> {
    // Hypothetical collapse only, with original production per-row service
    // and production expansion sum; never inserted into a candidate.
    let n = a.parts.len();
    if n == 0 || n > 1024 || !m.route_equal {
        return Err(val("E8 witness bound"));
    }
    let mut merged = checkpoint_vec(n)?;
    for (mut p, q) in a.parts.iter().zip(b.parts.iter()) {
        p.mass = sum([p.mass, q.mass]);
        p.birth = sum([p.birth, q.birth]);
        merged.push(p);
    }
    let merged = Packet {
        target: a.target,
        parts: PacketParts::Mixed(Arc::new(merged)),
    };
    let old_mass = mass(a);
    let new_mass = mass(&merged);
    let mut f = (old_mass / new_mass).min(1.);
    if 1. - f < 1e-14 {
        f = 1.;
    }
    let old = served_parts(&a.parts, 1.).map(bits).collect::<Vec<_>>();
    let new = served_parts(&merged.parts, f).map(bits).collect::<Vec<_>>();
    let mut mismatch = 0usize;
    for (p, q) in old.iter().zip(new.iter()) {
        if p[..4] != q[..4] {
            mismatch += 1
        }
    }
    mismatch += old.len().abs_diff(new.len());
    let old_birth = sum(served_parts(&a.parts, 1.).map(|p| p.birth));
    let new_birth = sum(served_parts(&merged.parts, f).map(|p| p.birth));
    Ok(
        json!({"cell":i,"pending":pending,"packet_index":j,"class":format!("{:?}",m.kind),
        "target_bits":[a.target.to_bits(),b.target.to_bits()],"row_count":n,
        "first_rows":a.parts.iter().map(bits).collect::<Vec<_>>(),
        "second_rows":b.parts.iter().map(bits).collect::<Vec<_>>(),
        "first_head_mass_bits":old_mass.to_bits(),"merged_mass_bits":new_mass.to_bits(),"fraction_bits":f.to_bits(),
        "first_served":old,"collapsed_served":new,"bit_moment_mismatch_rows":mismatch,
        "first_birth_sum_bits":old_birth.to_bits(),"collapsed_birth_sum_bits":new_birth.to_bits(),
        "two_full_head_event_rows":2*n,"one_collapsed_full_head_event_rows":n,
        "scope":"local consumer witness, hypothetical service equal first-head mass, not an actual next global service rate"}),
    )
}
pub(super) fn census(s: &RoadState) -> CoreResult<Value> {
    if s.cells.len() != s.pending.len() {
        return Err(val("E8 state shape"));
    }
    let mut total = Counts::default();
    let mut cells = checkpoint_vec(s.cells.len())?;
    let mut bad = None;
    let mut good = None;
    for (i, (c, pending)) in s.cells.iter().zip(&s.pending).enumerate() {
        let mut per = Counts::default();
        for (is_pending, queue) in [(false, &c.packets), (true, pending)] {
            let pos = if is_pending { None } else { Some(c.v[0]) };
            let mut run = u64::from(!queue.is_empty());
            let nr = queue.iter().map(|p| p.parts.len() as u64).sum::<u64>();
            for z in [&mut total, &mut per] {
                z.packets += queue.len() as u64;
                z.rows += nr;
                z.nonempty_queues += u64::from(!queue.is_empty());
                z.max_run_packets = z.max_run_packets.max(run);
            }
            for (j, p) in queue.windows(2).enumerate() {
                let m = classify(&p[0], &p[1], pos)?;
                run = if m.kind == Pair::Proportional {
                    run + 1
                } else {
                    1
                };
                for z in [&mut total, &mut per] {
                    z.pair(m, p[1].parts.len() as u64);
                    z.max_run_packets = z.max_run_packets.max(run);
                }
                if m.route_equal && m.kind != Pair::Readiness && p[0].parts.len() <= 1024 {
                    let slot = if m.kind == Pair::Proportional {
                        &mut good
                    } else {
                        &mut bad
                    };
                    if slot.is_none() {
                        *slot = Some(witness(&p[0], &p[1], i, is_pending, j, m)?);
                    }
                }
            }
        }
        per.check()?;
        cells.push(per);
    }
    total.check()?;
    Ok(
        json!({"scope":"read-only ordered adjacent homogeneous ideal real prefix; not original exact event/IEEE quotient",
        "state_time_s":s.t,"total":total,"by_cell":cells,"nonproportional_witness":bad,
        "proportional_witness":good,"logical_row_reduction_proved":false}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pack(target: f64, rows: &[(usize, f64, f64)]) -> Packet {
        Packet {
            target,
            parts: PacketParts::Mixed(Arc::new(
                rows.iter()
                    .map(|&(tag, mass, birth)| Part {
                        tag,
                        offset: 0,
                        mass,
                        birth,
                        a: PackedTime::new(Some(1.)).unwrap(),
                        b: PackedTime::new(Some(2.)).unwrap(),
                    })
                    .collect(),
            )),
        }
    }
    #[test]
    fn exact_dyadic_products_do_not_confuse_rounding() {
        assert!(same_product(3., 4., 6., 2.));
        assert!(!same_product(f64::from_bits(1), 0.5, 0., 1.));
        assert!(same_product(f64::MAX, 2., 2., f64::MAX));
    }
    #[test]
    fn exact_prefix_slope_and_readiness() {
        let a = pack(10., &[(1, 1., 2.), (2, 3., 9.)]);
        let b = pack(11., &[(1, 2., 4.), (2, 6., 18.)]);
        assert_eq!(classify(&a, &b, Some(9.)).unwrap().kind, Pair::Readiness);
        assert_eq!(classify(&a, &b, None).unwrap().kind, Pair::Readiness);
        assert_eq!(
            classify(&a, &b, Some(11.)).unwrap().kind,
            Pair::Proportional
        );
        let c = pack(11., &[(1, 2., 4.), (2, 6., 17.)]);
        assert_eq!(classify(&a, &c, Some(11.)).unwrap().kind, Pair::Birth);
        let d = pack(11., &[(1, 2., 4.), (2, 7., 18.)]);
        assert_eq!(classify(&a, &d, Some(11.)).unwrap().kind, Pair::Mass);
        let e = pack(11., &[(2, 2., 4.), (1, 6., 18.)]);
        assert_eq!(classify(&a, &e, Some(11.)).unwrap().kind, Pair::Keys);
    }
    #[test]
    fn local_original_served_parts_rejects_unequal_birth() {
        let a = pack(1., &[(1, 1., 2.)]);
        let b = pack(1., &[(1, 1., 4.)]);
        let m = classify(&a, &b, None).unwrap();
        let w = witness(&a, &b, 0, false, 0, m).unwrap();
        assert_eq!(w["class"], "Birth");
        assert_eq!(w["bit_moment_mismatch_rows"], 1);
        assert_ne!(w["first_birth_sum_bits"], w["collapsed_birth_sum_bits"]);
        assert_eq!(w["two_full_head_event_rows"], 2);
        assert_eq!(w["one_collapsed_full_head_event_rows"], 1);
    }
    #[test]
    fn maximal_run_counts_without_cross_queue_merge() {
        let a = pack(1., &[(1, 1., 2.), (2, 3., 9.)]);
        let b = pack(2., &[(1, 2., 4.), (2, 6., 18.)]);
        let c = pack(3., &[(1, 4., 8.), (2, 12., 36.)]);
        let d = pack(4., &[(1, 4., 8.), (2, 12., 35.)]);
        let s = RoadState {
            t: 5.,
            cells: vec![Cell {
                v: [4., 0., 0., 0., 0., 0., 0., 0.],
                packets: vec![a.clone(), b.clone(), c, d],
                latent: BTreeMap::new(),
            }],
            pending: vec![vec![a, b]],
            totals: [0.; 7],
            ledger: vec![],
        };
        let r = census(&s).unwrap();
        let t = &r["total"];
        assert_eq!(t["packets"], 6);
        assert_eq!(t["rows"], 12);
        assert_eq!(t["adjacent"], 4);
        assert_eq!(t["proportional_pairs"], 2);
        assert_eq!(t["ideal_removable_rows"], 4);
        assert_eq!(t["max_run_packets"], 3);
        assert_eq!(t["readiness_mismatch"], 1);
        assert_eq!(t["birth_mismatch"], 1);
    }
}
