//! Native crossing-trace audit; reference: tools/research/qim_v4_invariants.py.
//! Unsignalled capacity windows use certified classification, with the original
//! binary64 expression for ambiguous pairs. Any violating stream is scanned
//! directly for its exact historical worst-excess field; that work is counted.
//! Storage sums follow CPython v3.12.3 builtin_sum_impl (Neumaier float path).
//! https://github.com/python/cpython/blob/v3.12.3/Python/bltinmodule.c
use super::Res;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Number, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const EPS: f64 = 1e-6;
const EXACT: u64 = 1u64 << 53;
const U: f64 = 1.1102230246251565e-16;
const ETA: f64 = f64::from_bits(1);
type Event = (u64, usize, i64, f64, f64);
type Timed = (f64, usize, u64);

#[derive(Deserialize)]
struct Case {
    law: String,
    dt: f64,
    wave_speed: f64,
    groups: Vec<Vec<f64>>,
    classes: Vec<Vec<Number>>,
    paths: Vec<Vec<usize>>,
    routes: Vec<(usize, usize)>,
    signals: Vec<Option<(f64, f64, f64)>>,
    incoming: Vec<Vec<usize>>,
    offers: Vec<(f64, u64, usize)>,
    events: Vec<Event>,
}

// The reference operates on Python values, so integer-token arithmetic is not
// interchangeable with eagerly decoded f64 arithmetic. Keep an explicit input
// domain: consumed physical scalars are JSON float tokens (decimal point or
// exponent); footprints retain their separately checked int/float semantics.
// IDs/indices remain integer tokens. Unused coefficients are finite metadata.
// serde_json without arbitrary_precision can reclassify an oversized integer
// lexeme as Number::Float; reject that path before parsing the Value tree.
fn reject_retyped_integer_tokens(bytes: &[u8]) -> Res<()> {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' { i += 2; }
                else if bytes[i] == b'"' { i += 1; break; }
                else { i += 1; }
            }
        } else if bytes[i] == b'-' || bytes[i].is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit()
                || matches!(bytes[i], b'.' | b'e' | b'E' | b'+' | b'-')) { i += 1; }
            let token = std::str::from_utf8(&bytes[start..i])?;
            if !token.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
                // serde_json also maps the integer spelling -0 to Float(-0.0).
                require(token != "-0", "unsupported numeric schema: use -0.0 for floating zero or 0 for integer zero")?;
                let fits = if token.starts_with('-') {
                    token.parse::<i64>().is_ok()
                } else { token.parse::<u64>().is_ok() };
                require(fits, "unsupported numeric schema: integer JSON token exceeds i64/u64 range; no implicit float conversion")?;
            }
        } else { i += 1; }
    }
    Ok(())
}
fn float_token(value: Option<&Value>, path: &str) -> Res<()> {
    match value {
        Some(Value::Number(n)) if n.is_f64() && n.as_f64().is_some_and(f64::is_finite) => Ok(()),
        _ => Err(format!("unsupported numeric schema at {path}: expected finite JSON float token; integer physical arithmetic is not silently converted").into()),
    }
}
fn raw_array<'a>(value: &'a Value, path: &str) -> Res<&'a Vec<Value>> {
    value.as_array().ok_or_else(|| format!("invalid array at {path}").into())
}
fn parse_cases(bytes: &[u8]) -> Res<Vec<Case>> {
    reject_retyped_integer_tokens(bytes)?;
    let raw: Value = serde_json::from_slice(bytes)?;
    for (ci, c) in raw_array(&raw,"cases")?.iter().enumerate() {
        for name in ["dt","wave_speed"] {
            float_token(c.get(name),&format!("case[{ci}].{name}"))?;
        }
        for (j,g) in raw_array(&c["groups"],"groups")?.iter().enumerate() {
            for k in [0,2,3,4] {
                float_token(g.get(k),&format!("case[{ci}].groups[{j}][{k}]"))?;
            }
        }
        for (j,class) in raw_array(&c["classes"],"classes")?.iter().enumerate() {
            float_token(class.get(0),&format!("case[{ci}].classes[{j}][0]"))?;
        }
        for (j,signal) in raw_array(&c["signals"],"signals")?.iter().enumerate() {
            if !signal.is_null() {
                for k in 0..3 {
                    float_token(signal.get(k),&format!("case[{ci}].signals[{j}][{k}]"))?;
                }
            }
        }
        for (j,offer) in raw_array(&c["offers"],"offers")?.iter().enumerate() {
            float_token(offer.get(0),&format!("case[{ci}].offers[{j}][0]"))?;
        }
        for (j,event) in raw_array(&c["events"],"events")?.iter().enumerate() {
            for k in [3,4] {
                float_token(event.get(k),&format!("case[{ci}].events[{j}][{k}]"))?;
            }
        }
    }
    Ok(serde_json::from_value(raw)?)
}

#[derive(Clone, Copy, Debug)]
enum PyNumber {
    Int(u64),
    Float(f64),
}
impl PyNumber {
    fn value(self) -> f64 {
        match self {
            Self::Int(x) => x as f64,
            Self::Float(x) => x,
        }
    }
    fn read(n: &Number) -> Res<Self> {
        if let Some(x) = n.as_u64() {
            require(x <= EXACT, "integer footprint exceeds exact binary64 domain")?;
            Ok(Self::Int(x))
        } else if n.is_f64() {
            let x = n.as_f64().ok_or("invalid floating footprint")?;
            positive(x, "footprint must be finite and positive")?;
            Ok(Self::Float(x))
        } else {
            Err("footprint must be a positive finite number".into())
        }
    }
}

// CPython 3.12: accumulate an exact integer prefix, then use Neumaier for
// float items. Integer items after the first float use ordinary addition.
fn py_sum(values: impl IntoIterator<Item = PyNumber>) -> Res<f64> {
    let mut ints = 0u64;
    let mut floating = false;
    let (mut hi, mut correction) = (0.0_f64, 0.0_f64);
    for x in values {
        match (floating, x) {
            (false, PyNumber::Int(v)) => {
                ints = ints.checked_add(v).ok_or("integer footprint sum overflow")?;
                require(ints <= EXACT, "integer footprint prefix exceeds exact domain")?;
            }
            (false, PyNumber::Float(v)) => {
                hi = ints as f64 + v;
                floating = true;
            }
            (true, PyNumber::Int(v)) => hi += v as f64,
            (true, PyNumber::Float(v)) => {
                let t = hi + v;
                if hi.abs() >= v.abs() {
                    correction += (hi - t) + v;
                } else {
                    correction += (v - t) + hi;
                }
                hi = t;
            }
        }
    }
    if !floating {
        return Ok(ints as f64);
    }
    if correction != 0. && correction.is_finite() {
        hi += correction;
    }
    require(hi.is_finite(), "footprint sum is nonfinite")?;
    Ok(hi)
}

// CPython float modulo, including a negative phase relative to offset.
fn py_mod(x: f64, y: f64) -> f64 {
    let mut r = x % y;
    if r != 0. {
        if r.is_sign_negative() != y.is_sign_negative() {
            r += y;
        }
    } else {
        r = 0.0_f64.copysign(y);
    }
    r
}
// Positive arguments here; preserve float // rather than floor(x/y).
fn py_floor_div(x: f64, y: f64) -> Res<f64> {
    let rem = x % y;
    let div = (x - rem) / y;
    let mut value = div.floor();
    if div - value > 0.5 {
        value += 1.;
    }
    require(value.is_finite() && value >= 0. && value <= EXACT as f64,
        "spatial hold step index outside exact integer domain")?;
    Ok(value)
}

fn require(ok: bool, why: &str) -> Res<()> {
    if ok { Ok(()) } else { Err(why.into()) }
}
fn nonnegative(x: f64, why: &str) -> Res<()> {
    require(x.is_finite() && x >= 0., why)
}
fn positive(x: f64, why: &str) -> Res<()> {
    require(x.is_finite() && x > 0., why)
}
fn add(target: &mut u64, value: u64) -> Res<()> {
    *target = target.checked_add(value).ok_or("audit count overflow")?;
    Ok(())
}
fn pair_count(m: usize) -> Res<u64> {
    let m = u64::try_from(m)?;
    require(m < EXACT, "capacity stream exceeds exact count domain")?;
    let n = (m as u128) * (m as u128 + 1) / 2;
    u64::try_from(n).map_err(|_| "capacity pair count overflow".into())
}

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
struct Counts {
    storage: u64,
    fifo: u64,
    approach_capacity: u64,
    receive_capacity: u64,
    source_causality: u64,
    route_order: u64,
}
impl Counts {
    fn merge(&mut self, x: &Self) -> Res<()> {
        add(&mut self.storage, x.storage)?;
        add(&mut self.fifo, x.fifo)?;
        add(&mut self.approach_capacity, x.approach_capacity)?;
        add(&mut self.receive_capacity, x.receive_capacity)?;
        add(&mut self.source_causality, x.source_causality)?;
        add(&mut self.route_order, x.route_order)
    }
    fn pass(&self) -> bool {
        *self == Self::default()
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Worst {
    storage_m: f64,
    approach_excess_veh: f64,
    receive_excess_veh: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Work {
    capacity_streams: u64,
    accelerated_streams: u64,
    reference_streams: u64,
    signalled_streams: u64,
    original_window_pairs: u64,
    classification_pairs: u64,
    maximum_pairs: u64,
    certified_pairs: u64,
    signal_segments: u64,
}
impl Work {
    fn merge(&mut self, x: &Self) -> Res<()> {
        add(&mut self.capacity_streams, x.capacity_streams)?;
        add(&mut self.accelerated_streams, x.accelerated_streams)?;
        add(&mut self.reference_streams, x.reference_streams)?;
        add(&mut self.signalled_streams, x.signalled_streams)?;
        add(&mut self.original_window_pairs, x.original_window_pairs)?;
        add(&mut self.classification_pairs, x.classification_pairs)?;
        add(&mut self.maximum_pairs, x.maximum_pairs)?;
        add(&mut self.certified_pairs, x.certified_pairs)?;
        add(&mut self.signal_segments, x.signal_segments)
    }
}
#[derive(Default)]
struct Audit {
    counts: Counts,
    worst: Worst,
    events: u64,
    work: Work,
}
#[derive(Clone, Copy)]
struct Atom {
    footprint: PyNumber,
    vmax: f64,
    birth: f64,
    path: usize,
}

fn validate(c: &Case) -> Res<BTreeMap<u64, Atom>> {
    require(c.law.starts_with("kinematic-wave") || c.law.starts_with("point-queue")
        || c.law.starts_with("spatial-queue"), "unsupported trace law")?;
    positive(c.dt, "dt must be finite and positive")?;
    positive(c.wave_speed, "wave speed must be finite and positive")?;
    let n = c.groups.len();
    require(n > 0 && c.signals.len() == n, "invalid cell/signal dimensions")?;
    for g in &c.groups {
        require(g.len() >= 5 && g.iter().all(|x| x.is_finite()), "invalid road group")?;
        positive(g[0], "cell length must be positive")?;
        for &x in &g[1..5] { nonnegative(x, "negative road group coefficient")?; }
    }
    for class in &c.classes {
        require(class.len() >= 13, "class needs thirteen numeric coefficients")?;
        for x in class {
            require(x.as_f64().is_some_and(f64::is_finite), "nonfinite class coefficient")?;
        }
        positive(class[0].as_f64().unwrap(), "class maximum speed must be positive")?;
        let f = PyNumber::read(&class[12])?;
        positive(f.value(), "footprint must be positive")?;
    }
    for p in &c.paths {
        require(!p.is_empty() && p.iter().all(|&i| i < n), "invalid path cell")?;
    }
    for &(p, k) in &c.routes {
        require(p < c.paths.len() && k < c.classes.len(), "invalid route/class index")?;
    }
    for inc in &c.incoming {
        require(inc.iter().all(|&i| i < n), "invalid incoming-cell index")?;
    }
    for &(cycle, green, offset) in c.signals.iter().flatten() {
        positive(cycle, "signal cycle must be positive")?;
        require(green.is_finite() && green >= 0. && green <= cycle && offset.is_finite(),
            "invalid signal green/offset")?;
    }
    let mut atoms = BTreeMap::new();
    for &(birth, id, tag) in &c.offers {
        nonnegative(birth, "offer time must be finite and nonnegative")?;
        require(tag < c.routes.len(), "offer tag outside route registry")?;
        let (p, k) = c.routes[tag];
        let a = Atom { footprint: PyNumber::read(&c.classes[k][12])?,
            vmax: c.classes[k][0].as_f64().unwrap(), birth, path: p };
        require(atoms.insert(id, a).is_none(), "duplicate offered atom ID")?;
    }
    let mut integer_footprints = 0u64;
    for &(id, from, to, start, end) in &c.events {
        require(from < n && to >= -1 && (to == -1 || (to as usize) < n),
            "event cell outside network")?;
        nonnegative(start, "event start must be finite and nonnegative")?;
        require(end.is_finite() && end >= start, "event end precedes start")?;
        let a = atoms.get(&id).ok_or("event references unknown atom ID")?;
        if let PyNumber::Int(x) = a.footprint {
            add(&mut integer_footprints, x)?;
        }
    }
    // Bounds every integer-only storage intermediate, including on+held+entry.
    require(integer_footprints <= EXACT / 2,
        "integer footprint event sum exceeds supported exact storage domain")?;
    Ok(atoms)
}

#[derive(Clone, Copy, Debug)]
struct Key(f64);
impl Key {
    fn new(x: f64) -> Self { Self(if x == 0. { 0. } else { x }) }
}
impl PartialEq for Key { fn eq(&self, x: &Self) -> bool { self.0 == x.0 } }
impl Eq for Key {}
impl PartialOrd for Key {
    fn partial_cmp(&self, x: &Self) -> Option<Ordering> { Some(self.cmp(x)) }
}
impl Ord for Key { fn cmp(&self, x: &Self) -> Ordering { self.0.total_cmp(&x.0) } }

struct Fenwick(Vec<u64>);
impl Fenwick {
    fn new(n: usize) -> Self { Self(vec![0; n + 1]) }
    fn insert(&mut self, index: usize) -> Res<()> {
        let mut i = index + 1;
        while i < self.0.len() {
            add(&mut self.0[i], 1)?;
            i += i & i.wrapping_neg();
        }
        Ok(())
    }
    fn prefix(&self, end: usize) -> Res<u64> {
        let (mut i, mut result) = (end, 0);
        while i > 0 {
            add(&mut result, self.0[i])?;
            i &= i - 1;
        }
        Ok(result)
    }
}
fn up(x: f64) -> f64 { x.next_up() }
fn down(x: f64) -> f64 { x.next_down() }

struct Bands {
    scores: Vec<Key>,
    lower: Vec<Key>,
    upper: Vec<Key>,
}
fn certified_bands(times: &[f64], q: f64, k: f64) -> Option<Bands> {
    if times.is_empty() { return Some(Bands { scores: vec![], lower: vec![], upper: vec![] }); }
    let span = up(times[times.len()-1] - times[0]);
    let e1 = up(up(U * span) + ETA);
    let dmax = up(span + e1);
    let e2 = up(up(U * up(q * dmax)) + ETA);
    let pmax = up(up(q * dmax) + e2);
    let e3 = up(up(U * up(pmax + k)) + ETA);
    let amax = up(up(pmax + k) + e3);
    let e4 = up(up(U * up(amax + EPS)) + ETA);
    let bcap = up(up(up(q * e1) + e2) + e3);
    let bound = up(bcap + e4);
    if ![span,e1,dmax,e2,pmax,e3,amax,e4,bcap,bound].iter().all(|x| x.is_finite()) {
        return None;
    }
    let mut scores = Vec::with_capacity(times.len());
    let mut delta = 0.0_f64;
    for (j, &t) in times.iter().enumerate() {
        let product = q * t;
        let score = j as f64 - product;
        let lo = down(j as f64 - up(product));
        let hi = up(j as f64 - down(product));
        let dl = up(score - lo);
        let dh = up(hi - score);
        if ![product,score,lo,hi,dl,dh].iter().all(|x| x.is_finite()) { return None; }
        delta = delta.max(dl).max(dh);
        scores.push(Key::new(score));
    }
    let radius = up(bound + up(2. * delta));
    let cl = down(down(1. - k) - EPS);
    let ch = up(up(1. - k) - EPS);
    if ![radius,cl,ch].iter().all(|x| x.is_finite()) { return None; }
    let mut lower = Vec::with_capacity(times.len());
    let mut upper = Vec::with_capacity(times.len());
    for &Key(score) in &scores {
        let lo = down(down(score + cl) - radius);
        let hi = up(up(score + ch) + radius);
        if !lo.is_finite() || !hi.is_finite() || lo > hi { return None; }
        lower.push(Key::new(lo)); upper.push(Key::new(hi));
    }
    Some(Bands { scores, lower, upper })
}

fn green_time(signal: (f64,f64,f64), a: f64, b: f64, segments: &mut u64) -> Res<f64> {
    let (cycle, green, offset) = signal;
    let (mut total, mut t) = (0.0, a);
    while t < b - 1e-12 {
        let phase = py_mod(t - offset, cycle);
        require(phase.is_finite(), "nonfinite signal phase")?;
        let next;
        if phase < green {
            next = b.min(t + (green - phase));
            total += next - t;
        } else {
            next = b.min(t + (cycle - phase));
        }
        require(next.is_finite() && next > t, "signal integration made no time progress")?;
        t = next;
        add(segments, 1)?;
    }
    require(total.is_finite(), "nonfinite integrated green service")?;
    Ok(total)
}
// No mul_add: keep the historical separate operations.
fn pair(times: &[f64], a: usize, b: usize, q: f64, k: f64,
    signal: Option<(f64,f64,f64)>, segments: &mut u64) -> Res<(bool,f64)> {
    let d = match signal {
        Some(s) => green_time(s, times[a], times[b], segments)?,
        None => times[b] - times[a],
    };
    let p = q * d;
    let cap = p + k;
    let limit = cap + EPS;
    let n = (b - a + 1) as f64;
    let violation = n > limit;
    Ok((violation, if violation { n - cap } else { 0. }))
}
fn direct(times: &[f64], q: f64, k: f64, signal: Option<(f64,f64,f64)>,
    segments: &mut u64) -> Res<(u64,f64)> {
    let (mut count, mut worst) = (0u64, 0.0_f64);
    for a in 0..times.len() {
        for b in a..times.len() {
            let (bad, excess) = pair(times,a,b,q,k,signal,segments)?;
            if bad { add(&mut count,1)?; worst = worst.max(excess); }
        }
    }
    Ok((count,worst))
}
fn capacity(times: &[f64], q: f64, allowance: usize,
    signal: Option<(f64,f64,f64)>, reference: bool) -> Res<(u64,f64,Work)> {
    nonnegative(q, "capacity rate must be nonnegative")?;
    require((allowance as u128) <= EXACT as u128, "allowance outside exact domain")?;
    require(times.iter().all(|x| x.is_finite() && *x >= 0.)
        && times.windows(2).all(|w| w[0] <= w[1]), "invalid ordered crossing times")?;
    let pairs = pair_count(times.len())?;
    let k = allowance as f64;
    let mut work = Work { capacity_streams:1, original_window_pairs:pairs,
        signalled_streams:u64::from(signal.is_some()), ..Work::default() };
    let bands = if reference || signal.is_some() { None } else { certified_bands(times,q,k) };
    let Some(bands) = bands else {
        work.reference_streams = 1;
        work.classification_pairs = pairs;
        let (count,worst) = direct(times,q,k,signal,&mut work.signal_segments)?;
        return Ok((count,worst,work));
    };
    work.accelerated_streams = 1;
    let mut coordinates = bands.scores.clone();
    coordinates.sort(); coordinates.dedup();
    let mut tree = Fenwick::new(coordinates.len());
    let mut live: BTreeMap<Key,Vec<usize>> = BTreeMap::new();
    let mut count = 0u64;
    for b in 0..times.len() {
        let score = bands.scores[b];
        let position = coordinates.binary_search(&score).map_err(|_| "missing score coordinate")?;
        tree.insert(position)?;
        live.entry(score).or_default().push(b);
        let lo = bands.lower[b]; let hi = bands.upper[b];
        let less = coordinates.partition_point(|x| *x < lo);
        add(&mut count, tree.prefix(less)?)?;
        for (_, indices) in live.range(lo..hi) {
            for &a in indices {
                add(&mut work.classification_pairs,1)?;
                let (bad,_) = pair(times,a,b,q,k,None,&mut work.signal_segments)?;
                if bad { add(&mut count,1)?; }
            }
        }
    }
    work.certified_pairs = pairs.checked_sub(work.classification_pairs)
        .ok_or("ambiguous-pair census exceeds all pairs")?;
    let worst = if count > 0 {
        // Accepted conservative maximum policy: retain original values by direct
        // scan on a violating stream, and charge every pair to K_max.
        work.maximum_pairs = pairs;
        let (check,worst) = direct(times,q,k,None,&mut work.signal_segments)?;
        require(check == count, "certified capacity count disagrees with direct scan")?;
        worst
    } else { 0. };
    Ok((count,worst,work))
}

fn audit_case(c: &Case, reference: bool) -> Res<Audit> {
    let atoms = validate(c)?;
    let n = c.groups.len();
    let first_cells: BTreeSet<usize> = c.paths.iter().map(|p| p[0]).collect();
    let mut entries: Vec<Vec<Timed>> = vec![Vec::new();n];
    let mut exits: Vec<Vec<Timed>> = vec![Vec::new();n];
    let mut by_atom: BTreeMap<u64,Vec<(f64,usize,i64)>> = BTreeMap::new();
    for (idx,&(id,from,to,start,_)) in c.events.iter().enumerate() {
        exits[from].push((start,idx,id));
        if to >= 0 { entries[to as usize].push((start,idx,id)); }
        by_atom.entry(id).or_default().push((start,from,to));
    }
    for list in entries.iter_mut().chain(exits.iter_mut()) {
        list.sort_by(|a,b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
    }
    let kw = c.law.starts_with("kinematic-wave");
    let pq = c.law.starts_with("point-queue");
    let mut result = Audit { events:u64::try_from(c.events.len())?, ..Audit::default() };
    for j in 0..n {
        if first_cells.contains(&j) { continue; }
        let ent = &entries[j]; let ex = &exits[j];
        if !pq {
            for (index,&(tau,_,id)) in ent.iter().enumerate() {
                let entered = py_sum(ent[..index].iter().map(|x| atoms[&x.2].footprint))?;
                let departed = py_sum(ex.iter().filter(|x| x.0 <= tau + EPS)
                    .map(|x| atoms[&x.2].footprint))?;
                let on = entered - departed;
                let held = if kw {
                    py_sum(ex.iter().filter(|x| x.0 <= tau + EPS
                        && x.0 + c.groups[j][0] / c.wave_speed > tau + EPS)
                        .map(|x| atoms[&x.2].footprint))?
                } else {
                    let step0 = c.dt * py_floor_div(tau + EPS,c.dt)?;
                    py_sum(ex.iter().filter(|x| step0 - EPS <= x.0 && x.0 <= tau + EPS)
                        .map(|x| atoms[&x.2].footprint))?
                };
                let need = (on + held) + atoms[&id].footprint.value();
                require(need.is_finite(), "nonfinite storage requirement")?;
                if need > c.groups[j][4] + EPS {
                    add(&mut result.counts.storage,1)?;
                    result.worst.storage_m = result.worst.storage_m.max(need - c.groups[j][4]);
                }
            }
        }
        if ex.len() > ent.len() || ex.iter().zip(ent).any(|(x,y)| x.2 != y.2) {
            add(&mut result.counts.fifo,1)?;
        }
    }
    let incoming_cells: BTreeSet<usize> = c.incoming.iter().flatten().copied().collect();
    let mut sources: Vec<BTreeSet<usize>> = vec![BTreeSet::new();n];
    for p in &c.paths {
        for edge in p.windows(2) {
            if incoming_cells.contains(&edge[0]) { sources[edge[1]].insert(edge[0]); }
        }
    }
    for i in 0..n {
        let times: Vec<f64> = exits[i].iter().map(|x| x.0).collect();
        let (count,worst,work) = capacity(&times,c.groups[i][3],1,c.signals[i],reference)?;
        add(&mut result.counts.approach_capacity,count)?;
        result.worst.approach_excess_veh = result.worst.approach_excess_veh.max(worst);
        result.work.merge(&work)?;
    }
    for j in 0..n {
        let times: Vec<f64> = entries[j].iter().map(|x| x.0).collect();
        let (count,worst,work) = capacity(&times,c.groups[j][2],sources[j].len(),None,reference)?;
        add(&mut result.counts.receive_capacity,count)?;
        result.worst.receive_excess_veh = result.worst.receive_excess_veh.max(worst);
        result.work.merge(&work)?;
    }
    for (id, rows) in by_atom {
        let atom = atoms[&id]; let path = &c.paths[atom.path];
        if rows[0].1 == path[0]
            && rows[0].0 + EPS < atom.birth + c.groups[path[0]][0] / atom.vmax {
            add(&mut result.counts.source_causality,1)?;
        }
        if rows.len() > path.len() || rows.iter().zip(path).any(|(row,&cell)| row.1 != cell)
            || rows.windows(2).any(|w| w[1].0 + EPS < w[0].0) {
            add(&mut result.counts.route_order,1)?;
        }
    }
    Ok(result)
}

pub(super) fn run(path: &Path, threads: usize, reference: bool) -> Res<Value> {
    require(threads > 0, "threads must be positive")?;
    let cases = parse_cases(&fs::read(path)?)?;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    let rows: Vec<Res<Audit>> = pool.install(|| cases.par_iter().enumerate()
        .map(|(i,c)| audit_case(c,reference).map_err(|e| format!("case {i}: {e}").into()))
        .collect());
    let mut total = Audit::default();
    for row in rows {
        let row = row?;
        total.counts.merge(&row.counts)?;
        add(&mut total.events,row.events)?;
        total.worst.storage_m = total.worst.storage_m.max(row.worst.storage_m);
        total.worst.approach_excess_veh = total.worst.approach_excess_veh.max(row.worst.approach_excess_veh);
        total.worst.receive_excess_veh = total.worst.receive_excess_veh.max(row.worst.receive_excess_veh);
        total.work.merge(&row.work)?;
    }
    let counts = if cases.is_empty() { json!({}) } else { serde_json::to_value(total.counts)? };
    let worst = if cases.is_empty() { json!({}) } else { serde_json::to_value(total.worst)? };
    Ok(json!({"cases":cases.len(),"events":total.events,"violations":counts,"worst":worst,
        "pass":total.counts.pass(),
        "native_work":{"schema":"qim-invariants-native-v1","threads":threads,"reference":reference,
            "input_numeric_schema":"consumed physical scalars require finite JSON float tokens; integer IDs/indices; typed footprints; integer lexemes limited to i64/u64",
            "storage_sum":"CPython3.12.3 typed Neumaier; exact integer storage domain",
            "maximum_policy":"direct scan of every violating stream; all pairs charged",
            "capacity":total.work}}))
}
pub(super) fn cli(args: &[OsString]) -> Res<bool> {
    let (mut threads, mut reference, mut seen_threads) = (1usize,false,false);
    let mut positional: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--reference") => {
                require(!reference, "duplicate --reference")?;
                reference = true;
            }
            Some("--threads") => {
                require(!seen_threads, "duplicate --threads")?;
                i += 1;
                threads = args.get(i).and_then(|x| x.to_str()).ok_or("missing thread count")?.parse()?;
                require(threads > 0, "threads must be positive")?;
                seen_threads = true;
            }
            Some(x) if x.starts_with('-') => return Err(format!("unknown option {x}").into()),
            _ => positional.push(PathBuf::from(&args[i])),
        }
        i += 1;
    }
    require(positional.len() == 1 || positional.len() == 2,
        "usage: invariants CASES.json [OUTPUT.json] [--threads N] [--reference]")?;
    let report = run(&positional[0],threads,reference)?;
    let text = serde_json::to_string(&report)? + "\n";
    if positional.len() == 2 {
        let mut file = fs::File::create_new(&positional[1])?;
        file.write_all(text.as_bytes())?;
        file.flush()?;
    }
    print!("{text}");
    std::io::stdout().flush()?;
    report["pass"].as_bool().ok_or_else(|| "missing invariant verdict".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parity(times: &[f64], q: f64, k: usize) {
        let a = capacity(times,q,k,None,false).unwrap();
        let b = capacity(times,q,k,None,true).unwrap();
        assert_eq!(a.0,b.0,"count: {times:?}, q={q},k={k}");
        assert_eq!(a.1.to_bits(),b.1.to_bits(),"worst: {times:?}, q={q},k={k}");
    }
    #[test]
    fn invariant_capacity_example_and_zero_fast_lane() {
        let (n,w,_) = capacity(&[0.,0.25,1.,1.25],1.,1,None,false).unwrap();
        assert_eq!(n,6); assert_eq!(w,1.75);
        let times:Vec<_>=(0..1000).map(|j|j as f64).collect();
        let (n,w,work)=capacity(&times,1.,1,None,false).unwrap();
        assert_eq!((n,w),(0,0.));
        assert_eq!(work.classification_pairs,0);
        assert_eq!(work.maximum_pairs,0);
        assert_eq!(work.certified_pairs,500500);
    }
    #[test]
    fn invariant_capacity_empty_unary_equal_and_overflow() {
        for times in [vec![],vec![0.],vec![1.;12],vec![0.,1.,2.]] {
            for q in [0.,1.,3.,f64::MAX] {
                for k in 0..4 { parity(&times,q,k); }
            }
        }
    }
    #[test]
    fn invariant_capacity_threshold_and_random_parity() {
        let witness=[f64::from_bits(0x3fb999999999999a),f64::from_bits(0x3fe88887d5938c81)];
        let result=capacity(&witness,3.,0,None,false).unwrap();
        assert_eq!(result.0,2);
        assert!(result.2.classification_pairs>0);
        parity(&witness,3.,0);
        let mut seed=0xd1b54a32d192ed03u64;
        let mut next=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);seed>>32};
        for run in 0..600 {
            let m=(next()%35) as usize;
            let q=match run%7 {0=>0.,1=>1.,2=>3.,3=>1e-12,4=>1e12,_=>(next()%100) as f64/13.};
            let mut t=if run%4==0 {1e10} else {0.};
            let mut times=Vec::new();
            for _ in 0..m {
                t+=(next()%5) as f64 * if run%3==0 {1e-6} else {0.125};
                times.push(t);
            }
            parity(&times,q,(next()%5) as usize);
        }
        for delta in [-2i32,-1,0,1,2] {
            let x=1.-EPS;
            let y=f64::from_bits((x.to_bits() as i128+delta as i128) as u64);
            parity(&[0.,y],1.,1);
        }
    }
    #[test]
    fn invariant_cpython_sum_and_divmod() {
        assert_eq!(py_sum([PyNumber::Float(1e16),PyNumber::Float(1.),PyNumber::Float(-1e16)]).unwrap(),1.);
        assert_eq!(py_sum([PyNumber::Float(1e16),PyNumber::Int(1),PyNumber::Float(-1e16)]).unwrap(),0.);
        assert_eq!(py_sum([PyNumber::Int(3),PyNumber::Float(0.5),PyNumber::Int(2)]).unwrap(),5.5);
        assert_eq!(py_floor_div(0.9,0.1).unwrap(),8.);
        assert_eq!(py_mod(-0.1,0.3),0.19999999999999998);
        assert!(py_sum([PyNumber::Int(EXACT),PyNumber::Int(1)]).is_err());
    }
    #[test]
    fn invariant_signal_nonprogress_is_explicit() {
        let signal=(1.,0.5,0.);
        let mut steps=0;
        assert_eq!(green_time(signal,0.,2.,&mut steps).unwrap(),1.);
        assert_eq!(steps,4);
        let mut steps=0;
        assert!(green_time((1.,0.5,0.),1e16,1e16+4.,&mut steps).is_err());
    }
    fn fixture() -> Case {
        serde_json::from_value(json!({"law":"kinematic-wave-holes-finite-response","dt":1.,
            "wave_speed":5.,"groups":[[100.,10.,1.,1.,100.],[100.,10.,1.,1.,100.]],
            "classes":[[10.,2.,2.,4.,2.,1.,5.,1.,0.2,0.3,10.,0.,5.]],
            "paths":[[0,1]],"routes":[[0,0]],"signals":[null,null],
            "incoming":[[0],[1]],"offers":[[0.,1,0]],"events":[[1,0,1,10.,10.],[1,1,-1,20.,20.]]})).unwrap()
    }
    fn raw_fixture() -> Value {
        json!({"law":"kinematic-wave-holes-finite-response","dt":1.0,
            "wave_speed":5.0,"groups":[[100.0,10.0,1.0,1.0,100.0],[100.0,10.0,1.0,1.0,100.0]],
            "classes":[[10.0,2.0,2.0,4.0,2.0,1.0,5.0,1.0,0.2,0.3,10.0,0.0,5.0]],
            "paths":[[0,1]],"routes":[[0,0]],"signals":[null,null],
            "incoming":[[0],[1]],"offers":[[0.0,1,0]],
            "events":[[1,0,1,10.0,10.0],[1,1,-1,20.0,20.0]]})
    }
    #[test]
    fn invariant_raw_integer_timestamps_are_rejected_before_f64_conversion() {
        assert!(reject_retyped_integer_tokens(b"[-0]").is_err());
        assert!(reject_retyped_integer_tokens(br#"["-0", -0.0, 0]"#).is_ok());
        // Reviewer witnesses: exact integer duration1 was changed by eager f64
        // conversion into duration2 (false PASS) or duration0 (false violation).
        for (a,b,q) in [(9_007_199_254_740_993u64,9_007_199_254_740_994u64,0.5),
            (9_007_199_254_740_992u64,9_007_199_254_740_993u64,1.0),(10,11,1.0)] {
            let mut c=raw_fixture(); c["groups"][0][3]=json!(q);
            c["events"]=json!([[1,0,-1,a,a],[1,0,-1,b,b]]);
            let bytes=serde_json::to_vec(&vec![c]).unwrap();
            let error=parse_cases(&bytes).err().expect("integer time token must be rejected").to_string();
            assert!(error.contains("JSON float token"),"{error}");
        }
        // Oversized integer lexemes must not become Number::Float in serde_json.
        let c=raw_fixture(); let text=serde_json::to_string(&vec![c]).unwrap();
        let text=text.replacen("10.0,10.0", "18446744073709551616,18446744073709551616",1);
        let error=parse_cases(text.as_bytes()).err().expect("oversized integer must be rejected").to_string();
        assert!(error.contains("i64/u64"),"{error}");
    }
    #[test]
    fn invariant_raw_physical_schema_and_typed_footprints() {
        let mut c=raw_fixture(); c["classes"][0][12]=json!(5);
        let cases=parse_cases(&serde_json::to_vec(&vec![c]).unwrap()).unwrap();
        assert!(matches!(validate(&cases[0]).unwrap()[&1].footprint,PyNumber::Int(5)));
        assert!(audit_case(&cases[0],false).unwrap().counts.pass());
        for path in ["/dt","/wave_speed","/groups/0/0","/groups/0/2","/groups/0/3",
            "/groups/0/4","/classes/0/0","/offers/0/0","/events/0/3","/events/0/4"] {
            let mut c=raw_fixture(); *c.pointer_mut(path).unwrap()=json!(1);
            assert!(parse_cases(&serde_json::to_vec(&vec![c]).unwrap()).is_err(),"{path}");
        }
        for k in 0..3 {
            let mut c=raw_fixture(); c["signals"][0]=json!([2.0,1.0,0.0]);
            c["signals"][0][k]=json!(1);
            assert!(parse_cases(&serde_json::to_vec(&vec![c]).unwrap()).is_err());
        }
    }
    #[test]
    fn invariant_full_case_and_malformed_identity() {
        let c=fixture();
        assert!(audit_case(&c,false).unwrap().counts.pass());
        let mut c=fixture(); c.events[0].3=0.; c.events[0].4=0.;
        assert_eq!(audit_case(&c,false).unwrap().counts.source_causality,1);
        let mut c=fixture(); c.events[0].0=99;
        assert!(audit_case(&c,false).is_err());
        let mut c=fixture(); c.offers.push(c.offers[0]);
        assert!(audit_case(&c,false).is_err());
    }
}
