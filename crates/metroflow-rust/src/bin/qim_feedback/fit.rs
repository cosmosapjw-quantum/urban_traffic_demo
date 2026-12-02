use super::input::{Block, Day};
use serde::Serialize;

#[derive(Default, Clone, Copy, Serialize, Debug)]
pub struct Moments {
    pub n: u64,
    mean: f64,
    m2: f64,
}
impl Moments {
    fn add(&mut self, x: f64) {
        self.n += 1;
        let delta = x - self.mean;
        self.mean += delta / self.n as f64;
        self.m2 += delta * (x - self.mean);
    }
    pub fn combine(&mut self, b: Self) {
        if b.n == 0 {
            return;
        }
        if self.n == 0 {
            *self = b;
            return;
        }
        let n = self.n + b.n;
        let delta = b.mean - self.mean;
        self.m2 += b.m2 + delta * delta * (self.n as f64) * (b.n as f64) / (n as f64);
        self.mean += delta * (b.n as f64) / (n as f64);
        self.n = n;
    }
    pub fn summary(self) -> Summary {
        Summary {
            n: self.n,
            mean: if self.n > 0 { Some(self.mean) } else { None },
            se_if_iid: if self.n > 1 {
                Some((self.m2.max(0.) / (self.n - 1) as f64 / self.n as f64).sqrt())
            } else {
                None
            },
        }
    }
}
#[derive(Serialize, Debug)]
pub struct Summary {
    pub n: u64,
    pub mean: Option<f64>,
    pub se_if_iid: Option<f64>,
}
#[derive(Default)]
struct Group {
    raw: Moments,
    residual: Moments,
}
#[derive(Serialize)]
pub struct GroupResult {
    pub raw: Summary,
    pub residual: Summary,
    #[serde(skip)]
    pub accumulator: Moments,
}
impl Group {
    fn result(self) -> GroupResult {
        GroupResult {
            raw: self.raw.summary(),
            residual: self.residual.summary(),
            accumulator: self.residual,
        }
    }
}
struct Point {
    x: f64,
    change: f64,
    control: bool,
    project: bool,
    fill: bool,
}
impl Point {
    fn from(a: &Block, b: &Block) -> Result<Option<Self>, String> {
        if b.inmigrants < a.inmigrants || b.added < a.added {
            return Err("decreasing persistent stock".into());
        }
        let (Some(x), Some(y)) = (a.score, b.score) else {
            return Ok(None);
        };
        let control = a.inmigrants == b.inmigrants;
        let project = b.added > a.added;
        Ok(Some(Self {
            x,
            change: y - x,
            control,
            project,
            fill: !control && !project,
        }))
    }
}
#[derive(Serialize)]
pub struct Contrast {
    pub epoch: usize,
    pub common: usize,
    pub controls: usize,
    pub project_controls: usize,
    pub control_sxx: f64,
    pub slope: Option<f64>,
    pub fit_status: &'static str,
    pub project: GroupResult,
    pub fill: GroupResult,
}
pub fn compare(a: &Day, b: &Day) -> Result<Contrast, String> {
    b.follows(a)?;
    let mut points = Vec::with_capacity(a.blocks.len().min(b.blocks.len()));
    for (id, old) in &a.blocks {
        if let Some(new) = b.blocks.get(id) {
            if let Some(p) = Point::from(old, new)? {
                points.push(p)
            }
        }
    }
    Ok(fit(a.epoch, &points))
}
fn fit(epoch: usize, p: &[Point]) -> Contrast {
    let mut xs = Moments::default();
    let mut ys = Moments::default();
    let mut xmin = f64::INFINITY;
    let mut xmax = f64::NEG_INFINITY;
    for c in p.iter().filter(|c| c.control) {
        xs.add(c.x);
        ys.add(c.change);
        xmin = xmin.min(c.x);
        xmax = xmax.max(c.x);
    }
    let (mut sxx, mut sxy) = (0., 0.);
    for c in p.iter().filter(|c| c.control) {
        let dx = c.x - xs.mean;
        sxx += dx * dx;
        sxy += dx * (c.change - ys.mean);
    }
    let candidate = sxy / sxx;
    let (slope, fit_status) = if xs.n == 0 {
        (None, "no_controls")
    } else if xmin == xmax || sxx == 0. {
        (None, "rank_deficient")
    } else if !candidate.is_finite() {
        (None, "nonfinite_slope")
    } else {
        (Some(candidate), "identified")
    };
    let (mut project, mut fill) = (Group::default(), Group::default());
    for z in p {
        let g = if z.project {
            &mut project
        } else if z.fill {
            &mut fill
        } else {
            continue;
        };
        g.raw.add(z.change);
        if let Some(beta) = slope {
            g.residual
                .add(z.change - (ys.mean + beta * (z.x - xs.mean)));
        }
    }
    Contrast {
        epoch,
        common: p.len(),
        controls: xs.n as usize,
        project_controls: p.iter().filter(|q| q.control && q.project).count(),
        control_sxx: sxx,
        slope,
        fit_status,
        project: project.result(),
        fill: fill.result(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn block(score: f64, added: u64, inmigrants: u64) -> Block {
        Block {
            score: Some(score),
            added,
            inmigrants,
        }
    }
    #[test]
    fn disjoint_fill_and_overlapping_untaken_project() {
        let a = block(0.5, 0, 0);
        let p = Point::from(&a, &block(0.4, 1, 0)).unwrap().unwrap();
        assert!(p.control && p.project && !p.fill);
        assert!(Point::from(&block(0.3, 2, 1), &a).is_err());
    }
    #[test]
    fn regression_and_degenerate_controls() {
        let point = |x, change, control, project| Point {
            x,
            change,
            control,
            project,
            fill: !control && !project,
        };
        let c = fit(
            0,
            &[
                point(0., 0.1, true, false),
                point(0.5, 0.2, true, false),
                point(0.25, 0.25, false, true),
            ],
        );
        assert!((c.slope.unwrap() - 0.2).abs() < 1e-14);
        assert!((c.project.residual.mean.unwrap() - 0.1).abs() < 1e-14);
        assert_eq!(c.fill.residual.mean, None);
        let c = fit(
            1,
            &[
                point(0.1, 0.0, true, false),
                point(0.1, 0.1, true, false),
                point(0.2, 0.1, false, true),
            ],
        );
        assert_eq!(c.fit_status, "rank_deficient");
        assert_eq!(c.project.raw.n, 1);
        assert_eq!(c.project.residual.n, 0);
        assert_eq!(fit(0, &[]).fit_status, "no_controls");
    }
}
