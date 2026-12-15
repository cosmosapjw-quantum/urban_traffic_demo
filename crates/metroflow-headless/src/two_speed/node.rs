//! Same progressive proportional fill and aggregate Edmonds-Karp residual
//! as the historical two-speed solver. Reuse scratch; no per-vehicle rows.
use super::Result;
const EPS: f64 = 1e-12;
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Request {
    pub d: f64,
    pub a: usize,
    pub b: Option<usize>,
}
impl Request {
    fn resources(self) -> impl Iterator<Item = usize> {
        std::iter::once(self.a).chain(self.b)
    }
}
#[derive(Clone, Copy)]
struct Arc {
    v: usize,
    rev: usize,
    cap: f64,
}
pub(super) struct Allocator {
    pub flow: Vec<f64>,
    pub left: Vec<f64>,
    active: Vec<bool>,
    weight: Vec<f64>,
    used: Vec<bool>,
    adj: Vec<Vec<Arc>>,
    position: Vec<Option<(usize, usize)>>,
    prev: Vec<Option<(usize, usize)>>,
    queue: Vec<usize>,
    pub residual_calls: u64,
}
impl Allocator {
    pub fn new(requests: usize, resources: usize) -> Self {
        Self {
            flow: Vec::with_capacity(requests),
            left: vec![0.; resources],
            active: Vec::with_capacity(requests),
            weight: vec![0.; resources],
            used: vec![false; resources],
            adj: vec![Vec::new(); resources + 2],
            position: Vec::with_capacity(requests),
            prev: vec![None; resources + 2],
            queue: Vec::with_capacity(resources + 2),
            residual_calls: 0,
        }
    }
    fn add(&mut self, u: usize, v: usize, cap: f64, current: f64) -> (usize, usize) {
        let i = self.adj[u].len();
        let j = self.adj[v].len();
        self.adj[u].push(Arc {
            v,
            rev: j,
            cap: (cap - current).max(0.),
        });
        self.adj[v].push(Arc {
            v: u,
            rev: i,
            cap: current,
        });
        (u, i)
    }
    pub fn allocate(&mut self, req: &[Request], caps: &[f64], split: Option<usize>) -> Result<()> {
        let n = caps.len();
        if n != self.left.len()
            || req.iter().any(|r| {
                !r.d.is_finite() || r.d < 0. || r.a >= n || r.b.is_some_and(|b| b >= n || b == r.a)
            })
            || caps.iter().any(|&c| !c.is_finite() || c < 0.)
        {
            return Err("invalid allocation request".into());
        }
        self.left.copy_from_slice(caps);
        self.flow.resize(req.len(), 0.);
        self.flow.fill(0.);
        self.active.resize(req.len(), false);
        for (i, r) in req.iter().enumerate() {
            self.active[i] = r.d > EPS && r.resources().all(|r| self.left[r] > EPS);
        }
        let mut terminated = false;
        for _ in 0..req.len() + n + 2 {
            if !self.active.iter().any(|&x| x) {
                terminated = true;
                break;
            }
            self.weight.fill(0.);
            let mut delta = f64::INFINITY;
            for (i, r) in req.iter().enumerate() {
                if self.active[i] {
                    delta = delta.min((r.d - self.flow[i]) / r.d);
                    for j in r.resources() {
                        self.weight[j] += r.d;
                    }
                }
            }
            for j in 0..n {
                if self.weight[j] > 0. {
                    delta = delta.min(self.left[j] / self.weight[j]);
                }
            }
            if !delta.is_finite() || delta < 0. {
                return Err("negative or nonfinite resource allocation".into());
            }
            for (i, r) in req.iter().enumerate() {
                if self.active[i] {
                    self.flow[i] += delta * r.d;
                }
            }
            for j in 0..n {
                if self.weight[j] > 0. {
                    self.left[j] = (self.left[j] - delta * self.weight[j]).max(0.);
                }
            }
            for (i, r) in req.iter().enumerate() {
                if self.active[i] {
                    self.active[i] =
                        r.d - self.flow[i] > EPS && r.resources().all(|j| self.left[j] > EPS);
                }
            }
        }
        if !terminated {
            return Err("progressive filling failed to terminate".into());
        }
        let Some(split) = split else { return Ok(()) };
        if split > n {
            return Err("invalid split".into());
        }
        if req.iter().zip(&self.flow).all(|(r, f)| r.d - f <= EPS) {
            return Ok(());
        }
        self.used.fill(false);
        for r in req.iter().filter(|r| r.d > EPS) {
            for j in r.resources() {
                self.used[j] = true;
            }
        }
        if !(0..split).any(|j| self.used[j] && self.left[j] > EPS) {
            return Ok(());
        }
        self.residual_calls += 1;
        for a in &mut self.adj {
            a.clear();
        }
        self.position.resize(req.len(), None);
        self.position.fill(None);
        let source = n;
        let sink = n + 1;
        for j in 0..n {
            if self.used[j] {
                let consumed = caps[j] - self.left[j];
                if j < split {
                    self.add(source, j, caps[j], consumed);
                } else {
                    self.add(j, sink, caps[j], consumed);
                }
            }
        }
        for (i, r) in req.iter().enumerate().filter(|(_, r)| r.d > EPS) {
            let (u, v) = match r.b {
                None if r.a < split => (r.a, sink),
                Some(b) if r.a < split && b >= split => (r.a, b),
                _ => return Err("node request not sending/receiving bipartite".into()),
            };
            self.position[i] = Some(self.add(u, v, r.d, self.flow[i]));
        }
        let budget = (n + 2)
            .checked_mul(self.adj.iter().map(Vec::len).sum::<usize>().max(1))
            .ok_or("max-flow budget overflow")?;
        terminated = false;
        for _ in 0..budget {
            self.prev.fill(None);
            self.prev[source] = Some((source, 0));
            self.queue.clear();
            self.queue.push(source);
            let mut i = 0;
            while i < self.queue.len() && self.prev[sink].is_none() {
                let u = self.queue[i];
                i += 1;
                for (j, e) in self.adj[u].iter().enumerate() {
                    if e.cap > EPS && self.prev[e.v].is_none() {
                        self.prev[e.v] = Some((u, j));
                        self.queue.push(e.v);
                        if e.v == sink {
                            break;
                        }
                    }
                }
            }
            if self.prev[sink].is_none() {
                terminated = true;
                break;
            }
            let mut amount = f64::INFINITY;
            let mut v = sink;
            while v != source {
                let (u, j) = self.prev[v].unwrap();
                amount = amount.min(self.adj[u][j].cap);
                v = u;
            }
            v = sink;
            while v != source {
                let (u, j) = self.prev[v].unwrap();
                let rev = self.adj[u][j].rev;
                self.adj[u][j].cap -= amount;
                self.adj[v][rev].cap += amount;
                v = u;
            }
        }
        if !terminated {
            return Err("aggregate max-flow budget exhausted".into());
        }
        for (i, p) in self.position.iter().enumerate() {
            if let Some((u, j)) = *p {
                self.flow[i] = (req[i].d - self.adj[u][j].cap).max(0.);
            }
        }
        self.left.copy_from_slice(caps);
        for (a, r) in self.flow.iter().zip(req) {
            for j in r.resources() {
                self.left[j] -= a;
            }
        }
        if self.left.iter().any(|&x| x < -1e-8) {
            return Err("aggregate node resource violation".into());
        }
        for x in &mut self.left {
            *x = x.max(0.);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn residual_recovers_maximum_not_just_proportional() {
        let r = [
            Request {
                d: 10.,
                a: 0,
                b: Some(2),
            },
            Request {
                d: 10.,
                a: 0,
                b: Some(3),
            },
            Request {
                d: 10.,
                a: 1,
                b: Some(2),
            },
        ];
        let mut a = Allocator::new(3, 4);
        a.allocate(&r, &[10.; 4], None).unwrap();
        assert_eq!(a.flow.iter().sum::<f64>(), 15.);
        a.allocate(&r, &[10.; 4], Some(2)).unwrap();
        assert_eq!(a.flow, [0., 10., 10.]);
        assert_eq!(a.residual_calls, 1);
    }
}
