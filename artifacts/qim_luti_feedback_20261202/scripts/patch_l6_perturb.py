#!/usr/bin/env python3
"""L6 patch: growth-rule sensitivity to small score perturbations (Rust: metroflow-qim-luti perturb)."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

L = "qim_luti.rs"
sub(L, '''/// One slow epoch: growth from the completed day's access record, the next city snapshot, its''', '''/// Growth decision of `rule` ("A" | "B" | "C") from an access record, without materializing.
pub fn plan_for(state: &State, access: &Value, rule: &str) -> CoreResult<(Plan, Vec<Judgement>)> {
    let (judg, acc, _) = judge(state, access)?;
    let n = state.config.increment + state.pending;
    let p = match rule {
        "A" => rule_a(state, &judg, &acc, n)?,
        "B" => rule_b(state, &judg, n),
        "C" => rule_c(state, &judg, n),
        _ => return Err(bad("rule A|B|C")),
    };
    Ok((p, judg))
}

/// Score perturbation of an access record: every block score (full: impedance mean; legacy:
/// expected composite at 08:00) is multiplied by 1 + eps * u, u in [-1, 1] from a fixed hash of
/// (sample, block). Eligibility inputs are left unchanged.
pub fn perturb_scores(access: &Value, eps: f64, sample: u64) -> Value {
    let u = |b: &str| {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ sample.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for x in b.bytes() {
            h = (h ^ x as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        (h >> 11) as f64 / (1u64 << 53) as f64 * 2. - 1.
    };
    let mut a = access.clone();
    if let Some(rows) = a["full"]["rows"].as_array_mut() {
        for r in rows.iter_mut() {
            let b = r["block"].as_str().unwrap_or("").to_string();
            if let Some(x) = r["impedance_mean"].as_f64() {
                r["impedance_mean"] = json!(x * (1. + eps * u(&b)));
            }
        }
    }
    if let Some(snaps) = a["snapshots"].as_array_mut() {
        for s in snaps.iter_mut() {
            if let Some(rows) = s["blocks"].as_array_mut() {
                for r in rows.iter_mut() {
                    let b = r["block"].as_str().unwrap_or("").to_string();
                    if let Some(x) = r["composite"][2].as_f64() {
                        r["composite"][2] = json!(x * (1. + eps * u(&b)));
                    }
                }
            }
        }
    }
    a
}

/// One slow epoch: growth from the completed day's access record, the next city snapshot, its''')

B = "bin/metroflow-qim-luti.rs"
sub(B, '''use _metroflow_rust::qim_luti::{init, step, Config, State};''', '''use _metroflow_rust::qim_luti::{init, perturb_scores, plan_for, step, Config, State};''')
sub(B, '''        _ => return Err("usage: metroflow-qim-luti init ROOT MATRIX CONFIG_JSON DIR | step ROOT MATRIX DIR N ACCESS_JSON".into()),''', '''        Some("perturb") if a.len() == 7 => {
            // perturb DIR N ACCESS_JSON EPS SAMPLES: L1 change of each rule's placements (and
            // project blocks) under score perturbations of relative size EPS.
            let dir = Path::new(&a[2]);
            let n: u32 = a[3].parse()?;
            let state: State = serde_json::from_value(read(&dir.join(format!("state_{n}.json")))?)?;
            let access = read(Path::new(&a[4]))?;
            let eps: f64 = a[5].parse()?;
            let samples: u64 = a[6].parse()?;
            let mut out = serde_json::Map::new();
            for rule in ["A", "B", "C"] {
                let (base, _) = plan_for(&state, &access, rule).map_err(|e| e.to_string())?;
                let projects = |p: &_Plan| -> std::collections::BTreeSet<usize> { p.projects.iter().map(|x| x.0).collect() };
                let (mut moved, mut proj, mut changed) = (Vec::new(), Vec::new(), 0u64);
                for s in 0..samples {
                    let (p, _) = plan_for(&state, &perturb_scores(&access, eps, s), rule).map_err(|e| e.to_string())?;
                    let d: u64 = p.placed.iter().zip(&base.placed).map(|(x, y)| x.abs_diff(*y)).sum::<u64>() / 2;
                    moved.push(d);
                    proj.push(projects(&p).symmetric_difference(&projects(&base)).count() as u64 / 2);
                    if d > 0 {
                        changed += 1;
                    }
                }
                out.insert(rule.into(), json!({"samples": samples, "changed_samples": changed, "residents_moved_mean": moved.iter().sum::<u64>() as f64 / samples.max(1) as f64,
                    "residents_moved_max": moved.iter().max(), "projects_moved_mean": proj.iter().sum::<u64>() as f64 / samples.max(1) as f64, "projects_moved_max": proj.iter().max()}));
            }
            println!("{}", json!({"epoch": n, "eps": eps, "rules": out}));
        }
        _ => return Err("usage: metroflow-qim-luti init ROOT MATRIX CONFIG_JSON DIR | step ROOT MATRIX DIR N ACCESS_JSON [DAY_REPORT] | perturb DIR N ACCESS_JSON EPS SAMPLES".into()),''')
sub(B, '''type R<T> = Result<T, Box<dyn std::error::Error>>;''', '''type R<T> = Result<T, Box<dyn std::error::Error>>;
type _Plan = _metroflow_rust::qim_luti::Plan;''')
print("perturb patched")
