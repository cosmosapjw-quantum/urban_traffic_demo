//! C08 unit & adversarial mutation tests for the independent J01 causal verifier.

use metroflow_control::q16_causal::{
    solve_exact_minimality, verify_causal_bundle, verify_cycle_trace, write_branches_tsv,
    BranchRow, LowerBoundWitness, MinimumProof, SufficientWitness, InclusionWitness,
    TARGET_CYCLE_CELLS,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn synth_snapshot(t_s: f64, phase: u8, seq: u64, when: &str, h_113: f64, occ_113: f64) -> Value {
    let edges: Vec<Value> = (0..12)
        .map(|k| {
            let nk = (k + 1) % 12;
            let to = TARGET_CYCLE_CELLS[nk];
            let s = if to == 113 { 19.592083455756747 } else { 20.0 };
            let o = if to == 113 { occ_113 } else { 18.0 };
            let h = if to == 113 { h_113 } else { 0.0 };
            let b = (s - o).max(0.0);
            let a = (s - o - h).max(0.0);
            json!({
                "from": TARGET_CYCLE_CELLS[k],
                "to": to,
                "head_id": 100 + k,
                "head_dest": to,
                "head_req_m": 12.0,
                "from_head_claim": false,
                "to_storage_m": s,
                "to_occ_m": o,
                "to_reserved_m": 0.0,
                "to_holes_m": h,
                "to_available_a_m": a,
                "to_upper_b_m": b,
            })
        })
        .collect();
    json!({
        "seq": seq,
        "when": when,
        "trigger": "hole_mature",
        "t_s": t_s,
        "t_bits": t_s.to_bits(),
        "phase": phase,
        "detail": {"cell": 113, "len_m": 5.0},
        "p_b": true,
        "p_h0": h_113 <= 1e-12,
        "edges": edges,
    })
}

fn synth_row(mask: u64, y: u8, prev: u8) -> BranchRow {
    BranchRow {
        mask,
        popcount: mask.count_ones(),
        fired_mask: mask,
        y_p_b_40500: y,
        p_h0_40500: y,
        prevention_proved: prev,
        state_40500_sha256: format!("{mask:064x}"),
        heads_passed_40500: y == 0,
        state_86400_sha256: if y == 0 { Some(format!("8{:063x}", mask)) } else { None },
        transit_completed_86400: if y == 0 { Some(if prev == 1 { 30020 } else { 29000 }) } else { None },
        locked_end_86400: if y == 0 { Some(if prev == 1 { 0 } else { 10 }) } else { None },
        on_road_end_86400: if y == 0 { Some(if prev == 1 { 6 } else { 10 }) } else { None },
        drain_blocked_108000: if y == 0 { Some(if prev == 1 { 0 } else { 10 }) } else { None },
        drain_conservation_ok: if y == 0 { Some(prev == 1) } else { None },
        fail_reason: String::new(),
    }
}

fn tmpdir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mf_q16_c08_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn trace_verifier_rejects_missing_113_589_and_swapped_maturation() {
    let pre = synth_snapshot(40201.9, 0, 1, "pre", 5.0, 10.0);
    let post = synth_snapshot(40201.9, 0, 1, "post", 0.0, 10.0);
    let ok_doc = json!({
        "schema": "metroflow.q16.cycle_trace.v1",
        "target_cycle_cells": TARGET_CYCLE_CELLS,
        "dropped_snapshots": 0,
        "crosscheck_ok": true,
        "p_b_at_end": true,
        "p_h0_at_end": true,
        "snapshots": [pre.clone(), post.clone()],
        "final_snapshot": post.clone(),
    });
    verify_cycle_trace(&ok_doc).expect("valid trace must pass");

    // 1. Missing edge 113->589.
    let mut missing = ok_doc.clone();
    missing["snapshots"][0]["edges"].as_array_mut().unwrap().remove(9);
    assert!(verify_cycle_trace(&missing).is_err(), "missing 113->589 must fail");

    // 2. Swapped maturation phase order (phase 1 before phase 0 at same t_bits).
    let mut swapped = ok_doc.clone();
    swapped["snapshots"][0]["phase"] = json!(1);
    swapped["snapshots"][1]["phase"] = json!(0);
    assert!(verify_cycle_trace(&swapped).is_err(), "swapped phase order must fail");

    // 3. Illegally editing B during hole maturation.
    let mut bad_b = ok_doc.clone();
    bad_b["snapshots"][1]["edges"][8]["to_occ_m"] = json!(15.0);
    bad_b["snapshots"][1]["edges"][8]["to_upper_b_m"] = json!(19.592083455756747 - 15.0);
    bad_b["snapshots"][1]["edges"][8]["to_available_a_m"] = json!(19.592083455756747 - 15.0);
    assert!(verify_cycle_trace(&bad_b).is_err(), "hole_mature changing B must fail");

    // 4. Forged p_b boolean contradicting raw edges.
    let mut forged = ok_doc.clone();
    forged["snapshots"][0]["p_b"] = json!(false);
    assert!(verify_cycle_trace(&forged).is_err(), "forged p_b must fail");
}

#[test]
fn causal_bundle_verifier_handles_non_monotone_table_and_rejects_mutations() {
    // 3-bit non-monotone fixture matching docs/qim/q16_release_20261227/fixtures/example.tsv:
    // F = {3, 5, 6}, preventing = {3, 6} (wait: 5 breaks P but fails drain).
    // Minimal hitting sets of {3={0,1}, 5={0,2}, 6={1,2}} are {0,1}=3, {0,2}=5, {1,2}=6 (size 2, 3 ties).
    let rows = vec![
        synth_row(0, 1, 0),
        synth_row(1, 1, 0),
        synth_row(2, 1, 0),
        synth_row(3, 0, 1),
        synth_row(4, 1, 0),
        synth_row(5, 0, 0),
        synth_row(6, 0, 1),
        synth_row(7, 1, 0), // non-monotone!
    ];
    let (brk, prv, suf, lb_n, lb_s, f_cnt, p_cnt) = solve_exact_minimality(3, &rows).unwrap();
    assert_eq!(f_cnt, 3);
    assert_eq!(p_cnt, 2);
    assert_eq!(brk, vec![3, 5, 6]);
    assert_eq!(prv, vec![3, 6]);
    assert_eq!(suf.iter().map(|w| w.mask).collect::<Vec<_>>(), vec![3, 5, 6]);
    assert_eq!(lb_n, 4); // masks 0, 1, 2, 4 all have size < 2

    let dir = tmpdir("bundle");
    let dom = dir.join("domain.json");
    let pre = dir.join("prefix.json");
    let br = dir.join("branches.tsv");
    let min_p = dir.join("minimum.json");
    fs::write(&dom, serde_json::to_vec(&json!({
        "decisions": [{"u_idx":0},{"u_idx":1},{"u_idx":2}],
        "prefix_state_sha256": "aaa",
        "executable_sha256": "bbb",
        "manifest_sha256": "ccc"
    })).unwrap()).unwrap();
    fs::write(&pre, serde_json::to_vec(&json!({
        "p_b_at_prefix": false,
        "state_sha256": "aaa",
        "executable_sha256": "bbb",
        "manifest_sha256": "ccc"
    })).unwrap()).unwrap();
    write_branches_tsv(&br, &rows).unwrap();
    let proof = MinimumProof {
        schema: "metroflow.q16.minimum_proof.v1".into(),
        grid: "synth".into(),
        n_decisions: 3,
        total_masks: 8,
        release_t_s: 40205.91841669115,
        release_t_bits: 40205.91841669115f64.to_bits(),
        prefix_state_sha256: "aaa".into(),
        executable_sha256: "bbb".into(),
        manifest_sha256: "ccc".into(),
        baseline_40500_sha256: format!("{:064x}", 0),
        f_count: f_cnt,
        preventing_count: p_cnt,
        min_breaking_size: Some(2),
        min_breaking_masks: brk.clone(),
        min_preventing_size: Some(2),
        min_preventing_masks: prv.clone(),
        min_sufficient_size: Some(2),
        min_sufficient_masks: suf.clone(),
        lower_bound_checked_candidates: lb_n,
        lower_bound_witness_samples: lb_s,
        multi_cause_hypothesis_supported: Some(true),
        unexplored_count: 0,
        sensitivity: vec![],
    };
    fs::write(&min_p, serde_json::to_vec(&proof).unwrap()).unwrap();
    verify_causal_bundle(&dom, &pre, &br, &min_p).expect("valid bundle must pass");

    // 1. Deleted mask row.
    let br_del = dir.join("branches_del.tsv");
    let raw = fs::read_to_string(&br).unwrap();
    let trimmed: String = raw.lines().take(raw.lines().count() - 1).collect::<Vec<_>>().join("\n") + "\n";
    fs::write(&br_del, trimmed).unwrap();
    assert!(verify_causal_bundle(&dom, &pre, &br_del, &min_p).is_err(), "deleted row must fail");

    // 2. Unverified '?' row.
    let br_q = dir.join("branches_q.tsv");
    fs::write(&br_q, raw.replace("\t0\t1\t", "\t0\t?\t")).unwrap();
    assert!(verify_causal_bundle(&dom, &pre, &br_q, &min_p).is_err(), "'?' row must fail");

    // 3. Omitted tied minimum solution.
    let mut bad_tie = proof.clone();
    bad_tie.min_sufficient_masks.pop();
    let min_tie = dir.join("min_tie.json");
    fs::write(&min_tie, serde_json::to_vec(&bad_tie).unwrap()).unwrap();
    assert!(verify_causal_bundle(&dom, &pre, &br, &min_tie).is_err(), "omitted tie must fail");

    // 4. Hidden smaller solution (claim size 3 when size 2 exists).
    let mut bad_big = proof.clone();
    bad_big.min_sufficient_size = Some(3);
    bad_big.min_sufficient_masks = vec![SufficientWitness {
        mask: 7,
        items: vec![0, 1, 2],
        inclusion_witnesses: vec![InclusionWitness { element_idx: 0, counterexample_mask: 3 }],
    }];
    bad_big.lower_bound_witness_samples = vec![LowerBoundWitness { candidate_mask: 0, disjoint_f_mask: 3 }];
    let min_big = dir.join("min_big.json");
    fs::write(&min_big, serde_json::to_vec(&bad_big).unwrap()).unwrap();
    assert!(verify_causal_bundle(&dom, &pre, &br, &min_big).is_err(), "hidden smaller solution must fail");

    // 5. Mismatched prefix digest.
    let pre_bad = dir.join("prefix_bad.json");
    fs::write(&pre_bad, serde_json::to_vec(&json!({
        "p_b_at_prefix": false,
        "state_sha256": "zzz",
        "executable_sha256": "bbb",
        "manifest_sha256": "ccc"
    })).unwrap()).unwrap();
    assert!(verify_causal_bundle(&dom, &pre_bad, &br, &min_p).is_err(), "mismatched prefix must fail");

    let _ = fs::remove_dir_all(&dir);
}
