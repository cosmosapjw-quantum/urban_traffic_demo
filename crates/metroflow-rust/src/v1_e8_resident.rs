//! E8 bounded approximate resident-stock remap; never the default law.
use super::*;
const MAX_HEADS: usize = 32;
const MAX_KEYS: usize = 4096;
const ENTRY_SPAN: f64 = 10.;
const MASS: f64 = 0.020;
#[derive(Default, Debug)]
pub(super) struct Audit {
    pub groups: usize,
    pub input_rows: usize,
    pub output_rows: usize,
    pub retired_packets: usize,
    pub max_group_mass: f64,
    pub max_span: f64,
    pub max_mass_residual: f64,
    pub max_birth_residual: f64,
    pub mass_delay: f64,
}
pub(super) struct Allocation {
    pub base: usize,
    pub added: usize,
    pub limit: Option<usize>,
}
#[derive(Clone, Copy)]
struct Info {
    a: f64,
    b: f64,
    m: f64,
}
fn info(p: &Packet) -> CoreResult<Option<Info>> {
    if !p.parts.is_uniform() || p.parts.is_empty() || p.parts.len() > MAX_KEYS {
        return Ok(None);
    }
    let mut it = p.parts.iter();
    let f = it.next().ok_or_else(|| val("resident empty head"))?;
    let (Some(a), Some(b)) = (f.a.option(), f.b.option()) else {
        return Ok(None);
    };
    if !finite_nonnegative(a) || !finite_nonnegative(b) || a > b || b - a > ENTRY_SPAN {
        return Ok(None);
    }
    let mut mass = RoadExpansion::default();
    let mut key = None;
    for r in std::iter::once(f).chain(it) {
        if r.a.0 != f.a.0
            || r.b.0 != f.b.0
            || !r.mass.is_finite()
            || r.mass <= 0.
            || !finite_nonnegative(r.birth)
        {
            return Ok(None);
        }
        let Some(k) = compact_indices(r.tag, r.offset) else {
            return Ok(None);
        };
        if key.is_some_and(|v| v >= k) {
            return Ok(None);
        }
        key = Some(k);
        mass.add_finite(r.mass)?;
    }
    let m = mass.finish_finite()?;
    Ok((m > 0. && m <= MASS).then_some(Info { a, b, m }))
}
fn same_keys(a: &PacketParts, b: &PacketParts) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| (x.tag, x.offset) == (y.tag, y.offset))
}
fn group(q: &[Packet], i: usize) -> CoreResult<(usize, f64, f64, f64)> {
    let Some(first) = info(&q[i])? else {
        return Ok((i + 1, 0., 0., 0.));
    };
    let mut total = first.m;
    let mut latest = first.b;
    let mut end = i + 1;
    while end < q.len() && end - i < MAX_HEADS {
        let p = &q[end];
        if p.target.to_bits() != q[i].target.to_bits() || p.parts.len() != q[i].parts.len() {
            break;
        }
        let Some(v) = info(p)? else { break };
        if v.a < latest
            || v.b - first.a > ENTRY_SPAN
            || v.m > MASS - total
            || !same_keys(&q[i].parts, &p.parts)
        {
            break;
        }
        total += v.m;
        latest = v.b;
        end += 1;
    }
    Ok((end, first.a, latest, total))
}
impl Allocation {
    fn admit(&self, bytes: usize) -> CoreResult<()> {
        check_storage_limit(
            self.limit,
            self.base.saturating_add(self.added).saturating_add(bytes),
            "resident rank coalescence",
        )
    }
    fn retain(&mut self, bytes: usize) -> CoreResult<()> {
        self.added = self
            .added
            .checked_add(bytes)
            .ok_or_else(|| budget("resident retained byte overflow"))?;
        self.admit(0)
    }
}
fn merge(
    q: &[Packet],
    first: f64,
    last: f64,
    total: f64,
    alloc: &mut Allocation,
    audit: &mut Audit,
) -> CoreResult<Packet> {
    let n = q[0].parts.len();
    let old_rows = n
        .checked_mul(q.len())
        .ok_or_else(|| budget("resident row overflow"))?;
    let (existing, key_charge) = match &q[0].parts {
        PacketParts::SharedKeys { keys, .. } | PacketParts::DictionaryKeys { keys, .. } => {
            (Some(keys.clone()), 0)
        }
        _ => (None, n.saturating_mul(8).saturating_add(96)),
    };
    // Original entire candidate remains charged, plus all newly allocated
    // output buffers and a conservative finite expansion/iterator scratch.
    alloc.admit(
        key_charge
            .saturating_add(n.saturating_mul(32))
            .saturating_add(2 * 1024 * 1024 + 512),
    )?;
    let keys = if let Some(k) = existing {
        k
    } else {
        let mut v = checkpoint_vec(n)?;
        if v.capacity() != n {
            return Err(budget("resident key capacity differs"));
        }
        for r in &q[0].parts {
            v.push(compact_indices(r.tag, r.offset).ok_or_else(|| val("resident key domain"))?)
        }
        Arc::new(v)
    };
    let mut iters = smallvec::SmallVec::<[PartIter<'_>; MAX_HEADS]>::new();
    for p in q {
        iters.push(p.parts.iter());
    }
    let mut values = checkpoint_vec(n)?;
    if values.capacity() != n {
        return Err(budget("resident moment capacity differs"));
    }
    let (mut old_m, mut old_b, mut new_m, mut new_b, mut delay) = (
        RoadExpansion::default(),
        RoadExpansion::default(),
        RoadExpansion::default(),
        RoadExpansion::default(),
        RoadExpansion::default(),
    );
    for &key in keys.iter() {
        let (mut m, mut b) = (RoadExpansion::default(), RoadExpansion::default());
        for it in &mut iters {
            let r = it
                .next()
                .ok_or_else(|| arithmetic("resident row alignment"))?;
            if compact_indices(r.tag, r.offset) != Some(key) {
                return Err(arithmetic("resident key alignment"));
            }
            m.add_finite(r.mass)?;
            b.add_finite(r.birth)?;
            old_m.add_finite(r.mass)?;
            old_b.add_finite(r.birth)?;
            let a = r.a.unwrap();
            let z = r.b.unwrap();
            let duration = last - (a + (z - a) * 0.5);
            if !finite_nonnegative(duration) || duration > ENTRY_SPAN + 1e-12 {
                return Err(arithmetic("resident causal delay bound"));
            }
            delay.add_finite(r.mass * duration)?;
        }
        let m = m.finish_finite()?;
        let b = b.finish_finite()?;
        if m <= 0. || !finite_nonnegative(b) {
            return Err(arithmetic("resident merged moment"));
        }
        new_m.add_finite(m)?;
        new_b.add_finite(b)?;
        values.push((m, b));
    }
    if iters.iter_mut().any(|it| it.next().is_some()) {
        return Err(arithmetic("resident row overhang"));
    }
    let (m0, b0, m1, b1, d) = (
        old_m.finish_finite()?,
        old_b.finish_finite()?,
        new_m.finish_finite()?,
        new_b.finish_finite()?,
        delay.finish_finite()?,
    );
    let mr = (m0 - m1).abs();
    let br = (b0 - b1).abs();
    if (m0 - total).abs() > 1e-14
        || m0 > MASS + 1e-14
        || mr > 1e-12 * m0.max(1.)
        || br > 1e-12 * b0.max(1.)
        || d > m0 * ENTRY_SPAN + 1e-12
    {
        return Err(arithmetic("resident mass/birth/delay conservation"));
    }
    let time = PackedTime::new(Some(last))?;
    let (parts, bytes) = if moment_dictionary_enabled() {
        if let Some(plan) = v1_moment_dict::plan(&values) {
            let dict = plan.build(&values)?;
            let bytes = dict.bytes().saturating_add(96);
            (
                PacketParts::DictionaryKeys {
                    a: time,
                    b: time,
                    keys,
                    moments: Arc::new(dict),
                },
                bytes,
            )
        } else {
            (
                PacketParts::SharedKeys {
                    a: time,
                    b: time,
                    keys,
                    moments: Arc::new(values),
                },
                n.saturating_mul(16).saturating_add(96),
            )
        }
    } else {
        (
            PacketParts::SharedKeys {
                a: time,
                b: time,
                keys,
                moments: Arc::new(values),
            },
            n.saturating_mul(16).saturating_add(96),
        )
    };
    alloc.retain(key_charge.saturating_add(bytes))?;
    audit.groups += 1;
    audit.input_rows += old_rows;
    audit.output_rows += n;
    audit.retired_packets += q.len() - 1;
    audit.max_group_mass = audit.max_group_mass.max(m0);
    audit.max_span = audit.max_span.max(last - first);
    audit.max_mass_residual = audit.max_mass_residual.max(mr);
    audit.max_birth_residual = audit.max_birth_residual.max(br);
    audit.mass_delay += d;
    if !audit.mass_delay.is_finite() {
        return Err(arithmetic("resident delay census overflow"));
    }
    Ok(Packet {
        target: q[0].target,
        parts,
    })
}
pub(super) fn coalesce(
    q: &mut Vec<Packet>,
    alloc: &mut Allocation,
    audit: &mut Audit,
) -> CoreResult<()> {
    let (mut read, mut write) = (0, 0);
    while read < q.len() {
        let (end, first, last, total) = group(q, read)?;
        if end == read + 1 {
            if read != write {
                q.swap(read, write);
            }
        } else {
            let p = merge(&q[read..end], first, last, total, alloc, audit)?;
            q[write] = p;
        }
        write += 1;
        read = end;
    }
    // Only this candidate Vec is mutated. Original immutable snapshots
    // and the original record guard are unchanged.
    q.truncate(write);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(target: f64, a: f64, b: f64, m: [f64; 2]) -> Packet {
        Packet {
            target,
            parts: PacketParts::Uniform {
                a: PackedTime::new(Some(a)).unwrap(),
                b: PackedTime::new(Some(b)).unwrap(),
                rows: Arc::new(vec![
                    CorePart {
                        tag: 1,
                        offset: 0,
                        mass: m[0],
                        birth: m[0] * 2.,
                    },
                    CorePart {
                        tag: 2,
                        offset: 1,
                        mass: m[1],
                        birth: m[1] * 3.,
                    },
                ]),
            },
        }
    }
    fn allocation() -> Allocation {
        Allocation {
            base: 0,
            added: 0,
            limit: Some(10_000_000),
        }
    }
    #[test]
    fn e8_nonpoint_resident_reduces_actual_rows_and_preserves_marks() {
        let mut q = vec![
            p(10., 1., 2., [0.001, 0.002]),
            p(10., 2., 3., [0.002, 0.001]),
            p(11., 3., 4., [0.001, 0.002]),
        ];
        let mut audit = Audit::default();
        coalesce(&mut q, &mut allocation(), &mut audit).unwrap();
        assert_eq!(
            q.len(),
            2,
            "same-target nonpoint resident stock must actually shrink"
        );
        assert_eq!(q[0].target, 10.);
        let rows = q[0].parts.iter().collect::<Vec<_>>();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].tag, rows[0].offset), (1, 0));
        assert_eq!((rows[1].tag, rows[1].offset), (2, 1));
        assert_eq!(rows[0].mass, 0.003);
        assert_eq!(rows[1].mass, 0.003);
        assert_eq!(rows[0].birth, 0.006);
        assert!((rows[1].birth - 0.009).abs() < 1e-17);
        assert!(rows
            .iter()
            .all(|r| r.a.unwrap() == 3. && r.b.unwrap() == 3.));
        assert_eq!(audit.input_rows, 4);
        assert_eq!(audit.output_rows, 2);
        assert_eq!(q[1].target, 11.);
    }
    #[test]
    fn e8_protects_mass_time_target_and_key_order() {
        let mut q = vec![
            p(10., 0., 1., [0.01, 0.01]),
            p(10., 1., 2., [0.001, 0.002]),
            p(11., 2., 3., [0.001, 0.002]),
            p(11., 13., 14., [0.001, 0.002]),
        ];
        let mut a = Audit::default();
        coalesce(&mut q, &mut allocation(), &mut a).unwrap();
        assert_eq!(q.len(), 4);
        assert_eq!(a.groups, 0);
        let mut q = vec![
            p(10., 1., 2., [0.001, 0.002]),
            p(10., 2., 3., [0.001, 0.002]),
        ];
        let mut a = Audit::default();
        let mut budget = Allocation {
            base: 0,
            added: 0,
            limit: Some(1),
        };
        assert!(coalesce(&mut q, &mut budget, &mut a).is_err());
        assert_eq!(q.len(), 2);
    }
}
