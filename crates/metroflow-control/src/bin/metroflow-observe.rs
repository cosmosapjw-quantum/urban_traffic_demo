use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.as_slice() {
        [bins, raw, grid, out] => metroflow_control::qim_grid_run::probe::experiments(
            Path::new(bins),
            Path::new(raw),
            Path::new(grid),
            Path::new(out),
        ),
        _ => Err("usage: metroflow-observe BINS RAW BASELINE_GRID NEW_DIR (from repo root)".into()),
    }
}
