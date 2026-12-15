use metroflow_headless::akm3::pair;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let r = match a.as_slice() {
        [x] if x == "matrix" => serde_json::to_value(pair::matrix()?).map_err(|e| e.to_string())?,
        [x] if x == "bench" => pair::benchmark()?,
        [x, p] if x == "summary" => {
            let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
            let m =
                serde_json::from_reader(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
            pair::summarize(&m)?
        }
        _ => return Err("usage: metroflow-akm3-k01 matrix|bench|summary RAW".into()),
    };
    println!("{}", serde_json::to_string(&r).map_err(|e| e.to_string())?);
    Ok(())
}
