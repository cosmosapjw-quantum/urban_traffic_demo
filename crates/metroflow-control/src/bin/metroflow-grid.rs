use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.as_slice() {
        [mode, bins, grid, probe, out] if mode == "confirm" => metroflow_control::qim_grid_run::probe::confirm(Path::new(bins),Path::new(grid),Path::new(probe),Path::new(out)),
        [mode, bins, grid, feeder, out] if mode == "resolved" => metroflow_control::qim_grid_run::step::paired(Path::new(bins),Path::new(grid),Path::new(feeder),Path::new(out)),
        [mode, man] if mode == "step" => {let m=metroflow_control::read_json(Path::new(man))?;println!("{}",metroflow_control::qim_grid_run::step::select(&m["static"],10.)?); Ok(())},
        [mode, bins, city, out] if mode == "baseline" || mode == "feeder" => {
            metroflow_control::qim_grid_run::campaign(
                Path::new(bins),
                Path::new(city),
                Path::new(out),
                mode == "feeder",
            )
        }
        _ => Err("usage: metroflow-grid baseline|feeder BINS CITY NEW_DIR | resolved BINS GRID FEEDER NEW_DIR | confirm BINS GRID PROBE NEW_DIR | step MANIFEST (from repo root)".into()),
    }
}
