use _metroflow_rust::akm_e4;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let [m, p, arm] = a.as_slice() else {
        return Err("usage run MANIFEST ARM".into());
    };
    if m != "run" {
        return Err("usage run MANIFEST ARM".into());
    }
    let raw = std::fs::read(p).map_err(|e| e.to_string())?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .map_err(|e| e.to_string())?;
    let v = pool.install(|| akm_e4::run(&raw, arm))?;
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
