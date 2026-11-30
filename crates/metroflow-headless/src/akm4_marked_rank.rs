//! AKM4 cycle04 exact marked-rank compression on the certified free branch.
//! Restricted invariant manifold, not an interacting network solver.
use crate::akm3::finite_volume::RANK_PER_M;
use crate::akm3::velocity_transfer::{characteristic, Limits};
use crate::service_feasibility as source;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::Instant,
};
type Res<T> = Result<T, String>;
const Q: i64 = RANK_PER_M as i64;
const H: u64 = 86400;
const SINK: i64 = 100;
const LIM: Limits = Limits {
    tau_s: 1.,
    accel_mps2: 2.,
    brake_mps2: 4.,
};
const ID: &str = "akm4-certified-affine-rank-v0";
fn need(b: bool, s: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn bytes<T: Serialize>(v: &T) -> Res<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
fn read_json(path: &Path) -> Res<Value> {
    // These are prior-cycle evidence files, not interchangeable inputs.
    let expected = match path.file_name().and_then(|s| s.to_str()) {
        Some("C07_matrix.json") => {
            "a511ba481344f6dcaf27ff6f0517344a80ca4ddc386f942c29d44a76399c5fba"
        }
        Some("C07_synthesis.json") => {
            "d96f704edd85696c4412b54c1793eb02a42b1ea67d5ec4b296c5d27c91df201c"
        }
        Some("full.json") => "520c99ddfd76ef02caeeeda9a17bf71fce4c933c0a3b110c1a027463f2088204",
        Some("river_weekday_s17.json") => {
            "d567987906e111bcef07b487413260a6517d808f394095c970e96b8d626d987b"
        }
        Some("coastal_weekend_s41.json") => {
            "194dcacbb7494a62d932caa4f46c0936de7bb32a63fbd8acc16da4b666d8095d"
        }
        _ => return Err("unregistered archived receipt".into()),
    };
    need(
        fs::metadata(path).map_err(|e| e.to_string())?.len() <= 8 << 20,
        "archived receipt size",
    )?;
    let raw = fs::read(path).map_err(|e| e.to_string())?;
    need(hash(&raw) == expected, "archived receipt SHA256 mismatch")?;
    serde_json::from_slice(&raw).map_err(|e| e.to_string())
}
fn read_u(v: &Value) -> Res<u64> {
    v.as_u64().ok_or("missing integer".into())
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    first: u64,
    n: u64,
    x: i64,
    p: i64,
    ell: i64,
    u: f64,
    v0: f64,
}
fn fixture(n: u64) -> Res<Vec<Block>> {
    need(
        (3..=100000).contains(&n),
        "owner count outside fixed experiment",
    )?;
    let counts = [n / 3, n / 3, n - 2 * (n / 3)];
    let lengths = [4, 8, 10];
    let us = [4., 3., 2.];
    let vs = [2., 1., 0.];
    let mut out: Vec<Block> = vec![];
    for j in 0..3 {
        let (first, x) = if let Some(b) = out.last() {
            (
                b.first + b.n,
                b.x - (b.n - 1) as i64 * b.p - b.ell - 4 * us[j] as i64 - 1,
            )
        } else {
            (0, 0)
        };
        out.push(Block {
            first,
            n: counts[j],
            x,
            p: lengths[j] + 4 * us[j] as i64 + 1,
            ell: lengths[j],
            u: us[j],
            v0: vs[j],
        });
    }
    certify(&out)?;
    Ok(out)
}
fn certify(b: &[Block]) -> Res<()> {
    need(!b.is_empty() && b.len() <= 100000, "block shape")?;
    let mut n = 0;
    for (i, x) in b.iter().enumerate() {
        need(
            x.first == n
                && x.n > 0
                && x.n <= 100000
                && x.x.abs_diff(0) <= 10_000_000
                && x.ell > 0
                && x.ell <= 100
                && x.p > 0
                && x.p <= 1000
                && x.u.is_finite()
                && x.u > 0.
                && x.u <= 4.
                && x.v0.is_finite()
                && x.v0 >= 0.
                && x.v0 <= x.u,
            "invalid immutable block mark",
        )?;
        need((x.p - x.ell) as f64 >= 4. * x.u, "in-block gap certificate")?;
        if i > 0 {
            let a = &b[i - 1];
            let rear = a.x - (a.n - 1) as i64 * a.p - a.ell;
            need(
                (rear - x.x) as f64 >= 4. * x.u && a.u >= x.u && a.v0 >= x.v0,
                "cross-block free certificate",
            )?;
        }
        n += x.n;
        need(n <= 100000, "source cap")?;
    }
    Ok(())
}
fn disp(b: &Block, t: f64) -> Res<f64> {
    Ok(characteristic(LIM, b.v0, b.u, t)?.distance_m)
}
// Exact floor(Q*d), treating the positive finite binary64 displacement as a real.
fn rank_dyadic(d: f64) -> Res<i64> {
    need(
        d.is_finite() && (0.0..=1_000_000_000.).contains(&d),
        "displacement range",
    )?;
    let bits = d.to_bits();
    let e = ((bits >> 52) & 2047) as i32;
    let s = (bits & ((1u64 << 52) - 1)) | if e == 0 { 0 } else { 1u64 << 52 };
    let shift = if e == 0 { -1074 } else { e - 1023 - 52 };
    let k = s as u128 * Q as u128;
    let r = if shift >= 0 {
        k.checked_shl(shift as u32).ok_or("rank overflow")?
    } else {
        k.checked_shr((-shift) as u32).unwrap_or(0)
    };
    i64::try_from(r).map_err(|_| "rank overflow".into())
}
fn block_rank(n: u64, z: i64, k: i64, p: i64) -> (u64, u64) {
    let f = if z < k {
        0
    } else {
        (1 + (z - k) / p).min(n as i64) as u64
    };
    let r = f * k as u64
        + if f < n {
            (z - f as i64 * p).clamp(0, k) as u64
        } else {
            0
        };
    (f, r)
}
fn owner_rank(q: i64, x: i64, b: i64, k: i64) -> u64 {
    (q - Q * (b - x)).clamp(0, k) as u64
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Obs {
    full_a: u64,
    a: u64,
    full_b: u64,
    b: u64,
}
impl Obs {
    fn zero() -> Self {
        Self {
            full_a: 0,
            a: 0,
            full_b: 0,
            b: 0,
        }
    }
}
fn block_obs(b: &Block, q: i64) -> Obs {
    let k = b.ell * Q;
    let p = b.p * Q;
    let (full_a, a) = block_rank(b.n, q + Q * b.x, k, p);
    let (full_b, bb) = block_rank(b.n, q - Q * (SINK - b.x), k, p);
    Obs {
        full_a,
        a,
        full_b,
        b: bb,
    }
}
#[derive(Clone, Copy)]
struct Owner {
    block: usize,
    id: u64,
    x: i64,
    k: i64,
}
fn dense(bs: &[Block]) -> Vec<Owner> {
    bs.iter()
        .enumerate()
        .flat_map(|(j, b)| {
            (0..b.n).map(move |i| Owner {
                block: j,
                id: b.first + i,
                x: b.x - i as i64 * b.p,
                k: b.ell * Q,
            })
        })
        .collect()
}
fn dense_obs(bs: &[Block], os: &[Owner], q: &[i64]) -> Vec<Obs> {
    let mut r = vec![Obs::zero(); bs.len()];
    for o in os {
        let a = owner_rank(q[o.block], o.x, 0, o.k);
        let b = owner_rank(q[o.block], o.x, SINK, o.k);
        let x = &mut r[o.block];
        x.a += a;
        x.b += b;
        x.full_a += u64::from(a == o.k as u64);
        x.full_b += u64::from(b == o.k as u64);
    }
    r
}
fn compact_obs(bs: &[Block], q: &[i64]) -> Vec<Obs> {
    bs.iter().zip(q).map(|(b, &q)| block_obs(b, q)).collect()
}
fn disps(bs: &[Block], t: f64) -> Res<Vec<i64>> {
    bs.iter().map(|b| rank_dyadic(disp(b, t)?)).collect()
}
fn total(bs: &[Block]) -> u64 {
    bs.iter().map(|b| b.n * b.ell as u64 * Q as u64).sum()
}
fn snapshot(bs: &[Block], t: f64) -> Res<Vec<Obs>> {
    Ok(compact_obs(bs, &disps(bs, t)?))
}
fn verify_obs(bs: &[Block], r: &[Obs]) -> Res<()> {
    let mut a = 0;
    let mut b = 0;
    for (x, o) in bs.iter().zip(r) {
        need(
            o.b <= o.a
                && o.a <= x.n * x.ell as u64 * Q as u64
                && o.full_b <= o.full_a
                && o.full_a <= x.n,
            "rank partition",
        )?;
        a += o.a;
        b += o.b;
    }
    need(
        a <= total(bs) && a - b <= SINK as u64 * Q as u64,
        "capacity or source",
    )?;
    Ok(())
}
fn owner_query(bs: &[Block], id: u64, t: f64) -> Res<Value> {
    let j = bs.partition_point(|b| b.first + b.n <= id);
    let b = bs.get(j).ok_or("unknown owner")?;
    need(id >= b.first, "owner interval")?;
    let x = b.x - (id - b.first) as i64 * b.p;
    let q = rank_dyadic(disp(b, t)?)?;
    let a = owner_rank(q, x, 0, b.ell * Q);
    let bb = owner_rank(q, x, SINK, b.ell * Q);
    Ok(
        json!({"owner":id,"block":j,"initial_front_m":x,"length_m":b.ell,"entry_rank":a,"exit_rank":bb,"complete":bb==b.ell as u64*Q as u64}),
    )
}
fn observations(bs: &[Block], os: Option<&[Owner]>, h: u64) -> Res<Vec<Vec<Obs>>> {
    let mut out = Vec::with_capacity(257);
    for j in 0..=256 {
        let t = h as f64 * j as f64 / 256.;
        let q = disps(bs, t)?;
        let r = match os {
            Some(o) => dense_obs(bs, o, &q),
            None => compact_obs(bs, &q),
        };
        verify_obs(bs, &r)?;
        out.push(r);
    }
    Ok(out)
}
fn root(b: &Block, d: f64, h: f64) -> Res<Option<(f64, f64)>> {
    need(d > 0. && h > 0. && h <= H as f64, "root domain")?;
    if disp(b, h)? < d {
        return Ok(None);
    }
    let (mut lo, mut hi) = (0., h);
    while hi - lo > 1e-8 {
        let mid = (lo + hi) / 2.;
        if mid == lo || mid == hi {
            break;
        }
        if disp(b, mid)? >= d {
            hi = mid
        } else {
            lo = mid
        }
    }
    need(
        disp(b, lo)? <= d && disp(b, hi)? >= d && hi - lo <= 1e-8,
        "computed root bracket",
    )?;
    Ok(Some((lo, hi)))
}
fn p95(a: &mut [f64]) -> Option<f64> {
    if a.is_empty() {
        None
    } else {
        a.sort_by(f64::total_cmp);
        Some(a[(95 * a.len()).div_ceil(100) - 1])
    }
}
fn event_metrics(a: &[Option<f64>], b: &[Option<f64>], h: f64) -> Value {
    let mut times: Vec<_> = a.iter().chain(b).flatten().copied().collect();
    times.push(h);
    times.sort_by(f64::total_cmp);
    let mut sup = 0;
    let mut diff = vec![];
    let mut refs = vec![];
    let mut unmatched = 0;
    for t in times {
        let count = |v: &[Option<f64>]| v.iter().filter(|x| x.is_some_and(|s| s <= t)).count();
        sup = sup.max(count(a).abs_diff(count(b)));
    }
    for (&x, &y) in a.iter().zip(b) {
        match (x, y) {
            (Some(x), Some(y)) => {
                diff.push((x - y).abs());
                refs.push(y)
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
    }
    let p = p95(&mut diff);
    let lim = p95(&mut refs).map(|r| (r * 0.01).max(1.));
    let mut x: Vec<_> = a.iter().map(|x| x.unwrap_or(h)).collect();
    let mut y: Vec<_> = b.iter().map(|x| x.unwrap_or(h)).collect();
    x.sort_by(f64::total_cmp);
    y.sort_by(f64::total_cmp);
    let w = x.iter().zip(&y).map(|(a, b)| (a - b).abs()).sum::<f64>() / a.len() as f64;
    json!({"cdf_sup":sup as f64/a.len() as f64,"cdf_pass":sup as f64/a.len() as f64<=0.001,"matched":diff.len(),"unmatched_completion":unmatched,"p95_abs_s":p,"p95_limit_s":lim,"p95_pass":p.zip(lim).map(|(a,b)|a<=b),"capped_w1_s":w})
}
fn sum_boundary(x: &[Obs]) -> [u64; 2] {
    [x.iter().map(|r| r.a).sum(), x.iter().map(|r| r.b).sum()]
}
fn refinement() -> Res<Value> {
    let bs = fixture(64)?;
    let os = dense(&bs);
    let horizon = 1200.;
    let mut refs = Vec::new();
    let mut width = 0.0f64;
    for o in &os {
        let d = (SINK + bs[o.block].ell - o.x) as f64;
        let r = root(&bs[o.block], d, horizon)?;
        width = width.max(r.map_or(0., |(a, b)| b - a));
        refs.push(r.map(|r| r.1));
    }
    let refcur: Vec<_> = (0..=19200)
        .map(|t| snapshot(&bs, t as f64 / 16.).map(|r| sum_boundary(&r)))
        .collect::<Res<_>>()?;
    let mut rows = vec![];
    for den in [4u64, 8, 16] {
        let dt = 1. / den as f64;
        let stride = 16 / den;
        let mut x = vec![0.; bs.len()];
        let mut v: Vec<_> = bs.iter().map(|b| b.v0).collect();
        let mut right = vec![None; os.len()];
        let mut interp = right.clone();
        let mut stair_err = [0u64; 2];
        let mut lin_err = [0u64; 2];
        let mut dx = 0.0f64;
        for t in 0..1200 * den {
            let old = x.clone();
            for (j, b) in bs.iter().enumerate() {
                x[j] += dt * v[j];
                v[j] += dt * (b.u - v[j]).clamp(-4., 2.);
                dx = dx.max((x[j] - disp(b, (t + 1) as f64 * dt)?).abs());
            }
            for o in &os {
                let d = (SINK + bs[o.block].ell - o.x) as f64;
                let j = o.block;
                if right[o.id as usize].is_none() && x[j] >= d {
                    need(x[j] > old[j] && d >= old[j], "Euler event bracket")?;
                    right[o.id as usize] = Some((t + 1) as f64 * dt);
                    interp[o.id as usize] =
                        Some(t as f64 * dt + dt * (d - old[j]) / (x[j] - old[j]));
                }
            }
            for k in 1..=stride {
                let alpha = k as f64 / stride as f64;
                let q_stair: Vec<_> = (if k == stride { &x } else { &old })
                    .iter()
                    .map(|&d| rank_dyadic(d))
                    .collect::<Res<_>>()?;
                let q_lin: Vec<_> = old
                    .iter()
                    .zip(&x)
                    .map(|(a, b)| rank_dyadic(a + alpha * (b - a)))
                    .collect::<Res<_>>()?;
                let a = sum_boundary(&compact_obs(&bs, &q_stair));
                let b = sum_boundary(&compact_obs(&bs, &q_lin));
                let r = refcur[(t * stride + k) as usize];
                for j in 0..2 {
                    stair_err[j] = stair_err[j].max(a[j].abs_diff(r[j]));
                    lin_err[j] = lin_err[j].max(b[j].abs_diff(r[j]));
                }
            }
        }
        let norm = |e: [u64; 2]| e.map(|v| v as f64 / total(&bs) as f64);
        let s = norm(stair_err);
        let l = norm(lin_err);
        rows.push(json!({"den":den,"dt_s":dt,"max_block_displacement_error_m":dx,
 "right_endpoint":event_metrics(&right,&refs,horizon),"linear_event":event_metrics(&interp,&refs,horizon),
 "sampled_stair_rank_flux_sup":s,"sampled_linear_rank_flux_sup":l,"sampled_stair_rank_gate":s.iter().all(|x|*x<=0.001),"sampled_linear_rank_gate":l.iter().all(|x|*x<=0.001),
 "right_arrivals":right,"linear_arrivals":interp}));
    }
    Ok(
        json!({"scope":"same certified free generator, analytic characteristic numerical root vs Euler; flux sup sampled on 1/16s grid only","source":64,"horizon_s":1200,"root_width_max_s":width,"analytic_root_upper_s":refs,"comparisons":rows}),
    )
}
fn matrix() -> Res<Value> {
    let mut arms = vec![];
    for n in [1000, 10000, 100000] {
        let bs = fixture(n)?;
        let os = dense(&bs);
        let a = observations(&bs, Some(&os), H)?;
        let b = observations(&bs, None, H)?;
        need(a == b, "compact/dense rank mismatch")?;
        let mut queries = 0;
        let mut witnesses = vec![];
        // Full owner scan at three fixed times, exact owner/interval identity.
        for t in [0., 43200., 86400.] {
            let q = disps(&bs, t)?;
            for o in &os {
                let j = bs.partition_point(|b| b.first + b.n <= o.id);
                let x = &bs[j];
                need(
                    j == o.block && x.x - (o.id - x.first) as i64 * x.p == o.x && x.ell * Q == o.k,
                    "owner decode",
                )?;
                let aa = owner_rank(q[j], x.x - (o.id - x.first) as i64 * x.p, 0, x.ell * Q);
                let bb = owner_rank(q[j], x.x - (o.id - x.first) as i64 * x.p, SINK, x.ell * Q);
                need(
                    aa == owner_rank(q[o.block], o.x, 0, o.k)
                        && bb == owner_rank(q[o.block], o.x, SINK, o.k),
                    "owner rank decode",
                )?;
                queries += 1;
            }
            for o in [os.first().unwrap(), &os[os.len() / 2], os.last().unwrap()] {
                witnesses.push(owner_query(&bs, o.id, t)?);
            }
        }
        let last = b.last().unwrap();
        let complete = last.iter().map(|r| r.full_b).sum::<u64>();
        let totals = sum_boundary(last);
        arms.push(json!({"n":n,"blocks":bs,"source_rank":total(&bs),"query_times":257,"owner_queries_checked":queries,"dense_owner_visits":n*257,"compact_block_visits":bs.len()*257,"dense_state_bytes":os.capacity()*std::mem::size_of::<Owner>(),"block_state_bytes":bs.capacity()*std::mem::size_of::<Block>(),"completed":complete,"censored":n-complete,"entry_rank":totals[0],"exit_rank":totals[1],"live_rank":totals[0]-totals[1],"equal_observation_sha256":hash(&bytes(&b)?),"samples":b,"owner_witnesses":witnesses}));
    }
    Ok(
        json!({"schema":"akm4_marked_rank_matrix_v0","model_identity":ID,"status":"RESTRICTED_EXACT_FREE_BRANCH","release_accepted":false,"original_v03":"BLOCKED_UNCHANGED","scale":arms,"refinement":refinement()?}),
    )
}
fn bench() -> Res<Value> {
    let mut arms = vec![];
    for n in [1000, 10000, 100000] {
        let mut rows = vec![];
        for rep in 0..3 {
            let t = Instant::now();
            let bs = fixture(n)?;
            let block_prepare = t.elapsed().as_secs_f64();
            let t = Instant::now();
            let os = dense(&bs);
            let dense_prepare = t.elapsed().as_secs_f64();
            let mut ts = [0.; 2];
            let mut out: [Option<Vec<Vec<Obs>>>; 2] = [None, None];
            for j in if rep % 2 == 0 { [0, 1] } else { [1, 0] } {
                let t = Instant::now();
                out[j] = Some(observations(&bs, if j == 0 { Some(&os) } else { None }, H)?);
                ts[j] = t.elapsed().as_secs_f64();
            }
            need(out[0] == out[1], "benchmark physical mismatch")?;
            rows.push(json!({"rep":rep+1,"dense_prepare_s":dense_prepare,"block_prepare_s":block_prepare,"dense_s":ts[0],"block_s":ts[1],"physical_sha256":hash(&bytes(out[0].as_ref().unwrap())?)}));
        }
        arms.push(json!({"n":n,"pairs":rows}));
    }
    Ok(
        json!({"scope":"same generator/cached characteristics and 257 aggregate observations; preparation separate; excludes full owner export, I/O and city traffic","arms":arms}),
    )
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    n: u64,
    t: u64,
    blocks: Vec<Block>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: String,
    sha256: String,
    saved: Saved,
}
fn save(n: u64, t: u64, p: &Path) -> Res<Value> {
    need(t <= H, "checkpoint time")?;
    let saved = Saved {
        n,
        t,
        blocks: fixture(n)?,
    };
    let sha = hash(&bytes(&saved)?);
    let cp = Checkpoint {
        schema: "akm4_marked_rank_checkpoint_v0".into(),
        sha256: sha,
        saved,
    };
    let raw = bytes(&cp)?;
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(&raw)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(json!({"n":n,"time_s":t,"bytes":raw.len(),"sha256":hash(&raw)}))
}
fn read_cp(p: &Path) -> Res<Saved> {
    need(
        fs::metadata(p).map_err(|e| e.to_string())?.len() <= 65536,
        "checkpoint cap",
    )?;
    let raw = fs::read(p).map_err(|e| e.to_string())?;
    let c: Checkpoint = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    need(
        c.schema == "akm4_marked_rank_checkpoint_v0"
            && c.sha256 == hash(&bytes(&c.saved)?)
            && c.saved.t <= H
            && c.saved.blocks == fixture(c.saved.n)?,
        "checkpoint identity",
    )?;
    certify(&c.saved.blocks)?;
    Ok(c.saved)
}
fn snapshot_receipt(n: u64, t: u64) -> Res<Value> {
    need(t <= H, "snapshot horizon")?;
    let b = fixture(n)?;
    let r = snapshot(&b, t as f64)?;
    verify_obs(&b, &r)?;
    Ok(
        json!({"model_identity":ID,"n":n,"time_s":t,"per_block":r,"source_rank":total(&b),"owner_last":owner_query(&b,n-1,t as f64)?}),
    )
}
fn od(v: &Value) -> Res<(&str, &str)> {
    Ok((
        v[0].as_str().ok_or("OD origin")?,
        v[1].as_str().ok_or("OD destination")?,
    ))
}
fn census(root: &Path) -> Res<Value> {
    let mut rows = vec![];
    let mut pooled = BTreeMap::<String, u64>::new();
    let k06 = read_json(&root.join("artifacts/akm3_k06_timetable_20261129/C07_matrix.json"))?;
    let k15 =
        read_json(&root.join("artifacts/akm3_k15_terminal_synthesis_20261130/C07_synthesis.json"))?;
    for case in [
        "valley_weekday_s7",
        "river_weekday_s17",
        "coastal_weekend_s41",
    ] {
        let raw = fs::read(root.join(format!(
            "artifacts/akm3_k11_original_preflight_20261130/manifests/{case}.dt10.json"
        )))
        .map_err(|e| e.to_string())?;
        let s = source::read_registered_source(&raw)?;
        let alt = source::alternative_certificate(&s)?;
        let prior = if case.starts_with("valley") {
            read_json(&root.join("artifacts/akm3_k12_valley_full_day_20261130/runs/full.json"))?
        } else {
            read_json(&root.join(format!(
                "artifacts/akm3_k13_heldout_cities_20261130/plans/{case}.json"
            )))?
        };
        let reg = if case.starts_with("valley") {
            &k06["arms"][1]["receipt"]["registry"]
        } else {
            &prior["plan"]["heldout_registry"]
        };
        let old = &prior["plan"]["census"];
        let admitted: BTreeSet<_> = reg["groups"]
            .as_array()
            .ok_or("registry groups")?
            .iter()
            .map(|g| od(&g["od"]))
            .collect::<Res<_>>()?;
        let considered: BTreeMap<_, _> = alt
            .considered_groups
            .iter()
            .map(|g| ((g.od.0.as_str(), g.od.1.as_str()), g.decision.as_str()))
            .collect();
        let selected: BTreeSet<_> = alt
            .selected_groups
            .iter()
            .map(|g| (g.od.0.as_str(), g.od.1.as_str()))
            .collect();
        need(
            admitted.is_subset(&selected),
            "archived registry not subset of recomputed selected",
        )?;
        let mut bus = BTreeMap::<String, (u64, u64)>::new();
        let mut qtotal = 0u64;
        let mut qintra = 0u64;
        for o in &s.cohorts {
            let q = o.mass_q.checked_mul(2).ok_or("two legs overflow")?;
            qtotal += q;
            if o.intrazonal {
                qintra += q;
            }
            let key = (o.origin.as_str(), o.destination.as_str());
            let reason = if o.intrazonal {
                "INTRAZONAL_NO_BUS_RULE"
            } else if admitted.contains(&key) {
                "ADMITTED_EXISTING_REGISTRY"
            } else if o.origin == o.destination {
                "SAME_OD_NOT_INTERZONAL"
            } else if let Some(&r) = considered.get(&key) {
                if r == "ADMITTED" {
                    "SELECTED_NOT_IN_FINAL_REGISTRY"
                } else {
                    r
                }
            } else {
                "NOT_CONSIDERED_AFTER_SELECTION_CAP"
            };
            let e = bus.entry(reason.into()).or_default();
            e.0 += q;
            e.1 += 1;
        }
        need(
            bus.values().map(|x| x.0).sum::<u64>() == qtotal,
            "bus partition",
        )?;
        let support = bus.get("ADMITTED_EXISTING_REGISTRY").map_or(0, |x| x.0);
        need(
            qtotal == read_u(&old["source_bus_q"])?
                && support == read_u(&old["bus_supported_q"])?
                && qtotal - support == read_u(&old["bus_unassessed_q"])?,
            "bus archive parity",
        )?;
        need(qtotal % 5 == 0 && qintra % 5 == 0, "mode lattice")?;
        let car_total = qtotal * 12 / 5;
        let car_intra = qintra * 12 / 5;
        let noncar_total = qtotal * 3 / 5;
        let noncar_intra = qintra * 3 / 5;
        let car_support = read_u(&old["car_supported_q"])?;
        let car_noroute = read_u(&old["car_no_route_q"])?;
        need(
            car_total == read_u(&old["source_car_q"])?
                && car_intra == read_u(&old["car_intrazonal_q"])?
                && car_total == car_intra + car_noroute + car_support
                && noncar_total == read_u(&old["noncar_unassessed_q"])?,
            "car/noncar archive partition",
        )?;
        let terminal = k15["cases"]
            .as_array()
            .ok_or("terminal cases")?
            .iter()
            .find(|x| x["case"] == case)
            .ok_or("terminal case")?;
        for (mode, src, sup) in [
            ("bus", qtotal, support),
            ("car", car_total, car_support),
            ("noncar", noncar_total, 0),
        ] {
            need(
                read_u(&terminal["modes"][mode]["source_q"])? == src
                    && read_u(&terminal["modes"][mode]["supported_q"])? == sup,
                "terminal source/support parity",
            )?;
        }
        let reason: Vec<_> = bus
            .iter()
            .map(|(k, (q, c))| {
                *pooled.entry(format!("bus:{k}")).or_default() += *q;
                json!({"reason":k,"q":q,"person_leg_equiv":*q as f64/source::Q as f64,"cohorts":c})
            })
            .collect();
        for (key, q) in [
            ("car:INTRAZONAL_NO_RULE", car_intra),
            ("car:NO_ROUTE_PRIOR_K11_K13", car_noroute),
            ("car:SUPPORTED_PRIOR", car_support),
            ("noncar:INTRAZONAL_NO_RULE", noncar_intra),
            ("noncar:INTERZONAL_NO_RULE", noncar_total - noncar_intra),
        ] {
            *pooled.entry(key.into()).or_default() += q;
        }
        rows.push(json!({"case":case,"manifest_sha256":hash(&raw),"source_cohorts":s.cohorts.len(),"calendar_legs":s.calendar_legs,"source_bus_q":qtotal,"bus_supported_q":support,"bus_causes":reason,"g06_considered_groups":considered.len(),"g06_positive_interzonal_groups":alt.positive_interzonal_groups,"g06_selected":selected.len(),"final_registry_groups":admitted.len(),
 "car":{"source_q":car_total,"intrazonal_q":car_intra,"no_route_prior_q":car_noroute,"supported_prior_q":car_support},"noncar":{"source_q":noncar_total,"intrazonal_q":noncar_intra,"interzonal_q":noncar_total-noncar_intra},"cargo":{"source_g":s.cargo_millikg,"supported_prior_g":old["cargo_supported_g"],"unsupported_prior_g":old["cargo_unassessed_g"]}}));
    }
    let causes: Vec<_> = pooled
        .iter()
        .map(|(k, q)| json!({"cause":k,"q":q,"person_leg_equiv":*q as f64/source::Q as f64}))
        .collect();
    Ok(
        json!({"schema":"akm4_source_support_cause_v0","scope":"reparse all registered sources, recompute actual G06 considered groups, classify against immutable final K06/K13 registry; car legal no-route and cargo prior receipts, not new service","source_q_per_person_leg":source::Q,"cases":rows,"pooled":causes,"total_q":pooled.values().sum::<u64>(),"new_service_support_q":0,"release_accepted":false}),
    )
}
fn x_witness(root: &Path) -> Res<Value> {
    let p = root.join("crates/metroflow-rust/src/v1_road.rs");
    let raw = fs::read(&p).map_err(|e| e.to_string())?;
    need(
        hash(&raw) == "678a3650786d179c2f0dc82b836a7f813036cb7e8df58c6c921401dcac32a838",
        "original consumer changed",
    )?;
    let x = f64::from_bits(1);
    let f = 0.5;
    let individual = x * f + x * f;
    let merged = (x + x) * f;
    need(
        individual.to_bits() == 0 && merged.to_bits() == 1,
        "binary64 witness",
    )?;
    let mut normal = None;
    'outer: for a in [0.1f64, 0.2, 0.3, 0.7, 1., 2., 3.] {
        for b in [0.1f64, 0.2, 0.3, 0.7, 1., 2., 3.] {
            for f in [0.1f64, 0.3, 0.7, 0.9] {
                let i = a * f + b * f;
                let m = (a + b) * f;
                if i.to_bits() != m.to_bits() {
                    normal = Some(
                        json!({"a":a,"b":b,"factor":f,"individual":i,"merged":m,"individual_bits":i.to_bits(),"merged_bits":m.to_bits()}),
                    );
                    break 'outer;
                }
            }
        }
    }
    Ok(
        json!({"scope":"actual original source pinned; arithmetic witness of per-row rounded service, not original frontier run","source_sha256":hash(&raw),"consumer":"served_parts then zero filtering; check_state_codec counts each logical part","subnormal":{"individual_bits":individual.to_bits(),"merged_bits":merged.to_bits()},"normal_witness":normal,"old_rows":79793302,"rejected_rows":95601045,"unchanged_limit":94448066,"minimum_reduction":1152979,"actual_frontier_advance":false}),
    )
}
fn pu(s: &str) -> Res<u64> {
    s.parse().map_err(|_| "invalid integer".into())
}
pub fn command(args: &[String]) -> Res<Value> {
    match args{
 [c] if c=="matrix"=>matrix(),
 [c] if c=="bench"=>bench(),
 [c] if c=="refinement"=>refinement(),
 [c,p] if c=="census"=>census(Path::new(p)),
 [c,p] if c=="x-witness"=>x_witness(Path::new(p)),
 [c,n,t] if c=="snapshot"=>snapshot_receipt(pu(n)?,pu(t)?),
 [c,n,t,p] if c=="checkpoint"=>save(pu(n)?,pu(t)?,Path::new(p)),
 [c,p,t] if c=="resume"=>{let s=read_cp(Path::new(p))?;let t=pu(t)?;need(t>=s.t,"resume before saved time")?;snapshot_receipt(s.n,t)},
 _=>Err("usage matrix|bench|refinement|census ROOT|x-witness ROOT|snapshot N T|checkpoint N T PATH|resume PATH T".into())
 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_boundary_prefix() {
        assert_eq!(block_rank(5, 23, 4, 10), (2, 11));
        assert_eq!(block_rank(5, 24, 4, 10), (3, 12));
        assert_eq!(block_rank(5, 25, 4, 10), (3, 12));
        assert_eq!(block_rank(5, 3, 4, 10), (0, 3));
    }
    #[test]
    fn rejects_nonfree_blocks() {
        let mut b = fixture(64).unwrap();
        b[1].u = 4.;
        b[1].v0 = 3.;
        assert!(certify(&b).is_err());
        let mut b = fixture(64).unwrap();
        b[1].x += 100;
        assert!(certify(&b).is_err());
    }
    #[test]
    fn rank_exact_and_dense() {
        assert_eq!(rank_dyadic(0.125).unwrap(), 240);
        assert_eq!(rank_dyadic(f64::from_bits(1)).unwrap(), 0);
        let b = fixture(1000).unwrap();
        let os = dense(&b);
        assert_eq!(
            observations(&b, Some(&os), H).unwrap(),
            observations(&b, None, H).unwrap()
        );
    }
    #[test]
    fn event_root_bracket() {
        let b = fixture(64).unwrap();
        let r = root(&b[0], 104., 1200.).unwrap().unwrap();
        assert!(r.1 - r.0 <= 1e-8);
        assert!(disp(&b[0], r.0).unwrap() <= 104. && disp(&b[0], r.1).unwrap() >= 104.);
        assert!(root(&b[0], 1000000., 1200.).unwrap().is_none());
    }
    #[test]
    fn source_partition_and_refinement() {
        let b = fixture(100000).unwrap();
        let r = snapshot(&b, H as f64).unwrap();
        verify_obs(&b, &r).unwrap();
        assert!(r.iter().map(|r| r.full_b).sum::<u64>() < 100000);
        let v = refinement().unwrap();
        assert_eq!(v["comparisons"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn archived_receipt_bytes_must_be_pinned() {
        let p = std::env::temp_dir()
            .join(format!("metroflow-cycle04-tampered-{}", std::process::id()))
            .join("C07_synthesis.json");
        std::fs::create_dir(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"{}").unwrap();
        let result = read_json(&p);
        std::fs::remove_file(&p).unwrap();
        std::fs::remove_dir(p.parent().unwrap()).unwrap();
        assert!(result.is_err(), "unregistered archived bytes accepted");
    }
}
