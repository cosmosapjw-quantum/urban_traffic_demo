use metroflow_headless::akm3::timetable;
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let v = match args.as_slice() {
        [mode, manifest, old] if mode == "matrix" => {
            timetable::matrix(&read(manifest)?, &read(old)?)?
        }
        [mode, manifest, old] if mode == "bench" => {
            timetable::bench(&read(manifest)?, &read(old)?)?
        }
        [mode, matrix] if mode == "summary" => timetable::summary(&read(matrix)?)?,
        _ => return Err(
            "usage: metroflow-akm3-k06 matrix|bench ORIGINAL_MANIFEST G06_RECEIPT; summary MATRIX"
                .into(),
        ),
    };
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
