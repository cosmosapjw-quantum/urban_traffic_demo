//! Strict Rust spatial-frame ledger auditor (`C07`, fixes Defects 5 & 6).
//!
//! Enforces:
//! - Mandatory 64-char lowercase hex `state_digests[i].sha256` AND `frames[i].state_sha256`
//!   and exact equality (never skipped when raw `sha256` is absent).
//! - Mandatory row-derived `total_atoms`, `total_pending`, `max_atoms`, `nonempty_links`
//!   checked against exact folded cell arrays AND per-minute `series_per_minute`.
//! - Exact dense/delta reconstruction with bounds & duplicate-link checks.
//! - Strictly increasing timestamps (`900..=86400`, 96 frames; or 95 only under `--legacy-95`).
use crate::{require, Result};
use serde_json::{json, Value};

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn nonneg_int_u64(v: &Value, label: &str) -> Result<u64> {
    if let Some(u) = v.as_u64() {
        return Ok(u);
    }
    if let Some(f) = v.as_f64() {
        if f.is_finite() && f >= 0.0 && f.fract() == 0.0 && f <= ((1u64 << 53) - 1) as f64 {
            return Ok(f as u64);
        }
    }
    Err(format!("{label}: expected exact non-negative integer"))
}

pub fn audit_frames_strict(sp: &Value, day: &Value, folded: bool, legacy_95: bool) -> Result<Value> {
    let index = |v: &Value| {
        v.as_u64()
            .and_then(|x| usize::try_from(x).ok())
            .ok_or_else(|| "invalid link index".to_owned())
    };
    let n = index(&sp["link_count"])?;
    let parents = if folded {
        let p = day["transit_row_parent_links"]
            .as_array()
            .ok_or("missing parents")?;
        require(
            !p.is_empty() && day["transit_row_orig_cells"] == n,
            "invalid fold",
        )?;
        let out = p.iter().map(index).collect::<Result<Vec<_>>>()?;
        for w in out.windows(2) {
            require(w[1] > w[0], "transit_row_parent_links must be strictly increasing")?;
        }
        out
    } else {
        require(
            day.get("transit_row_parent_links").is_none(),
            "unexpected fold",
        )?;
        vec![]
    };
    require(
        n > 0 && parents.iter().all(|&p| p < n),
        "invalid physical links",
    )?;
    let frames = sp["frames"].as_array().ok_or("missing frames")?;
    if legacy_95 {
        require(
            frames.len() == 95 && sp["unobserved_digest_times_s"] == json!([86400.0]),
            "observation horizon",
        )?;
    } else {
        require(
            frames.len() == 96 && sp["unobserved_digest_times_s"] == json!([]),
            "observation horizon",
        )?;
    }
    let raw_digests = day["state_digests"]
        .as_array()
        .ok_or("missing state_digests")?;
    require(
        raw_digests.len() >= frames.len(),
        "state_digests shorter than frames",
    )?;

    let mut current = Vec::<[f64; 5]>::new();
    let mut checks = json!({});
    let number = |v: &Value| {
        v.as_f64()
            .filter(|x| x.is_finite() && *x >= 0.0)
            .ok_or_else(|| "invalid stock".to_owned())
    };
    let row = |v: &Value| -> Result<[f64; 5]> {
        require(v.as_array().is_some_and(|a| a.len() == 5), "invalid row")?;
        let spd = number(&v[4])?;
        Ok([
            number(&v[0])?,
            number(&v[1])?,
            number(&v[2])?,
            number(&v[3])?,
            if spd == 0.0 { 0.0 } else { spd },
        ])
    };
    let minutes = day["series_per_minute"]
        .as_array()
        .ok_or("missing minutes")?;

    for (i, frame) in frames.iter().enumerate() {
        let time = 900.0 * (i + 1) as f64;
        let raw = &raw_digests[i];
        require(
            frame["time_s"] == time && raw["time_s"] == time,
            &format!("frame {i} wrong frame time"),
        )?;

        // Defect 5 fix: raw AND display sha256 are BOTH mandatory, 64-hex lowercase, and equal!
        let raw_sha = raw
            .get("sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("frame {i} missing raw state_digests.sha256"))?;
        require(
            is_hex64(raw_sha),
            &format!("frame {i} invalid raw state_digests.sha256"),
        )?;
        let disp_sha = frame
            .get("state_sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("frame {i} missing display state_sha256"))?;
        require(
            is_hex64(disp_sha),
            &format!("frame {i} invalid display state_sha256"),
        )?;
        require(
            disp_sha == raw_sha,
            &format!("frame {i} state_sha256 mismatch"),
        )?;

        let rows = frame["rows"].as_array().ok_or("missing rows")?;
        match frame["encoding"].as_str() {
            Some("dense") if rows.len() == n => {
                current = rows.iter().map(row).collect::<Result<_>>()?;
            }
            Some("delta") if current.len() == n => {
                let mut seen = vec![false; n];
                for entry in rows {
                    let e_arr = entry.as_array().filter(|a| a.len() == 2).ok_or("invalid delta entry")?;
                    let link = index(&e_arr[0])?;
                    require(link < n && !seen[link], "duplicate or out-of-range delta link")?;
                    seen[link] = true;
                    current[link] = row(&e_arr[1])?;
                }
            }
            _ => return Err(format!("frame {i} invalid spatial encoding")),
        }

        let minute = minutes
            .iter()
            .find(|m| m[0].as_f64() == Some(time))
            .ok_or_else(|| format!("frame {i} missing minute"))?;
        let mut expected_cols = Vec::with_capacity(5);
        for key in ["mass", "pending", "entered", "exited", "speed"] {
            let values = raw["cells"][key].as_array().ok_or("missing cells")?;
            require(values.len() == n + parents.len(), "wrong cell count")?;
            let vals = values.iter().map(number).collect::<Result<Vec<_>>>()?;
            expected_cols.push(vals);
        }
        let mut exp_rows: Vec<[f64; 5]> = (0..n)
            .map(|c| {
                let v = expected_cols[4][c];
                [
                    expected_cols[0][c],
                    expected_cols[1][c],
                    expected_cols[2][c],
                    expected_cols[3][c],
                    if v == 0.0 { 0.0 } else { v },
                ]
            })
            .collect();
        for (j, &parent) in parents.iter().enumerate() {
            let ri = n + j;
            let m0 = exp_rows[parent][0];
            let v0 = exp_rows[parent][4];
            let mb = expected_cols[0][ri];
            let vb = expected_cols[4][ri];
            let m_sum = m0 + mb;
            let v_fold = if m_sum > 0.0 {
                (m0 * v0 + mb * vb) / m_sum
            } else {
                v0.max(vb)
            };
            exp_rows[parent] = [
                m_sum,
                exp_rows[parent][1] + expected_cols[1][ri],
                exp_rows[parent][2] + expected_cols[2][ri],
                exp_rows[parent][3] + expected_cols[3][ri],
                if v_fold == 0.0 { 0.0 } else { v_fold },
            ];
        }
        for (k, key) in ["mass", "pending", "entered", "exited", "speed"]
            .iter()
            .enumerate()
        {
            require(
                current
                    .iter()
                    .zip(&exp_rows)
                    .all(|(r, e)| r[k].to_bits() == e[k].to_bits()),
                &format!("frame {i} ledger mismatch {key}"),
            )?;
            if k < 2 {
                let total = exp_rows.iter().map(|e| e[k]).sum::<f64>();
                require(
                    number(&frame[["total_atoms", "total_pending"][k]])? == total
                        && number(&minute[k + 1])? == total,
                    &format!("frame {i} minute total mismatch"),
                )?;
            }
        }

        // Defect 6 fix: independently re-derive and REQUIRE max_atoms and nonempty_links!
        let mut exp_max_atoms = 0u64;
        for (idx, e) in exp_rows.iter().enumerate() {
            require(
                e[0].is_finite() && e[0] >= 0.0 && e[0].fract() == 0.0 && e[0] <= ((1u64 << 53) - 1) as f64,
                &format!("frame {i} link {idx} non-integer atom mass {}", e[0]),
            )?;
            exp_max_atoms = exp_max_atoms.max(e[0] as u64);
        }
        let exp_nonempty = exp_rows.iter().filter(|e| e[0] > 0.0).count() as u64;
        let got_max_atoms = nonneg_int_u64(
            frame
                .get("max_atoms")
                .ok_or_else(|| format!("frame {i} missing max_atoms"))?,
            &format!("frame {i} max_atoms"),
        )?;
        let got_nonempty = nonneg_int_u64(
            frame
                .get("nonempty_links")
                .ok_or_else(|| format!("frame {i} missing nonempty_links"))?,
            &format!("frame {i} nonempty_links"),
        )?;
        require(
            got_max_atoms == exp_max_atoms,
            &format!("frame {i} max_atoms mismatch: got {got_max_atoms}, expected {exp_max_atoms}"),
        )?;
        require(
            got_nonempty == exp_nonempty,
            &format!("frame {i} nonempty_links mismatch: got {got_nonempty}, expected {exp_nonempty}"),
        )?;

        if let Some(label) = match i {
            0 => Some("first_900s"),
            47 => Some("middle_43200s"),
            94 => Some("penultimate_85500s"),
            95 => Some("last_86400s"),
            _ => None,
        } {
            checks[label] = json!({
                "frame_index": i,
                "time_s": time,
                "total_atoms": frame["total_atoms"],
                "total_pending": frame["total_pending"],
                "max_atoms": exp_max_atoms,
                "links_checked": n,
                "nonempty_links": exp_nonempty,
                "raw_ledger_mismatches": 0
            });
        }
    }
    Ok(json!({
        "checked_frames": checks,
        "ledger_frames_verified": frames.len(),
        "busrow_folded_count": parents.len()
    }))
}
