//! Render all paired 5-minute queue observations from the arterial closure study.
//! Run with the results directory. Regeneration replaces only lock-trajectories.svg.
use metroflow_control::{read_json, require, Result};
use std::{fmt::Write as _, fs, path::Path};

// Queue observation files contain the manifest identity, but no step_s field.
// Bind the two grids to the manifests of the verified paired replays.
const GRIDS: [(&str, &str); 2] = [
    (
        "coarse",
        "27b95644f712b5456314deea511d2ae4dca239355cae23636d57b6448af46b99",
    ),
    (
        "fine",
        "96dd2f731e04d3d39cef310994622dd09da0cee8d2c8c69a1a722ee2cddbc3ad",
    ),
];
const CITY: &str = "5950dcbac53046797da75ade26fb4aee37f7411567f2cb3181c8c909b7b3d542";
const POLICIES: [(&str, &str, &str, &str); 4] = [
    ("base", "Baseline", "Fixed routes", "Event entry"),
    ("gain300", "Rerouting", "10 s updates", "300 s threshold"),
    ("causal", "Causal entry", "Fixed routes", "Road priority"),
    ("anchors", "Clock anchors", "Fixed routes", "Causal entry"),
];
const STEP_MIN: usize = 5;
const COUNT: usize = 24 * 60 / STEP_MIN;
struct Series {
    // The first index is 00:05. No midnight initial condition is inferred.
    values: Vec<[u64; 2]>,
    first: Option<usize>,
}

fn load(dir: &Path, group: &str, (grid, id): (&str, &str)) -> Result<Series> {
    let input = read_json(&dir.join(format!("{group}-{grid}.json")))?;
    let binding = &input["binding"];
    let spec = binding["run_spec"].as_str().ok_or("run specification")?;
    let has = |s: &str| spec.split(';').any(|v| v == s);
    let causal = matches!(group, "causal" | "anchors");
    require(
        input["schema"] == "metroflow_queue_bound_v1"
            && input["sample_s"] == STEP_MIN * 60
            && binding["city_identity"] == CITY
            && binding["manifest_static_identity"] == id
            && has(if causal {
                "source=causal"
            } else {
                "source=event"
            })
            && has("clock=anchors") == (group == "anchors")
            && has("routing=dynamic") == (group == "gain300")
            && (group != "gain300" || has("route_update=10") && has("route_abs=300")),
        "unexpected grid, observation format or policy",
    )?;
    let rows = input["samples"].as_array().ok_or("missing samples")?;
    require(rows.len() == COUNT, "incomplete day")?;
    let mut values = Vec::with_capacity(COUNT);
    let mut first = None;
    let mut previous = 0;
    for (i, s) in rows.iter().enumerate() {
        let road = s["on_road"].as_u64().ok_or("on_road")?;
        let locked = s["locked_vehicles"].as_u64().ok_or("locked_vehicles")?;
        require(
            s["t"].as_f64() == Some(((i + 1) * STEP_MIN * 60) as f64)
                && previous <= locked
                && locked <= road,
            "bad observation time or vehicle stock",
        )?;
        if locked > 0 && first.is_none() {
            first = Some(i);
        }
        values.push([road, locked]);
        previous = locked;
    }
    require(
        input["locked_end"] == previous
            && match first {
                Some(i) => {
                    input["first_sample_s"].as_f64() == Some(((i + 1) * STEP_MIN * 60) as f64)
                }
                None => input["first_sample_s"].is_null(),
            },
        "summary disagrees with observations",
    )?;
    Ok(Series { values, first })
}

fn number(n: u64) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", n / 1000, n % 1000)
    }
}

fn panel(s: &mut String, series: &Series, x: i32, y: i32, step: u64) {
    // Plot width 576 pixels gives exactly two SVG units per sample.
    let xend = x + 576;
    let base = y + 165;
    let pos = |i: usize, n: u64| {
        (
            x + 2 * (i as i32 + 1),
            base as f64 - 55. * n as f64 / step as f64,
        )
    };
    let [road, locked] = series.values[COUNT - 1].map(number);
    let label = match series.first {
        Some(i) => {
            let m = (i + 1) * STEP_MIN;
            format!("First detection  {:02}:{:02}", m / 60, m % 60)
        }
        None => "No lock detected".to_string(),
    };
    writeln!(s,r##"<g><title>{label}. At 24:00, {road} vehicles on the road and {locked} confirmed locked.</title>
 <text x="{x}" y="{}" class="tag">{label}</text>
 <text x="{xend}" y="{}" text-anchor="end">24:00    On road  {road}    ·    Locked  {locked}</text>
 <rect x="{}" y="{y}" width="72" height="165" fill="#faebcb"/>"##,y-19,y-19,x+168).unwrap();
    for tick in 0..=3 {
        let h = base - 55 * tick;
        let value = number(step * tick as u64);
        writeln!(s,r#"<path d="M{x} {h}H{xend}" class="grid"/><text x="{}" y="{}" text-anchor="end" class="tick">{value}</text>"#,x-12,h+5).unwrap();
    }
    for hour in [0, 3, 6, 9, 12, 15, 18, 21, 24] {
        let px = x + hour * 24;
        writeln!(s,r#"<path d="M{px} {base}v6" class="grid"/><text x="{px}" y="{}" class="tick" text-anchor="middle">{hour:02}</text>"#,base+25).unwrap();
    }
    let mut road_line = String::new();
    let mut lock_line = String::new();
    for (i, &[a, b]) in series.values.iter().enumerate() {
        let (u, v) = pos(i, a);
        write!(road_line, "{u},{v:.2} ").unwrap();
        write!(lock_line, "{u},{:.2} ", pos(i, b).1).unwrap();
    }
    // Thin dashes over the wider solid stroke keep both series visible at equality.
    writeln!(s,r#"<polyline points="{road_line}" class="road"/><polyline points="{lock_line}" class="locked"/>"#).unwrap();
    if let Some(i) = series.first {
        let (u, v) = pos(i, series.values[i][1]);
        writeln!(s,r##"<circle cx="{u}" cy="{v:.2}" r="5.5" stroke="white" stroke-width="2" fill="#c44622"/>"##).unwrap();
    }
    s.push_str("</g>\n");
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    require(args.len() == 2, "usage: metroflow-queue-figure RESULTS_DIR")?;
    let dir = Path::new(&args[1]);
    let anchors = GRIDS
        .iter()
        .all(|(grid, _)| dir.join(format!("anchors-{grid}.json")).is_file());
    let policies = &POLICIES[..if anchors { 4 } else { 3 }];
    let mut rows = Vec::new();
    for &(group, ..) in policies {
        rows.push([load(dir, group, GRIDS[0])?, load(dir, group, GRIDS[1])?]);
    }
    let peak = rows
        .iter()
        .flatten()
        .flat_map(|s| s.values.iter())
        .map(|v| v[0])
        .max()
        .ok_or("empty samples")?;
    let step = peak.div_ceil(3000).max(1) * 1000;
    let foot = 176 + rows.len() as i32 * 256;
    let height = foot + 87;
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="{height}" viewBox="0 0 1600 {height}">
<title>Road occupancy and confirmed queue locks</title>
<desc>Five-minute observations of vehicle counts in a simulated city. Each row shows one policy at both time steps. Arterial s65-197 closes at 07:00 and reopens at 10:00. Red dots mark the first observed lock.</desc>
<style>text{{font-family:'DejaVu Sans',sans-serif;fill:#18364a;font-size:16px}}.head{{font-size:32px;font-weight:bold}}.col{{font-size:22px;font-weight:bold}}.tick{{font-size:15px;fill:#465e6b}}.tag{{font-weight:bold;fill:#275060}}.grid{{stroke:#ccd9de;stroke-width:1.2}}.road{{fill:none;stroke:#006577;stroke-width:4;stroke-linejoin:round}}.locked{{fill:none;stroke:#c44622;stroke-width:2.9;stroke-dasharray:7 5;stroke-linejoin:round}}</style>
<rect width="1600" height="{height}" fill="white"/>
<text x="41" y="49" class="head">Road occupancy and confirmed queue locks</text>
<path class="road" d="M913 42h42"/><text x="965" y="48">On road</text>
<path class="locked" d="M1073 42h42"/><text x="1125" y="48">Locked</text>
<rect x="1235" y="31" width="37" height="21" fill="#faebcb"/><text x="1283" y="48">Road closed 07:00–10:00</text>
<text x="41" y="89">Each line connects 5-minute observations. Counts include only vehicles on the road. Both time steps use the same scale.</text>
<path class="grid" d="M41 111H1558"/>
<text x="41" y="150" class="tag">POLICY</text>
<text x="296" y="150" class="col">1.25 s time step</text>
<text x="970" y="150" class="col">0.625 s time step</text>
"##
    );
    for (i, ((_, title, a, b), pair)) in policies.iter().zip(&rows).enumerate() {
        let start = 167 + i as i32 * 256;
        writeln!(s,r#"<path class="grid" d="M41 {start}H1558"/><text x="41" y="{}" class="col">{title}</text><text x="41" y="{}">{a}</text><text x="41" y="{}">{b}</text>"#,start+104,start+135,start+161).unwrap();
        panel(&mut s, &pair[0], 296, start + 51, step);
        panel(&mut s, &pair[1], 970, start + 51, step);
    }
    writeln!(s,r##"<path class="grid" d="M41 {foot}H1558"/>
 <circle cx="47" cy="{}" r="5" fill="#c44622"/>
 <text x="63" y="{}">First detection in a sample. The actual lock may start earlier. A zero count does not rule out undetected locks.</text>
 <text x="41" y="{}">Horizontal axis in hours, vertical axis in vehicles. Locked vehicles form a subset of road occupancy. Vehicles awaiting entry are excluded.</text>
 </svg>"##,foot+26,foot+32,foot+63).unwrap();
    let dest = dir.join("lock-trajectories.svg");
    fs::write(&dest, s).map_err(|e| e.to_string())?;
    println!(
        "{}: {} policies, 2 steps, {COUNT} observations per run, peak {peak}",
        dest.display(),
        rows.len()
    );
    Ok(())
}
