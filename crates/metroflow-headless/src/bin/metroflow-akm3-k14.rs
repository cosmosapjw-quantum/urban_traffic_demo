//! Native read-only K14 contract discriminator.
use metroflow_headless::akm3::product_review as k14;
use std::path::Path;
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    let r=match a.as_slice(){
        [m,root] if m=="crosswalk"=>k14::crosswalk(Path::new(root))?,
        [m,root,runs,prior,bins] if m=="review"=>k14::review(Path::new(root),Path::new(runs),Path::new(prior),Path::new(bins))?,
        _=>return Err("usage: metroflow-akm3-k14 crosswalk ROOT | review ROOT RUNS ORIGINAL_CHECKPOINT BIN_DIR".into()),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
    );
    Ok(())
}
