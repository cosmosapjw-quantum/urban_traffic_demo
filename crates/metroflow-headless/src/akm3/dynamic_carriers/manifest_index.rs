//! Exact derived manifest and egress indexes for the unchanged K07 transition.
use super::*;
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct IndexWork {
    pub rider_checks: u64,
    pub cargo_checks: u64,
    pub egress_checks: u64,
}
pub(super) struct ManifestIndex {
    pub(super) riders: Vec<Vec<usize>>,
    pub(super) cargo: Vec<Vec<usize>>,
    pub(super) due: BTreeMap<u64, Vec<usize>>,
    pub(super) work: IndexWork,
}
impl ManifestIndex {
    pub(super) fn new(input: &Input, state: &State) -> Result<Self> {
        let mut a = Self {
            riders: vec![vec![]; input.trips.len()],
            cargo: vec![vec![]; input.trips.len()],
            due: BTreeMap::new(),
            work: IndexWork::default(),
        };
        for (i, p) in input.people.iter().enumerate() {
            for leg in &p.legs {
                for &r in &leg.rides {
                    a.riders.get_mut(r).ok_or("ride index")?.push(i);
                }
            }
        }
        for (i, c) in input.cargo.iter().enumerate() {
            a.cargo.get_mut(c.run).ok_or("cargo index")?.push(i);
        }
        for (i, p) in state.people.iter().enumerate() {
            if let Phase::Egress { due } = p.phase {
                if due < state.tick {
                    return Err("stale egress event".into());
                }
                a.due.entry(due).or_default().push(i);
            }
        }
        Ok(a)
    }
    pub(super) fn insert_due(&mut self, due: u64, i: usize) {
        self.due.entry(due).or_default().push(i);
    }
    pub(super) fn take_due(&mut self, t: u64) -> Result<Vec<usize>> {
        if self.due.first_key_value().is_some_and(|(&k, _)| k < t) {
            return Err("missed indexed egress clock".into());
        }
        let mut xs = self.due.remove(&t).unwrap_or_default();
        xs.sort_unstable();
        if xs.windows(2).any(|ab| ab[0] == ab[1]) {
            return Err("duplicate egress event".into());
        }
        self.work.egress_checks += xs.len() as u64;
        Ok(xs)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_return_ride_candidates_preserve_scan_order() {
        let x = small("robust_red", 4).unwrap();
        let s = State::new(&x).unwrap();
        let a = ManifestIndex::new(&x, &s).unwrap();
        for r in 0..x.trips.len() {
            let want = x
                .people
                .iter()
                .enumerate()
                .filter(|(_, p)| p.legs.iter().any(|l| l.rides.contains(&r)))
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            assert_eq!(a.riders[r], want, "run {r}");
        }
    }
}

#[cfg(test)]
mod equivalence {
    use super::*;
    #[test]
    fn indexed_actual_step_matches_every_state_and_egress_order() {
        for name in ["robust_red", "tight_red", "scarce_red", "outonly_red"] {
            let x = small(name, 4).unwrap();
            let mut a = State::new(&x).unwrap();
            let mut b = State::new(&x).unwrap();
            let mut sa = Scratch::new(x.edges.len());
            let mut sb = Scratch::new(x.edges.len());
            sb.manifest = Some(ManifestIndex::new(&x, &b).unwrap());
            let cal = order(&x);
            let mut wa = Work::default();
            let mut wb = Work::default();
            while a.tick < x.horizon {
                a.step(&x, &cal, CalendarMode::Indexed, &mut sa, &mut wa)
                    .unwrap();
                b.step(&x, &cal, CalendarMode::Indexed, &mut sb, &mut wb)
                    .unwrap();
                assert_eq!(a, b, "{name} tick {}", a.tick);
            }
            a.settle(&x).unwrap();
            b.settle_indexed(&x, sb.manifest.as_mut().unwrap()).unwrap();
            assert_eq!(a, b);
            assert!(sb.manifest.as_ref().unwrap().due.is_empty());
            assert_eq!(physical(&x, &a).unwrap(), physical(&x, &b).unwrap());
        }
    }
}
