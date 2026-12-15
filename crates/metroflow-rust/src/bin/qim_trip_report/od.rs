use super::{visit_csv, Res};
use rayon::join;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
struct Sum {
    high: f64,
    low: f64,
}
impl Sum {
    fn add(&mut self, x: f64) {
        let t = self.high + x;
        self.low += if self.high.abs() >= x.abs() {
            (self.high - t) + x
        } else {
            (x - t) + self.high
        };
        self.high = t;
    }
    fn total(&self) -> f64 {
        self.high + self.low
    }
}
#[derive(Default)]
struct Stat {
    n: u64,
    total: Sum,
    affected: bool,
}
type Key = (u64, u64);
fn load(path: &Path) -> Res<BTreeMap<Key, Stat>> {
    let mut rows = BTreeMap::<Key, Stat>::new();
    visit_csv(
        path,
        [
            "mode",
            "complete",
            "release",
            "first_cell",
            "last_cell",
            "orig_mask",
        ],
        |[mode, completed, release, origin, destination, mask]| {
            if mode != "0" {
                return Ok(());
            }
            let completed: f64 = completed.parse()?;
            if completed.is_nan() {
                return Ok(());
            }
            let release: f64 = release.parse()?;
            let travel = completed - release;
            if !travel.is_finite() || travel < 0. {
                return Err("invalid completed travel time".into());
            }
            let stat = rows
                .entry((origin.parse()?, destination.parse()?))
                .or_default();
            stat.n = stat.n.checked_add(1).ok_or("OD count overflow")?;
            stat.total.add(travel);
            stat.affected |= mask.parse::<u64>()? & 1 != 0;
            Ok(())
        },
    )?;
    Ok(rows)
}
struct Difference {
    key: Key,
    n: u64,
    x: f64,
    y: f64,
    affected: bool,
}
impl Difference {
    fn delta(&self) -> f64 {
        self.y - self.x
    }
}
fn summary(rows: Vec<&Difference>, x: &str, y: &str) -> Res<Value> {
    let mut weighted = Sum::default();
    let mut total = 0u64;
    let mut better = 0usize;
    let mut better_trips = 0u64;
    let mut worse_trips = 0u64;
    let mut positive = Vec::new();
    let mut increases = Sum::default();
    for row in &rows {
        let d = row.delta();
        total = total.checked_add(row.n).ok_or("OD count overflow")?;
        weighted.add(d * row.n as f64);
        if d > 1e-9 {
            worse_trips = worse_trips.checked_add(row.n).ok_or("OD count overflow")?;
            increases.add(d);
            positive.push(*row);
        } else if d < -1e-9 {
            better += 1;
            better_trips = better_trips.checked_add(row.n).ok_or("OD count overflow")?;
        }
    }
    positive.sort_unstable_by(|a, b| {
        b.delta()
            .total_cmp(&a.delta())
            .then_with(|| b.n.cmp(&a.n))
            .then_with(|| b.key.cmp(&a.key))
    });
    let worse = positive.len();
    let p95 = if worse == 0 {
        0.
    } else {
        positive[worse - 1 - (0.95 * (worse - 1) as f64) as usize].delta()
    };
    let mut worst = Vec::new();
    for row in positive.iter().take(8) {
        let mut result = json!({"od":[row.key.0,row.key.1],"n":row.n,"change_s":row.delta()});
        result[x] = json!(row.x);
        result[y] = json!(row.y);
        worst.push(result);
    }
    Ok(
        json!({"ods":rows.len(),"worse":worse,"better":better,"equal":rows.len()-worse-better,
        "trips_in_worse_ods":worse_trips,"trips_in_better_ods":better_trips,
        "trip_weighted_change_s":weighted.total()/total.max(1) as f64,
        "worse_mean_increase_s":increases.total()/worse.max(1) as f64,
        "worse_p95_increase_s":p95,"worst":worst}),
    )
}
pub(super) fn compare(dir: &Path, x: &str, y: &str) -> Res<Value> {
    if x == y || ["od", "n", "change_s"].contains(&x) || ["od", "n", "change_s"].contains(&y) {
        return Err("distinct non-reserved run names required".into());
    }
    let (a, b) = join(
        || load(&dir.join(format!("{x}.trips.csv"))),
        || load(&dir.join(format!("{y}.trips.csv"))),
    );
    let (a, b) = (a?, b?);
    let mut rows = Vec::new();
    for (key, sx) in &a {
        if let Some(sy) = b.get(key) {
            rows.push(Difference {
                key: *key,
                n: sy.n,
                x: sx.total.total() / sx.n as f64,
                y: sy.total.total() / sy.n as f64,
                affected: sx.affected,
            });
        }
    }
    Ok(json!({"all":summary(rows.iter().collect(),x,y)?,
        "affected":summary(rows.iter().filter(|r| r.affected).collect(),x,y)?,
        "unaffected":summary(rows.iter().filter(|r| !r.affected).collect(),x,y)?}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weighted_od_worsening_and_loss_of_common_support() {
        let rows = [
            Difference {
                key: (1, 2),
                n: 3,
                x: 4.,
                y: 6.,
                affected: true,
            },
            Difference {
                key: (2, 3),
                n: 1,
                x: 6.,
                y: 5.,
                affected: false,
            },
        ];
        let r = summary(rows.iter().collect(), "x", "y").unwrap();
        assert_eq!(r["worse"], 1);
        assert_eq!(r["better"], 1);
        assert_eq!(r["trip_weighted_change_s"], 1.25);
        assert_eq!(r["worst"][0]["od"], json!([1, 2]));
        assert_eq!(summary(vec![], "x", "y").unwrap()["ods"], 0);
    }
}
