//! Cycle09: exact remerge of the cycle08 integer map; joint resolution is a distinct discretization.
use super::*;
const ID9: &str = "akm4-exact-remerge-joint-v0";
fn join(a: Block, b: Block) -> Option<Block> {
    if a.id.checked_add(a.n)? != b.id || a.ell != b.ell || a.u != b.u || a.v != b.v {
        return None;
    }
    let g =
        a.x.checked_sub((a.n as i64 - 1).checked_mul(a.p)?)?
            .checked_sub(b.x)?;
    if g < a.ell || (a.n > 1 && a.p != g) || (b.n > 1 && b.p != g) {
        return None;
    }
    Some(Block {
        n: a.n.checked_add(b.n)?,
        p: g,
        ..a
    })
}
fn append(v: &mut Vec<Block>, b: Block, merge: bool, m: &mut usize) {
    if merge {
        if let Some(a) = v.last_mut() {
            if let Some(z) = join(*a, b) {
                *a = z;
                *m += 1;
                return;
            }
        }
    }
    v.push(b);
}
fn q9(d: i64, joint: bool) -> i64 {
    if joint {
        Q * (d / 4) * (d / 4)
    } else {
        Q
    }
}
fn initial(case: &str, n: usize, d: i64, q: i64) -> Res<Vec<Block>> {
    need(
        [4, 8, 16, 32].contains(&d) && (q == Q || q == q9(d, true)) && (4..=100000).contains(&n),
        "registered refinement",
    )?;
    let base = fixture(if case == "fragmented" { "free" } else { case }, n, 4)?;
    let s = q * d / (Q * 4);
    let mut b: Vec<_> = base
        .into_iter()
        .map(|b| Block {
            x: b.x * s,
            p: b.p * s,
            ell: b.ell * s,
            u: b.u * (q / Q),
            v: b.v * (q / Q),
            ..b
        })
        .collect();
    if case == "fragmented" {
        b = b
            .iter()
            .flat_map(|a| {
                (0..a.n).map(move |i| Block {
                    id: a.id + i,
                    n: 1,
                    x: a.x - i as i64 * a.p,
                    ..*a
                })
            })
            .collect();
    }
    Ok(b)
}
fn cone9(h: Option<i64>, v: i64, u: i64, d: i64, q: i64, min: &mut i64) -> Res<()> {
    need(v >= 0 && v <= u && u <= 4 * q, "velocity invariant")?;
    if let Some(h) = h {
        let c = h - 2 * d * v;
        *min = (*min).min(c);
        need(c >= 0, "cone")?;
    }
    Ok(())
}
fn ob9(b: &[Block], z: i64) -> Obs {
    let mut o = [0; 4];
    for &x in b {
        for (j, k) in [0, 100 * z].into_iter().enumerate() {
            let (a, c) = rank(x, k);
            o[2 * j] += a;
            o[2 * j + 1] += c;
        }
    }
    o
}
fn od9(b: &[Rod], z: i64) -> Obs {
    let mut o = [0; 4];
    for x in b {
        for (j, k) in [0, 100 * z].into_iter().enumerate() {
            let a = x.x - k;
            o[2 * j] += i64::from(a >= x.ell);
            o[2 * j + 1] += a.clamp(0, x.ell);
        }
    }
    o
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct State9 {
    case: String,
    n: usize,
    d: i64,
    q: i64,
    h: i64,
    t: i64,
    merge: bool,
    b: Vec<Block>,
    ev: Vec<Event>,
    obs: Vec<Obs>,
    visits: u64,
    peak: usize,
    splits: usize,
    merges: usize,
    min_cone: i64,
}
impl State9 {
    fn new(case: &str, n: usize, d: i64, q: i64, h: i64, merge: bool) -> Res<Self> {
        let b = initial(case, n, d, q)?;
        need((1..=1200).contains(&h), "horizon")?;
        Ok(Self {
            case: case.into(),
            n,
            d,
            q,
            h,
            t: 0,
            merge,
            ev: vec![None; n],
            obs: vec![ob9(&b, q * d)],
            visits: 0,
            peak: b.len(),
            splits: 0,
            merges: 0,
            min_cone: i64::MAX,
            b,
        })
    }
    fn advance(&mut self, end: i64) -> Res<()> {
        need(self.t <= end && end <= self.h * self.d, "advance range")?;
        let d = self.d;
        let q = self.q;
        let z = q * d;
        let mut buf = Vec::with_capacity(self.b.capacity());
        while self.t < end {
            let mut prev = if red(&self.case, self.t, d) {
                Some(0)
            } else {
                None
            };
            buf.clear();
            for &b in &self.b {
                let h = prev.map(|r| r - b.x);
                cone9(h, b.v, b.u, d, q, &mut self.min_cone)?;
                let vh = next_v(b.v, target(h, b.u, d), d, q);
                let vi = if b.n > 1 {
                    cone9(Some(b.p - b.ell), b.v, b.u, d, q, &mut self.min_cone)?;
                    next_v(b.v, target(Some(b.p - b.ell), b.u, d), d, q)
                } else {
                    vh
                };
                let moved = Block { x: b.x + b.v, ..b };
                for i in full(b, 100 * z)..full(moved, 100 * z) {
                    let k = b.id + i;
                    let rem = 100 * z + b.ell - b.x + i as i64 * b.p;
                    need(self.ev[k].is_none() && rem > 0 && rem <= b.v, "event")?;
                    self.ev[k] = Some([self.t, rem, b.v]);
                }
                if b.n > 1 && vh != vi {
                    append(
                        &mut buf,
                        Block {
                            n: 1,
                            v: vh,
                            ..moved
                        },
                        self.merge,
                        &mut self.merges,
                    );
                    append(
                        &mut buf,
                        Block {
                            id: b.id + 1,
                            n: b.n - 1,
                            x: moved.x - b.p,
                            v: vi,
                            ..moved
                        },
                        self.merge,
                        &mut self.merges,
                    );
                    self.splits += 1;
                } else {
                    append(
                        &mut buf,
                        Block { v: vh, ..moved },
                        self.merge,
                        &mut self.merges,
                    );
                }
                prev = Some(tail(b));
                self.visits += 1;
            }
            std::mem::swap(&mut self.b, &mut buf);
            self.t += 1;
            self.peak = self.peak.max(self.b.len());
            if self.t % d == 0 {
                self.obs.push(ob9(&self.b, z));
            }
        }
        let mut prev = if red(&self.case, self.t, d) {
            Some(0)
        } else {
            None
        };
        for &b in &self.b {
            cone9(prev.map(|p| p - b.x), b.v, b.u, d, q, &mut self.min_cone)?;
            if b.n > 1 {
                cone9(Some(b.p - b.ell), b.v, b.u, d, q, &mut self.min_cone)?;
            }
            prev = Some(tail(b));
        }
        need(
            self.b.iter().map(|b| b.n).sum::<usize>() == self.n,
            "owner partition",
        )?;
        need(
            self.b.len() + self.merges == initial(&self.case, self.n, d, q)?.len() + self.splits,
            "block accounting",
        )?;
        Ok(())
    }
    fn summary(&self) -> Value {
        json!({"visits":self.visits,"peak":self.peak,"final":self.b.len(),"splits":self.splits,"merges":self.merges})
    }
}
fn equivalent(a: &State9, b: &State9) -> Res<()> {
    need(
        decode(&a.b) == decode(&b.b) && a.ev == b.ev && a.obs == b.obs && a.min_cone == b.min_cone,
        "remerge physical mismatch",
    )
}
fn dense9(
    case: &str,
    n: usize,
    d: i64,
    q: i64,
    h: i64,
    check_float: bool,
) -> Res<(Vec<Rod>, Vec<Event>, Vec<Obs>, i64, [f64; 2])> {
    let z = q * d;
    let mut x = decode(&initial(case, n, d, q)?);
    let mut y = x.clone();
    let mut ev = vec![None; n];
    let mut obs = vec![od9(&x, z)];
    let mut min = i64::MAX;
    let mut err = [0.0f64; 2];
    let mut f: Vec<_> = if check_float {
        x.iter()
            .map(|r| {
                (
                    r.x as f64 / z as f64,
                    r.v as f64 / q as f64,
                    r.ell as f64 / z as f64,
                    r.u as f64 / q as f64,
                )
            })
            .collect()
    } else {
        vec![]
    };
    let mut g = f.clone();
    for t in 0..=h * d {
        for (i, &r) in x.iter().enumerate() {
            let h = if i > 0 {
                Some(x[i - 1].x - x[i - 1].ell - r.x)
            } else if red(case, t, d) {
                Some(-r.x)
            } else {
                None
            };
            cone9(h, r.v, r.u, d, q, &mut min)?;
            if check_float {
                err[0] = err[0].max((r.x as f64 / z as f64 - f[i].0).abs());
                err[1] = err[1].max((r.v as f64 / q as f64 - f[i].1).abs());
            }
            let w = h.map_or(r.u, |h| (h / (4 * d)).max(0).min(r.u));
            let a = (w - r.v).max(-4 * q).min(2 * q);
            let dv = a / d - i64::from(a % d < 0);
            y[i] = Rod {
                x: r.x + r.v,
                v: r.v + dv,
                ..r
            };
            if check_float {
                let (p, v, l, u) = f[i];
                let hg = if i > 0 {
                    Some(f[i - 1].0 - f[i - 1].2 - p)
                } else if red(case, t, d) {
                    Some(-p)
                } else {
                    None
                };
                let w = hg.map_or(u, |s| u.min((s / 4.).max(0.)));
                g[i] = (
                    p + v / d as f64,
                    v + (w - v).clamp(-4., 2.) / d as f64,
                    l,
                    u,
                );
            }
        }
        if t == h * d {
            break;
        }
        for (i, r) in x.iter().enumerate() {
            let k = 100 * z + r.ell;
            if r.x < k && y[i].x >= k {
                need(ev[i].is_none() && r.v > 0, "dense event")?;
                ev[i] = Some([t, k - r.x, r.v]);
            }
        }
        std::mem::swap(&mut x, &mut y);
        if check_float {
            std::mem::swap(&mut f, &mut g);
        }
        if (t + 1) % d == 0 {
            obs.push(od9(&x, z));
        }
    }
    Ok((x, ev, obs, min, err))
}
fn pair9(case: &str, n: usize, d: i64, q: i64, h: i64, flt: bool) -> Res<(State9, Value)> {
    let mut a = State9::new(case, n, d, q, h, false)?;
    let mut b = State9::new(case, n, d, q, h, true)?;
    a.advance(d * h)?;
    b.advance(d * h)?;
    equivalent(&a, &b)?;
    let (x, ev, obs, min, err) = dense9(case, n, d, q, h, flt)?;
    need(
        decode(&b.b) == x && b.ev == ev && b.obs == obs && b.min_cone == min,
        "independent dense mismatch",
    )?;
    let completed = ev.iter().filter(|x| x.is_some()).count();
    let r = json!({"case":case,"n":n,"den":d,"q":q,"horizon_s":h,"split_only":a.summary(),"remerge":b.summary(),"dense_updates":n as u64*(h*d)as u64,"completed":completed,"censored":n-completed,"same_lattice_exact":true,"min_cone_position_units":min,"same_grid_float_euler_max_error":if flt{json!(err)}else{Value::Null},"terminal_sha256":hash(&x)?,"events_sha256":hash(&ev)?,"samples_sha256":hash(&obs)?,"samples":obs,"events":if n<=64{json!(ev)}else{Value::Null}});
    Ok((b, r))
}
fn rational(t: [i64; 3], d: i64) -> (i128, i128) {
    (
        t[0] as i128 * t[2] as i128 + t[1] as i128,
        d as i128 * t[2] as i128,
    )
}
fn ratle(a: (i128, i128), b: (i128, i128)) -> bool {
    a.0 * b.1 <= b.0 * a.1
}
fn compare9(a: &State9, b: &State9) -> Value {
    let ta = times(&a.ev, a.d);
    let tb = times(&b.ev, b.d);
    let n = a.n;
    let ra: Vec<_> =
        a.ev.iter()
            .filter_map(|x| x.map(|t| rational(t, a.d)))
            .collect();
    let rb: Vec<_> =
        b.ev.iter()
            .filter_map(|x| x.map(|t| rational(t, b.d)))
            .collect();
    let mut sup = 0usize;
    for &t in ra.iter().chain(&rb) {
        sup = sup.max(
            ra.iter()
                .filter(|&&x| ratle(x, t))
                .count()
                .abs_diff(rb.iter().filter(|&&x| ratle(x, t)).count()),
        );
    }
    let mut err = vec![];
    let mut refs = vec![];
    let mut unmatched = 0;
    let mut w1 = 0.0;
    for (&x, &y) in ta.iter().zip(&tb) {
        w1 += (x.unwrap_or(a.h as f64) - y.unwrap_or(a.h as f64)).abs();
        match (x, y) {
            (Some(x), Some(y)) => {
                err.push((x - y).abs());
                refs.push(y)
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
    }
    err.sort_by(f64::total_cmp);
    refs.sort_by(f64::total_cmp);
    let p = (!err.is_empty()).then(|| err[(95 * err.len()).div_ceil(100) - 1]);
    let l = (!refs.is_empty()).then(|| (0.01 * refs[(95 * refs.len()).div_ceil(100) - 1]).max(1.));
    let za = (a.q * a.d) as f64;
    let zb = (b.q * b.d) as f64;
    let mass = initial(&a.case, a.n, a.d, a.q)
        .unwrap()
        .iter()
        .map(|x| x.n as i64 * x.ell)
        .sum::<i64>() as f64
        / za;
    let mut flux = [0.0f64; 2];
    for (x, y) in a.obs.iter().zip(&b.obs) {
        for j in 0..2 {
            flux[j] =
                flux[j].max((x[2 * j + 1] as f64 / za - y[2 * j + 1] as f64 / zb).abs() / mass)
        }
    }
    let c = sup as f64 / n as f64;
    json!({"case":a.case,"den":a.d,"ref_den":b.d,"cdf_sup":c,"cdf_pass":c<=0.001,"p95_abs_s":p,"p95_limit_s":l,"p95_pass":p.zip(l).map(|(x,y)|x<=y),"matched":err.len(),"unmatched":unmatched,"capped_owner_mean_abs_s":w1/n as f64,"sampled_rank_flux_sup":flux,"sampled_rank_flux_pass":flux.iter().all(|&x|x<=0.001)})
}
fn matrix9() -> Res<Value> {
    let mut small = vec![];
    let mut refine = vec![];
    let mut scale = vec![];
    for case in CASES {
        for joint in [false, true] {
            let mut states = vec![];
            for d in [4, 8, 16, 32] {
                let (b, mut r) = pair9(case, 64, d, q9(d, joint), 1200, true)?;
                r["scheme"] = json!(if joint { "joint" } else { "fixed" });
                small.push(r);
                states.push(b);
            }
            if joint {
                for a in &states[..3] {
                    refine.push(compare9(a, &states[3]));
                }
            }
        }
    }
    for case in ["reopen", "slow"] {
        for n in [1000, 10000, 100000] {
            scale.push(pair9(case, n, 8, q9(8, true), 120, false)?.1);
        }
    }
    scale.push(pair9("fragmented", 1000, 8, q9(8, true), 120, false)?.1);
    scale.push(pair9("reopen", 1000, 8, q9(8, true), 1200, false)?.1);
    Ok(
        json!({"schema":ID9,"small":small,"refinement":refine,"scale":scale,"release_accepted":false}),
    )
}
fn bench9() -> Res<Value> {
    let mut arms = vec![];
    for (case, n, h) in [
        ("reopen", 100000, 120),
        ("slow", 100000, 120),
        ("reopen", 1000, 1200),
        ("fragmented", 1000, 120),
    ] {
        let mut ps = vec![];
        for rep in 0..3 {
            let mut ts = [0.; 2];
            let mut a = None;
            let mut b = None;
            for j in if rep % 2 == 0 { [0, 1] } else { [1, 0] } {
                let t = Instant::now();
                let mut s = State9::new(case, n, 8, q9(8, true), h, j == 1)?;
                s.advance(8 * h)?;
                let x = decode(&s.b);
                std::hint::black_box(&x);
                ts[j] = t.elapsed().as_secs_f64();
                if j == 0 {
                    a = Some(s)
                } else {
                    b = Some(s)
                }
            }
            let a = a.unwrap();
            let b = b.unwrap();
            equivalent(&a, &b)?;
            ps.push(json!({"rep":rep+1,"split_s":ts[0],"remerge_s":ts[1],"split_visits":a.visits,"remerge_visits":b.visits}));
        }
        arms.push(json!({"case":case,"n":n,"horizon_s":h,"pairs":ps}));
    }
    Ok(
        json!({"scope":"paired same-Q split-only vs remerge, includes setup/advance/terminal decode, excludes JSON","arms":arms}),
    )
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Check9 {
    schema: String,
    sha256: String,
    state: State9,
}
fn checkpoint9(p: &Path) -> Res<Value> {
    let mut s = State9::new("reopen", 64, 8, q9(8, true), 1200, true)?;
    s.advance(160)?;
    let c = Check9 {
        schema: ID9.into(),
        sha256: hash(&s)?,
        state: s,
    };
    let data = bytes(&c)?;
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(&data)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(json!({"bytes":data.len(),"tick":c.state.t,"blocks":c.state.b.len(),"sha256":c.sha256}))
}
fn resume9(p: &Path) -> Res<Value> {
    need(
        fs::metadata(p).map_err(|e| e.to_string())?.len() <= 2 << 20,
        "checkpoint size",
    )?;
    let c: Check9 = serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut s = State9::new("reopen", 64, 8, q9(8, true), 1200, true)?;
    s.advance(160)?;
    need(
        c.schema == ID9 && c.sha256 == hash(&c.state)? && c.state == s,
        "checkpoint prefix identity",
    )?;
    s.advance(9600)?;
    let (fresh, _) = pair9("reopen", 64, 8, q9(8, true), 1200, false)?;
    equivalent(&s, &fresh)?;
    Ok(
        json!({"terminal_sha256":hash(&decode(&s.b))?,"events_sha256":hash(&s.ev)?,"samples_sha256":hash(&s.obs)?}),
    )
}
pub fn command(a: &[String]) -> Res<Value> {
    match a {
        [c] if c == "matrix" => matrix9(),
        [c] if c == "bench" => bench9(),
        [c, p] if c == "checkpoint" => checkpoint9(Path::new(p)),
        [c, p] if c == "resume" => resume9(Path::new(p)),
        _ => Err("usage matrix|bench|checkpoint PATH|resume PATH".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn singleton_metadata_is_not_physical() {
        let a = Block {
            id: 0,
            n: 1,
            x: 30,
            p: 7,
            ell: 5,
            u: 4,
            v: 2,
        };
        let b = Block {
            id: 1,
            n: 2,
            x: 20,
            p: 10,
            ell: 5,
            u: 4,
            v: 2,
        };
        assert_eq!(decode(&[join(a, b).unwrap()]), decode(&[a, b]));
        assert!(join(a, Block { v: 3, ..b }).is_none());
        assert!(join(a, Block { p: 11, ..b }).is_none());
    }
    #[test]
    fn fragmented_free_rejoins() -> Res<()> {
        let (b, _) = pair9("fragmented", 64, 8, q9(8, true), 120, true)?;
        assert_eq!(b.b.len(), 1);
        assert_eq!(b.merges, 63);
        Ok(())
    }
    #[test]
    fn actual_interaction_exact() -> Res<()> {
        let (b, _) = pair9("reopen", 64, 32, q9(32, true), 120, true)?;
        assert!(b.splits > 0);
        Ok(())
    }
}
