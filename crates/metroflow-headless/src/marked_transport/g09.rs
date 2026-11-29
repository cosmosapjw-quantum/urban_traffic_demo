//! G09 whole-carrier slot adapter over the selected G08 conditional marked clock.
//! Research-only; no new mobility law or fractional bus crossing.
use super::*;
use g08::{Arm, Clock};

pub const IDENTITY: &str = "akm2-p1-conditional-marked-clock-eta8-v0";
pub const LENGTH: [u64; 12] = [150, 60, 60, 130, 130, 80, 150, 60, 60, 130, 130, 80];
pub const TAIL: [&str; 12] = ["s", "x", "u", "x", "v", "z", "x", "u", "z", "v", "z", "d"];
pub const HEAD: [&str; 12] = ["x", "u", "z", "v", "z", "d", "s", "x", "u", "x", "v", "z"];
pub const IDS: [&str; 12] = [
    "approach",
    "bridge",
    "upper_exit",
    "long",
    "lower_exit",
    "exit",
    "r_approach",
    "r_bridge",
    "r_upper_exit",
    "r_long",
    "r_lower_exit",
    "r_exit",
];
pub const PATHS: [[usize; 4]; 4] = [[0, 1, 2, 5], [0, 3, 4, 5], [11, 8, 7, 6], [11, 10, 9, 6]];
pub const XY: [(&str, [f64; 2]); 6] = [
    ("s", [0., 0.]),
    ("x", [150., 0.]),
    ("u", [200., 30.]),
    ("v", [200., -80.]),
    ("z", [250., 0.]),
    ("d", [330., 0.]),
];
fn can_transfer(m: Mark, available: u64, send: bool, receive: bool) -> Result<bool> {
    Ok(send && receive && available >= m.footprint()? * Q)
}
#[cfg(test)]
mod gate_tests {
    use super::*;
    #[test]
    fn atomic_bus_cannot_use_car_footprint_or_partial_credit() {
        let b = Mark {
            birth: 0,
            route: 0,
            class: 1,
            speed: 7,
        };
        assert!(!can_transfer(b, 8 * Q - 1, true, true).unwrap());
        assert!(can_transfer(b, 8 * Q, true, true).unwrap());
        assert!(!can_transfer(b, 8 * Q, true, false).unwrap());
        assert!(!can_transfer(b, 8 * Q, false, true).unwrap());
    }
}
