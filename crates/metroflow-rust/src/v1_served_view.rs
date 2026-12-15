//! Exact dictionary service values; original ordinal and reduction order remain.
use super::{PacketParts, Part, PartIter};

pub(super) struct Scratch {
    values: [(f64, f64); 256],
}
impl Scratch {
    pub(super) fn new() -> Self {
        Self {
            values: [(0.0, 0.0); 256],
        }
    }
}

/// Includes the fixed table, a possible construction copy and iterator/control
/// storage. This live charge is never credited as expired source observations.
pub(super) const WORKSPACE_BYTES: usize = 16 * 1024;
const _: () = assert!(
    2 * std::mem::size_of::<Scratch>()
        + 2 * std::mem::size_of::<View<'static>>()
        + 2 * std::mem::size_of::<PartIter<'static>>()
        + 1024
        <= WORKSPACE_BYTES
);

pub(super) struct View<'a> {
    parts: &'a PacketParts,
    fraction: f64,
    values: Option<&'a [(f64, f64)]>,
}
impl<'a> View<'a> {
    pub(super) fn new(
        parts: &'a PacketParts,
        fraction: f64,
        scratch: Option<&'a mut Scratch>,
    ) -> Self {
        let values = match (parts, scratch) {
            (PacketParts::DictionaryKeys { moments, .. }, Some(scratch))
                if moments.values.len() <= 256 =>
            {
                for (out, &(mass, birth)) in scratch.values.iter_mut().zip(&moments.values) {
                    let scaled_mass = mass * fraction;
                    *out = (
                        scaled_mass,
                        if scaled_mass > 0.0 {
                            birth * fraction
                        } else {
                            0.0
                        },
                    );
                }
                crate::v1_trace::add(
                    "service.dictionary_values_scaled",
                    moments.values.len() as u64,
                );
                crate::v1_trace::add("service.dictionary_rows", moments.codes.len() as u64);
                Some(&scratch.values[..moments.values.len()])
            }
            _ => None,
        };
        Self {
            parts,
            fraction,
            values,
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = Part> + '_ {
        let (rows, factor) = match (self.parts, self.values) {
            (
                PacketParts::DictionaryKeys {
                    a,
                    b,
                    keys,
                    moments,
                },
                Some(values),
            ) => (
                PartIter::DictionaryKeys {
                    a: *a,
                    b: *b,
                    keys: keys.iter(),
                    codes: moments.codes.iter(),
                    values,
                },
                None,
            ),
            _ => (self.parts.iter(), Some(self.fraction)),
        };
        rows.filter_map(move |mut p| {
            if let Some(f) = factor {
                let mass = p.mass * f;
                if mass > 0.0 {
                    p.mass = mass;
                    p.birth *= f;
                    Some(p)
                } else {
                    None
                }
            } else if p.mass > 0.0 {
                Some(p)
            } else {
                None
            }
        })
    }

    #[cfg(test)]
    pub(super) fn is_cached(&self) -> bool {
        self.values.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{served_parts, v1_moment_dict, PackedTime};
    use super::*;
    use std::sync::Arc;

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
    #[test]
    fn cached_dictionary_keeps_underflow_signed_zero_and_fraction_identity() {
        let mut scratch = Scratch::new();
        let mut cases = 0;
        for k in [1usize, 2, 256] {
            let values: Vec<_> = (0..k)
                .map(|i| match i % 4 {
                    0 => (f64::from_bits(1), -0.0),
                    1 => (0.125, -0.0),
                    2 => (0.3, 0.7),
                    _ => (f64::MAX, f64::MAX),
                })
                .collect();
            let n = 1024;
            let parts = PacketParts::DictionaryKeys {
                a: PackedTime::new(Some(-0.0)).unwrap(),
                b: PackedTime::new(Some(1.0)).unwrap(),
                keys: Arc::new((0..n).map(|i| (i as u32, (i % 7) as u32)).collect()),
                moments: Arc::new(v1_moment_dict::MomentDict {
                    codes: Arc::new((0..n).map(|i| (i % k) as u8).collect()),
                    values,
                }),
            };
            for f in [
                0.0,
                -0.0,
                1.0,
                0.5,
                0.3,
                0.7,
                f64::from_bits(1),
                f64::from_bits(0x3fefffffffffffff),
            ] {
                let expected: Vec<_> = served_parts(&parts, f).map(bits).collect();
                let view = View::new(&parts, f, Some(&mut scratch));
                assert!(view.is_cached());
                assert_eq!(view.iter().map(bits).collect::<Vec<_>>(), expected);
                assert_eq!(view.iter().map(bits).collect::<Vec<_>>(), expected);
                cases += 1;
            }
        }
        assert_eq!(cases, 24);
    }

    #[test]
    fn scratch_charge_is_bounded_and_missing_scratch_uses_scalar() {
        assert_eq!(std::mem::size_of::<Scratch>(), 4096);
        assert!(WORKSPACE_BYTES >= std::mem::size_of::<Scratch>());
        let row = Part {
            tag: 3,
            offset: 7,
            mass: 1.0,
            birth: -0.0,
            a: PackedTime::new(Some(-0.0)).unwrap(),
            b: PackedTime::new(Some(1.0)).unwrap(),
        };
        let parts = PacketParts::Mixed(Arc::new(vec![row]));
        let mut scratch = Scratch::new();
        let view = View::new(&parts, 0.5, Some(&mut scratch));
        assert!(!view.is_cached());
        assert_eq!(
            view.iter().map(bits).collect::<Vec<_>>(),
            served_parts(&parts, 0.5).map(bits).collect::<Vec<_>>()
        );
        assert_eq!(
            view.iter().next().unwrap().birth.to_bits(),
            (-0.0f64).to_bits()
        );
        let mut planner = v1_moment_dict::MomentDictPlan::new();
        for i in 0..256 {
            assert!(planner.add((1.0, i as f64)));
        }
        assert!(!planner.add((1.0, 256.0)));
    }
}
