// Compile from crates/metroflow-control/examples. Use the actual C09 driver.
#[allow(dead_code)]
#[path = "q13_matrix_driver.rs"]
mod matrix;
use std::path::PathBuf;
fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let input = args.next().unwrap();
    let work = args.next().unwrap();
    let published = metroflow_control::read_json(&work.join("matrix.json")).unwrap();
    let table = &published["routing_3grid_125_0625_03125"]["separate_q10_tdsp_regret_table"];
    let root = work.join("matrix/route");
    for (grid, d) in [
        ("coarse", input.join("connected")),
        ("fine", input.join("fine-standard")),
        ("ufine", root.join("inputs/ufine")),
    ] {
        for arm in ["fixed", "spillback_enroute_off", "spillback_enroute_on"] {
            let dir = root.join("runs").join(arm).join(grid);
            let trips =
                metroflow_control::q10_theory::load_outward_cars(&dir.join("trips.csv")).unwrap();
            let v = matrix::quick_tdsp_regret(
                &d.join("closure0.manifest.sparse.json"),
                &dir.join("link_traj.json"),
                &trips,
            )
            .unwrap();
            println!("{grid} {arm} {v}");
            assert_eq!(v, table[arm][grid]);
        }
    }
}
