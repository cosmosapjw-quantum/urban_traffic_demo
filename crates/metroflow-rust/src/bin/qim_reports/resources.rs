use super::AccurateSum;
use super::R;
use serde_json::{json, Map, Value};
use std::{fs, path::Path};
#[derive(Clone, Copy, Debug)]
pub struct Usage {
    pub wall: f64,
    pub cpu: f64,
    pub rss: f64,
}
fn num(s: &str) -> R<f64> {
    let v = s.parse::<f64>().map_err(|e| e.to_string())?;
    if v >= 0. && v.is_finite() {
        Ok(v)
    } else {
        Err(format!("invalid timing {s}"))
    }
}
fn parse(text: &str, compact: bool) -> R<Usage> {
    let (wall, user, system, rss) = if compact {
        let words = text.split_whitespace().collect::<Vec<_>>();
        let [w, u, s, r] = words.as_slice() else {
            return Err("invalid .resources record".into());
        };
        (num(w)?, num(u)?, num(s)?, *r)
    } else {
        let value = |prefix: &str| {
            text.lines()
                .find_map(|l| l.trim().strip_prefix(prefix))
                .map(str::trim)
                .ok_or_else(|| format!("missing {prefix}"))
        };
        let t = value("Elapsed (wall clock) time (h:mm:ss or m:ss):")?;
        let mut parts = t.split(':').map(num).collect::<R<Vec<_>>>()?;
        let wall = match parts.as_mut_slice() {
            [m, s] => *s + 60.0 * *m,
            [h, m, s] => *s + 60.0 * *m + 3600.0 * *h,
            _ => return Err(format!("invalid wall time {t}")),
        };
        (
            wall,
            num(value("User time (seconds):")?)?,
            num(value("System time (seconds):")?)?,
            value("Maximum resident set size (kbytes):")?,
        )
    };
    let kib = rss.parse::<u64>().map_err(|e| e.to_string())?;
    Ok(Usage {
        wall,
        cpu: user + system,
        rss: kib as f64 / 1048576.,
    })
}
pub fn usage(dir: &Path, stem: &str) -> R<Option<Usage>> {
    for (ext, compact) in [("time", false), ("resources", true)] {
        let path = dir.join(format!("{stem}.{ext}"));
        match fs::read_to_string(&path) {
            Ok(data) => {
                return parse(&data, compact)
                    .map(Some)
                    .map_err(|e| format!("{}: {e}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(None)
}
pub fn complete(dir: &Path) -> bool {
    if dir.join("done").is_file() {
        return true;
    }
    let nonempty = |name: String| {
        dir.join(name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    };
    nonempty("init.resources".into())
        && (0..=5).all(|i| {
            ["day", "state", "access"]
                .iter()
                .all(|p| nonempty(format!("{p}_{i}.json")))
                && nonempty(format!("day_{i}.resources"))
                && (i == 0 || nonempty(format!("step_{i}.resources")))
        })
}
fn round(x: f64, d: usize) -> f64 {
    // Fixed-decimal formatting uses the same nearest-even conversion as Python round on finite binary64.
    format!("{x:.d$}").parse().expect("finite rounded number")
}
fn numbers(dir: &Path, kind: &str) -> R<Vec<Usage>> {
    let mut ids = std::collections::BTreeSet::new();
    let prefix = format!("{kind}_");
    for e in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let f = e.file_name();
        if let Some(s) = f
            .to_str()
            .and_then(|n| n.strip_prefix(&prefix))
            .and_then(|n| {
                n.strip_suffix(".time")
                    .or_else(|| n.strip_suffix(".resources"))
            })
        {
            let i = s
                .parse::<usize>()
                .map_err(|_| format!("invalid {kind} timing index {s}"))?;
            if s != i.to_string() {
                return Err(format!("noncanonical {kind} index {s}"));
            }
            ids.insert(i);
        }
    }
    ids.into_iter()
        .map(|i| usage(dir, &format!("{kind}_{i}"))?.ok_or_else(|| "timing disappeared".into()))
        .collect()
}
fn stats(mut x: Vec<f64>) -> Value {
    if x.is_empty() {
        return Value::Null;
    }
    x.sort_by(f64::total_cmp);
    json!({"min":x[0],"median_upper":x[x.len()/2],"max":x.last(),"n":x.len()})
}
pub fn cost(root: &Path) -> R<Value> {
    let mut dirs = fs::read_dir(root)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    dirs.sort_by_key(|d| d.file_name());
    let mut records = Map::new();
    let (mut dw, mut dc, mut sw, mut tw, mut peaks) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for e in dirs {
        let dir = e.path();
        if !dir.is_dir() || !complete(&dir) {
            continue;
        }
        let days = numbers(&dir, "day")?;
        let steps = numbers(&dir, "step")?;
        let init = usage(&dir, "init")?;
        let all = days.iter().chain(&steps).chain(init.iter());
        let total_wall = round(AccurateSum::of(all.clone().map(|x| x.wall)), 1);
        let total_cpu = round(AccurateSum::of(all.clone().map(|x| x.cpu)), 1);
        let peak = round(
            all.map(|x| x.rss)
                .reduce(f64::max)
                .ok_or("completed campaign without timing records")?,
            3,
        );
        let daywall: Vec<_> = days.iter().map(|x| round(x.wall, 2)).collect();
        let daycpu: Vec<_> = days.iter().map(|x| round(x.cpu, 2)).collect();
        let stepwall: Vec<_> = steps.iter().map(|x| round(x.wall, 2)).collect();
        dw.extend_from_slice(&daywall);
        dc.extend_from_slice(&daycpu);
        sw.extend_from_slice(&stepwall);
        tw.push(total_wall);
        peaks.push(peak);
        records.insert(
            e.file_name()
                .into_string()
                .map_err(|_| "invalid campaign name")?,
            json!({
        "days": days.len(),
        "day_wall_s": daywall,
        "day_cpu_s": daycpu,
        "step_wall_s": stepwall,
        "init_wall_s": init.map(|t|round(t.wall,2)),
        "total_wall_s": total_wall,
        "total_cpu_s": total_cpu,
        "peak_rss_gib": peak}),
        );
    }
    let sum = AccurateSum::of(tw.iter().copied()).round_ties_even() as u64;
    Ok(json!({
        "campaigns": records,
        "aggregate": {"day_wall":stats(dw),
        "day_cpu": stats(dc),
        "step_wall": stats(sw),
        "total_wall": stats(tw),
        "sum_s": sum,
        "peak_rss_gib": stats(peaks)}}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_formats() {
        let a = parse("3661.25 2 3 1048576", true).unwrap();
        let b=parse("Elapsed (wall clock) time (h:mm:ss or m:ss): 1:01:01.25\nUser time (seconds): 2\nSystem time (seconds): 3\nMaximum resident set size (kbytes): 1048576",false).unwrap();
        assert_eq!((a.wall, a.cpu, a.rss), (b.wall, b.cpu, b.rss));
        assert!(parse("nan 1 1 50", true).is_err());
    }
}
