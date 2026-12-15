use metroflow_control::{file_sha, read_json};
use std::path::PathBuf;

#[test]
fn frozen_closure_inputs_and_negative_baselines() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../results/q08_release_candidate_20261209/s3");
    assert_eq!(
        file_sha(&dir.join("inputs.tar.zst")).unwrap(),
        "998cb2792013ea181a25d2456f4da0738c7d7c7e25ae0abaf2ef23c1c37f8918"
    );
    let table = read_json(&dir.join("inventory.json")).unwrap();
    for (key, expected, dt) in [
        (
            "connected/static",
            "ad067d89fa3aaf20eb482f5cda7c7da28389e1a48eb730a3ad0a0a113bfc1288",
            1.25,
        ),
        (
            "fine-standard/static",
            "b4b90264fcc16d6ccb1d995ead17e7fb637553f318c0a73ccb94b356b821bd02",
            0.625,
        ),
        (
            "gain300/dynamic",
            "e423cfd90bcdd7f33b0c5b24c369d6164dc5f5c6d1898756cffeb3975e4d6f2b",
            1.25,
        ),
        (
            "fine-gain300/dynamic",
            "5fac50c4d4961b2a4b2edd1e4a131a302188150b83a6ebf023fe551505a9c07f",
            0.625,
        ),
    ] {
        let e = &table["executions"][format!("{key}.execution.json")];
        assert_eq!(e["receipt_sha256"], expected);
        assert_eq!(e["step_s"], dt);
        assert_eq!(e["duration_s"], 86400);
    }
    for (key, a, b) in [("gain300", 0, 0), ("fine-gain300", 9045, 5148)] {
        let r = read_json(&dir.join(format!("{key}.json"))).unwrap();
        assert_eq!(r["site"], "s65-197");
        assert_eq!(r["all"]["static_censored"], a);
        assert_eq!(r["all"]["dynamic_censored"], b);
    }
}
