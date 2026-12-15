//! Functional graph closure. Missing edges use u32::MAX, never an array index.
pub(crate) const NONE: u32 = u32::MAX;
#[derive(Default)]
pub(crate) struct Graph {
    mark: Vec<u8>,
    pos: Vec<u32>,
    stack: Vec<u32>,
    pub(crate) cycles: Vec<Vec<u32>>,
}
impl Graph {
    pub(crate) fn locked(&self, i: usize) -> bool {
        self.mark[i] == 3
    }
    pub(crate) fn solve(&mut self, next: &[u32]) {
        assert!(next.len() < u32::MAX as usize);
        self.mark.resize(next.len(), 0);
        self.mark.fill(0);
        self.pos.resize(next.len(), 0);
        self.cycles.clear();
        for root in 0..next.len() {
            if self.mark[root] != 0 {
                continue;
            }
            self.stack.clear();
            let mut id = root as u32;
            let status = loop {
                if id == NONE {
                    break 2;
                }
                let j = id as usize;
                match self.mark[j] {
                    0 => {
                        self.mark[j] = 1;
                        self.pos[j] = self.stack.len() as u32;
                        self.stack.push(id);
                        id = next[j];
                    }
                    1 => {
                        self.cycles
                            .push(self.stack[self.pos[j] as usize..].to_vec());
                        break 3;
                    }
                    state => break state,
                }
            };
            for &i in &self.stack {
                self.mark[i as usize] = status;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn peel(next: &[u32]) -> Vec<bool> {
        let mut old = vec![true; next.len()];
        loop {
            let new: Vec<_> = next.iter().map(|&j| j != NONE && old[j as usize]).collect();
            if new == old {
                return new;
            }
            old = new
        }
    }
    #[test]
    fn exhaustive_partial_functions() {
        let mut g = Graph::default();
        for n in 0..=4usize {
            for mut x in 0..(n + 1).pow(n as u32) {
                let f: Vec<_> = (0..n)
                    .map(|_| {
                        let j = x % (n + 1);
                        x /= n + 1;
                        if j == n {
                            NONE
                        } else {
                            j as u32
                        }
                    })
                    .collect();
                g.solve(&f);
                let expected = peel(&f);
                let mut cyc = Vec::new();
                for (i, &b) in expected.iter().enumerate() {
                    assert_eq!(g.locked(i), b);
                    let mut a = i;
                    for _ in 0..n {
                        if f[a] == NONE {
                            break;
                        }
                        a = f[a] as usize;
                        if a == i {
                            cyc.push(i as u32);
                            break;
                        }
                    }
                }
                let mut found: Vec<u32> = g.cycles.iter().flatten().copied().collect();
                found.sort_unstable();
                assert_eq!(found, cyc);
                for c in &g.cycles {
                    for (i, &j) in c.iter().enumerate() {
                        assert_eq!(f[j as usize], c[(i + 1) % c.len()])
                    }
                }
            }
        }
    }
    #[test]
    fn long_chain_no_recursion() {
        let mut g = Graph::default();
        let mut f: Vec<u32> = (1..=100000).collect();
        f[99999] = NONE;
        g.solve(&f);
        assert!(!g.locked(0));
        f[99999] = 99998;
        g.solve(&f);
        assert!(g.locked(0));
        assert_eq!(g.cycles, vec![vec![99998, 99999]]);
    }
}
