use _metroflow_rust::akm_k08;
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    let v = pool.install(|| match args.as_slice() {
        [m, p] if m == "matrix" => akm_k08::matrix(&read(p)?),
        [m, p] if m == "summary" => akm_k08::summary(&read(p)?),
        [m, p] if m == "bench" => akm_k08::bench(&read(p)?),
        _ => Err("usage: metroflow-akm3-k08 matrix|bench K07_MATRIX | summary K08_MATRIX".into()),
    })?;
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
