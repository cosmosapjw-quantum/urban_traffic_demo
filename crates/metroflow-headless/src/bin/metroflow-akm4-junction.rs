//! AKM4 cycle02 ordered hybrid junction. Conservative reference, not a production closure.
use metroflow_headless::akm3::velocity_transfer::{characteristic, Limits};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

type Res<T> = Result<T, String>;
const H: u64 = 600;
const J: f64 = 10.;
const SINK: [f64; 2] = [40., 60.];
const LEN: [f64; 4] = [5., 8., 4., 6.];
const U: [f64; 4] = [4., 3., 4., 3.];
const LIM: Limits = Limits {
    tau_s: 1.,
    accel_mps2: 2.,
    brake_mps2: 4.,
};
const ID: &str = "akm4-reserved-junction-v0";
const CASES: [Case; 6] = [
    Case::Merge,
    Case::Diverge,
    Case::Mixed,
    Case::Reopening,
    Case::Blocked,
    Case::Closed,
];

fn need(ok: bool, msg: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Case {
    Merge,
    Diverge,
    Mixed,
    Reopening,
    Blocked,
    Closed,
}
impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Diverge => "diverge",
            Self::Mixed => "mixed",
            Self::Reopening => "reopening",
            Self::Blocked => "blocked",
            Self::Closed => "closed",
        }
    }
    fn parse(s: &str) -> Res<Self> {
        CASES
            .into_iter()
            .find(|c| c.name() == s)
            .ok_or("unknown case".into())
    }
    fn allows(self, lane: usize, out: usize, tick: u64, den: u64) -> bool {
        match self {
            Self::Closed => false,
            Self::Blocked => out != 0,
            Self::Reopening => {
                !(lane == 1 && tick < 8 * den || out == 0 && tick >= 12 * den && tick < 35 * den)
            }
            _ => true,
        }
    }
    fn lanes(self) -> usize {
        if self == Self::Diverge {
            1
        } else {
            2
        }
    }
    fn route(self, lane: usize, k: usize) -> usize {
        if self == Self::Merge {
            0
        } else {
            (lane + k) % 2
        }
    }
    fn eventual_open(self) -> Option<u64> {
        match self {
            Self::Closed | Self::Blocked => None,
            Self::Reopening => Some(35),
            _ => Some(0),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    tick: u64,
    x: f64,
    v: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Owner {
    id: usize,
    lane: usize,
    out: usize,
    length: f64,
    u: f64,
    x: f64,
    v: f64,
    grant: Option<Grant>,
    front: Option<u64>,
    clear: Option<u64>,
    done: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    case: Case,
    den: u64,
    tick: u64,
    rr: usize,
    owners: Vec<Owner>,
    min_cone_m: f64,
    max_grant_x_error_m: f64,
    max_grant_v_error_mps: f64,
    peak_live: usize,
    peak_outgoing: usize,
    active_closed_owner_ticks: u64,
    fifo_blocked_lane_ticks: u64,
}
impl State {
    fn new(case: Case, den: u64) -> Res<Self> {
        need([4, 8, 16].contains(&den), "unsupported dt")?;
        let mut owners = Vec::new();
        for lane in 0..case.lanes() {
            let mut x = 0.;
            for k in 0..4 {
                owners.push(Owner {
                    id: owners.len(),
                    lane,
                    out: case.route(lane, k),
                    length: LEN[k],
                    u: U[k],
                    x,
                    v: 0.,
                    grant: None,
                    front: None,
                    clear: None,
                    done: None,
                });
                x -= LEN[k];
            }
        }
        let s = Self {
            case,
            den,
            tick: 0,
            rr: 0,
            owners,
            min_cone_m: 0.,
            max_grant_x_error_m: 0.,
            max_grant_v_error_mps: 0.,
            peak_live: 0,
            peak_outgoing: 0,
            active_closed_owner_ticks: 0,
            fifo_blocked_lane_ticks: 0,
        };
        s.validate()?;
        Ok(s)
    }
    fn locks(&self) -> Res<(Option<usize>, [Option<usize>; 2])> {
        let mut token = None;
        let mut out = [None; 2];
        for o in &self.owners {
            if o.grant.is_some() && o.done.is_none() {
                need(o.out < 2 && out[o.out].is_none(), "double output lock")?;
                out[o.out] = Some(o.id);
                if o.clear.is_none() {
                    need(token.is_none(), "double conflict lock")?;
                    token = Some(o.id);
                }
            }
        }
        Ok((token, out))
    }
    fn gap(&self, i: usize) -> f64 {
        let o = &self.owners[i];
        // Ghost is retained for all ungranted owners, even when predecessor is departing.
        let ghost = -o.x;
        if i > 0 && self.owners[i - 1].lane == o.lane {
            ghost.min(self.owners[i - 1].x - self.owners[i - 1].length - o.x)
        } else {
            ghost
        }
    }
    fn validate(&self) -> Res<f64> {
        need(
            [4, 8, 16].contains(&self.den) && self.tick <= H * self.den && self.rr < 2,
            "invalid clock",
        )?;
        need(self.owners.len() == 4 * self.case.lanes(), "wrong source")?;
        need(
            [
                self.min_cone_m,
                self.max_grant_x_error_m,
                self.max_grant_v_error_mps,
            ]
            .iter()
            .all(|x| x.is_finite()),
            "nonfinite diagnostic",
        )?;
        let mut min = 0.0f64;
        for (i, o) in self.owners.iter().enumerate() {
            let k = i % 4;
            let lane = i / 4;
            need(
                o.id == i
                    && o.lane == lane
                    && o.out == self.case.route(lane, k)
                    && o.length == LEN[k]
                    && o.u == U[k],
                "immutable owner mark changed",
            )?;
            need(
                o.x.is_finite() && o.v.is_finite() && o.v >= -1e-12 && o.v <= o.u + 1e-12,
                "invalid motion",
            )?;
            if let Some(g) = &o.grant {
                need(
                    g.tick <= self.tick
                        && g.x.is_finite()
                        && g.v.is_finite()
                        && g.x <= 1e-10
                        && g.v >= 0.
                        && g.v <= o.u
                        && self.case.allows(o.lane, o.out, g.tick, self.den),
                    "invalid grant",
                )?;
                if k > 0 {
                    let p = &self.owners[i - 1];
                    need(
                        p.clear.is_some_and(|t| t <= g.tick),
                        "FIFO grant before preceding conflict release",
                    )?;
                }
                need(
                    o.front.is_some() == (o.x > 0.)
                        && o.clear.is_some() == (o.x - o.length >= J)
                        && o.done.is_some() == (o.x - o.length >= SINK[o.out]),
                    "event/position mismatch",
                )?;
                if let Some(f) = o.front {
                    need(f > g.tick && f <= self.tick, "front chronology")?;
                }
                if let Some(c) = o.clear {
                    need(
                        o.front.is_some_and(|f| f <= c) && c <= self.tick,
                        "clear chronology",
                    )?;
                }
                if let Some(d) = o.done {
                    need(
                        o.clear.is_some_and(|c| c <= d) && d <= self.tick,
                        "sink chronology",
                    )?;
                }
            } else {
                need(
                    o.front.is_none() && o.clear.is_none() && o.done.is_none(),
                    "ungranted event",
                )?;
                let cone = self.gap(i) - 2. * o.v;
                min = min.min(cone);
                need(cone >= -1e-10, "waiting cone violation")?;
            }
        }
        self.locks()?;
        Ok(min)
    }
    fn head(&self, lane: usize) -> Option<usize> {
        self.owners
            .iter()
            .position(|o| o.lane == lane && o.grant.is_none())
    }
    fn step(&mut self, observe: bool) -> Res<u64> {
        need(self.tick < H * self.den, "past horizon")?;
        let (token, out) = self.locks()?;
        let mut next = self.clone();
        let eligible = |i: usize| {
            let o = &self.owners[i];
            out[o.out].is_none() && self.case.allows(o.lane, o.out, self.tick, self.den)
        };
        if token.is_none() {
            for lane in 0..2 {
                if let Some(i) = self.head(lane) {
                    if !eligible(i)
                        && self.owners[i + 1..]
                            .iter()
                            .any(|o| o.lane == lane && o.grant.is_none() && eligible(o.id))
                    {
                        next.fifo_blocked_lane_ticks += 1;
                    }
                }
            }
            if let Some(i) = [self.rr, 1 - self.rr]
                .into_iter()
                .filter_map(|lane| self.head(lane))
                .find(|&i| eligible(i))
            {
                let o = &mut next.owners[i];
                o.grant = Some(Grant {
                    tick: self.tick,
                    x: o.x,
                    v: o.v,
                });
                next.rr = 1 - o.lane;
            }
        }
        let dt = 1. / self.den as f64;
        next.tick += 1;
        let mut splits = 0;
        for i in 0..self.owners.len() {
            let old = &self.owners[i];
            let o = &mut next.owners[i];
            if old.done.is_some() {
                continue;
            }
            let w = if o.grant.is_some() {
                old.u
            } else {
                (self.gap(i) / 4.).clamp(0., old.u)
            };
            let a = (w - old.v).clamp(-4., 2.);
            o.x = old.x + dt * old.v;
            o.v = old.v + dt * a;
            need(o.x >= old.x, "reverse position")?;
            if let Some(g) = &o.grant {
                if !self.case.allows(o.lane, o.out, self.tick, self.den) {
                    next.active_closed_owner_ticks += 1;
                }
                let t = (next.tick - g.tick) as f64 * dt;
                let m = characteristic(LIM, g.v, o.u, t).map_err(|e| e.to_string())?;
                next.max_grant_x_error_m = next
                    .max_grant_x_error_m
                    .max((o.x - g.x - m.distance_m).abs());
                next.max_grant_v_error_mps =
                    next.max_grant_v_error_mps.max((o.v - m.speed_mps).abs());
                if o.x > 0. && o.front.is_none() {
                    o.front = Some(next.tick)
                }
                if o.x - o.length >= J && o.clear.is_none() {
                    o.clear = Some(next.tick)
                }
                if o.x - o.length >= SINK[o.out] && o.done.is_none() {
                    o.done = Some(next.tick)
                }
                if observe {
                    for edge in [15., 25.] {
                        if old.x <= edge && o.x > edge {
                            splits += 1
                        }
                    }
                }
            }
        }
        next.min_cone_m = next.min_cone_m.min(next.validate()?);
        next.peak_live = next.peak_live.max(
            next.owners
                .iter()
                .filter(|o| o.grant.is_some() && o.done.is_none())
                .count(),
        );
        next.peak_outgoing = next.peak_outgoing.max(
            next.owners
                .iter()
                .filter(|o| o.clear.is_some() && o.done.is_none())
                .count(),
        );
        *self = next;
        Ok(splits)
    }
    fn advance(&mut self, until: u64, observe: bool) -> Res<u64> {
        need(until >= self.tick && until <= H * self.den, "bad horizon")?;
        let mut hits = 0;
        while self.tick < until {
            hits += self.step(observe)?
        }
        Ok(hits)
    }
    fn bound_s(&self) -> Option<f64> {
        let t = self.case.eventual_open()? as f64;
        let mut q = 0.0f64;
        for o in &self.owners {
            let x0 = -LEN[..o.id % 4].iter().sum::<f64>();
            let d = SINK[o.out] + o.length - x0;
            let a0 = 2.0f64.min(o.u / 2.);
            q = q.max(o.u / (2. * a0) + 2. * d / o.u);
        }
        Some(t + self.owners.len() as f64 * (q + 3. / self.den as f64))
    }
}
#[derive(Debug, PartialEq, Serialize)]
struct Run {
    schema: &'static str,
    model_identity: &'static str,
    case: Case,
    den: u64,
    physical_horizon_s: u64,
    source: usize,
    completed: usize,
    censored: usize,
    per_out_source: [usize; 2],
    per_out_completed: [usize; 2],
    drain_s: Option<f64>,
    conditional_bound_s: Option<f64>,
    observed_splits: u64,
    physical: State,
}
fn receipt(state: State, observed_splits: u64) -> Res<Run> {
    state.validate()?;
    need(state.tick == H * state.den, "receipt before horizon")?;
    let n = state.owners.len();
    let completed = state.owners.iter().filter(|o| o.done.is_some()).count();
    let mut src = [0; 2];
    let mut dst = [0; 2];
    for o in &state.owners {
        src[o.out] += 1;
        if o.done.is_some() {
            dst[o.out] += 1;
        }
    }
    let drain = if completed == n {
        state
            .owners
            .iter()
            .filter_map(|o| o.done)
            .max()
            .map(|t| t as f64 / state.den as f64)
    } else {
        None
    };
    let bound = state.bound_s();
    if let Some(b) = bound {
        need(
            drain.is_some_and(|d| d <= b),
            "conditional drain bound violated",
        )?;
    }
    Ok(Run {
        schema: "akm4_junction_run_v0",
        model_identity: ID,
        case: state.case,
        den: state.den,
        physical_horizon_s: H,
        source: n,
        completed,
        censored: n - completed,
        per_out_source: src,
        per_out_completed: dst,
        drain_s: drain,
        conditional_bound_s: bound,
        observed_splits,
        physical: state,
    })
}
fn run(case: Case, den: u64, observe: bool) -> Res<Run> {
    let mut s = State::new(case, den)?;
    let hits = s.advance(H * den, observe)?;
    receipt(s, hits)
}
fn stamps(r: &Run, kind: usize, out: Option<usize>) -> Vec<Option<u64>> {
    r.physical
        .owners
        .iter()
        .filter(|o| out.is_none_or(|j| o.out == j))
        .map(|o| {
            let t = match kind {
                0 => o.front,
                1 => o.clear,
                _ => o.done,
            };
            t.map(|t| t * (16 / r.den))
        })
        .collect()
}
fn sup_count(a: &[Option<u64>], b: &[Option<u64>]) -> u64 {
    a.iter()
        .chain(b)
        .filter_map(|x| *x)
        .chain([H * 16])
        .map(|t| {
            let n =
                |v: &[Option<u64>]| v.iter().filter(|x| x.is_some_and(|x| x <= t)).count() as i64;
            n(a).abs_diff(n(b))
        })
        .max()
        .unwrap_or(0)
}
fn p95(v: &mut [u64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    Some(v[(95 * v.len()).div_ceil(100) - 1] as f64 / 16.)
}
fn comparison(a: &Run, b: &Run) -> Res<Value> {
    need(
        a.case == b.case && a.source == b.source && b.den == 16,
        "unmatched input",
    )?;
    let n = a.source as f64;
    let mut flux = [0.; 3];
    for k in 0..3 {
        flux[k] = sup_count(&stamps(a, k, None), &stamps(b, k, None)) as f64 / n;
    }
    let route_flux: Vec<Value> = (0..2)
        .map(|j| {
            let m = a.per_out_source[j];
            if m == 0 {
                Value::Null
            } else {
                json!((0..3)
                    .map(
                        |k| sup_count(&stamps(a, k, Some(j)), &stamps(b, k, Some(j))) as f64
                            / m as f64
                    )
                    .collect::<Vec<_>>())
            }
        })
        .collect();
    let x = stamps(a, 2, None);
    let y = stamps(b, 2, None);
    let mut errors = Vec::new();
    let mut reference = Vec::new();
    let mut unmatched = 0;
    for (u, v) in x.iter().zip(&y) {
        match (*u, *v) {
            (Some(u), Some(v)) => {
                errors.push(u.abs_diff(v));
                reference.push(v)
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
    }
    let matched = errors.len();
    let p = p95(&mut errors);
    let rp = p95(&mut reference);
    let lim = rp.map(|v| (v * 0.01).max(1.));
    let cap = |z: &[Option<u64>]| z.iter().map(|x| x.unwrap_or(H * 16)).collect::<Vec<_>>();
    let mut u = cap(&x);
    let mut v = cap(&y);
    let paired: u64 = u.iter().zip(&v).map(|(a, b)| a.abs_diff(*b)).sum();
    u.sort_unstable();
    v.sort_unstable();
    let sorted: u64 = u.iter().zip(&v).map(|(a, b)| a.abs_diff(*b)).sum();
    let mut events = vec![0, H * 16];
    events.extend(&u);
    events.extend(&v);
    events.sort_unstable();
    events.dedup();
    let area: u64 = events
        .windows(2)
        .map(|p| {
            let cu = u.iter().filter(|&&t| t <= p[0]).count() as i64;
            let cv = v.iter().filter(|&&t| t <= p[0]).count() as i64;
            cu.abs_diff(cv) * (p[1] - p[0])
        })
        .sum();
    need(
        sorted == area && sorted <= paired,
        "empirical distance identity",
    )?;
    let w1 = sorted as f64 / (16. * n);
    Ok(json!({"case":a.case,"coarse_den":a.den,"fine_den":b.den,
        "source":a.source,"matched_completed":matched,"unmatched_completion":unmatched,
        "coarse_censored":a.censored,"fine_censored":b.censored,
        "cdf_sup":flux[2],"cdf_pass":flux[2]<=0.001,
        "flux_sup_front_clear_sink":flux,"flux_pass":flux.iter().all(|x|*x<=0.001),
        "route_flux_sup_front_clear_sink":route_flux,
        "matched_p95_error_s":p,"reference_matched_p95_s":rp,"p95_limit_s":lim,
        "p95_pass":p.zip(lim).map(|(p,l)|p<=l),
        "capped_w1_s":w1,"capped_owner_mean_bound_s":paired as f64/(16.*n),
        "exact_area_ticks":area,"trailing_5s_bound":w1/5.}))
}
fn matrix() -> Res<Value> {
    let mut runs = Vec::new();
    let mut comps = Vec::new();
    for case in CASES {
        let a = run(case, 4, false)?;
        let b = run(case, 8, false)?;
        let c = run(case, 16, false)?;
        comps.push(comparison(&a, &c)?);
        comps.push(comparison(&b, &c)?);
        runs.extend([a, b, c]);
    }
    let split = run(Case::Mixed, 16, true)?;
    need(
        split.physical
            == runs
                .iter()
                .find(|r| r.case == Case::Mixed && r.den == 16)
                .unwrap()
                .physical,
        "split changed physics",
    )?;
    Ok(
        json!({"schema":"akm4_junction_matrix_v0","model_identity":ID,"status":"REFERENCE_ONLY",
        "original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"runs":runs,
        "comparisons":comps,"split_physical_equal":true,"observed_split_count":split.observed_splits}),
    )
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: String,
    sha256: String,
    state: State,
}
fn canonical(s: &State) -> Res<Vec<u8>> {
    serde_json::to_vec(s).map_err(|e| e.to_string())
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn encode(s: &State) -> Res<Vec<u8>> {
    serde_json::to_vec(&Checkpoint {
        schema: "akm4_junction_checkpoint_v0".into(),
        sha256: digest(&canonical(s)?),
        state: s.clone(),
    })
    .map_err(|e| e.to_string())
}
fn decode(bytes: &[u8]) -> Res<State> {
    need(bytes.len() <= 1 << 20, "checkpoint size")?;
    let c: Checkpoint = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    need(
        c.schema == "akm4_junction_checkpoint_v0" && c.sha256 == digest(&canonical(&c.state)?),
        "checkpoint identity",
    )?;
    c.state.validate()?;
    // Bounded reference: exact prefix replay also rejects digest-resealed impossible state.
    let mut r = State::new(c.state.case, c.state.den)?;
    r.advance(c.state.tick, false)?;
    need(
        canonical(&r)? == canonical(&c.state)?,
        "checkpoint prefix mismatch",
    )?;
    Ok(c.state)
}
fn resume(path: &Path) -> Res<Run> {
    need(
        fs::metadata(path).map_err(|e| e.to_string())?.len() <= 1 << 20,
        "checkpoint size",
    )?;
    let mut s = decode(&fs::read(path).map_err(|e| e.to_string())?)?;
    s.advance(H * s.den, false)?;
    receipt(s, 0)
}
fn parse_den(s: &str) -> Res<u64> {
    s.parse().map_err(|_| "invalid denominator".into())
}
fn cli() -> Res<Value> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let value = |r: Run| serde_json::to_value(r).map_err(|e| e.to_string());
    match a.as_slice(){
        [c] if c=="matrix"=>matrix(),
        [c,case,den] if c=="run"=>value(run(Case::parse(case)?,parse_den(den)?,false)?),
        [c,case,den,flag] if c=="run" && flag=="split"=>value(run(Case::parse(case)?,parse_den(den)?,true)?),
        [c,case,den,cut,path] if c=="checkpoint"=>{
            let mut s=State::new(Case::parse(case)?,parse_den(den)?)?;
            let t=cut.parse::<u64>().map_err(|_|"invalid checkpoint time".to_owned())?;
            need(t<=H,"checkpoint time past horizon")?;
            s.advance(t*s.den,false)?;
            let bytes=encode(&s)?;
            // Refuse overwrite. The caller chooses a new checkpoint path.
            use std::io::Write;
            let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
            f.write_all(&bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())?;
            Ok(json!({"schema":"akm4_junction_checkpoint_receipt","tick":s.tick,"sha256":digest(&bytes),"bytes":bytes.len()}))
        }
        [c,path] if c=="resume"=>value(resume(Path::new(path))?),
        _=>Err("usage: matrix | run CASE DEN [split] | checkpoint CASE DEN CUT_SECONDS PATH | resume PATH".into())
    }
}
fn main() {
    match cli() {
        Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_open_drain() {
        let a = run(Case::Merge, 16, false).unwrap();
        let b = run(Case::Closed, 16, false).unwrap();
        assert_eq!(a.completed, 8);
        assert_eq!(b.completed, 0);
    }
    #[test]
    fn diverge_and_mixed() {
        let a = run(Case::Diverge, 16, false).unwrap();
        assert_eq!(a.per_out_completed, [2, 2]);
        let b = run(Case::Mixed, 16, false).unwrap();
        assert_eq!(b.per_out_completed, [4, 4]);
        assert_eq!(b.physical.peak_live, 2);
        let c = run(Case::Mixed, 16, true).unwrap();
        assert_eq!(c.physical, b.physical);
        assert_eq!(c.observed_splits, 16);
    }
    #[test]
    fn reopening_and_fifo_block() {
        let a = run(Case::Reopening, 16, false).unwrap();
        assert_eq!(a.completed, 8);
        assert!(a.physical.active_closed_owner_ticks > 0);
        let b = run(Case::Blocked, 16, false).unwrap();
        assert_eq!(b.completed, 1);
        assert_eq!(b.per_out_completed, [0, 1]);
        assert!(b.physical.fifo_blocked_lane_ticks > 0);
    }
    #[test]
    fn metric_atom_and_censor() {
        assert_eq!(sup_count(&[Some(1), None], &[Some(2), None]), 1);
        assert_eq!(sup_count(&[Some(H * 16)], &[None]), 1);
        let a = run(Case::Merge, 4, false).unwrap();
        let b = run(Case::Merge, 16, false).unwrap();
        let c = comparison(&a, &b).unwrap();
        assert!(
            c["capped_w1_s"].as_f64().unwrap() <= c["capped_owner_mean_bound_s"].as_f64().unwrap()
        );
    }
    #[test]
    fn checkpoint_replay_and_resealed_tamper() {
        let mut s = State::new(Case::Reopening, 16).unwrap();
        s.advance(18 * 16, false).unwrap();
        let mut r = decode(&encode(&s).unwrap()).unwrap();
        r.advance(H * 16, false).unwrap();
        assert_eq!(r, run(Case::Reopening, 16, false).unwrap().physical);
        s.rr = 1 - s.rr;
        assert!(decode(&encode(&s).unwrap()).is_err());
        let mut v: Value = serde_json::from_slice(&encode(&r).unwrap()).unwrap();
        v["sha256"] = json!("bad");
        assert!(decode(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]
    fn invalid_inputs() {
        assert!(State::new(Case::Merge, 0).is_err());
        assert!(Case::parse("unknown").is_err());
    }
}
