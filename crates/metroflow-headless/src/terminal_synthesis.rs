//! Terminal AKM2 observational synthesis; never a solver or product admission.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
type Result<T> = std::result::Result<T, String>;
const TICKS: u64 = 16;
const T: f64 = 120.;
const DWELL: u64 = 60 * TICKS;
const H: u64 = 1000 * TICKS;
const END: u64 = 1800 * TICKS;
const ID: &str = "akm2-p1-conditional-marked-clock-eta8-v0";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Leg {
    request_tick: u64,
    unsupported: Option<String>,
    carrier: Option<u64>,
    dispatch_tick: Option<u64>,
    done_tick: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Person {
    id: u64,
    mode: String,
    initial_away: bool,
    out: Leg,
    home: Leg,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Dispatch {
    carrier: u64,
    back: bool,
    mode: String,
    tick: u64,
    seats: usize,
    riders: Vec<u64>,
    done_tick: Option<u64>,
}
#[derive(Clone, Debug, Deserialize)]
struct Window {
    population: usize,
    persons: Vec<Person>,
    dispatches: Vec<Dispatch>,
    access: Value,
    final_access: Value,
    fleet: Value,
    completed_chains: usize,
    bus_completed_chains: usize,
}
fn near(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-10 * (1. + a.abs().max(b.abs()))
}
fn val(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| "missing finite value".into())
}
fn uint(v: &Value) -> Result<u64> {
    v.as_u64().ok_or_else(|| "missing integer".into())
}
fn arr(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or_else(|| "missing array".into())
}
fn require(b: bool, msg: &str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn hash(x: &[u8]) -> String {
    format!("{:x}", Sha256::digest(x))
}
fn benefit(l: &Leg, h: u64) -> Result<Option<f64>> {
    if l.done_tick.is_some_and(|d| d < l.request_tick)
        || l.unsupported.is_some() && l.done_tick.is_some()
    {
        return Err("unsupported or negative-age completion".into());
    }
    Ok(l.done_tick
        .filter(|&d| d < h)
        .map(|d| (-((d - l.request_tick) as f64 / TICKS as f64) / T).exp()))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Score {
    population: usize,
    completed_legs: usize,
    complete_chains: usize,
    out_only: usize,
    neither: usize,
    leg_score: f64,
    chain_score: f64,
    oneway_loss: f64,
    imbalance_loss: f64,
    leg_completion: f64,
    chain_completion: f64,
    leg_quality: Option<f64>,
    chain_quality: Option<f64>,
    leg_effective_s: Option<f64>,
    chain_effective_s: Option<f64>,
}
fn chain_score(ps: &[Person], h: u64) -> Result<Score> {
    require(!ps.is_empty(), "empty score population")?;
    let (mut a, mut j, mut one, mut imb) = (0., 0., 0., 0.);
    let (mut both, mut only, mut neither) = (0usize, 0usize, 0usize);
    for p in ps {
        let x = benefit(&p.out, h)?;
        let y = benefit(&p.home, h)?;
        let u = x.unwrap_or(0.);
        let v = y.unwrap_or(0.);
        a += u + v;
        match (x, y) {
            (Some(_), Some(_)) => {
                both += 1;
                j += u.sqrt() * v.sqrt();
                imb += (u.sqrt() - v.sqrt()).powi(2);
            }
            (Some(_), None) => {
                only += 1;
                one += u;
            }
            (None, None) => neither += 1,
            (None, Some(_)) => return Err("return without completed parent".into()),
        }
    }
    let n = ps.len();
    let d = n as f64;
    let c = 2 * both + only;
    a /= 2. * d;
    j /= d;
    one /= 2. * d;
    imb /= 2. * d;
    let p = c as f64 / (2. * d);
    let r = both as f64 / d;
    require(
        near(a - j, one + imb) && j <= a + 1e-12 && a <= p + 1e-12 && j <= r + 1e-12 && r <= p,
        "chain identity",
    )?;
    Ok(Score {
        population: n,
        completed_legs: c,
        complete_chains: both,
        out_only: only,
        neither,
        leg_score: a,
        chain_score: j,
        oneway_loss: one,
        imbalance_loss: imb,
        leg_completion: p,
        chain_completion: r,
        leg_quality: (p > 0.).then(|| a / p),
        chain_quality: (r > 0.).then(|| j / r),
        leg_effective_s: (a > 0.).then(|| -T * a.ln()),
        chain_effective_s: (j > 0.).then(|| -T * j.ln()),
    })
}
#[cfg(test)]
mod chain_tests {
    use super::*;
    fn leg(done: Option<u64>) -> Leg {
        Leg {
            request_tick: 0,
            unsupported: None,
            carrier: None,
            dispatch_tick: None,
            done_tick: done,
        }
    }
    #[test]
    fn equal_leg_score_different_chain_and_exact_gap() {
        let a = Person {
            id: 0,
            mode: "Car".into(),
            initial_away: false,
            out: leg(Some(0)),
            home: leg(None),
        };
        let mut b = a.clone();
        b.id = 1;
        let s = chain_score(&[a.clone(), b.clone()], H).unwrap();
        assert_eq!((s.leg_score, s.chain_score, s.oneway_loss), (0.5, 0., 0.5));
        let mut c = a;
        c.home = leg(Some(0));
        b.out = leg(None);
        let t = chain_score(&[c, b], H).unwrap();
        assert_eq!((t.leg_score, t.chain_score, t.oneway_loss), (0.5, 0.5, 0.));
        assert_eq!(s.chain_effective_s, None);
    }
    #[test]
    fn empty_and_return_without_outward_rejected() {
        assert!(chain_score(&[], H).is_err());
        let p = Person {
            id: 0,
            mode: "Bus".into(),
            initial_away: false,
            out: leg(None),
            home: leg(Some(0)),
        };
        assert!(chain_score(&[p], H).is_err());
    }
}
