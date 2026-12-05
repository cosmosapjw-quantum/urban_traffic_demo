//! Read-only projection of hash-bound native fresh-run QIM receipts.
//! The envelopes describe sampled atoms, not integrated flux or physical density.
use crate::{require, Result};
use rayon::prelude::*;
use serde::de::{self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Number, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const MAX_SAMPLES: usize = 1440;
const EPS: f64 = 1e-6;
const FIELDS: &[&str] = &[
    "schema",
    "time_s",
    "step_s",
    "manifest_sha256",
    "executable_sha256",
    "model_identity",
    "original_identity",
    "run_spec",
    "product",
    "persons",
    "vehicles",
    "cargo_kg",
    "hourly",
    "series_per_minute",
    "car_travel_time_s",
    "road_totals",
    "road_ledger_by_class",
    "peak_rss_bytes",
    "wall_s",
];

// Reject duplicate keys in interpreted values instead of silently keeping the last.
struct Strict(Value);
struct StrictVisitor;
impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value with unique object keys")
    }
    fn visit_bool<E: de::Error>(self, x: bool) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::Bool(x)))
    }
    fn visit_i64<E: de::Error>(self, x: i64) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_u64<E: de::Error>(self, x: u64) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_f64<E: de::Error>(self, x: f64) -> std::result::Result<Strict, E> {
        Number::from_f64(x)
            .map(|n| Strict(Value::Number(n)))
            .ok_or_else(|| E::custom("nonfinite number"))
    }
    fn visit_str<E: de::Error>(self, x: &str) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_string<E: de::Error>(self, x: String) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_unit<E: de::Error>(self) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_none<E: de::Error>(self) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Strict, A::Error> {
        let mut v = Vec::new();
        while let Some(Strict(x)) = a.next_element()? {
            v.push(x);
        }
        Ok(Strict(Value::Array(v)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> std::result::Result<Strict, A::Error> {
        let mut m = Map::new();
        while let Some(k) = a.next_key::<String>()? {
            if m.contains_key(&k) {
                return Err(de::Error::custom(format!("duplicate key: {k}")));
            }
            m.insert(k, a.next_value::<Strict>()?.0);
        }
        Ok(Strict(Value::Object(m)))
    }
}
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

struct ProjectionSeed<'a> {
    fields: Option<&'a [&'a str]>,
}
impl<'de> DeserializeSeed<'de> for ProjectionSeed<'_> {
    type Value = Map<String, Value>;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<Self::Value, D::Error> {
        struct Project<'a> {
            fields: Option<&'a [&'a str]>,
        }
        impl<'de> Visitor<'de> for Project<'_> {
            type Value = Map<String, Value>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("native receipt object")
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut seen = HashSet::new();
                let mut m = Map::new();
                while let Some(k) = a.next_key::<String>()? {
                    if !seen.insert(k.clone()) {
                        return Err(de::Error::custom(format!("duplicate root key: {k}")));
                    }
                    if self.fields.is_none_or(|f| f.contains(&k.as_str())) {
                        m.insert(k, a.next_value::<Strict>()?.0);
                    } else {
                        a.next_value::<IgnoredAny>()?;
                    }
                }
                Ok(m)
            }
        }
        d.deserialize_map(Project {
            fields: self.fields,
        })
    }
}
struct HashReader<'a, R> {
    inner: R,
    hash: &'a mut Sha256,
    bytes: &'a mut u64,
}
impl<R: Read> Read for HashReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        *self.bytes += n as u64;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
}
fn digest_ok(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
pub(crate) fn read_selected(
    path: &Path,
    expected: &str,
    fields: Option<&[&str]>,
) -> Result<Map<String, Value>> {
    require(
        digest_ok(expected),
        "expected SHA-256 must be lowercase hexadecimal",
    )?;
    let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Explicit read budget for this first, bounded day-replay format.
    const MAX_BYTES: u64 = 64 * 1024 * 1024;
    require(
        f.metadata().map_err(|e| e.to_string())?.len() <= MAX_BYTES,
        "replay receipt exceeds 64 MiB",
    )?;
    let mut h = Sha256::new();
    let mut bytes = 0;
    let projection = {
        let mut d = serde_json::Deserializer::from_reader(BufReader::with_capacity(
            65536,
            HashReader {
                inner: f.take(MAX_BYTES + 1),
                hash: &mut h,
                bytes: &mut bytes,
            },
        ));
        let p = ProjectionSeed { fields }
            .deserialize(&mut d)
            .map_err(|e| format!("replay JSON: {e}"))?;
        d.end().map_err(|e| format!("replay JSON: {e}"))?;
        p
    };
    require(bytes <= MAX_BYTES, "replay receipt exceeds 64 MiB")?;
    require(
        format!("{:x}", h.finalize()) == expected,
        "source receipt SHA-256 mismatch",
    )?;
    Ok(projection)
}
fn read_projection(path: &Path, expected: &str) -> Result<Map<String, Value>> {
    read_selected(path, expected, Some(FIELDS))
}

#[derive(Clone, Copy)]
struct Sample {
    t: f64,
    atoms: u64,
    pending: u64,
}
#[derive(Serialize)]
struct Bin {
    samples: usize,
    first_s: f64,
    last_s: f64,
    atoms_min: u64,
    atoms_max: u64,
    pending_min: u64,
    pending_max: u64,
}
fn finite(v: &Value, label: &str) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite() && *x >= 0.0)
        .ok_or_else(|| format!("invalid nonnegative number: {label}"))
}
fn count(v: &Value, label: &str) -> Result<u64> {
    if let Some(x) = v.as_u64() {
        require(x <= (1u64 << 53), &format!("invalid exact count: {label}"))?;
        return Ok(x);
    }
    let x = finite(v, label)?;
    require(
        x <= 9007199254740992.0 && x.fract() == 0.0,
        &format!("invalid exact count: {label}"),
    )?;
    Ok(x as u64)
}
fn envelope(s: &[Sample]) -> Bin {
    let first = s[0];
    let (mut lo, mut hi, mut pl, mut ph) = (first.atoms, first.atoms, first.pending, first.pending);
    for x in &s[1..] {
        lo = lo.min(x.atoms);
        hi = hi.max(x.atoms);
        pl = pl.min(x.pending);
        ph = ph.max(x.pending);
    }
    Bin {
        samples: s.len(),
        first_s: first.t,
        last_s: s[s.len() - 1].t,
        atoms_min: lo,
        atoms_max: hi,
        pending_min: pl,
        pending_max: ph,
    }
}
fn project(
    mut m: Map<String, Value>,
    expected: &str,
    requested: usize,
    parallel: bool,
) -> Result<Value> {
    require(
        (1..=MAX_SAMPLES).contains(&requested),
        "bins must be in 1..=1440",
    )?;
    require(
        m.get("schema").and_then(Value::as_str) == Some("metroflow_qim_receipt_v1"),
        "requires native fresh-run QIM receipt",
    )?;
    for key in ["manifest_sha256", "executable_sha256"] {
        require(
            m.get(key).and_then(Value::as_str).is_some_and(digest_ok),
            &format!("missing/invalid {key}"),
        )?;
    }
    for key in ["model_identity", "original_identity", "run_spec"] {
        require(
            m.get(key)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            &format!("missing/invalid {key}"),
        )?;
    }
    let t = finite(m.get("time_s").unwrap_or(&Value::Null), "time_s")?;
    let dt = finite(m.get("step_s").unwrap_or(&Value::Null), "step_s")?;
    require(
        t > 0.0 && t <= 86400.0 && dt > 0.0,
        "requires a positive horizon of at most 86400 seconds and a positive step",
    )?;
    let series = m
        .remove("series_per_minute")
        .ok_or("missing minute series")?;
    let rows = series.as_array().ok_or("invalid minute series")?;
    require(
        rows.len() <= MAX_SAMPLES && rows.len() == ((t + EPS) / 60.0).floor() as usize,
        "missing or extra minute samples",
    )?;
    let hourly = m.remove("hourly").ok_or("missing native hourly ledger")?;
    let hours = hourly.as_array().ok_or("invalid native hourly ledger")?;
    require(
        hours.len() == (t / 3600.0).ceil() as usize,
        "missing or extra hourly bins",
    )?;
    let mut hour_max = Vec::with_capacity(hours.len());
    for (i, h) in hours.iter().enumerate() {
        require(
            count(&h["hour"], "hour")? == i as u64,
            "hourly bins out of order",
        )?;
        hour_max.push((
            count(&h["max_atoms_on_road"], "hour atoms")?,
            count(&h["max_pending"], "hour pending")?,
        ));
        for key in [
            "transfers",
            "sinks",
            "admissions",
            "max_node_iterations",
            "node_iterations",
        ] {
            count(&h[key], key)?;
        }
        finite(&h["wall_s"], "hour wall_s")?;
    }
    let mut samples = Vec::with_capacity(rows.len());
    for (i, r) in rows.iter().enumerate() {
        let a = r.as_array().ok_or("invalid minute row")?;
        require(a.len() == 7, "minute row must contain seven values")?;
        let ts = finite(&a[0], "minute time")?;
        require(
            (ts - 60.0 * (i + 1) as f64).abs() < EPS && ts <= t + EPS,
            "minute series not on complete ordered grid",
        )?;
        let atoms = count(&a[1], "atoms")?;
        let pending = count(&a[2], "pending")?;
        for x in &a[3..] {
            count(x, "outer-tick count")?;
        }
        let hour = i / 60;
        let (ha, hp) = *hour_max.get(hour).ok_or("minute without hourly bin")?;
        require(
            atoms <= ha && pending <= hp,
            "minute stock exceeds native hourly maximum",
        )?;
        samples.push(Sample {
            t: ts,
            atoms,
            pending,
        });
    }
    drop(series);
    let n = samples.len();
    let k = n.min(requested);
    let make = |j: usize| envelope(&samples[j * n / k..(j + 1) * n / k]);
    // Each disjoint bin is independently reduced; indexed collection preserves order.
    let bins: Vec<Bin> = if parallel {
        (0..k).into_par_iter().map(make).collect()
    } else {
        (0..k).map(make).collect()
    };
    let mut ledger = Map::new();
    for key in ["product", "persons", "vehicles", "cargo_kg"] {
        let v = m
            .remove(key)
            .ok_or_else(|| format!("missing native ledger {key}"))?;
        require(v.is_object(), &format!("invalid ledger {key}"))?;
        ledger.insert(key.to_owned(), v);
    }
    for key in ["car_travel_time_s", "road_totals", "road_ledger_by_class"] {
        if let Some(v) = m.remove(key) {
            ledger.insert(key.to_owned(), v);
        }
    }
    let mut out = json!({
        "schema":"metroflow_qim_replay_v1","source_schema":"metroflow_qim_receipt_v1",
        "scope":"read-only sampled atom envelopes and native hourly/terminal ledgers; not physical or release acceptance",
        "source_sha256":expected,"time_s":t,"step_s":dt,"sample_count":n,"bin_count":k,
        "bins":bins,"hourly":hourly,"ledger":ledger
    });
    for key in [
        "manifest_sha256",
        "executable_sha256",
        "model_identity",
        "original_identity",
        "run_spec",
        "peak_rss_bytes",
        "wall_s",
    ] {
        if let Some(v) = m.remove(key) {
            out[key] = v;
        }
    }
    Ok(out)
}
pub fn command(args: &[String]) -> Result<Value> {
    require(
        args.len() == 3 || (args.len() == 4 && args[3] == "--parallel"),
        "usage: metroflow qim-replay RECEIPT EXPECTED_SHA256 BINS [--parallel]",
    )?;
    let bins = args[2].parse::<usize>().map_err(|_| "invalid bin count")?;
    require(
        (1..=MAX_SAMPLES).contains(&bins),
        "bins must be in 1..=1440",
    )?;
    project(
        read_projection(Path::new(&args[0]), &args[1])?,
        &args[1],
        bins,
        args.len() == 4,
    )
}

#[cfg(test)]
mod benchmark {
    use super::*;
    use std::{hint::black_box, time::Instant};

    fn sources() -> Vec<(String, String)> {
        std::fs::read_to_string(std::env::var("Q05_INPUTS").unwrap())
            .unwrap()
            .lines()
            .map(|l| {
                let (hash, path) = l.split_once("  ").unwrap();
                (hash.into(), path.into())
            })
            .collect()
    }

    #[test]
    #[ignore = "explicit actual-input performance experiment"]
    fn actual_input_bench() {
        let mode = std::env::var("Q05_BENCH_MODE").unwrap();
        for (hash, path) in sources() {
            let expected = project(
                read_projection(Path::new(&path), &hash).unwrap(),
                &hash,
                72,
                false,
            )
            .unwrap();
            let mut timings = Vec::new();
            for _ in 0..9 {
                let t = Instant::now();
                let m = if mode == "full" {
                    let raw = std::fs::read(&path).unwrap();
                    assert_eq!(crate::sha(&raw), hash);
                    match serde_json::from_slice::<Value>(&raw).unwrap() {
                        Value::Object(m) => m,
                        _ => panic!("receipt root is not an object"),
                    }
                } else {
                    read_projection(Path::new(&path), &hash).unwrap()
                };
                let out = project(m, &hash, 72, mode == "parallel").unwrap();
                let bytes = serde_json::to_vec_pretty(&out).unwrap();
                timings.push(t.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(out, expected);
                black_box(bytes);
            }
            timings.sort_by(f64::total_cmp);
            println!(
                "{}",
                json!({"path":path,"mode":mode,"median_ms":timings[4],"min_ms":timings[0],"max_ms":timings[8],"trials":9,"exact_equal":true})
            );
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn vector_minmax(s: &[u32]) -> (u32, u32) {
        use std::arch::x86_64::*;
        let mut lo = _mm256_set1_epi32(-1);
        let mut hi = _mm256_setzero_si256();
        let mut chunks = s.chunks_exact(8);
        for c in &mut chunks {
            // Each chunk has eight initialized u32 values. Unaligned load is intentional.
            let x = unsafe { _mm256_loadu_si256(c.as_ptr().cast()) };
            lo = _mm256_min_epu32(lo, x);
            hi = _mm256_max_epu32(hi, x);
        }
        let (mut lows, mut highs) = ([0u32; 8], [0u32; 8]);
        unsafe {
            _mm256_storeu_si256(lows.as_mut_ptr().cast(), lo);
            _mm256_storeu_si256(highs.as_mut_ptr().cast(), hi);
        }
        let mut low = *lows.iter().min().unwrap();
        let mut high = *highs.iter().max().unwrap();
        for &x in chunks.remainder() {
            low = low.min(x);
            high = high.max(x);
        }
        (low, high)
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    #[ignore = "explicit SIMD candidate experiment; not production"]
    fn simd_candidate_bench() {
        if !std::is_x86_feature_detected!("avx2") {
            println!("{}", json!({"simd_candidate":"unavailable"}));
            return;
        }
        for (hash, path) in sources() {
            let m = read_projection(Path::new(&path), &hash).unwrap();
            let samples: Vec<Sample> = m["series_per_minute"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| Sample {
                    t: r[0].as_f64().unwrap(),
                    atoms: count(&r[1], "atoms").unwrap(),
                    pending: count(&r[2], "pending").unwrap(),
                })
                .collect();
            assert!(samples
                .iter()
                .all(|x| x.atoms <= u32::MAX as u64 && x.pending <= u32::MAX as u64));
            let n = samples.len();
            let expected: Vec<_> = (0..72)
                .map(|j| {
                    let x = envelope(&samples[j * n / 72..(j + 1) * n / 72]);
                    (x.atoms_min, x.atoms_max, x.pending_min, x.pending_max)
                })
                .collect();
            let scalar = || {
                (0..72)
                    .map(|j| {
                        let x = envelope(&samples[j * n / 72..(j + 1) * n / 72]);
                        (x.atoms_min, x.atoms_max, x.pending_min, x.pending_max)
                    })
                    .collect::<Vec<_>>()
            };
            // Include AoS-to-SoA conversion in candidate cost; no amortization assumption.
            let vector = || {
                let a: Vec<u32> = samples.iter().map(|x| x.atoms as u32).collect();
                let p: Vec<u32> = samples.iter().map(|x| x.pending as u32).collect();
                (0..72)
                    .map(|j| {
                        let range = j * n / 72..(j + 1) * n / 72;
                        // AVX2 runtime feature check above; all slices nonempty and bounded.
                        let (al, ah) = unsafe { vector_minmax(&a[range.clone()]) };
                        let (pl, ph) = unsafe { vector_minmax(&p[range]) };
                        (al as u64, ah as u64, pl as u64, ph as u64)
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(scalar(), expected);
            assert_eq!(vector(), expected);
            let mut st = Vec::new();
            let mut vt = Vec::new();
            for _ in 0..5 {
                let t = Instant::now();
                for _ in 0..2000 {
                    black_box(scalar());
                }
                st.push(t.elapsed().as_secs_f64() * 1000.0 / 2000.0);
                let t = Instant::now();
                for _ in 0..2000 {
                    black_box(vector());
                }
                vt.push(t.elapsed().as_secs_f64() * 1000.0 / 2000.0);
            }
            st.sort_by(f64::total_cmp);
            vt.sort_by(f64::total_cmp);
            println!(
                "{}",
                json!({"path":path,"simd_candidate":"avx2_u32","exact_equal":true,"scalar_median_ms":st[2],"simd_including_pack_median_ms":vt[2],"repetitions_per_trial":2000,"trials":5,"production_enabled":false})
            );
        }
    }
}
