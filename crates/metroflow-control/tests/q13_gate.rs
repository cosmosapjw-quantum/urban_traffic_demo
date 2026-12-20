#![cfg(unix)]
use metroflow_control::{
    file_sha,
    q13_gate::{self, A, Q},
    read_json,
};
use serde_json::json;
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}
struct View(PathBuf);
impl Drop for View {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
// Only the named inputs are mutable. All other data is shared with the checkout.
fn branch(base: &Path, dir: &Path, rel: &str) {
    fs::create_dir_all(dir).unwrap();
    let mut parts = rel.splitn(2, '/');
    let next = parts.next().unwrap();
    for e in fs::read_dir(base).unwrap() {
        let e = e.unwrap();
        let dst = dir.join(e.file_name());
        if e.file_name() == next {
            if let Some(rest) = parts.next() {
                branch(&e.path(), &dst, rest);
            } else {
                fs::copy(e.path(), dst).unwrap();
            }
        } else if e.file_name() != ".git" {
            symlink(e.path(), dst).unwrap();
        }
    }
}
fn run(root: &Path, approved: bool) -> std::process::Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_metroflow-q13-release-gate"));
    c.arg("--root").arg(root);
    if approved {
        c.arg("--require-approved");
    }
    c.output().unwrap()
}
#[test]
fn approval_is_read_only() {
    let r = root();
    let p = r.join("docs/qim/PLAN.json");
    let before = file_sha(&p).unwrap();
    let plan = read_json(&p).unwrap();
    let version = plan["version"].as_str().unwrap_or("");
    let accepted = plan["release_accepted"] == true;
    let out = run(&r, true);
    if version == "1.5.2" {
        assert_eq!(out.status.success(), accepted, "{:?}", out.stderr);
    } else {
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("wrong plan version"), "unexpected err: {err}");
        assert_eq!(q13_gate::validate_retained(&r).unwrap(), 25);
    }
    assert_eq!(before, file_sha(&p).unwrap());
}
#[test]
fn missing_duplicate_mixed_and_resealed_inputs_fail() {
    for (i, rel) in [
        format!("{Q}/C06/1/policy.json"),
        format!("{Q}/C06/1/keys.tsv"),
        format!("{Q}/C08/1/fine.json"),
        format!("{A}/candidate.sha256"),
        format!("{Q}/C06/1/policy.json"),
        format!("{Q}/C06/1/policy.json"),
        format!("{Q}/C06/1/policy.json"),
        format!("{Q}/C06/1/policy.json"),
    ]
    .iter()
    .enumerate()
    {
        let tmp =
            View(std::env::temp_dir().join(format!("metroflow-gate-{}-{i}", std::process::id())));
        fs::create_dir(&tmp.0).unwrap();
        branch(&root(), &tmp.0, rel);
        let p = tmp.0.join(rel);
        match i {
            0 => fs::remove_file(p).unwrap(),
            1 => {
                let text = fs::read_to_string(&p).unwrap();
                fs::write(p, format!("{text}{text}")).unwrap();
            }
            3 => fs::write(p, "another candidate\n").unwrap(),
            _ => {
                let mut v = read_json(&p).unwrap();
                let arm = &mut v["fresh"]["arms"]["uncontrolled_q08_enroute_on"];
                match i {
                    4 => arm["all"]["upper_s"] = json!(-1),
                    5 => arm["status"]["Exact"] = json!(28613),
                    6 => arm["all"]["censored"] = json!(0),
                    7 => arm["trips_sha256"] = json!("wrong candidate"),
                    _ => {
                        v["runs"][1]["wall_s"] = json!(920.);
                        v["runs"][1]["fast_limits"] = json!(true);
                    }
                }
                fs::write(p, v.to_string()).unwrap();
            }
        }
        let is_152 = read_json(&tmp.0.join("docs/qim/PLAN.json")).unwrap()["version"] == "1.5.2";
        let err = if is_152 {
            let out = run(&tmp.0, false);
            assert!(!out.status.success(), "case {i}");
            String::from_utf8_lossy(&out.stderr).into_owned()
        } else {
            let res = q13_gate::validate_retained(&tmp.0);
            assert!(res.is_err(), "case {i}");
            res.unwrap_err()
        };
        assert!(
            err.contains("evidence") || err.contains("candidate") || err.contains("No such file"),
            "{i}: {err}"
        );
    }
}
