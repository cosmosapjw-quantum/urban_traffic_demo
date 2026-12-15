use _metroflow_rust::atlas_fabric_prod;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const EXPECTED_ATLAS_FABRIC_V20_SHA: &str =
    "82513ff8393b8037084da21f2007b2e2a4dc7fc492d40aefe179e10fc0266f18";
const EXPECTED_ATLAS_GROW_V20_SHA: &str =
    "caa5b64695ce1d962a62d4211223cb3d5fd9f0fd0c9ee664fbcf605a79f40453";

fn sha256_file(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    format!("{:x}", Sha256::digest(&bytes))
}

fn read_json_and_check_portable(path: &Path) -> Value {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(
        !raw.contains("/home/"),
        "host path leaked into {}",
        path.display()
    );
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

#[test]
fn q09_n07_preserves_v20_generators_byte_intact() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert_eq!(
        sha256_file(&root.join("crates/metroflow-rust/src/atlas_fabric.rs")),
        EXPECTED_ATLAS_FABRIC_V20_SHA,
        "UGD-1 Option A violated: atlas_fabric.rs must remain byte-intact"
    );
    assert_eq!(
        sha256_file(&root.join("crates/metroflow-rust/src/atlas_grow.rs")),
        EXPECTED_ATLAS_GROW_V20_SHA,
        "UGD-1 Option A violated: atlas_grow.rs must remain byte-intact"
    );
}

#[test]
fn q09_n07_sweep_loto_and_flagship_receipts_pass_all_gates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shape_dir = root.join("results/q09_production_release_20261213/N07_SHAPE");

    let sweep = read_json_and_check_portable(&shape_dir.join("sweep_50_prod.json"));
    assert_eq!(sweep["gate_pass"], true);
    assert_eq!(sweep["requested"], 50);
    assert_eq!(sweep["passed"], 50);
    assert_eq!(sweep["small_faces_total"], 0);
    assert_eq!(sweep["corridor_violations_total"], 0);

    let loto = read_json_and_check_portable(&shape_dir.join("loto_218_prod.json"));
    assert_eq!(loto["gate_pass"], true);
    assert_eq!(loto["requested"], 218);
    assert_eq!(loto["built_v21"], 218);
    assert_eq!(loto["small_faces_total_v21"], 0);
    assert_eq!(loto["corridor_violations_total_v21"], 0);
    assert_eq!(loto["all_density_medians_in_0_85_1_25"], true);
    assert_eq!(loto["all_own_band_use_medians_in_0_90_1_15"], true);
    assert_eq!(loto["gridiron_elongation_pass"], true);
    assert_eq!(loto["no_other_family_elongation_regression"], true);

    let fams = loto["families"].as_object().expect("families object");
    assert_eq!(fams.len(), 5);
    for (name, f) in fams {
        let dens = f["blocks_per_km2_ratio_median_v21"]
            .as_f64()
            .expect("density median");
        assert!(
            (0.85..=1.25).contains(&dens),
            "{name} density ratio {dens} outside [0.85, 1.25]"
        );
        let own = f["own_band_use_over_town_prod_median"]
            .as_f64()
            .expect("own band median");
        assert!(
            (0.90..=1.15).contains(&own),
            "{name} own_band_use {own} outside [0.90, 1.15]"
        );
        let ci = f["paired_v21_vs_v20_elong_w1_log_ci95"]
            .as_array()
            .expect("elong ci95");
        let lo = ci[0].as_f64().expect("ci lo");
        let hi = ci[1].as_f64().expect("ci hi");
        if name == "gridiron" {
            let er = f["block_elongation_ratio_v21"].as_f64().expect("elong r");
            assert!(er < 1.35, "gridiron elongation ratio {er} >= 1.35");
            assert!(hi < 1.0, "gridiron elong CI upper {hi} >= 1.0");
        } else {
            assert!(lo <= 1.0, "{name} elong CI lower {lo} > 1.0");
        }
    }

    let flagship = read_json_and_check_portable(&shape_dir.join("flagship_prod_24h.json"));
    assert_eq!(flagship["gate_pass"], true);
    assert_eq!(flagship["repeat_bit_identical"], true);
    assert_eq!(flagship["restart_bit_identical"], true);
    assert_eq!(flagship["mid_checkpoint_matches_save"], true);
    assert_eq!(flagship["locked"], 0);
    assert_eq!(flagship["negative_inventory"], 0);
}

#[test]
fn q09_n07_fabric_prod_generation_is_deterministic() {
    let (city_a, rec_a) =
        atlas_fabric_prod::generate("compact", "flat", 12000.0, 11, 100_000, 1.0)
            .expect("generate compact run 1");
    let (city_b, rec_b) =
        atlas_fabric_prod::generate("compact", "flat", 12000.0, 11, 100_000, 1.0)
            .expect("generate compact run 2");
    assert_eq!(city_a["identity"], city_b["identity"]);
    assert_eq!(
        serde_json::to_vec(&city_a).unwrap(),
        serde_json::to_vec(&city_b).unwrap(),
        "fabric-prod-compact generation must be byte-identical across repeats"
    );
    assert_eq!(rec_a["blocks"], rec_b["blocks"]);
    assert_eq!(rec_a["sections"], rec_b["sections"]);
}
