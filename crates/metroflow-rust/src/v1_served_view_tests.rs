//! Pre-change characterization for the existing E8 service consumer.
//! Frozen witnesses contain decoded rows, not captured DictionaryKeys layouts.
//! All reencoding below is test-only and retains every row and ordinal.
use super::*;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

const PREFIX: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/akm4_existing_e8_20261130/C07_prefix.json"
));
const PREFIX_SHA256: &str = "b863fe621d90755a3519a91d963c16537b4d9319a45024c007db919f298509a6";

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

fn six(p: Part) -> [u64; 6] {
    [
        p.tag as u64,
        p.offset as u64,
        p.mass.to_bits(),
        p.birth.to_bits(),
        p.a.0,
        p.b.0,
    ]
}
fn event_bits(e: EventRow) -> [u64; 7] {
    [
        e.0 as u64,
        e.1 as u64,
        e.2.map_or(u64::MAX, |j| j as u64),
        e.3.to_bits(),
        e.4.to_bits(),
        e.5.to_bits(),
        e.6.to_bits(),
    ]
}
fn decode_frozen(rows: &[[u64; 6]]) -> Vec<Part> {
    rows.iter()
        .map(|r| {
            let a = PackedTime::new(Some(f64::from_bits(r[4]))).unwrap();
            let b = PackedTime::new(Some(f64::from_bits(r[5]))).unwrap();
            let p = Part {
                tag: usize::try_from(r[0]).unwrap(),
                offset: usize::try_from(r[1]).unwrap(),
                mass: f64::from_bits(r[2]),
                birth: f64::from_bits(r[3]),
                a,
                b,
            };
            assert!(p.mass.is_finite() && p.mass > 0.0 && finite_nonnegative(p.birth));
            assert_eq!(six(p), *r);
            p
        })
        .collect()
}

/// Exact first-occurrence bit dictionary. Unlike the production planner this
/// test constructor intentionally permits a dictionary that is not economical.
fn dictionary(rows: &[Part]) -> PacketParts {
    let first = rows.first().expect("nonempty fixture");
    assert!(rows
        .iter()
        .all(|p| (p.a.0, p.b.0) == (first.a.0, first.b.0)));
    let mut seen = BTreeMap::<(u64, u64), u8>::new();
    let mut values = Vec::new();
    let mut codes = Vec::with_capacity(rows.len());
    let mut keys = Vec::with_capacity(rows.len());
    for p in rows {
        let bits = (p.mass.to_bits(), p.birth.to_bits());
        let code = if let Some(&code) = seen.get(&bits) {
            code
        } else {
            let code =
                u8::try_from(values.len()).expect("fixture dictionary has at most 256 values");
            seen.insert(bits, code);
            values.push((p.mass, p.birth));
            code
        };
        codes.push(code);
        keys.push((
            u32::try_from(p.tag).unwrap(),
            u32::try_from(p.offset).unwrap(),
        ));
    }
    PacketParts::DictionaryKeys {
        a: first.a,
        b: first.b,
        keys: Arc::new(keys),
        moments: Arc::new(v1_moment_dict::MomentDict {
            codes: Arc::new(codes),
            values,
        }),
    }
}

#[test]
fn frozen_e8_eight_decoded_heads_preserve_all_served_bits() {
    assert_eq!(
        format!("{:x}", Sha256::digest(PREFIX.as_bytes())),
        PREFIX_SHA256
    );
    let doc: Prefix = serde_json::from_str(PREFIX).unwrap();
    let factors = [0.0, -0.0, 1.0, 0.3, 0.7, 0.5, f64::from_bits(1)];
    let mut checked = 0usize;
    let mut emitted_rows = 0usize;
    let mut cached_cases = 0usize;
    let mut scratch = v1_served_view::Scratch::new();
    let mut reports = Vec::new();
    for (name, side, time) in [
        ("before", &doc.before, 25750.0),
        ("rejected", &doc.rejected, 25760.0),
    ] {
        assert_eq!(side.state_time_s, time);
        for (kind, witness) in [
            ("nonproportional", &side.nonproportional_witness),
            ("proportional", &side.proportional_witness),
        ] {
            for (which, bits) in [
                ("first", &witness.first_rows),
                ("second", &witness.second_rows),
            ] {
                assert_eq!(bits.len(), witness.row_count);
                let rows = decode_frozen(bits);
                let mixed = PacketParts::Mixed(Arc::new(rows.clone()));
                let coded = dictionary(&rows);
                assert_eq!(coded.iter().map(six).collect::<Vec<_>>(), *bits);
                let unique = match &coded {
                    PacketParts::DictionaryKeys { moments, .. } => moments.values.len(),
                    _ => unreachable!(),
                };
                for &f in &factors {
                    let eager = portion(&mixed, f).unwrap();
                    let expected: Vec<_> = eager.iter().copied().map(six).collect();
                    let scalar: Vec<_> = served_parts(&mixed, f).map(six).collect();
                    let decoded: Vec<_> = served_parts(&coded, f).map(six).collect();
                    let view = v1_served_view::View::new(&coded, f, Some(&mut scratch));
                    assert!(view.is_cached());
                    assert_eq!(view.iter().map(six).collect::<Vec<_>>(), expected);
                    assert_eq!(
                        view.iter().map(six).collect::<Vec<_>>(),
                        expected,
                        "repeat traversal must not consume the cache"
                    );
                    assert_eq!(
                        sum(view.iter().map(|p| p.mass)).to_bits(),
                        sum(eager.iter().map(|p| p.mass)).to_bits()
                    );
                    assert_eq!(
                        sum(view.iter().map(|p| p.birth)).to_bits(),
                        sum(eager.iter().map(|p| p.birth)).to_bits()
                    );
                    cached_cases += 1;
                    assert_eq!(
                        expected, scalar,
                        "original eager/streamed {name}/{kind}/{which}"
                    );
                    assert_eq!(
                        expected,
                        decoded,
                        "dictionary decoded {name}/{kind}/{which} factor bits {}",
                        f.to_bits()
                    );
                    assert_eq!(
                        sum(eager.iter().map(|p| p.mass)).to_bits(),
                        sum(served_parts(&coded, f).map(|p| p.mass)).to_bits()
                    );
                    assert_eq!(
                        sum(eager.iter().map(|p| p.birth)).to_bits(),
                        sum(served_parts(&coded, f).map(|p| p.birth)).to_bits()
                    );
                    checked += 1;
                    emitted_rows += expected.len();
                }
                reports.push(json!({"side":name,"kind":kind,"head":which,"time_s":time,"rows":rows.len(),"distinct_bit_pairs":unique}));
            }
        }
    }
    assert_eq!(reports.len(), 8);
    assert_eq!(checked, 56);
    assert_eq!(cached_cases, 56);
    println!(
        "METROFLOW_SERVED_VIEW_CHARACTERIZATION {}",
        json!({
            "scope":"eight frozen decoded heads; exact test reencoding, not original dictionary layout or whole-city replay",
            "source_sha256":PREFIX_SHA256,"heads":reports,"factor_bits":factors.map(f64::to_bits),
            "head_factor_cases":checked,"cached_head_factor_cases":cached_cases,"emitted_rows_compared":emitted_rows,"all_six_field_bits_equal":true,
            "original_ordered_mass_and_birth_sums_equal":true
        })
    );
}

fn warm_road(tags: usize) -> V1Road {
    let mut groups = vec![vec![10.0, 10.0, 2.0, 2.0, 200.0, 1.0]; 2];
    groups[1][2] = 0.125; // 1.25 vehicle-equivalents per 10 s: forces a partial head.
    let mut road = V1Road::new(
        "served-dictionary-physical-characterization".into(),
        10.0,
        groups,
        vec![Some((100.0, 50.0, 50.0)), None],
        (0..tags).map(|_| (vec![0, 1], 0)).collect(),
        vec![vec![
            10.0, 2.0, 2.0, 4.0, 2.0, 1.0, 5.0, 1.0, 0.2, 0.3, 10.0, 0.0, 5.0,
        ]],
        vec![vec![0], vec![1]],
        vec![],
        100000,
        None,
        true,
    )
    .unwrap();
    road.set_phase_storage_budget(64 * 1024 * 1024).unwrap();
    let offers = (0..tags)
        .map(|i| {
            (
                i,
                if i % 2 == 0 { 0.0625 } else { 0.125 },
                0.0,
                Some(0.0),
                Some(0.0),
            )
        })
        .collect();
    road.owned_step(10.0, offers).unwrap();
    for _ in 0..4 {
        road.owned_step(10.0, vec![]).unwrap();
    }
    assert_eq!(road.state.t, 50.0);
    assert_eq!(
        road.state.cells[0].packets.len(),
        1,
        "red signal retains one complete point-source head"
    );
    assert_eq!(road.state.cells[0].packets[0].parts.len(), tags);
    road.check_state(&road.state).unwrap();
    road
}

/// Before each paired step, reencode only homogeneous packet backing. This
/// deliberately exercises both consumer representations without process-wide
/// environment changes or reliance on an automatic production packing choice.
fn reencode_state(state: &mut RoadState, coded: bool) -> (usize, usize) {
    let mut packets = 0;
    let mut count = 0;
    for p in state
        .cells
        .iter_mut()
        .flat_map(|c| c.packets.iter_mut())
        .chain(state.pending.iter_mut().flatten())
    {
        let rows: Vec<_> = p.parts.iter().collect();
        if rows.is_empty() {
            continue;
        }
        let (a, b) = (rows[0].a, rows[0].b);
        if !rows.iter().all(|r| (r.a.0, r.b.0) == (a.0, b.0)) {
            continue;
        }
        p.parts = if coded {
            dictionary(&rows)
        } else {
            PacketParts::Uniform {
                a,
                b,
                rows: Arc::new(rows.iter().copied().map(compact_core_part).collect()),
            }
        };
        packets += 1;
        count += rows.len();
    }
    (packets, count)
}
fn expanded_snapshot(road: &V1Road, state: &RoadState) -> Vec<u8> {
    let mut bytes = Vec::new();
    road.write_snapshot_codec_version(&mut bytes, state, false, false)
        .unwrap();
    bytes
}

#[test]
fn paired_full_road_steps_preserve_partial_service_events_and_expanded_state() {
    let mut reports = Vec::new();
    for tags in [32usize, 128] {
        let road = warm_road(tags);
        let mut raw = road.state.clone();
        let mut coded = raw.clone();
        let mut events_checked = 0usize;
        let mut dictionary_packet_steps = 0usize;
        let mut dictionary_row_steps = 0usize;
        let mut cache_dispatch_step_pairs = 0usize;
        let mut partial_witness = None;
        let mut per_step = Vec::new();
        for step in 0..16 {
            reencode_state(&mut raw, false);
            let (packets, rows) = reencode_state(&mut coded, true);
            dictionary_packet_steps += packets;
            dictionary_row_steps += rows;
            let raw_dispatch = raw
                .cells
                .iter()
                .flat_map(|c| &c.packets)
                .any(|p| matches!(p.parts, PacketParts::DictionaryKeys { .. }));
            let cached_dispatch = coded
                .cells
                .iter()
                .flat_map(|c| &c.packets)
                .any(|p| matches!(p.parts, PacketParts::DictionaryKeys { .. }));
            assert!(!raw_dispatch, "raw side contains no dictionary");
            if step == 0 {
                assert!(
                    cached_dispatch,
                    "first partial serve must exercise the explicit cached test helper"
                );
            }
            cache_dispatch_step_pairs += usize::from(cached_dispatch);
            road.check_state(&raw).unwrap();
            road.check_state(&coded).unwrap();
            assert_eq!(
                expanded_snapshot(&road, &raw),
                expanded_snapshot(&road, &coded)
            );
            let old_head = if step == 0 {
                raw.cells[0].packets[0].parts.iter().collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            let (next_raw, raw_events) = road.step_state(&raw, 10.0, vec![], None).unwrap();
            let (next_default_coded, default_events) =
                road.step_state(&coded, 10.0, vec![], None).unwrap();
            let (next_coded, coded_events) = if cached_dispatch {
                road.step_state_cached(&coded, 10.0, vec![], None).unwrap()
            } else {
                road.step_state(&coded, 10.0, vec![], None).unwrap()
            };
            assert_eq!(
                default_events.iter().map(event_bits).collect::<Vec<_>>(),
                coded_events.iter().map(event_bits).collect::<Vec<_>>()
            );
            assert_eq!(
                expanded_snapshot(&road, &next_default_coded),
                expanded_snapshot(&road, &next_coded)
            );
            let a: Vec<_> = raw_events.iter().map(event_bits).collect();
            let b: Vec<_> = coded_events.iter().map(event_bits).collect();
            assert_eq!(
                a, b,
                "all seven event fields must retain bits at step {step}, tags {tags}"
            );
            assert_eq!(
                expanded_snapshot(&road, &next_raw),
                expanded_snapshot(&road, &next_coded),
                "full expanded state at step {step}, tags {tags}"
            );
            road.check_state(&next_raw).unwrap();
            road.check_state(&next_coded).unwrap();
            if step == 0 {
                let sent: Vec<_> = raw_events
                    .iter()
                    .filter(|e| e.1 == 0 && e.2 == Some(1))
                    .collect();
                assert_eq!(sent.len(), tags, "every first-head ordinal must be served");
                let total_sent = sum(sent.iter().map(|e| e.3));
                let total_head = sum(old_head.iter().map(|p| p.mass));
                assert!(
                    total_sent > 0.0 && total_sent < total_head,
                    "a positive proper partial service is required"
                );
                assert!(
                    !next_raw.cells[0].packets.is_empty(),
                    "partial service must retain the remainder"
                );
                for event in &sent {
                    let p = old_head.iter().find(|p| p.tag == event.0).unwrap();
                    assert!(event.3 > 0.0 && event.3 < p.mass);
                }
                let e = sent[0];
                let p = old_head.iter().find(|p| p.tag == e.0).unwrap();
                partial_witness = Some(
                    json!({"source_row":six(*p),"event":event_bits(e),"head_mass":total_head,"transferred_mass":total_sent,"fraction_from_totals":total_sent / total_head,"partial_event_rows":sent.len()}),
                );
            }
            events_checked += a.len();
            per_step.push(json!({"time_s":next_raw.t,"events":a.len(),"dictionary_packets_before":packets,"dictionary_rows_before":rows,"explicit_cache_helper_used":cached_dispatch,"expanded_snapshot_bytes":expanded_snapshot(&road,&next_raw).len()}));
            raw = next_raw;
            coded = next_coded;
        }
        assert!(events_checked > 0 && dictionary_row_steps >= tags && partial_witness.is_some());
        assert!(cache_dispatch_step_pairs > 0);
        reports.push(json!({"tags":tags,"paired_steps":16,"start_s":50,"end_s":raw.t,"events_compared":events_checked,"dictionary_packet_steps":dictionary_packet_steps,"dictionary_row_steps":dictionary_row_steps,"cache_dispatch_step_pairs":cache_dispatch_step_pairs,"partial_service":partial_witness,"steps":per_step,"final_totals_bits":raw.totals.map(f64::to_bits)}));
    }
    println!(
        "METROFLOW_SERVED_VIEW_ROAD_CHARACTERIZATION {}",
        json!({
            "scope":"two-cell default consumer vs explicit test-only cache; default dictionary, raw and cached state/events all compared; not a city run",
            "cases":reports,"paired_steps":32,"all_event_bits_equal":true,"all_expanded_snapshots_byte_equal":true
        })
    );
}

#[test]
fn cached_workspace_is_charged_once_and_survives_receiving_credit() {
    let road = warm_road(128);
    let mut state = road.state.clone();
    let (packets, rows) = reencode_state(&mut state, true);
    assert!(packets > 0 && rows == 128);
    let charge = v1_served_view::WORKSPACE_BYTES;
    let mut original = road.work_budget(&state, &[], None, 0).unwrap();
    let mut cached = road.work_budget(&state, &[], None, charge).unwrap();
    assert_eq!(cached.base.checked_sub(original.base), Some(charge));
    assert_eq!(
        cached.transfer_exclusive_cell_scratch,
        original.transfer_exclusive_cell_scratch
    );
    assert_eq!(cached.limit, original.limit);
    let stats = state.debug_stats();
    let observation = road.source_observation_reserve(&state, &stats);
    let old_owner = state
        .retained_storage_bytes()
        .max(road.retained_input_bytes);
    let old_floor = receiving_lifetime_floor_bytes(
        original.base,
        original.transfer_exclusive_cell_scratch,
        observation,
        old_owner,
        old_owner,
    )
    .unwrap();
    let cached_floor = receiving_lifetime_floor_bytes(
        cached.base,
        cached.transfer_exclusive_cell_scratch,
        observation,
        old_owner,
        old_owner,
    )
    .unwrap();
    assert_eq!(
        cached_floor.checked_sub(old_floor),
        Some(charge),
        "expiring source/combination scratch must not credit the still-live service cache"
    );

    // Use the same existing full-base guard phase and exactly the same cap.
    // The cached path is allowed to reject where the old path fitted; no
    // numeric cap or old charge is relaxed to accommodate the new table.
    let cap = cached.base.checked_sub(1).unwrap();
    original.limit = Some(cap);
    cached.limit = Some(cap);
    assert_eq!(original.limit, cached.limit);
    original.require(0, "entry interval split").unwrap();
    let error = cached.require(0, "entry interval split").unwrap_err();
    assert_eq!(error.kind, crate::core_error::ErrorKind::Resource);
    assert!(error.message.contains("entry interval split"));
    assert_eq!(cached.base - original.base, charge);
    println!(
        "METROFLOW_SERVED_VIEW_BUDGET {}",
        json!({
            "scope":"same-state native work_budget and existing full-base receiving guard; no city execution",
            "fixture_rows":rows,"scratch_payload_bytes":std::mem::size_of::<v1_served_view::Scratch>(),
            "conservative_workspace_bytes":charge,"original_base":original.base,"cached_base":cached.base,
            "original_receiving_floor":old_floor,"cached_receiving_floor":cached_floor,
            "shared_cap":cap,"original_guard_pass":true,"cached_guard_kind":"Resource",
            "cached_guard_message":error.message,"same_cap":true,"receiving_credit_preserves_charge":true
        })
    );
}
