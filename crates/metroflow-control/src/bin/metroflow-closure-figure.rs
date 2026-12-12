//! Two independent populations: network sink counts and matched outward cars.
use metroflow_control::{read_json, require, Result};
use std::{fmt::Write as _, fs::File, io::Write as _, path::Path};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    require(
        args.len() == 3,
        "usage: metroflow-closure-figure S3_DIRECTORY NEW_FILE.svg",
    )?;
    let dir = Path::new(&args[1]);
    let inventory = read_json(&dir.join("inventory.json"))?;
    let refinements = &inventory["closure_refinements_fixed_denominator"];
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1580" height="730" viewBox="0 0 1580 730">
<title>Step sensitivity during and after arterial closure</title>
<desc>Hourly cumulative sink differences are fine minus coarse. The right panel counts outward cars unfinished at midnight by route policy and simulation step.</desc>
<style>text{font-family:'DejaVu Sans',sans-serif;fill:#18364a;font-size:17px}.head{font-size:26px;font-weight:bold}.note{fill:#435c6c}.key{font-weight:bold;fill:#036f67}.grid{stroke:#d6e1e5;stroke-width:1}.axis{stroke:#516f7c;stroke-width:1.5}.val{font-size:16px;font-weight:bold}</style>
<rect width="1580" height="730" fill="white"/>
<text x="45" y="39" class="key" letter-spacing="2">METROFLOW   /   CONNECTED NETWORK</text>
<text x="1535" y="39" text-anchor="end">Arterial s65-197 closed 07:00–10:00   ·   24-hour simulation</text>
<path class="axis" d="M45 59H1535"/><path class="grid" d="M936 88V620"/>
<text x="45" y="109" class="head">A   Difference in cumulative network exits</text>
<text x="45" y="147">Fine (0.625 s) minus coarse (1.25 s), as a percentage of 63,884 vehicles</text>
<text x="45" y="184" class="note">Positive values mean more exits at the finer step.</text>
<text x="972" y="109" class="head">B   Unfinished outward cars by 24:00</text>
<text x="972" y="147">Matched cohort of 28,613 cars per simulation</text>
<rect x="973" y="169" width="32" height="16" fill="#9aacb7"/><text x="1016" y="183">1.25 s</text>
<rect x="1130" y="169" width="32" height="16" fill="#006b70"/><text x="1173" y="183">0.625 s</text>
<rect x="284" y="219" width="81" height="360" fill="#fceade"/>
<text x="324.5" y="213" text-anchor="middle" class="val">Closed</text>
<rect x="95" y="255" width="648" height="18" fill="#d8efe9"/>
<path class="axis" d="M95 219V579H743M95 264H743" fill="none"/>"##,
    );
    for k in -7..=1 {
        let y = 264 - k * 45;
        if k != 0 {
            write!(svg, r#"<path class="grid" d="M95 {y}H743"/>"#).unwrap();
        }
        write!(
            svg,
            r#"<text x="83" y="{}" class="note" text-anchor="end">{}%</text>"#,
            y + 5,
            10 * k
        )
        .unwrap();
    }
    for h in [0, 3, 5, 7, 10, 12, 15, 18, 21, 24] {
        let x = 95 + h * 27;
        write!(svg,r#"<path class="axis" d="M{x} 579v5"/><text x="{x}" y="608" text-anchor="middle">{h:02}</text>"#).unwrap();
    }
    for k in 0..=5 {
        let x = 1110 + k * 76;
        write!(svg,r#"<path class="grid" d="M{x} 219V579"/><text x="{x}" y="608" class="note" text-anchor="middle">{}</text>"#,k*2000).unwrap();
    }
    let mut static_counts = [0; 2];
    for (i, (key, name, color)) in [
        ("static", "Static", "#32475a"),
        ("standard", "Standard", "#006c78"),
        ("fast", "Fast", "#bc5218"),
        ("gain300", "Gain 300", "#7352a1"),
    ]
    .iter()
    .copied()
    .enumerate()
    {
        let r = &refinements[key];
        let delta = r["hourly_cumulative_fine_minus_coarse"]
            .as_array()
            .ok_or("missing series")?;
        let total = r["curve"]["denominator_full_day_vehicles"]
            .as_f64()
            .ok_or("missing denominator")?;
        require(
            delta.len() == 24 && total == 63884. && r["curve"]["tolerance"] == 0.02,
            "unexpected time axis, scale or tolerance",
        )?;
        let mut path = String::from("95,264 ");
        let mut pts = String::new();
        let mut end = 0.;
        for (j, v) in delta.iter().enumerate() {
            let diff = v.as_f64().ok_or("missing difference")?;
            let sinks = &r["curve"]["cumulative_sinks"];
            require(
                sinks[1][j].as_f64().ok_or("fine")? - sinks[0][j].as_f64().ok_or("coarse")? == diff,
                "difference orientation",
            )?;
            end = diff * 100. / total;
            require((-70.0..=10.0).contains(&end), "outside plot")?;
            let x = 95 + (j + 1) * 27;
            let y = 264. - 4.5 * end;
            write!(path, "{x},{y:.2} ").unwrap();
            write!(
                pts,
                r#"<circle cx="{x}" cy="{y:.2}" r="3.5" fill="{color}"/>"#
            )
            .unwrap();
        }
        write!(svg,r#"<polyline fill="none" stroke="{color}" stroke-width="3.5" points="{path}"/>{pts}<text x="754" y="{:.2}" style="fill:{color}" class="val">{name} {end:+.1}%</text>"#,269.-4.5*end).unwrap();
        let row = 260 + i * 90;
        write!(
            svg,
            r#"<text x="973" y="{}" class="val" style="fill:{color}">{name}</text>"#,
            row + 6
        )
        .unwrap();
        for (j, dt) in [1.25, 0.625].into_iter().enumerate() {
            let policy = if i == 0 { "standard" } else { key };
            let file = if j == 1 {
                format!("fine-{policy}")
            } else if policy == "standard" {
                "connected_pair".to_owned()
            } else {
                policy.to_owned()
            };
            let p = read_json(&dir.join(format!("{file}.json")))?;
            require(
                p["step_s"] == dt
                    && p["horizon_s"] == 86400.
                    && p["connected_control"] == true
                    && p["site"] == "s65-197"
                    && p["site"] == "s65-197"
                    && p["closure_half_open_s"][0] == 25200
                    && p["closure_half_open_s"][1] == 36000
                    && p["all"]["n"] == 28613
                    && p["policy_variant"] == policy,
                "wrong population, step, closure or routing",
            )?;
            let baseline = p["all"]["static_censored"].as_u64().ok_or("static count")?;
            if i == 0 {
                static_counts[j] = baseline;
            }
            require(static_counts[j] == baseline, "inconsistent fixed routes")?;
            let n = if i == 0 {
                baseline
            } else {
                p["all"]["dynamic_censored"]
                    .as_u64()
                    .ok_or("dynamic count")?
            };
            require(n <= 10000, "car count outside plot")?;
            let y = row + j * 26 - 24;
            let width = n as f64 * 0.038;
            let fill = ["#9aacb7", "#006b70"][j];
            write!(svg,r#"<rect x="1110" y="{y}" width="{width:.2}" height="21" fill="{fill}"/><text class="val" x="{:.2}" y="{}">{n}</text>"#,1119.+width,y+16).unwrap();
        }
    }
    svg.push_str(r##"<path class="grid" d="M45 631H1535"/>
<text x="45" y="662" class="note">Hourly endpoints, 00 to 24 h. The green band marks the ±2% tolerance.</text>
<text x="45" y="697" class="note">Dynamic updates every 60 s (Standard) or 10 s (Fast and Gain 300). Absolute gain threshold 60 s, raised to 300 s for Gain 300.</text>
<text x="972" y="662" class="note">Only outward cars enter the right-hand counts.</text></svg>"##);
    File::create_new(&args[2])
        .and_then(|mut file| file.write_all(svg.as_bytes()))
        .map_err(|e| e.to_string())?;
    Ok(())
}
