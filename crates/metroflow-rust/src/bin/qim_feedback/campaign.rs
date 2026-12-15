use super::{
    fit::{compare, Contrast, Moments, Summary},
    input::Day,
};
use rayon::prelude::*;
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::{Component, Path},
};

#[derive(Serialize)]
pub struct Campaign {
    name: String,
    transitions: Vec<Contrast>,
}
#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    campaigns: Vec<Campaign>,
    pub pooled_project: Summary,
    pub pooled_fill: Summary,
    project_with_no_fit: u64,
    fill_with_no_fit: u64,
}
fn indices(dir: &Path) -> Result<Vec<usize>, String> {
    let mut states = BTreeSet::new();
    let mut access = BTreeSet::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let Some(stem) = name.to_str().and_then(|s| s.strip_suffix(".json")) else {
            continue;
        };
        let (set, suffix) = if let Some(n) = stem.strip_prefix("state_") {
            (&mut states, n)
        } else if let Some(n) = stem.strip_prefix("access_") {
            (&mut access, n)
        } else {
            continue;
        };
        if suffix.is_empty() || !suffix.bytes().all(|v| v.is_ascii_digit()) {
            continue;
        }
        let i = suffix
            .parse::<usize>()
            .map_err(|_| format!("invalid epoch index {suffix}"))?;
        if i.to_string() != suffix {
            return Err(format!("noncanonical epoch index {suffix}"));
        }
        set.insert(i);
    }
    if states.is_empty() || states != access || states.iter().copied().ne(0..states.len()) {
        return Err(format!(
            "{}: need matching contiguous state/access files starting at zero",
            dir.display()
        ));
    }
    Ok(states.into_iter().collect())
}
fn campaign(root: &Path, name: &str) -> Result<Campaign, String> {
    let dir = root.join(name);
    let mut previous = None;
    let mut transitions = Vec::new();
    for i in indices(&dir)? {
        let day = Day::read(
            &dir.join(format!("state_{i}.json")),
            &dir.join(format!("access_{i}.json")),
        )?;
        if day.epoch != i {
            return Err(format!("{name}: epoch mismatch at {i}"));
        }
        if let Some(ref old) = previous {
            transitions.push(compare(old, &day).map_err(|e| format!("{name}, epoch {i}: {e}"))?);
        }
        previous = Some(day);
    }
    Ok(Campaign {
        name: name.into(),
        transitions,
    })
}
pub fn scan(root: &Path, workers: usize, names: &[String]) -> Result<Report, String> {
    let mut seen = HashSet::new();
    if workers == 0 || names.is_empty() {
        return Err("positive worker count and named campaigns required".into());
    }
    for n in names {
        let path = Path::new(n);
        let single =
            matches!(path.components().next(),Some(Component::Normal(c)) if c == path.as_os_str());
        if !single
            || !seen.insert(
                root.join(n)
                    .canonicalize()
                    .map_err(|e| format!("{n}: {e}"))?,
            )
        {
            return Err(format!("invalid or duplicate campaign {n}"));
        }
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers.min(names.len()))
        .build()
        .map_err(|e| e.to_string())?;
    let ordered = pool.install(|| {
        names
            .par_iter()
            .map(|n| campaign(root, n))
            .collect::<Vec<_>>()
    });
    let campaigns = ordered.into_iter().collect::<Result<Vec<_>, _>>()?;
    let (mut project, mut fill) = (Moments::default(), Moments::default());
    let (mut project_with_no_fit, mut fill_with_no_fit) = (0, 0);
    for c in &campaigns {
        for t in &c.transitions {
            project.combine(t.project.accumulator);
            fill.combine(t.fill.accumulator);
            project_with_no_fit += t.project.raw.n - t.project.residual.n;
            fill_with_no_fit += t.fill.raw.n - t.fill.residual.n;
        }
    }
    Ok(Report {
        schema: "qim_feedback_control_v1",
        campaigns,
        pooled_project: project.summary(),
        pooled_fill: fill.summary(),
        project_with_no_fit,
        fill_with_no_fit,
    })
}
