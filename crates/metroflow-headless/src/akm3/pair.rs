//! AKM3 K01: fixed-order positive conditional quadrature, not network transport.
use crate::pair_dynamics::{Params, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const HORIZON: u64 = 32;
pub const DISTANCE: f64 = 20.;
pub const ID: &str = "akm3-k01-fixed-order-conditional-v0";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arm {
    Ordered,
    Annealed,
    Local,
    Context,
}
pub const ARMS: [Arm; 4] = [Arm::Ordered, Arm::Annealed, Arm::Local, Arm::Context];
pub const STEPS: [f64; 4] = [0.5, 0.25, 0.125, 0.0625];
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Atom {
    pub h: f64,
    pub v: f64,
    pub ell: f64,
    pub cap: f64,
    pub target: f64,
    pub tau: f64,
}
impl Atom {
    fn params(self) -> Params {
        Params {
            ell_m: self.ell,
            cap_mps: self.cap,
            target_s: self.target,
            tau_s: self.tau,
            cone_s: 2.,
        }
    }
}
pub const TYPES: [Atom; 9] = [
    Atom {
        h: 8.,
        v: 2.,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 12.,
        v: 3.,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 16.,
        v: 2.5,
        ell: 8.,
        cap: 4.,
        target: 5.,
        tau: 0.5,
    },
    Atom {
        h: 6.,
        v: 1.,
        ell: 8.,
        cap: 4.,
        target: 5.,
        tau: 0.5,
    },
    Atom {
        h: 28.,
        v: 4.,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 4.,
        v: 0.5,
        ell: 8.,
        cap: 4.,
        target: 5.,
        tau: 0.5,
    },
    Atom {
        h: 10.,
        v: 2.5,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 14.,
        v: 2.5,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
    Atom {
        h: 6.,
        v: 2.5,
        ell: 5.,
        cap: 6.,
        target: 4.,
        tau: 0.75,
    },
];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub types: Vec<usize>,
    pub heldout: bool,
}
pub fn scenarios() -> Vec<Scenario> {
    let repeat = |name: &str, motif: &[usize], n: usize, heldout: bool| Scenario {
        name: name.into(),
        types: motif.repeat(n),
        heldout,
    };
    let mut pulse = vec![7, 8];
    pulse.extend([6; 30]);
    vec![
        repeat("alternating", &[1, 0, 1, 0], 1, false),
        repeat("clustered", &[1, 1, 0, 0], 1, false),
        repeat("pulse", &pulse, 1, false),
        repeat("mixed_periodic", &[0, 2, 1, 3], 8, false),
        repeat("pair_a", &[0, 0, 1, 1, 0, 0, 1, 1], 4, true),
        repeat("pair_b", &[0, 0, 0, 1, 0, 1, 1, 1], 4, true),
        repeat(
            "mixed_holdout",
            &[
                0, 2, 0, 1, 3, 2, 1, 0, 2, 3, 3, 0, 1, 2, 3, 1, 4, 0, 3, 2, 1, 5, 3, 4, 2, 1, 0, 3,
                5, 4, 1, 2,
            ],
            1,
            true,
        ),
    ]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub arm: Arm,
    pub owners: Vec<usize>,
    pub types: Vec<usize>,
    pub weights: Vec<usize>,
    pub offsets: Vec<usize>,
    pub columns: Vec<usize>,
    pub edge_counts: Vec<usize>,
    pub equitable: bool,
    pub ring_length_m: f64,
    pub initial_gap_sum_m: f64,
}
impl Graph {
    pub fn new(types: &[usize], arm: Arm) -> Result<Self> {
        if types.len() < 2
            || types
                .iter()
                .any(|&t| t >= TYPES.len() || !TYPES[t].params().valid())
        {
            return Err("invalid ring atoms".into());
        }
        let n = types.len();
        let mut keys = BTreeMap::new();
        let mut owners = Vec::with_capacity(n);
        let mut group_types = vec![];
        let mut weights = vec![];
        for (i, &t) in types.iter().enumerate() {
            let key = match arm {
                Arm::Ordered => (i, 0),
                Arm::Context => (t, types[(i + 1) % n]),
                _ => (t, 0),
            };
            let a = *keys.entry(key).or_insert_with(|| {
                let k = group_types.len();
                group_types.push(t);
                weights.push(0usize);
                k
            });
            weights[a] += 1;
            owners.push(a);
        }
        let k = weights.len();
        let mut rows = vec![BTreeMap::<usize, usize>::new(); k];
        for i in 0..n {
            *rows[owners[i]].entry(owners[(i + 1) % n]).or_default() += 1;
        }
        let equitable = arm != Arm::Annealed && rows.iter().all(|r| r.len() == 1);
        let mut offsets = vec![0];
        let mut columns = vec![];
        let mut edge_counts = vec![];
        let mut incoming = vec![0usize; k];
        for (a, r) in rows.iter().enumerate() {
            if r.values().sum::<usize>() != weights[a] {
                return Err("row count mismatch".into());
            }
            for (&b, &c) in r {
                columns.push(b);
                edge_counts.push(c);
                incoming[b] += c;
            }
            offsets.push(columns.len());
        }
        if incoming != weights {
            return Err("stationary mass mismatch".into());
        }
        let initial_gap_sum_m = types.iter().map(|&t| TYPES[t].h).sum::<f64>();
        let ring_length_m = initial_gap_sum_m + types.iter().map(|&t| TYPES[t].ell).sum::<f64>();
        Ok(Self {
            arm,
            owners,
            types: group_types,
            weights,
            offsets,
            columns,
            edge_counts,
            equitable,
            ring_length_m,
            initial_gap_sum_m,
        })
    }
    pub fn leader(&self, a: usize, v: &[f64]) -> f64 {
        if self.arm == Arm::Annealed {
            return self
                .weights
                .iter()
                .zip(v)
                .map(|(&n, &x)| n as f64 * x)
                .sum::<f64>()
                / self.owners.len() as f64;
        }
        let k = self.offsets[a]..self.offsets[a + 1];
        k.map(|j| self.edge_counts[j] as f64 * v[self.columns[j]])
            .sum::<f64>()
            / self.weights[a] as f64
    }
}
#[cfg(test)]
mod graph_tests {
    use super::*;
    #[test]
    fn exact_directed_counts_and_context_certificate() {
        let a = Graph::new(&[1, 0, 1, 0], Arm::Local).unwrap();
        assert_eq!(a.weights, vec![2, 2]);
        assert!(a.equitable);
        assert_eq!(a.leader(0, &[3., 2.]), 2.);
        let c = Graph::new(&[1, 1, 0, 0], Arm::Local).unwrap();
        assert!(!c.equitable);
        assert_eq!(c.leader(0, &[3., 2.]), 2.5);
        let q = Graph::new(&[1, 1, 0, 0], Arm::Context).unwrap();
        assert!(q.equitable);
        assert_eq!(q.weights.len(), 4);
    }
}
