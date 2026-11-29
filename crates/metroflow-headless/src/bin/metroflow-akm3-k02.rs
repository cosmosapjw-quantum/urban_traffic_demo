use metroflow_headless::marked_transport::k02;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let r = match a.as_slice() {
        [x] if x == "matrix" => serde_json::to_value(k02::matrix()?).map_err(|e| e.to_string())?,
        [x] if x == "bench" => k02::benchmark()?,
        [x, p] if x == "summary" => {
            let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
            let m =
                serde_json::from_reader(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
            k02::summary(&m)?
        }
        _ => return Err("usage: metroflow-akm3-k02 matrix|summary RAW|bench".into()),
    };
    println!("{}", serde_json::to_string(&r).map_err(|e| e.to_string())?);
    Ok(())
}
