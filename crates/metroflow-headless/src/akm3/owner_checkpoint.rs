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
