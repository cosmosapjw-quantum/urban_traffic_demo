//! C07 comprehensive frame-audit negative/positive matrix & side-output contract tests.
use metroflow_control::qim_exec_replay::required_artifact_set_with_sides;
use metroflow_control::qim_frame_audit::audit_frames_strict;
use serde_json::{json, Value};

fn base_pair(count: usize, legacy_95: bool, folded: bool) -> (Value, Value) {
    let mut sp = json!({
        "link_count": 2,
        "frames": [],
        "unobserved_digest_times_s": if legacy_95 { json!([86400.0]) } else { json!([]) }
    });
    let mut day = json!({
        "series_per_minute": [],
        "state_digests": []
    });
    if folded {
        day["transit_row_parent_links"] = json!([1]);
        day["transit_row_orig_cells"] = json!(2);
    }
    let mut ent1 = 0.0_f64;
    let mut ex1 = 0.0_f64;
    let mut prev_m1 = 0.0_f64;
    for i in 1..=count {
        let t = i as f64 * 900.0;
        let sha = format!("{i:064x}");
        let use_delta = i % 2 == 0;
        let (rows, cells, max_atoms, nonempty, total_atoms, total_pending) = if folded {
            // Link 0: mass 2, speed 6.0; Link 1: mass 0, speed 5.0; Bus row (parent 1): mass 0, speed 0.0 (zero-occupancy fold!)
            let r = if use_delta { json!([]) } else { json!([[2, 0, 2, 0, 6.0], [0, 0, 0, 0, 5.0]]) };
            let c = json!({"mass":[2,0,0],"pending":[0,0,0],"entered":[2,0,0],"exited":[0,0,0],"speed":[6.0,5.0,0.0]});
            (r, c, 2, 1, 2, 0)
        } else {
            let m1 = if i % 3 == 0 { 1.0 } else { 0.0 };
            if m1 > prev_m1 {
                ent1 += m1 - prev_m1;
            } else if m1 < prev_m1 {
                ex1 += prev_m1 - m1;
            }
            prev_m1 = m1;
            let rows_val = if use_delta && i > 2 {
                // Always emit both links if changed, otherwise just link 1 when toggled
                json!([[1, [m1, 0.0, ent1, ex1, 5.0]]])
            } else {
                json!([[2.0, 0.0, 2.0, 0.0, 6.0], [m1, 0.0, ent1, ex1, 5.0]])
            };
            let enc_rows = (if use_delta && i > 2 { "delta" } else { "dense" }, rows_val);
            sp["frames"].as_array_mut().unwrap().push(json!({
                "time_s": t,
                "state_sha256": sha,
                "total_atoms": 2.0 + m1,
                "total_pending": 0.0,
                "nonempty_links": if m1 > 0.0 { 2 } else { 1 },
                "max_atoms": 2,
                "encoding": enc_rows.0,
                "rows": enc_rows.1
            }));
            day["series_per_minute"].as_array_mut().unwrap().push(json!([t, 2.0 + m1, 0.0]));
            day["state_digests"].as_array_mut().unwrap().push(json!({
                "time_s": t,
                "sha256": sha,
                "cells": {"mass":[2.0, m1],"pending":[0.0,0.0],"entered":[2.0,ent1],"exited":[0.0,ex1],"speed":[6.0,5.0]}
            }));
            continue;
        };
        sp["frames"].as_array_mut().unwrap().push(json!({
            "time_s": t,
            "state_sha256": sha,
            "total_atoms": total_atoms,
            "total_pending": total_pending,
            "nonempty_links": nonempty,
            "max_atoms": max_atoms,
            "encoding": if use_delta { "delta" } else { "dense" },
            "rows": rows
        }));
        day["series_per_minute"].as_array_mut().unwrap().push(json!([t, total_atoms, total_pending]));
        day["state_digests"].as_array_mut().unwrap().push(json!({
            "time_s": t,
            "sha256": sha,
            "cells": cells
        }));
    }
    (sp, day)
}

#[test]
fn positive_dense_delta_zero_occupancy_fold_and_legacy95() {
    let (sp_plain, day_plain) = base_pair(96, false, false);
    let ok_plain = audit_frames_strict(&sp_plain, &day_plain, false, false).unwrap();
    assert_eq!(ok_plain["ledger_frames_verified"], 96);
    assert_eq!(ok_plain["busrow_folded_count"], 0);

    let (sp_fold, day_fold) = base_pair(96, false, true);
    let ok_fold = audit_frames_strict(&sp_fold, &day_fold, true, false).unwrap();
    assert_eq!(ok_fold["ledger_frames_verified"], 96);
    assert_eq!(ok_fold["busrow_folded_count"], 1);
    assert_eq!(ok_fold["checked_frames"]["last_86400s"]["max_atoms"], 2);
    assert_eq!(ok_fold["checked_frames"]["last_86400s"]["nonempty_links"], 1);

    let (sp_95, day_95) = base_pair(95, true, false);
    assert!(audit_frames_strict(&sp_95, &day_95, false, true).is_ok());
    // 95 frames MUST fail when --legacy-95 is false!
    assert!(audit_frames_strict(&sp_95, &day_95, false, false).is_err());
}

#[test]
fn negative_frame_matrix_rejects_every_single_mutation() {
    // 1. Raw & display sha256: missing, null, bad len, non-hex, mismatch
    let cases: Vec<(&str, Box<dyn Fn(&mut Value, &mut Value)>)> = vec![
        ("raw_sha_missing", Box::new(|_sp, day| { day["state_digests"][95].as_object_mut().unwrap().remove("sha256"); })),
        ("raw_sha_null", Box::new(|_sp, day| { day["state_digests"][95]["sha256"] = Value::Null; })),
        ("raw_sha_short", Box::new(|_sp, day| { day["state_digests"][95]["sha256"] = json!("abcd"); })),
        ("raw_sha_upper", Box::new(|sp, day| {
            let s = "A".repeat(64);
            day["state_digests"][95]["sha256"] = json!(s);
            sp["frames"][95]["state_sha256"] = json!(s);
        })),
        ("disp_sha_missing", Box::new(|sp, _day| { sp["frames"][95].as_object_mut().unwrap().remove("state_sha256"); })),
        ("disp_sha_null", Box::new(|sp, _day| { sp["frames"][95]["state_sha256"] = Value::Null; })),
        ("disp_sha_short", Box::new(|sp, _day| { sp["frames"][95]["state_sha256"] = json!("0".repeat(63)); })),
        ("disp_sha_nonhex", Box::new(|sp, _day| { sp["frames"][95]["state_sha256"] = json!("g".repeat(64)); })),
        ("sha_mismatch", Box::new(|sp, _day| { sp["frames"][95]["state_sha256"] = json!("f".repeat(64)); })),
        ("terminal_digest_swap", Box::new(|sp, day| {
            let a = day["state_digests"][94]["sha256"].clone();
            day["state_digests"][95]["sha256"] = a;
            sp["frames"][95]["state_sha256"] = json!("e".repeat(64));
        })),
        // 2. Summary fields: solo max_atoms, solo nonempty_links, both missing
        ("solo_max_atoms", Box::new(|sp, _day| { sp["frames"][95]["max_atoms"] = json!(888); })),
        ("solo_nonempty", Box::new(|sp, _day| { sp["frames"][95]["nonempty_links"] = json!(888); })),
        ("missing_max_atoms", Box::new(|sp, _day| { sp["frames"][95].as_object_mut().unwrap().remove("max_atoms"); })),
        ("missing_nonempty", Box::new(|sp, _day| { sp["frames"][95].as_object_mut().unwrap().remove("nonempty_links"); })),
        // 3. Each of the 5 columns mutated independently on frame 0
        ("col_mass", Box::new(|_sp, day| { day["state_digests"][0]["cells"]["mass"][0] = json!(3.0); })),
        ("col_pending", Box::new(|_sp, day| { day["state_digests"][0]["cells"]["pending"][0] = json!(1.0); })),
        ("col_entered", Box::new(|_sp, day| { day["state_digests"][0]["cells"]["entered"][0] = json!(3.0); })),
        ("col_exited", Box::new(|_sp, day| { day["state_digests"][0]["cells"]["exited"][0] = json!(1.0); })),
        ("col_speed", Box::new(|_sp, day| { day["state_digests"][0]["cells"]["speed"][0] = json!(9.0); })),
        // 4. Delta duplicate & out-of-bounds link
        ("delta_dup", Box::new(|sp, _day| {
            sp["frames"][1]["rows"] = json!([[0, [2.0, 0.0, 2.0, 0.0, 6.0]], [0, [2.0, 0.0, 2.0, 0.0, 6.0]]]);
        })),
        ("delta_oob", Box::new(|sp, _day| {
            sp["frames"][1]["rows"] = json!([[2, [2.0, 0.0, 2.0, 0.0, 6.0]]]);
        })),
        // 5. Frame count / timestamp violations
        ("frame_95_no_legacy", Box::new(|sp, _day| { sp["frames"].as_array_mut().unwrap().pop(); })),
        ("frame_97", Box::new(|sp, _day| {
            let mut f = sp["frames"][95].clone();
            f["time_s"] = json!(87300.0);
            sp["frames"].as_array_mut().unwrap().push(f);
        })),
        ("dup_timestamp", Box::new(|sp, day| {
            sp["frames"][5]["time_s"] = sp["frames"][4]["time_s"].clone();
            day["state_digests"][5]["time_s"] = day["state_digests"][4]["time_s"].clone();
        })),
        ("missing_minute", Box::new(|_sp, day| { day["series_per_minute"].as_array_mut().unwrap().pop(); })),
    ];

    for (name, mutate) in cases {
        let (mut sp, mut day) = base_pair(96, false, false);
        mutate(&mut sp, &mut day);
        let res = audit_frames_strict(&sp, &day, false, false);
        assert!(res.is_err(), "mutation `{name}` unexpectedly passed!");
    }

    // Required artifact set check for side outputs + HTML
    assert!(required_artifact_set_with_sides(false, false, true, false, false, false).is_err());
    let req = required_artifact_set_with_sides(false, true, true, true, true, true).unwrap();
    for k in ["day.json", "spatial.json", "temporal.json", "view.html", "trip_table.csv", "trip_causes.json", "move_trace.json"] {
        assert!(req.contains(k), "missing {k}");
    }
}
