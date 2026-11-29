use _metroflow_rust::akm_g09::g10;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() == 2 && a[0] == "--summary" {
        println!(
            "{}",
            serde_json::to_string(&g10::summarize(std::path::Path::new(&a[1]))?)?
        );
        return Ok(());
    }
    if a.len() < 4 {
        return Err(
            "usage: metroflow-akm2-g10 G06 G08 G09 heldout|stress P|scale D THREADS".into(),
        );
    }
    let g06 = std::fs::read(&a[0])?;
    let g08 = std::fs::read(&a[1])?;
    let g09 = std::fs::read(&a[2])?;
    let result = match a[3..] {
        [ref x] if x == "heldout" => {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build()?;
            pool.install(|| g10::heldout(&g06, &g08, &g09))?
        }
        [ref x, ref n] if x == "stress" => {
            let p = n.parse::<usize>()?;
            let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build()?;
            pool.install(|| g10::stress(&g06, &g08, &g09, p))?
        }
        [ref x, ref n, ref t] if x == "scale" => {
            g10::scale(&g06, &g08, &g09, n.parse()?, t.parse()?)?
        }
        _ => return Err("invalid G10 command".into()),
    };
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}
