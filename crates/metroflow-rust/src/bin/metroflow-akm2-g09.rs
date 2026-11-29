use _metroflow_rust::akm_g09;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: metroflow-akm2-g09 G06_RECEIPT G08_DECISION".into());
    }
    let a = std::fs::read(&args[0])?;
    let b = std::fs::read(&args[1])?;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build()?;
    let r = pool.install(|| akm_g09::execute(&a, &b))?;
    println!("{}", serde_json::to_string(&r)?);
    Ok(())
}
