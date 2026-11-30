//! Native terminal synthesis, no Python fallback.
use metroflow_control::{terminal, Result};
use std::path::Path;
fn main() -> Result<()> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    let v = match a.as_slice() {
        [mode, root] if mode == "synthesis" => terminal::synthesis(Path::new(root))?,
        [mode, root] if mode == "verify" => terminal::verify(Path::new(root), false)?,
        [mode, root] if mode == "verify-memory-reference" => {
            terminal::verify(Path::new(root), true)?
        }
        _ => {
            return Err(
                "usage: metroflow-akm3-k15 synthesis|verify|verify-memory-reference ROOT".into(),
            )
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
    );
    Ok(())
}
