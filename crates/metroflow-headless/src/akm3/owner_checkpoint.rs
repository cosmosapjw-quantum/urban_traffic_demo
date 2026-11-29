use crate::marked_transport::Result;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Span {
    pub owner: usize,
    pub lo: u64,
    pub hi: u64,
}
impl Span {
    pub fn len(self) -> u64 {
        self.hi - self.lo
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Representation {
    Compact,
    Atoms,
}
fn append(q: &mut VecDeque<Span>, p: Span, mode: Representation) -> Result<()> {
    if p.lo >= p.hi {
        return Err("empty span".into());
    }
    match mode {
        Representation::Compact => {
            if let Some(last) = q.back_mut() {
                if last.owner == p.owner && last.hi == p.lo {
                    last.hi = p.hi;
                    return Ok(());
                }
            }
            q.push_back(p);
        }
        Representation::Atoms => {
            for i in p.lo..p.hi {
                q.push_back(Span {
                    owner: p.owner,
                    lo: i,
                    hi: i + 1,
                });
            }
        }
    }
    Ok(())
}
fn take(q: &mut VecDeque<Span>, k: u64) -> Result<Span> {
    let p = q.front_mut().ok_or("empty queue")?;
    if k == 0 || k > p.len() {
        return Err("invalid take".into());
    }
    let out = Span {
        owner: p.owner,
        lo: p.lo,
        hi: p.lo + k,
    };
    p.lo += k;
    if p.lo == p.hi {
        q.pop_front();
    }
    Ok(out)
}
#[cfg(test)]
mod prefix_tests {
    use super::*;
    #[test]
    fn coalesce_same_owner_only_and_split() {
        let mut q = VecDeque::new();
        for p in [
            Span {
                owner: 0,
                lo: 0,
                hi: 5,
            },
            Span {
                owner: 0,
                lo: 5,
                hi: 9,
            },
            Span {
                owner: 1,
                lo: 0,
                hi: 2,
            },
        ] {
            append(&mut q, p, Representation::Compact).unwrap();
        }
        assert_eq!(q.len(), 2);
        assert_eq!(
            take(&mut q, 6).unwrap(),
            Span {
                owner: 0,
                lo: 0,
                hi: 6
            }
        );
        assert_eq!(
            q[0],
            Span {
                owner: 0,
                lo: 6,
                hi: 9
            }
        );
        assert_eq!(q[1].owner, 1);
    }
}

use crate::akm3::finite_volume::Delay;
use rayon::prelude::*;
/// Parallelism is read-only: indexed budgets are written to disjoint slots.
/// Allocation and physical ownership commit remain canonical and serial.
fn budgets(ds: &[Delay], out: &mut [(u64, u64)], pool: Option<&rayon::ThreadPool>) -> Result<()> {
    if ds.len() != out.len() {
        return Err("budget shape".into());
    }
    if let Some(pool) = pool {
        pool.install(|| {
            ds.par_iter()
                .zip(out.par_iter_mut())
                .try_for_each(|(d, o)| {
                    *o = d.budgets()?;
                    Ok::<(), String>(())
                })
        })
    } else {
        for (d, o) in ds.iter().zip(out) {
            *o = d.budgets()?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod budget_tests {
    use super::*;
    use crate::akm3::finite_volume::HistoryMode;
    #[test]
    fn parallel_budgets_equal() {
        let ds = (0..12)
            .map(|_| Delay::new(10, 1, 4, 100, HistoryMode::Ring).unwrap())
            .collect::<Vec<_>>();
        let (mut a, mut b) = (vec![(0, 0); 12], vec![(0, 0); 12]);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        budgets(&ds, &mut a, None).unwrap();
        budgets(&ds, &mut b, Some(&pool)).unwrap();
        assert_eq!(a, b);
    }
}
