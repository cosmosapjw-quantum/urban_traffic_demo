use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
pub mod compare;
pub mod event_work;
pub mod inventory;
pub mod plan;
pub mod plan4;
pub mod qim_plan;
pub mod qim_corpus;
pub mod qim_acceptance;
pub mod q03_campaign;
pub type Result<T> = std::result::Result<T, String>;
pub fn require(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.to_owned())
    }
}
pub fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn file_sha(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut b = [0u8; 65536];
    loop {
        let n = f.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
pub fn read_json(path: &Path) -> Result<Value> {
    serde_json::from_reader(std::io::BufReader::new(
        std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?,
    ))
    .map_err(|e| format!("{}: {e}", path.display()))
}

pub mod terminal;

pub mod q03_gate;

pub mod qim_replay;

pub mod qim_spatial;

pub mod qim_review;

pub mod q05_validate;

pub mod qim_converge;

pub mod qim_zones;
pub mod qim_grid_run;
pub mod qim_grid;
pub mod qim_physics_audit;
pub mod q10_theory;
pub mod q10_tdsp;
pub mod q10_perf_verify;
pub mod q10_gate;
pub mod q13_gate;
pub mod q14_gate;
pub mod q15_gate;
pub mod qim_exec_replay;
pub mod qim_frame_audit;
