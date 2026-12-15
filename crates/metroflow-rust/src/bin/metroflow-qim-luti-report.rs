#![recursion_limit = "256"]
//! Native resource and per-epoch reporting on QIM research campaign outputs.
#[path = "qim_reports/epochs.rs"]
mod epochs;
#[path = "qim_reports/resources.rs"]
mod resources;
use serde_json::Value;
use std::{fs, path::Path};
type R<T> = Result<T, String>;

/// Neumaier compensation preserves low-order terms in the archival Python 3.12 sums.
#[derive(Copy, Clone, Default)]
struct AccurateSum {
    high: f64,
    correction: f64,
}
impl AccurateSum {
    fn add(&mut self, x: f64) {
        let next = self.high + x;
        self.correction += if self.high.abs() >= x.abs() {
            (self.high - next) + x
        } else {
            (x - next) + self.high
        };
        self.high = next;
    }
    fn value(self) -> f64 {
        self.high + self.correction
    }
    fn of(xs: impl Iterator<Item = f64>) -> f64 {
        let mut s = Self::default();
        for x in xs {
            s.add(x)
        }
        s.value()
    }
}
fn read<T: serde::de::DeserializeOwned>(p: &Path) -> R<T> {
    let data = fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", p.display()))
}
fn main() -> R<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let report: Value = match args.as_slice() {
        [op, d] if op == "cost" => resources::cost(Path::new(d))?,
        [op, d, names @ ..] if op == "epochs" && !names.is_empty() => {
            epochs::campaigns(Path::new(d), names)?
        }
        _ => {
            return Err(
                "usage: metroflow-qim-luti-report cost LUTI_DIR | epochs LUTI_DIR CAMPAIGN..."
                    .into(),
            )
        }
    };
    serde_json::to_writer(std::io::stdout().lock(), &report).map_err(|e| e.to_string())?;
    println!();
    Ok(())
}
