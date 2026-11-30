fn main() {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match metroflow_headless::akm4_footprint::midpoint::command(&a) {
        Ok(v) => println!("{}", serde_json::to_string(&v).unwrap()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}
