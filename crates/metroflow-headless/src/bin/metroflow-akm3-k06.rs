use metroflow_headless::{akm3::timetable, k06_audit, k06_receipt_audit};
fn read(p: &str) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let v = match args.as_slice() {
        [mode, manifest, old, previous, matrix, workers, simd]
            if mode == "audit-receipt" || mode == "audit-receipt-coverage" => {
            let f = if mode == "audit-receipt" { k06_receipt_audit::audit } else { k06_receipt_audit::coverage };
            f(&read(manifest)?, &read(old)?, &read(previous)?, &read(matrix)?, workers.parse().map_err(|_| "K06 invalid worker count".to_string())?, simd)?
        }
        [mode, workers, simd] if mode == "audit" => k06_audit::audit(workers.parse().map_err(|_| "K06 invalid worker count".to_string())?, simd)?,
        [mode, workers, simd] if mode == "audit-coverage" => k06_audit::coverage(workers.parse().map_err(|_| "K06 invalid worker count".to_string())?, simd)?,
        [mode, manifest, old] if mode == "matrix" => {
            timetable::matrix(&read(manifest)?, &read(old)?)?
        }
        [mode, manifest, old] if mode == "bench" => {
            timetable::bench(&read(manifest)?, &read(old)?)?
        }
        [mode, matrix] if mode == "summary" => timetable::summary(&read(matrix)?)?,
        _ => return Err(
            "usage: metroflow-akm3-k06 matrix|bench ORIGINAL_MANIFEST G06_RECEIPT; summary MATRIX; audit|audit-coverage WORKERS scalar|auto; audit-receipt|audit-receipt-coverage MANIFEST G06 K05 MATRIX WORKERS scalar|auto"
                .into(),
        ),
    };
    println!("{}", serde_json::to_string(&v).map_err(|e| e.to_string())?);
    Ok(())
}
