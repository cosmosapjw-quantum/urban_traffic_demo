//! AKM4 cycle08: exact quotient of an explicit integer-lattice FTL map.
//! Not exact continuous-time dynamics or a general network solver.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Instant};
type Res<T> = Result<T, String>;
const Q: i64 = 1 << 20;
const ID: &str = "akm4-interacting-lattice-block-v0";
const CASES: [&str; 4] = ["free", "reopen", "slow", "closed"];
fn need(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn bytes<T: Serialize>(x: &T) -> Res<Vec<u8>> {
    serde_json::to_vec(x).map_err(|e| e.to_string())
}
fn hash<T: Serialize>(x: &T) -> Res<String> {
    Ok(format!("{:x}", Sha256::digest(bytes(x)?)))
}
fn next_v(v: i64, w: i64, d: i64, q: i64) -> i64 {
    v + (w - v).clamp(-4 * q, 2 * q).div_euclid(d)
}
fn target(h: Option<i64>, u: i64, d: i64) -> i64 {
    h.map_or(u, |h| u.min(h.div_euclid(4 * d).max(0)))
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Block {
    id: usize,
    n: usize,
    x: i64,
    p: i64,
    ell: i64,
    u: i64,
    v: i64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Rod {
    id: usize,
    x: i64,
    ell: i64,
    u: i64,
    v: i64,
}
fn tail(b: Block) -> i64 {
    b.x - (b.n as i64 - 1) * b.p - b.ell
}
fn decode(b: &[Block]) -> Vec<Rod> {
    b.iter()
        .flat_map(|z| {
            (0..z.n).map(move |i| Rod {
                id: z.id + i,
                x: z.x - i as i64 * z.p,
                ell: z.ell,
                u: z.u,
                v: z.v,
            })
        })
        .collect()
}
fn fixture(case: &str, n: usize, d: i64) -> Res<Vec<Block>> {
    need(
        CASES.contains(&case) && [4, 8, 16].contains(&d) && (4..=100000).contains(&n),
        "fixture",
    )?;
    let z = Q * d;
    if case == "slow" {
        let k = n / 4;
        let a = Block {
            id: 0,
            n: k,
            x: -8 * z,
            p: 21 * z,
            ell: 8 * z,
            u: 2 * Q,
            v: 0,
        };
        let b = Block {
            id: k,
            n: n - k,
            x: tail(a) - 17 * z,
            p: 22 * z,
            ell: 5 * z,
            u: 4 * Q,
            v: 0,
        };
        Ok(vec![a, b])
    } else {
        Ok(vec![Block {
            id: 0,
            n,
            x: -8 * z,
            p: 22 * z,
            ell: 5 * z,
            u: 4 * Q,
            v: 0,
        }])
    }
}
fn red(case: &str, t: i64, d: i64) -> bool {
    case == "closed" || (case == "reopen" && t < 20 * d)
}
fn cone(h: Option<i64>, v: i64, u: i64, d: i64, min: &mut i64) -> Res<()> {
    need(v >= 0 && v <= u && u <= 4 * Q, "velocity invariant")?;
    if let Some(h) = h {
        let c = h - 2 * d * v;
        *min = (*min).min(c);
        need(c >= 0, "safety cone")?;
    }
    Ok(())
}
type Event = Option<[i64; 3]>;
type Obs = [i64; 4];
fn full(b: Block, bound: i64) -> usize {
    if b.x < bound + b.ell {
        0
    } else {
        ((b.x - bound - b.ell) / b.p + 1).min(b.n as i64) as usize
    }
}
fn rank(b: Block, bound: i64) -> (i64, i64) {
    let f = full(b, bound);
    let r = f as i64 * b.ell
        + if f < b.n {
            (b.x - f as i64 * b.p - bound).clamp(0, b.ell)
        } else {
            0
        };
    (f as i64, r)
}
fn obs_b(bs: &[Block], d: i64) -> Obs {
    let mut o = [0; 4];
    for &b in bs {
        for (j, k) in [0, 100 * Q * d].into_iter().enumerate() {
            let (f, r) = rank(b, k);
            o[2 * j] += f;
            o[2 * j + 1] += r;
        }
    }
    o
}
fn obs_d(xs: &[Rod], d: i64) -> Obs {
    let mut o = [0; 4];
    for x in xs {
        for (j, k) in [0, 100 * Q * d].into_iter().enumerate() {
            let z = x.x - k;
            o[2 * j] += i64::from(z >= x.ell);
            o[2 * j + 1] += z.clamp(0, x.ell);
        }
    }
    o
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct State {
    case: String,
    n: usize,
    d: i64,
    h: i64,
    t: i64,
    blocks: Vec<Block>,
    events: Vec<Event>,
    obs: Vec<Obs>,
    visits: u64,
    peak: usize,
    min_cone: i64,
    splits: usize,
}
impl State {
    fn new(case: &str, n: usize, d: i64, h: i64) -> Res<Self> {
        let blocks = fixture(case, n, d)?;
        need((1..=1200).contains(&h), "horizon")?;
        let peak = blocks.len();
        Ok(Self {
            case: case.into(),
            n,
            d,
            h,
            t: 0,
            obs: vec![obs_b(&blocks, d)],
            blocks,
            events: vec![None; n],
            visits: 0,
            peak,
            min_cone: i64::MAX,
            splits: 0,
        })
    }
    fn advance(&mut self, end: i64) -> Res<()> {
        need(self.t <= end && end <= self.h * self.d, "advance horizon")?;
        let mut buf = Vec::with_capacity(self.blocks.capacity());
        while self.t < end {
            let d = self.d;
            let ghost = red(&self.case, self.t, d);
            let mut prev = if ghost { Some(0) } else { None };
            buf.clear();
            for &b in &self.blocks {
                let gap = prev.map(|r| r - b.x);
                cone(gap, b.v, b.u, d, &mut self.min_cone)?;
                let vhead = next_v(b.v, target(gap, b.u, d), d, Q);
                let vin = if b.n > 1 {
                    cone(Some(b.p - b.ell), b.v, b.u, d, &mut self.min_cone)?;
                    next_v(b.v, target(Some(b.p - b.ell), b.u, d), d, Q)
                } else {
                    vhead
                };
                let moved = Block { x: b.x + b.v, ..b };
                let lo = full(b, 100 * Q * d);
                let hi = full(moved, 100 * Q * d);
                for i in lo..hi {
                    let id = b.id + i;
                    let rem = 100 * Q * d + b.ell - (b.x - i as i64 * b.p);
                    need(
                        self.events[id].is_none() && rem > 0 && rem <= b.v,
                        "block event",
                    )?;
                    self.events[id] = Some([self.t, rem, b.v]);
                }
                if b.n > 1 && vhead != vin {
                    buf.push(Block {
                        n: 1,
                        v: vhead,
                        ..moved
                    });
                    buf.push(Block {
                        id: b.id + 1,
                        n: b.n - 1,
                        x: moved.x - b.p,
                        v: vin,
                        ..moved
                    });
                    self.splits += 1;
                } else {
                    buf.push(Block { v: vhead, ..moved });
                }
                prev = Some(tail(b));
                self.visits += 1;
            }
            std::mem::swap(&mut self.blocks, &mut buf);
            self.t += 1;
            self.peak = self.peak.max(self.blocks.len());
            if self.t % d == 0 {
                self.obs.push(obs_b(&self.blocks, d));
            }
        }
        let mut prev = if red(&self.case, self.t, self.d) {
            Some(0)
        } else {
            None
        };
        for &b in &self.blocks {
            cone(prev.map(|r| r - b.x), b.v, b.u, self.d, &mut self.min_cone)?;
            if b.n > 1 {
                cone(Some(b.p - b.ell), b.v, b.u, self.d, &mut self.min_cone)?;
            }
            prev = Some(tail(b));
        }
        Ok(())
    }
}
struct Dense {
    rods: Vec<Rod>,
    events: Vec<Event>,
    obs: Vec<Obs>,
    visits: u64,
    min_cone: i64,
}
fn dense(case: &str, n: usize, d: i64, h: i64) -> Res<Dense> {
    let mut xs = decode(&fixture(case, n, d)?);
    let mut buf = xs.clone();
    let mut events = vec![None; n];
    let mut obs = vec![obs_d(&xs, d)];
    let mut min = i64::MAX;
    for t in 0..h * d {
        for (i, &x) in xs.iter().enumerate() {
            let g = if i > 0 {
                Some(xs[i - 1].x - xs[i - 1].ell - x.x)
            } else if red(case, t, d) {
                Some(-x.x)
            } else {
                None
            };
            cone(g, x.v, x.u, d, &mut min)?;
            // Independent direct owner loop and arithmetic expression.
            let w = match g {
                None => x.u,
                Some(g) => (g / (4 * d)).max(0).min(x.u),
            };
            let delta = w - x.v;
            let a = delta.max(-4 * Q).min(2 * Q);
            let v = x.v + a.div_euclid(d);
            let new = x.x + x.v;
            let k = 100 * Q * d + x.ell;
            if x.x < k && new >= k {
                need(events[i].is_none() && x.v > 0, "dense event")?;
                events[i] = Some([t, k - x.x, x.v]);
            }
            buf[i] = Rod { x: new, v, ..x };
        }
        std::mem::swap(&mut xs, &mut buf);
        if (t + 1) % d == 0 {
            obs.push(obs_d(&xs, d));
        }
    }
    for (i, x) in xs.iter().enumerate() {
        let g = if i > 0 {
            Some(xs[i - 1].x - xs[i - 1].ell - x.x)
        } else if red(case, h * d, d) {
            Some(-x.x)
        } else {
            None
        };
        cone(g, x.v, x.u, d, &mut min)?;
    }
    Ok(Dense {
        rods: xs,
        events,
        obs,
        visits: n as u64 * (h * d) as u64,
        min_cone: min,
    })
}
fn same(b: &State, a: &Dense) -> Res<Vec<Rod>> {
    let x = decode(&b.blocks);
    need(
        x == a.rods && b.events == a.events && b.obs == a.obs && b.min_cone == a.min_cone,
        "same lattice mismatch",
    )?;
    need(
        x.len() == b.n && x.iter().enumerate().all(|(i, x)| x.id == i),
        "owner identity",
    )?;
    Ok(x)
}
fn times(e: &[Event], d: i64) -> Vec<Option<f64>> {
    e.iter()
        .map(|x| x.map(|[t, r, v]| (t as f64 + r as f64 / v as f64) / d as f64))
        .collect()
}
fn float_error(case: &str, n: usize, d: i64, h: i64) -> Res<[f64; 2]> {
    let mut x = decode(&fixture(case, n, d)?);
    let mut y = x.clone();
    let z = (Q * d) as f64;
    let q = Q as f64;
    let mut r: Vec<_> = x
        .iter()
        .map(|a| {
            (
                a.x as f64 / z,
                a.v as f64 / q,
                a.ell as f64 / z,
                a.u as f64 / q,
            )
        })
        .collect();
    let mut s = r.clone();
    let mut err = [0.0f64; 2];
    for t in 0..h * d {
        for i in 0..n {
            let (p, v, ell, u) = r[i];
            let g = if i > 0 {
                Some(r[i - 1].0 - r[i - 1].2 - p)
            } else if red(case, t, d) {
                Some(-p)
            } else {
                None
            };
            let w = g.map_or(u, |h| u.min((h / 4.).max(0.)));
            s[i] = (
                p + v / d as f64,
                v + ((w - v).clamp(-4., 2.)) / d as f64,
                ell,
                u,
            );
            let a = x[i];
            let g = if i > 0 {
                Some(x[i - 1].x - x[i - 1].ell - a.x)
            } else if red(case, t, d) {
                Some(-a.x)
            } else {
                None
            };
            y[i] = Rod {
                x: a.x + a.v,
                v: next_v(a.v, target(g, a.u, d), d, Q),
                ..a
            };
            err[0] = err[0].max((y[i].x as f64 / z - s[i].0).abs());
            err[1] = err[1].max((y[i].v as f64 / q - s[i].1).abs());
        }
        std::mem::swap(&mut r, &mut s);
        std::mem::swap(&mut x, &mut y);
    }
    Ok(err)
}
fn pair(case: &str, n: usize, d: i64, h: i64) -> Res<(State, Dense, Value)> {
    let a = dense(case, n, d, h)?;
    let mut b = State::new(case, n, d, h)?;
    b.advance(h * d)?;
    let x = same(&b, &a)?;
    let completed = b.events.iter().filter(|x| x.is_some()).count();
    let row = json!({"case":case,"n":n,"den":d,"horizon_s":h,"initial_blocks":fixture(case,n,d)?.len(),"peak_blocks":b.peak,"final_blocks":b.blocks.len(),"splits":b.splits,"block_visits":b.visits,"dense_visits":a.visits,"min_cone_position_units":b.min_cone,"completed":completed,"censored":n-completed,"same_lattice_exact":true,"terminal_sha256":hash(&x)?,"events_sha256":hash(&b.events)?,"samples_sha256":hash(&b.obs)?,"final_obs":b.obs.last(),"samples":b.obs,"events":if n<=64{json!(b.events)}else{Value::Null},"terminal":if n<=64{json!(x)}else{Value::Null}});
    Ok((b, a, row))
}
fn compare(a: &State, b: &State) -> Value {
    let ta = times(&a.events, a.d);
    let tb = times(&b.events, b.d);
    let h = a.h as f64;
    let n = a.n;
    let mut knots: Vec<_> = ta.iter().chain(&tb).filter_map(|x| *x).collect();
    knots.sort_by(f64::total_cmp);
    let mut sup = 0usize;
    for t in knots {
        let x = ta.iter().filter(|x| x.is_some_and(|x| x <= t)).count();
        let y = tb.iter().filter(|x| x.is_some_and(|x| x <= t)).count();
        sup = sup.max(x.abs_diff(y));
    }
    let mut diff = vec![];
    let mut refs = vec![];
    let mut unmatched = 0;
    let mut w1 = 0.;
    for (&x, &y) in ta.iter().zip(&tb) {
        w1 += (x.unwrap_or(h) - y.unwrap_or(h)).abs();
        match (x, y) {
            (Some(x), Some(y)) => {
                diff.push((x - y).abs());
                refs.push(y)
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
    }
    diff.sort_by(f64::total_cmp);
    refs.sort_by(f64::total_cmp);
    let p = if diff.is_empty() {
        None
    } else {
        Some(diff[(95 * diff.len()).div_ceil(100) - 1])
    };
    let lim = if refs.is_empty() {
        None
    } else {
        Some((0.01 * refs[(95 * refs.len()).div_ceil(100) - 1]).max(1.))
    };
    let mut flux = [0.0f64; 2];
    let mass = fixture(&a.case, a.n, a.d)
        .unwrap()
        .iter()
        .map(|b| b.n as i64 * b.ell)
        .sum::<i64>() as f64
        / a.d as f64;
    for (x, y) in a.obs.iter().zip(&b.obs) {
        for j in 0..2 {
            flux[j] = flux[j].max(
                (x[2 * j + 1] as f64 / a.d as f64 - y[2 * j + 1] as f64 / b.d as f64).abs() / mass,
            );
        }
    }
    let s = sup as f64 / n as f64;
    json!({"case":a.case,"den":a.d,"ref_den":b.d,"cdf_sup":s,"cdf_pass":s<=0.001,"p95_abs_s":p,"p95_limit_s":lim,"p95_pass":p.zip(lim).map(|(x,y)|x<=y),"matched":diff.len(),"unmatched":unmatched,"capped_owner_w1_s":w1/n as f64,"sampled_rank_flux_sup":flux,"sampled_rank_flux_pass":flux.iter().all(|&x|x<=0.001)})
}
fn matrix() -> Res<Value> {
    let mut small = vec![];
    let mut refine = vec![];
    let mut scale = vec![];
    for case in CASES {
        let mut states = vec![];
        for d in [4, 8, 16] {
            let (b, _, mut row) = pair(case, 64, d, 1200)?;
            row["same_grid_float_euler_max_error"] = json!(float_error(case, 64, d, 1200)?);
            small.push(row);
            states.push(b);
        }
        for a in &states[..2] {
            refine.push(compare(a, &states[2]));
        }
    }
    for case in ["reopen", "slow"] {
        for n in [1000, 10000, 100000] {
            let (_, _, r) = pair(case, n, 8, 120)?;
            scale.push(r);
        }
    }
    Ok(
        json!({"schema":"akm4_adaptive_split_matrix_v0","model_identity":ID,"scope":"exact integer lattice map, no general network closure","small":small,"refinement":refine,"scale":scale,"release_accepted":false}),
    )
}
fn bench() -> Res<Value> {
    let mut arms = vec![];
    for case in ["reopen", "slow"] {
        for n in [1000, 10000, 100000] {
            let mut rows = vec![];
            for rep in 0..3 {
                let mut ts = [0.0; 2];
                let mut aa = None;
                let mut bb = None;
                for j in if rep % 2 == 0 { [0, 1] } else { [1, 0] } {
                    let t = Instant::now();
                    if j == 0 {
                        aa = Some(dense(case, n, 8, 120)?)
                    } else {
                        let mut b = State::new(case, n, 8, 120)?;
                        b.advance(960)?;
                        bb = Some((decode(&b.blocks), b));
                    }
                    ts[j] = t.elapsed().as_secs_f64();
                }
                let a = aa.unwrap();
                let (x, b) = bb.unwrap();
                need(
                    x == a.rods && b.events == a.events && b.obs == a.obs,
                    "bench parity",
                )?;
                rows.push(json!({"rep":rep+1,"dense_s":ts[0],"block_s":ts[1],"terminal_sha256":hash(&x)?,"dense_visits":a.visits,"block_visits":b.visits}));
            }
            arms.push(json!({"case":case,"n":n,"pairs":rows}));
        }
    }
    Ok(
        json!({"scope":"same output, setup+advance+terminal decode, excludes serialization; paired release timing","arms":arms}),
    )
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: String,
    sha256: String,
    state: State,
}
fn checkpoint(path: &Path) -> Res<Value> {
    let mut s = State::new("reopen", 64, 8, 1200)?;
    s.advance(160)?;
    let c = Checkpoint {
        schema: ID.into(),
        sha256: hash(&s)?,
        state: s,
    };
    let raw = bytes(&c)?;
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(&raw)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(
        json!({"bytes":raw.len(),"tick":c.state.t,"blocks":c.state.blocks.len(),"state_sha256":c.sha256}),
    )
}
fn resume(path: &Path) -> Res<Value> {
    need(
        fs::metadata(path).map_err(|e| e.to_string())?.len() <= 2 << 20,
        "checkpoint size",
    )?;
    let c: Checkpoint = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    need(
        c.schema == ID
            && c.sha256 == hash(&c.state)?
            && c.state.case == "reopen"
            && c.state.n == 64
            && c.state.d == 8
            && c.state.h == 1200
            && c.state.t == 160,
        "checkpoint identity",
    )?;
    let mut b = State::new("reopen", 64, 8, 1200)?;
    b.advance(160)?;
    need(b == c.state, "checkpoint prefix replay")?;
    b.advance(9600)?;
    let (_, a, _) = pair("reopen", 64, 8, 1200)?;
    let x = same(&b, &a)?;
    Ok(
        json!({"terminal_sha256":hash(&x)?,"events_sha256":hash(&b.events)?,"samples_sha256":hash(&b.obs)?}),
    )
}
pub fn command(a: &[String]) -> Res<Value> {
    match a {
        [c] if c == "matrix" => matrix(),
        [c] if c == "bench" => bench(),
        [c, p] if c == "checkpoint" => checkpoint(Path::new(p)),
        [c, p] if c == "resume" => resume(Path::new(p)),
        _ => Err("usage matrix|bench|checkpoint PATH|resume PATH".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brake_on_interaction() {
        assert_eq!(next_v(16, 0, 4, 4), 12);
        assert_eq!(next_v(0, 16, 4, 4), 2);
    }
    #[test]
    fn split_and_censor() -> Res<()> {
        let (b, _, _) = pair("reopen", 64, 8, 120)?;
        assert!(b.splits > 0);
        let (b, _, _) = pair("closed", 64, 8, 120)?;
        assert!(b.events.iter().all(|x| x.is_none()));
        Ok(())
    }
    #[test]
    fn free_block_stays_exact() -> Res<()> {
        let (b, _, _) = pair("free", 64, 8, 120)?;
        assert_eq!(b.blocks.len(), 1);
        assert_eq!(b.splits, 0);
        Ok(())
    }
}

pub mod remerge;
