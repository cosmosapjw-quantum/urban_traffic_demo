use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
#[test]
fn forwards_explicit_native_stream_mode_with_checkpoint() {
    let d = std::env::temp_dir().join(format!(
        "metroflow-stream-cli-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&d).unwrap();
    let exe = d.join("metroflow-qim-run");
    fs::write(&exe, "#!/bin/sh\nprintf '%s\\n' \"$@\"\nexit 37\n").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_metroflow"))
        .args([
            "--bin-dir",
            d.to_str().unwrap(),
            "run",
            "--manifest",
            "m.json",
            "--mm",
            "mm.json",
            "--until",
            "86400",
            "--out",
            "r.json",
            "--stream-interval",
            "1800",
            "--digest-times",
            "28800",
            "--checkpoint",
            "state.bin",
            "--spec",
            "kinematic-wave;clock=anchors",
        ])
        .output()
        .unwrap();
    fs::remove_dir_all(&d).unwrap();
    assert_eq!(
        out.status.code(),
        Some(37),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout),"--stream\nm.json\n86400\nr.json\n1800\n28800\nkinematic-wave;clock=anchors;mm=mm.json\nstate.bin\n");
}
