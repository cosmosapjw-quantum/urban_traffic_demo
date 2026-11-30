//! AKM4 is a scoped research ledger, not an acceptance or execution oracle.
use crate::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::path::{Component, Path};
const PINS: &[(&str, &str)] = &[
    (
        "docs/v1/PLAN.json",
        "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313",
    ),
    (
        "scenarios/v1/release_matrix.json",
        "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
    ),
    (
        "docs/akm3/PLAN.json",
        "6005c5902d29a1faac37e0d62e232ffd0e8971240c0fd364ae063652bc5ceab3",
    ),
    (
        "docs/akm3/RESEARCH_SSOT_KO.md",
        "562bfb93fd4e2900b7825c9ae808ddb768ac72630c754b3792b614d3ce60d32d",
    ),
];
const FIRST: &str = "docs/akm4/PLAN.json";
const SECOND: &str = "docs/akm4/cycles/02/PLAN.json";
const THIRD: &str = "docs/akm4/cycles/03/PLAN.json";
const FOURTH: &str = "docs/akm4/cycles/04/PLAN.json";
const FIFTH: &str = "docs/akm4/cycles/05/PLAN.json";
const SIXTH: &str = "docs/akm4/cycles/06/PLAN.json";
const SEVENTH: &str = "docs/akm4/cycles/07/PLAN.json";
const EIGHTH: &str = "docs/akm4/cycles/08/PLAN.json";
const NINTH: &str = "docs/akm4/cycles/09/PLAN.json";
const EIGHTH_SHA: &str = "6a22f5ddd4bac055566d7390e6720b706dbe2fb4caa2ce5425214c9cf4dc5c97";
const EIGHTH_HEAD: &str = "c4fe21dcb2d50679fab1be1c2e2aad076e50eb26";
const SEVENTH_SHA: &str = "393bc11c297abb595c8982e14680bf2e0f599400ebbd64184b4ce6fd3bc454e2";
const SEVENTH_HEAD: &str = "5bef294cd1ac9bc1442661556720f2f1d578ee22";
const SIXTH_SHA: &str = "1d92d555e80dbdedf177e0a61e9297286f4cbdc1c8851ac9950eb20f14f1224c";
const SIXTH_HEAD: &str = "234b7abaa5abb32fce9849eca1f02ecf878c5615";
const FIFTH_SHA: &str = "01e3ddc0232576d5541eb0a2b4f23bb2d709db5a1aacd788e39fae05edf553bd";
const FIFTH_HEAD: &str = "005f162f0dee81de7f10b74212b56d5234e1fcf9";
const FOURTH_SHA: &str = "049b8397b1a1ae6836a6adac491ac46315e0dd047156e8635c57d95ef9b25817";
const FOURTH_HEAD: &str = "e09c2ad3c6230ae54a1728fff237d9b3be10e442";
const THIRD_SHA: &str = "cf46b0baada52c57a5d579cfa95b62be84062af32e1f4ff82a0f931a15b33f3a";
const THIRD_HEAD: &str = "1848cafc7a3f44439e74d70bfd55145ec4c11bc1";
const SECOND_SHA: &str = "65356194855abf618ddfe5d926160e7fb1a2a0bb4f99d7eb30b26de0a0eeffd6";
const SECOND_HEAD: &str = "e69899055e052c9cc31b5afd26b6f18f235bee69";
const PARENT_SHA: &str = "dd54f77eedca94bacaaa49ec2e50d38d36c64ff2856f8a86b788c14273ae6811";
const PARENT_HEAD: &str = "bcb59a6d87ca5975b079fdda4789e2b948d88122";
fn stage_id(i: usize) -> String {
    if i < 10 {
        format!("R{}", i + 1)
    } else {
        format!("C{}", i - 9)
    }
}
fn validate(p: &Value, root: &Path) -> Result<usize> {
    require(
        p["plan_id"] == "METROFLOW-AKM4" && p["version"] == "4.0.0",
        "AKM4 identity",
    )?;
    let second = p["cycle_id"] == "02";
    let third = p["cycle_id"] == "03";
    let fourth = p["cycle_id"] == "04";
    let fifth = p["cycle_id"] == "05";
    let sixth = p["cycle_id"] == "06";
    let seventh = p["cycle_id"] == "07";
    let eighth = p["cycle_id"] == "08";
    let ninth = p["cycle_id"] == "09";
    require(
        second
            || third
            || fourth
            || fifth
            || sixth
            || seventh
            || eighth
            || ninth
            || p.get("cycle_id").is_none(),
        "unknown cycle",
    )?;
    if ninth {
        require(
            p["parent_cycle_head"] == EIGHTH_HEAD
                && p["parent_plan_sha256"] == EIGHTH_SHA
                && file_sha(&root.join(EIGHTH))? == EIGHTH_SHA
                && file_sha(&root.join(SEVENTH))? == SEVENTH_SHA
                && file_sha(&root.join(SIXTH))? == SIXTH_SHA
                && file_sha(&root.join(FIFTH))? == FIFTH_SHA
                && file_sha(&root.join(FOURTH))? == FOURTH_SHA
                && file_sha(&root.join(THIRD))? == THIRD_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if eighth {
        require(
            p["parent_cycle_head"] == SEVENTH_HEAD
                && p["parent_plan_sha256"] == SEVENTH_SHA
                && file_sha(&root.join(SEVENTH))? == SEVENTH_SHA
                && file_sha(&root.join(SIXTH))? == SIXTH_SHA
                && file_sha(&root.join(FIFTH))? == FIFTH_SHA
                && file_sha(&root.join(FOURTH))? == FOURTH_SHA
                && file_sha(&root.join(THIRD))? == THIRD_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if seventh {
        require(
            p["parent_cycle_head"] == SIXTH_HEAD
                && p["parent_plan_sha256"] == SIXTH_SHA
                && file_sha(&root.join(SIXTH))? == SIXTH_SHA
                && file_sha(&root.join(FIFTH))? == FIFTH_SHA
                && file_sha(&root.join(FOURTH))? == FOURTH_SHA
                && file_sha(&root.join(THIRD))? == THIRD_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if sixth {
        require(
            p["parent_cycle_head"] == FIFTH_HEAD
                && p["parent_plan_sha256"] == FIFTH_SHA
                && file_sha(&root.join(FIFTH))? == FIFTH_SHA
                && file_sha(&root.join(FOURTH))? == FOURTH_SHA
                && file_sha(&root.join(THIRD))? == THIRD_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if fifth {
        require(
            p["parent_cycle_head"] == FOURTH_HEAD
                && p["parent_plan_sha256"] == FOURTH_SHA
                && file_sha(&root.join(FOURTH))? == FOURTH_SHA
                && file_sha(&root.join(THIRD))? == THIRD_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if fourth {
        require(
            p["parent_cycle_head"] == THIRD_HEAD
                && p["parent_plan_sha256"] == THIRD_SHA
                && file_sha(&root.join(THIRD))? == THIRD_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if third {
        require(
            p["parent_cycle_head"] == SECOND_HEAD
                && p["parent_plan_sha256"] == SECOND_SHA
                && file_sha(&root.join(SECOND))? == SECOND_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable prior cycles",
        )?;
    }
    if second {
        require(
            p["parent_cycle_head"] == PARENT_HEAD
                && p["parent_plan_sha256"] == PARENT_SHA
                && file_sha(&root.join(FIRST))? == PARENT_SHA,
            "immutable parent cycle",
        )?;
    }
    require(
        p["current_scheduler"]
            == (if ninth {
                NINTH
            } else if eighth {
                EIGHTH
            } else if seventh {
                SEVENTH
            } else if sixth {
                SIXTH
            } else if fifth {
                FIFTH
            } else if fourth {
                FOURTH
            } else if third {
                THIRD
            } else if second {
                SECOND
            } else {
                FIRST
            })
            && p["current_scientific_authority"] == "docs/akm4/RESEARCH_SSOT_KO.md"
            && p["release_authority"] == "docs/v1/PLAN.json",
        "authority",
    )?;
    require(
        p["execution_authorized"] == true
            && p["release_accepted"] == false
            && p["automatic_restart"] == false
            && p["automatic_start"] == false,
        "authorization/no promotion",
    )?;
    require(
        p["architecture"]["scientific_runtime"] == "Rust"
            && p["architecture"]["scheduler"] == "Rust"
            && p["architecture"]["python_physics_fallback"] == false,
        "architecture",
    )?;
    require(
        file_sha(&root.join("docs/akm4/PLAN.proposed.json"))?
            == "2bc404d879a912ebd9da25e2e1d7a6333a5f3c1163fdba9f9299ca892f282727",
        "proposal changed",
    )?;
    let orig = read_json(&root.join("docs/akm4/PLAN.proposed.json"))?;
    for key in [
        "baseline",
        "constraints",
        "performance_targets",
        "proposed_numerical_targets",
        "experiments",
        "decision_axes",
        "architecture",
        "release_authority",
    ] {
        require(p[key] == orig[key], &format!("frozen contract {key}"))?;
    }
    for (path, sha) in PINS {
        require(
            p["protected_sha256"][*path] == *sha && file_sha(&root.join(path))? == *sha,
            &format!("protected: {path}"),
        )?;
    }
    let stages = p["stages"].as_array().ok_or("stages")?;
    require(stages.len() == 20, "exactly 20 stages")?;
    let mut n = 0;
    let mut pending = false;
    for (i, s) in stages.iter().enumerate() {
        require(s["id"] == stage_id(i), "stage sequence")?;
        let deps = if i == 0 {
            json!([])
        } else {
            json!([stage_id(i - 1)])
        };
        require(s["depends_on"] == deps, "stage dependency")?;
        let ev = s["evidence_refs"].as_array().ok_or("evidence refs")?;
        match (s["status"].as_str(), s["execution"].as_str()) {
            (Some("VERIFIED_SCOPED"), Some("COMPLETED_SCOPED")) => {
                require(
                    !pending && !ev.is_empty(),
                    "completion must be prefix with evidence",
                )?;
                for e in ev {
                    let path = e.as_str().ok_or("evidence path")?;
                    require(
                        !path.is_empty()
                            && Path::new(path)
                                .components()
                                .all(|x| matches!(x, Component::Normal(_)))
                            && root.join(path).is_file()
                            && (!(second
                                || third
                                || fourth
                                || fifth
                                || sixth
                                || seventh
                                || eighth
                                || ninth)
                                || path
                                    == format!(
                                        "docs/akm4/cycles/{}/stages/{}{:02}.md",
                                        if ninth {
                                            "09"
                                        } else if eighth {
                                            "08"
                                        } else if seventh {
                                            "07"
                                        } else if sixth {
                                            "06"
                                        } else if fifth {
                                            "05"
                                        } else if fourth {
                                            "04"
                                        } else if third {
                                            "03"
                                        } else {
                                            "02"
                                        },
                                        if i < 10 { "R" } else { "C" },
                                        if i < 10 { i + 1 } else { i - 9 }
                                    )),
                        "evidence missing/unsafe",
                    )?;
                }
                n += 1;
            }
            (Some("PLANNED"), Some("NOT_RUN")) => {
                require(ev.is_empty(), "pending evidence")?;
                pending = true;
            }
            _ => return Err("invalid stage status".into()),
        }
    }
    let ready = if n == 20 {
        json!([])
    } else {
        json!([stage_id(n)])
    };
    require(p["ready"] == ready, "ready mismatch")?;
    require(
        p["status"]
            == if n == 20 {
                "SCOPED_CYCLE_CLOSED_WITH_OPEN_OBLIGATIONS"
            } else {
                "ACTIVE_USER_AUTHORIZED"
            },
        "cycle status",
    )?;
    Ok(n)
}
fn command_at(root: &Path, action: &str, path: &str) -> Result<Value> {
    let p = read_json(&root.join(path))?;
    require(
        (path == NINTH && p["cycle_id"] == "09")
            || (path == EIGHTH && p["cycle_id"] == "08")
            || (path == SEVENTH && p["cycle_id"] == "07")
            || (path == SIXTH && p["cycle_id"] == "06")
            || (path == FIFTH && p["cycle_id"] == "05")
            || (path == FOURTH && p["cycle_id"] == "04")
            || (path == THIRD && p["cycle_id"] == "03")
            || (path == SECOND && p["cycle_id"] == "02")
            || (path == FIRST && p.get("cycle_id").is_none()),
        "cycle path mismatch",
    )?;
    let n = validate(&p, root)?;
    match action {
        "validate" | "next" => Ok(
            json!({"plan_id":"METROFLOW-AKM4","version":"4.0.0","cycle_id":if path==NINTH {"09"} else if path==EIGHTH {"08"} else if path==SEVENTH {"07"} else if path==SIXTH {"06"} else if path==FIFTH {"05"} else if path==FOURTH {"04"} else if path==THIRD {"03"} else if path==SECOND {"02"} else {"01"},"status":"LEDGER_VALIDATED_ONLY","scoped_completed":n,"total":20,"ready":p["ready"],"release_accepted":false,"automatic_start":false}),
        ),
        "render" => Ok(p),
        _ => Err("expected validate|next|render".into()),
    }
}

pub fn command_first(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, FIRST)
}
pub fn command_second(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, SECOND)
}
pub fn command_third(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, THIRD)
}
pub fn command_fourth(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, FOURTH)
}
pub fn command_fifth(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, FIFTH)
}
pub fn command_sixth(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, SIXTH)
}
pub fn command_seventh(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, SEVENTH)
}
pub fn command_eighth(root: &Path, action: &str) -> Result<Value> {
    command_at(root, action, EIGHTH)
}
pub fn command(root: &Path, action: &str) -> Result<Value> {
    let marker = root.join("docs/akm4/ACTIVE_CYCLE");
    if marker.try_exists().map_err(|e| e.to_string())? {
        let id = std::fs::read_to_string(marker).map_err(|e| e.to_string())?;
        match id.as_str() {
            "02\n" => command_at(root, action, SECOND),
            "03\n" => command_at(root, action, THIRD),
            "04\n" => command_at(root, action, FOURTH),
            "05\n" => command_at(root, action, FIFTH),
            "06\n" => command_at(root, action, SIXTH),
            "07\n" => command_at(root, action, SEVENTH),
            "08\n" => command_at(root, action, EIGHTH),
            "09\n" => command_at(root, action, NINTH),
            _ => Err("invalid explicit active cycle".into()),
        }
    } else {
        command_first(root, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_promotion_skipped_stage_and_changed_targets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join("docs/akm4/PLAN.json")).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["status"] = json!("PLANNED");
        bad["stages"][0]["execution"] = json!("NOT_RUN");
        bad["stages"][0]["evidence_refs"] = json!([]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["proposed_numerical_targets"] = json!({});
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["../outside"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][10]["depends_on"] = json!([]);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle02_cannot_reuse_old_stage_or_unpin_parent() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(SECOND)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["current_scheduler"] = json!(FIRST);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle03_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(THIRD)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/02/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle04_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(FOURTH)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/03/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle05_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(FIFTH)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/04/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle06_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(SIXTH)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/05/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle07_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(SEVENTH)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/06/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle08_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(EIGHTH)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/07/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
    #[test]
    fn cycle09_requires_immutable_parent_and_own_evidence() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let p = read_json(&root.join(NINTH)).unwrap();
        assert!(validate(&p, &root).is_ok());
        let mut bad = p.clone();
        bad["parent_plan_sha256"] = json!("bad");
        assert!(validate(&bad, &root).is_err());
        let mut bad = p.clone();
        bad["stages"][0]["evidence_refs"] = json!(["docs/akm4/cycles/08/stages/R01.md"]);
        assert!(validate(&bad, &root).is_err());
        let mut bad = p;
        bad["release_accepted"] = json!(true);
        assert!(validate(&bad, &root).is_err());
    }
}
