//! Render the fixed S3 study without loading a Python runtime or a charting library.
//! Usage: metroflow-physics-figure RAW_ROOT NEW_FILE.svg
use metroflow_control::{read_json, require, Result};
use std::{fmt::Write as _, fs::File, io::Write as _, path::Path};
type Point = (f64, f64);
fn main() -> Result<()> {
    let argv: Vec<_> = std::env::args_os().collect();
    require(
        argv.len() == 3,
        "usage: metroflow-physics-figure RAW_ROOT NEW_FILE.svg",
    )?;
    let root = Path::new(&argv[1]);
    let mut data = Vec::new();
    for (key, dt) in [
        ("10", 10.),
        ("5", 5.),
        ("2_5", 2.5),
        ("1_25", 1.25),
        ("0_625", 0.625),
        ("0_3125", 0.3125),
        ("0_15625", 0.15625),
    ] {
        let r = read_json(
            &root
                .join(if dt == 0.15625 { "confirm" } else { "probe" })
                .join(format!("dt_{key}.json")),
        )?;
        let m = &r["car_travel_time_s"]["outward_release_to_completion"];
        let mean = m["mean"].as_f64().ok_or("mean missing")?;
        require(
            r["time_s"] == 28800.
                && r["step_s"] == dt
                && (360.0..=560.0).contains(&mean)
                && r["route_choice"]["active"] == false,
            "wrong fabric series",
        )?;
        data.push((dt, mean));
    }
    let mut paths = vec![];
    for tag in ["static", "dynamic"] {
        let p = read_json(&root.join(format!("probe/{tag}.physics.json")))?;
        require(
            p["step_s"] == 1.25
                && p["time_s"] == 86400.
                && p["binding"]["manifest_static_identity"]
                    == "575ed3d50219e4d1eb23d80b138a80e9c3b8d0305ae170160b680bf78faf433a"
                && p["binding"]["run_spec"]
                    .as_str()
                    .ok_or("law")?
                    .contains("routing=dynamic")
                    == (tag == "dynamic"),
            "wrong closure or policy",
        )?;
        let mut points = vec![];
        for (i, w) in p["intervals"]
            .as_array()
            .ok_or("intervals")?
            .iter()
            .enumerate()
        {
            let x = w["accumulation_veh"].as_f64().ok_or("N")?;
            let y = w["production_veh_m_s"].as_f64().ok_or("P")? / 1000.;
            require(
                w["end_s"] == 300. * (i + 1) as f64 && x >= 0. && y >= 0.,
                "invalid time or sign",
            )?;
            points.push((x, y));
        }
        require(points.len() == 288, "incomplete day")?;
        paths.push(points);
    }
    let bound = read_json(&root.join("confirm/design.json"))?["policy"]["strict_upper_bound_s"]
        .as_f64()
        .ok_or("missing geometry bound")?;
    require((1.25..2.5).contains(&bound), "unexpected bound")?;
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1500" height="720" viewBox="0 0 1500 720">
<title>Time resolution and network response in a synthetic river city</title>
<desc>Travel time levels off at shorter steps. Static and dynamic routing both show clockwise winding during a bridge closure.</desc>
<style>text{font-family:'DejaVu Sans',sans-serif;fill:#18364a;font-size:16px}.head{font-size:25px;font-weight:bold}.note{fill:#435c6c}.key{font-weight:bold;fill:#036f67}.grid{stroke:#d6e1e5;stroke-width:1}.axis{stroke:#516f7c;stroke-width:1.5}.val{font-size:15px;font-weight:bold}</style>
<rect width="1500" height="720" fill="white"/>
<text x="45" y="39" class="key" letter-spacing="2">METROFLOW   /   RIVER NETWORK   •   SEED 11</text>
<path class="axis" d="M45 59H1455"/><path class="grid" d="M750 88V670"/>
<text x="45" y="109" class="head">A   Travel time under refinement</text>
<text x="45" y="143" class="note">First 8 hours  ·  Fixed routes  ·  Original network</text>
<text x="45" y="190">Mean outward car travel time (s)</text>
<text x="790" y="109" class="head">B   Network response to bridge closure</text>
<text x="790" y="143" class="note">24 hours  ·  Bridge closed 07:00–10:00  ·  1.25 s step</text>
<text x="790" y="190">Production proxy (veh·km/s)</text>
<path d="M1160 185h38" stroke="#bc5218" stroke-width="4"/><text x="1208" y="190">Static</text>
<path d="M1300 185h38" stroke="#006d85" stroke-dasharray="7 4" stroke-width="4"/><text x="1349" y="190">Dynamic</text>"##,
    );
    let xbound = 111. + 94. * (10. / bound).log2();
    write!(
        svg,
        r##"<rect x="{xbound:.2}" y="218" width="{:.2}" height="334" fill="#eaf6f3"/>"##,
        695. - xbound
    )
    .unwrap();
    for i in 0..=5 {
        let y = 552. - 334. * i as f64 / 5.;
        write!(svg,r#"<path class="grid" d="M94 {y:.2}H695"/><text x="82" y="{:.2}" text-anchor="end" class="note">{}</text>"#,y+5.,360+i*40).unwrap();
    }
    write!(svg,r##"<path d="M{xbound:.2} 218V467M{xbound:.2} 504V552" stroke="#05786d" stroke-width="2" stroke-dasharray="5 4"/>
<text x="398" y="264" class="key">Step below {bound:.3} s</text>
<text x="398" y="291" class="note">Shortest link / speed bound</text>
<path class="axis" d="M94 218V552H695 M843 218V552H1443" fill="none"/>"##).unwrap();
    let mut trace = String::new();
    for (i, &(dt, v)) in data.iter().enumerate() {
        let x = 111. + 94. * i as f64;
        let y = 552. - (v - 360.) * 334. / 200.;
        write!(trace, "{x:.2},{y:.2} ").unwrap();
        let ty = if i == 0 { y + 4. } else { y - 19. };
        let lx = match i {
            0 => x + 58.,
            1 => x + 30.,
            _ => x,
        };
        write!(svg,r##"<text x="{lx}" y="{ty:.2}"  class="val" text-anchor="middle">{v:.3}</text><path class="axis" d="M{x} 552v6"/><text x="{x}" y="578" text-anchor="middle">{dt}</text>"##).unwrap();
    }
    write!(
        svg,
        r##"<polyline fill="none" stroke="#06776e" stroke-width="3.5" points="{trace}"/>"##
    )
    .unwrap();
    for (i, &(_, v)) in data.iter().enumerate() {
        write!(svg,r##"<circle cx="{}" cy="{:.2}" r="6" fill="#06776e" stroke="white" stroke-width="2"/>"##,111+94*i,552.-(v-360.)*334./200.).unwrap();
    }
    for i in 0..=7 {
        let y = 552. - 334. * i as f64 / 7.;
        write!(svg,r#"<path class="grid" d="M843 {y:.2}H1443"/><text x="831" y="{:.2}" text-anchor="end" class="note">{i}</text>"#,y+5.).unwrap();
    }
    for i in 0..=6 {
        let x = 843 + i * 100;
        write!(svg,r#"<path class="axis" d="M{x} 552v6"/><text x="{x}" y="578" text-anchor="middle">{}</text>"#,200*i).unwrap();
    }
    let coord = |(x, y): Point| (843. + x * 0.5, 552. - 334. * y / 7.);
    for (i, pts) in paths.iter().enumerate() {
        let mut trace = String::new();
        for &(x, y) in pts {
            require(x <= 1200. && y <= 7., "axis exceeded")?;
            let (u, v) = coord((x, y));
            write!(trace, "{u:.2},{v:.2} ").unwrap();
        }
        let (color, dash) = if i == 0 {
            ("#bc5218", "none")
        } else {
            ("#006d85", "7 4")
        };
        write!(svg,r##"<polyline fill="none" stroke="{color}" stroke-opacity=".85" stroke-width="3" stroke-linejoin="round" stroke-dasharray="{dash}" points="{trace}"/>"##).unwrap();
        for &(a, b) in &[(107, 109), (119, 121)] {
            let (x, y) = coord(pts[a]);
            let (u, v) = coord(pts[b]);
            let ang = (v - y).atan2(u - x);
            let t = if i == 0 { 0.62 } else { 0.38 };
            let t0 = x + (u - x) * t;
            let t1 = y + (v - y) * t;
            let mut arrow = String::new();
            for (dx, dy) in [(11., 0.), (-9., -7.), (-5., 0.), (-9., 7.)] {
                write!(
                    arrow,
                    "{:.2},{:.2} ",
                    t0 + dx * ang.cos() - dy * ang.sin(),
                    t1 + dx * ang.sin() + dy * ang.cos()
                )
                .unwrap();
            }
            write!(
                svg,
                r##"<polygon points="{arrow}" fill="{color}" stroke="white" stroke-width="1.2"/>"##
            )
            .unwrap();
        }
    }
    svg.push_str(r##"<text x="393" y="619" text-anchor="middle">Physical step (s)  ·  Each interval halves the step</text>
<text x="1143" y="619" text-anchor="middle">Mean on-road accumulation (vehicles)</text>
<path class="grid" d="M45 644H713M790 644H1455"/>
<text x="45" y="675" class="note">Means use completed outward trips at each step.</text>
<text x="790" y="675" class="note">Each point covers 5 min. Arrows indicate time direction.</text>
<text x="790" y="700" class="note">Production uses link lengths and exit counts.</text>
</svg>"##);
    File::create_new(&argv[2])
        .and_then(|mut f| f.write_all(svg.as_bytes()))
        .map_err(|e| e.to_string())
}
