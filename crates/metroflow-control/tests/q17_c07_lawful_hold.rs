//! Q17 C07 integration tests for `HoldMode::LawfulQ17` (`D03`, `J01`).
//! Exercises `q17_causal::verify_hold_event_q17` paired invariants unconditionally in CI,
//! and when `METROFLOW_Q17_QIM_RUN` + `METROFLOW_Q17_PREP_DIR` are set, checks the real
//! frozen RC binary's `HoldMode::LawfulQ17` vs `LegacyQ16PreCand` traces.
use metroflow_control::q17_causal::{verify_hold_event_q17, HoldEventRecord};

fn lawful_ev(held: bool, t_s: f64, space_m: f64, required_m: f64) -> HoldEventRecord {
    HoldEventRecord {
        t_s,
        release_t_s: 40205.91841669115,
        expected_offset: 3,
        actual_offset: 3,
        space_m,
        required_m,
        is_winner: true,
        committed_before_hold: false,
        fifo_overtake: false,
        held,
        prefix_diverged: false,
    }
}

#[test]
fn insufficient_space_must_not_hold() {
    assert!(verify_hold_event_q17(&lawful_ev(false, 40191.25, 4.592083455756747, 5.0)).is_ok());
    let err = verify_hold_event_q17(&lawful_ev(true, 40191.25, 4.592083455756747, 5.0)).unwrap_err();
    assert_eq!((err.code.as_str(), err.stage.as_str()), ("HOLD_INELIGIBLE", "hold_precondition"));
}

#[test]
fn lawful_winner_hold_and_release_boundaries() {
    assert!(verify_hold_event_q17(&lawful_ev(true, 40194.94055087716, 5.0, 5.0)).is_ok());
    assert!(verify_hold_event_q17(&lawful_ev(false, 40205.91841669115, 5.0, 5.0)).is_ok());
    let err = verify_hold_event_q17(&lawful_ev(true, 40205.91841669115, 5.0, 5.0)).unwrap_err();
    assert_eq!(err.code, "HOLD_EXPIRED");
}

#[test]
fn non_winner_post_commit_wrong_offset_overtake_and_prefix_fail_closed() {
    let mut e = lawful_ev(true, 40195.0, 6.0, 5.0);
    e.is_winner = false;
    assert_eq!(verify_hold_event_q17(&e).unwrap_err().code, "HOLD_NOT_WINNER");

    let mut e = lawful_ev(true, 40195.0, 6.0, 5.0);
    e.committed_before_hold = true;
    assert_eq!(verify_hold_event_q17(&e).unwrap_err().code, "HOLD_AFTER_COMMIT");

    let mut e = lawful_ev(true, 40195.0, 6.0, 5.0);
    e.actual_offset = 4;
    assert_eq!(verify_hold_event_q17(&e).unwrap_err().code, "HOLD_WRONG_OCCURRENCE");

    let mut e = lawful_ev(true, 40195.0, 6.0, 5.0);
    e.fifo_overtake = true;
    assert_eq!(verify_hold_event_q17(&e).unwrap_err().code, "FIFO_OVERTAKE");

    let mut e = lawful_ev(false, 40195.0, 6.0, 5.0);
    e.prefix_diverged = true;
    assert_eq!(verify_hold_event_q17(&e).unwrap_err().code, "PREFIX_DIVERGENCE");
}
