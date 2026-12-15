//! Explicit bounded kernel measurement, never an automatic city campaign.
//! Old and cached consumers see the exact same dictionary and fraction.
use super::*;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::time::Instant;

const PREFIX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/akm4_existing_e8_20261130/C07_prefix.json"
));
const PREFIX_SHA256: &str = "b863fe621d90755a3519a91d963c16537b4d9319a45024c007db919f298509a6";
const FACTORS: [f64; 2] = [0.3, 0.7];

#[derive(Deserialize)]
struct Witness {
    row_count: usize,
    first_rows: Vec<[u64; 6]>,
    second_rows: Vec<[u64; 6]>,
}
#[derive(Deserialize)]
struct Side {
    state_time_s: f64,
    nonproportional_witness: Witness,
    proportional_witness: Witness,
}
#[derive(Deserialize)]
struct Prefix {
    before: Side,
    rejected: Side,
}
struct Case {
    name: String,
    provenance: &'static str,
    parts: PacketParts,
}
fn bits(p: Part) -> [u64; 6] {
    [
        p.tag as u64,
        p.offset as u64,
        p.mass.to_bits(),
        p.birth.to_bits(),
        p.a.0,
        p.b.0,
    ]
}
fn decoded_dictionary(rows: &[[u64; 6]]) -> PacketParts {
    assert!(!rows.is_empty());
    let a = PackedTime::new(Some(f64::from_bits(rows[0][4]))).unwrap();
    let b = PackedTime::new(Some(f64::from_bits(rows[0][5]))).unwrap();
    let mut lookup = BTreeMap::<(u64, u64), u8>::new();
    let mut keys = Vec::with_capacity(rows.len());
    let mut codes = Vec::with_capacity(rows.len());
    let mut values = Vec::new();
    for r in rows {
        assert_eq!((r[4], r[5]), (a.0, b.0));
        let m = f64::from_bits(r[2]);
        let birth = f64::from_bits(r[3]);
        assert!(m.is_finite() && m > 0.0 && finite_nonnegative(birth));
        let pair = (r[2], r[3]);
        let code = if let Some(&code) = lookup.get(&pair) {
            code
        } else {
            let code = u8::try_from(values.len()).expect("at most 256 distinct pairs");
            lookup.insert(pair, code);
            values.push((m, birth));
            code
        };
        keys.push((u32::try_from(r[0]).unwrap(), u32::try_from(r[1]).unwrap()));
        codes.push(code);
    }
    let parts = PacketParts::DictionaryKeys {
        a,
        b,
        keys: Arc::new(keys),
        moments: Arc::new(v1_moment_dict::MomentDict {
            codes: Arc::new(codes),
            values,
        }),
    };
    assert_eq!(parts.iter().map(bits).collect::<Vec<_>>(), rows);
    parts
}
fn cases() -> Vec<Case> {
    assert_eq!(
        format!("{:x}", Sha256::digest(PREFIX.as_bytes())),
        PREFIX_SHA256
    );
    let doc: Prefix = serde_json::from_str(PREFIX).unwrap();
    let mut result = Vec::new();
    for (label, side, time, provenance) in [
        (
            "valid_before",
            &doc.before,
            25750.0,
            "original valid 25750 decoded witness; dictionary reencoded for this kernel",
        ),
        (
            "rejected",
            &doc.rejected,
            25760.0,
            "actual rejected 25760 decoded witness; dictionary reencoded for this kernel",
        ),
    ] {
        assert_eq!(side.state_time_s, time);
        for (kind, witness) in [
            ("nonproportional", &side.nonproportional_witness),
            ("proportional", &side.proportional_witness),
        ] {
            for (head, rows) in [
                ("first", &witness.first_rows),
                ("second", &witness.second_rows),
            ] {
                assert_eq!(rows.len(), witness.row_count);
                result.push(Case {
                    name: format!("{label}_{kind}_{head}"),
                    provenance,
                    parts: decoded_dictionary(rows),
                });
            }
        }
    }
    for (n, k) in [
        (16usize, 2usize),
        (128, 2),
        (4096, 8),
        (65536, 64),
        (256, 256),
    ] {
        let rows: Vec<_> = (0..n)
            .map(|i| {
                let j = i % k;
                let mass = (j + 1) as f64 / 65536.0;
                let birth = mass * ((j % 8) as f64 + 0.25);
                [
                    i as u64,
                    (i % 7) as u64,
                    mass.to_bits(),
                    birth.to_bits(),
                    0.0f64.to_bits(),
                    1.0f64.to_bits(),
                ]
            })
            .collect();
        result.push(Case {
            name: format!("synthetic_n{n}_k{k}"),
            provenance: "synthetic repeated-value cost discriminator; no city interpretation",
            parts: decoded_dictionary(&rows),
        });
    }
    assert_eq!(result.len(), 13);
    result
}

// Bounded deterministic route-like projection for count and destination work.
// This is intentionally not a claim to reproduce an unavailable road registry.
fn destination(p: &Part) -> Option<u64> {
    (p.tag & 3 != 3).then_some(((p.tag % 17) + p.offset) as u64)
}
fn mix(h: u64, x: u64) -> u64 {
    h.rotate_left(9).wrapping_add(x) ^ 0x9e3779b97f4a7c15
}

/// Five passes matching the shape of the production source consumers:
/// incoming count, destination stream, trace count, original ordered fsum,
/// then all event-source fields. The original f64 reduction is not regrouped.
#[inline]
fn consumers<F, I>(rows: F) -> [u64; 5]
where
    F: Fn() -> I,
    I: Iterator<Item = Part>,
{
    let incoming = rows().filter(|p| destination(p).is_some()).count() as u64;
    let destinations = rows().filter_map(|p| destination(&p)).fold(0u64, mix);
    let trace_count = rows().count() as u64;
    let mass_sum = sum(rows().map(|p| p.mass)).to_bits();
    let event_fields = rows().fold(0u64, |h, p| bits(p).into_iter().fold(h, mix));
    [incoming, destinations, trace_count, mass_sum, event_fields]
}

fn timed(parts: &PacketParts, repeats: usize, cached: bool) -> (u64, Vec<[u64; 5]>) {
    // Observation storage is allocated before timing identically for both arms.
    let mut checksums = Vec::with_capacity(repeats);
    let started = Instant::now();
    for repeat in 0..repeats {
        let source = black_box(parts);
        let fraction = black_box(FACTORS[repeat % FACTORS.len()]);
        let output = if cached {
            // Include safe scratch initialization and cache construction for
            // every service invocation, even though production can reuse it.
            let mut scratch = v1_served_view::Scratch::new();
            let view = v1_served_view::View::new(source, fraction, Some(&mut scratch));
            consumers(|| view.iter())
        } else {
            consumers(|| served_parts(source, fraction))
        };
        checksums.push(black_box(output));
    }
    let elapsed = u64::try_from(started.elapsed().as_nanos()).unwrap();
    (elapsed, checksums)
}

fn timed_reuse(parts: &PacketParts, repeats: usize) -> (u64, Vec<[u64; 5]>) {
    // Match timed(): only observation storage is allocated before the timer.
    let mut checksums = Vec::with_capacity(repeats);
    let started = Instant::now();
    // Production reuses one scratch across service invocations in a Road.step.
    // This kernel reuses it across this arm's repetitions for one encoded packet.
    let mut scratch = v1_served_view::Scratch::new();
    for repeat in 0..repeats {
        let source = black_box(parts);
        let fraction = black_box(FACTORS[repeat % FACTORS.len()]);
        // Rebuild the scaled values for the current fraction on every service.
        let view = v1_served_view::View::new(source, fraction, Some(&mut scratch));
        let output = consumers(|| view.iter());
        checksums.push(black_box(output));
    }
    let elapsed = u64::try_from(started.elapsed().as_nanos()).unwrap();
    (elapsed, checksums)
}

#[test]
#[ignore = "explicit bounded performance measurement"]
fn measured_served_view() {
    assert!(
        !crate::v1_trace::enabled(),
        "kernel timing requires native tracing disabled"
    );
    let order = std::env::var("METROFLOW_SERVED_BENCH_ORDER")
        .unwrap_or_else(|_| "0".to_string())
        .parse::<usize>()
        .expect("benchmark order is 0 or 1");
    assert!(order <= 1);
    let reuse = std::env::var("METROFLOW_SERVED_BENCH_REUSE")
        .unwrap_or_else(|_| "0".to_string())
        .parse::<usize>()
        .expect("benchmark scratch reuse is 0 or 1");
    assert!(reuse <= 1);
    let reuse_scratch = reuse == 1;
    let mut reports = Vec::new();
    for (index, case) in cases().into_iter().enumerate() {
        let (n, k, dictionary_bytes) = match &case.parts {
            PacketParts::DictionaryKeys { moments, .. } => {
                (moments.len(), moments.values.len(), moments.payload_bytes())
            }
            _ => unreachable!(),
        };
        let repeats = 1_000_000usize.div_ceil(n).clamp(32, 20_000);
        let mut expected = Vec::new();
        for &f in &FACTORS {
            let old: Vec<_> = served_parts(&case.parts, f).map(bits).collect();
            let mut scratch = v1_served_view::Scratch::new();
            let view = v1_served_view::View::new(&case.parts, f, Some(&mut scratch));
            assert!(view.is_cached());
            assert_eq!(
                old,
                view.iter().map(bits).collect::<Vec<_>>(),
                "six-field equality before timing: {}",
                case.name
            );
            let oracle = consumers(|| served_parts(&case.parts, f));
            assert_eq!(oracle, consumers(|| view.iter()));
            expected.push(oracle);
        }
        let cached_first = (index + order) % 2 == 1;
        let measure_cached = || {
            if reuse_scratch {
                timed_reuse(&case.parts, repeats)
            } else {
                timed(&case.parts, repeats, true)
            }
        };
        let (old, cached) = if cached_first {
            let cached = measure_cached();
            let old = timed(&case.parts, repeats, false);
            (old, cached)
        } else {
            let old = timed(&case.parts, repeats, false);
            let cached = measure_cached();
            (old, cached)
        };
        assert_eq!(old.1.len(), repeats);
        assert_eq!(cached.1.len(), repeats);
        for (repeat, (a, b)) in old.1.iter().zip(&cached.1).enumerate() {
            assert_eq!(a, b, "{} repetition {repeat}", case.name);
            assert_eq!(*a, expected[repeat % FACTORS.len()]);
        }
        assert!(old.0 > 0 && cached.0 > 0);
        let digest = old.1.iter().flat_map(|x| x.iter().copied()).fold(0u64, mix);
        reports.push(json!({
            "case":case.name,"provenance":case.provenance,"rows":n,"dictionary_values":k,
            "dictionary_moment_payload_bytes":dictionary_bytes,"repeats":repeats,
            "scratch_initializations_per_cached_arm":if reuse_scratch {1} else {repeats},
            "logical_input_rows_per_arm":repeats*n,"logical_input_rows_five_views_per_arm":5*repeats*n,
            "fraction_bits":FACTORS.map(f64::to_bits),"cached_first":cached_first,
            "original_ns":old.0,"cached_ns":cached.0,"original_over_cached":old.0 as f64/cached.0 as f64,
            "original_ns_per_service":old.0 as f64/repeats as f64,"cached_ns_per_service":cached.0 as f64/repeats as f64,
            "full_six_field_equality_before_timing":true,"per_repeat_consumer_digest_equal":true,
            "deterministic_consumer_digest":format!("{digest:016x}")
        }));
    }
    println!(
        "METROFLOW_SERVED_VIEW_KERNEL_BENCH {}",
        json!({
            "scope":"same encoded packet and fraction; five serial consumer-shaped traversals; kernel only, not complete Road.step or city throughput",
            "source_sha256":PREFIX_SHA256,"arch":std::env::consts::ARCH,"os":std::env::consts::OS,
            "order_offset":order,"cases":reports,"scratch_payload_bytes":std::mem::size_of::<v1_served_view::Scratch>(),
            "conservative_workspace_charge":v1_served_view::WORKSPACE_BYTES,
            "scratch_initialization_and_view_construction_timed_per_service":!reuse_scratch,
            "scratch_initialization_timed":true,"view_construction_timed_per_service":true,
            "scratch_reuse_enabled":reuse_scratch,
            "reuse_scope":if reuse_scratch {"one Scratch per timed cached arm, reused across repeats for one encoded packet"} else {"none; one Scratch per service repetition"},
            "excluded":"fixture parse/reencoding, observation-vector allocation, equality checks and process startup; parent records separate fresh-process timing",
            "interpretation":"single-process paired measurements; repeated fresh-process medians required before any performance selection"
        })
    );
}
