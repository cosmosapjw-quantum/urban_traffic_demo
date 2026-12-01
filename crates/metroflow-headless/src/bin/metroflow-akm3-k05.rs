use metroflow_headless::akm3::owner_checkpoint as k05;
use std::path::Path;
fn parse_spec(red: &str, k: &str, step: &str) -> Result<k05::Scenario, String> {
    Ok(k05::Scenario::registered(
        red.parse::<bool>().map_err(|_| "red must be true/false")?,
        k.parse().map_err(|_| "invalid segments")?,
        step.parse().map_err(|_| "invalid step")?,
    ))
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let value =
        match args.as_slice() {
            [x, workers, mode] if x == "audit" => {
                metroflow_headless::k05_audit::audit(workers.parse().map_err(|_| "workers")?, mode)?
            }
            [x, d] if x == "matrix" => {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                k05::matrix(Path::new(d))?
            }
            [x] if x == "bench" => k05::benchmark()?,
            [x, red, k, step] if x == "run" => serde_json::to_value(k05::run(
                parse_spec(red, k, step)?,
                k05::Representation::Compact,
                1,
                None,
            )?)
            .map_err(|e| e.to_string())?,
            [x, red, k, step, p] if x == "resume" => serde_json::to_value(k05::resume_from(
                parse_spec(red, k, step)?,
                k05::Representation::Compact,
                1,
                Path::new(p),
            )?)
            .map_err(|e| e.to_string())?,
            _ => return Err(
                "usage: metroflow-akm3-k05 audit THREADS scalar|auto|matrix DIR|bench|run RED K STEP|resume RED K STEP FILE"
                    .into(),
            ),
        };
    println!(
        "{}",
        serde_json::to_string(&value).map_err(|e| e.to_string())?
    );
    Ok(())
}
