#!/usr/bin/env python3
"""L3 patch: weighted source admission (spec source=weighted, identity +source-weighted).
A source whose cell is fed by approaches of a node becomes a contender of that node's event loop:
readiness (offer), receiving budget and residual storage at its own instant, weighted storage
apportionment with the approaches (source weight = the cell's node-model weight), passage debt
served by the node allocation with the same weights. Sources of cells without approaches keep the
post-loop admission (no contender exists)."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

V = "v1_road.rs"
sub(V, '''    fn rates(
        &self,
        heads: &BTreeMap<usize, BTreeMap<usize, f64>>,
        send: &BTreeMap<usize, f64>,
        receive: &BTreeMap<usize, f64>,
    ) -> CoreResult<BTreeMap<usize, f64>> {
        let mut q: BTreeMap<usize, f64> = heads.keys().map(|&i| (i, 0.)).collect();
        let mut active: smallvec::SmallVec<[usize; 8]> = heads.keys().copied().filter(|i| send[i] > 0.).collect();
        while !active.is_empty() {
            let mut bound = active.iter().map(|i| (send[i] - q[i]) / self.groups[*i][5]).fold(f64::INFINITY, f64::min);
            for (&j, &supply) in receive {
                let slope = sum(active
                    .iter()
                    .map(|i| heads[i].get(&j).copied().unwrap_or(0.) * self.groups[*i][5]));''', '''    fn rates(
        &self,
        heads: &BTreeMap<usize, BTreeMap<usize, f64>>,
        send: &BTreeMap<usize, f64>,
        receive: &BTreeMap<usize, f64>,
    ) -> CoreResult<BTreeMap<usize, f64>> {
        self.rates_w(heads, send, receive, &|i| self.groups[i][5])
    }
    /// `rates` with the node-model weight of every head given by `weight` (QIM weighted sources
    /// use keys past the cell count for source approaches); same arithmetic.
    pub(crate) fn rates_w(
        &self,
        heads: &BTreeMap<usize, BTreeMap<usize, f64>>,
        send: &BTreeMap<usize, f64>,
        receive: &BTreeMap<usize, f64>,
        weight: &dyn Fn(usize) -> f64,
    ) -> CoreResult<BTreeMap<usize, f64>> {
        let mut q: BTreeMap<usize, f64> = heads.keys().map(|&i| (i, 0.)).collect();
        let mut active: smallvec::SmallVec<[usize; 8]> = heads.keys().copied().filter(|i| send[i] > 0.).collect();
        while !active.is_empty() {
            let mut bound = active.iter().map(|i| (send[i] - q[i]) / weight(*i)).fold(f64::INFINITY, f64::min);
            for (&j, &supply) in receive {
                let slope = sum(active
                    .iter()
                    .map(|i| heads[i].get(&j).copied().unwrap_or(0.) * weight(*i)));''')
sub(V, '''            let step = bound.max(0.);
            for &i in &active {
                *q.get_mut(&i).unwrap() += step * self.groups[i][5];
            }''', '''            let step = bound.max(0.);
            for &i in &active {
                *q.get_mut(&i).unwrap() += step * weight(i);
            }''')

R = "v1_qim_road.rs"
sub(R, '''    pub admit_offer: bool,
}
impl QimConfig {''', '''    pub admit_offer: bool,
    /// qim-source-weighted-v1 (spec source=weighted): a source fed by approaches competes in its
    /// node's event loop with the node-model weights (requires event-time sources).
    pub source_weighted: bool,
}
impl QimConfig {''')
sub(R, "holes_event: true, source_event: true, fair_merge: true, admit_offer: false }",
    "holes_event: true, source_event: true, fair_merge: true, admit_offer: false, source_weighted: false }")
sub(R, '''    pub admit_offer: bool,
    pub t: f64,''', '''    pub admit_offer: bool,
    pub source_weighted: bool,
    /// Weighted sources: node (index into the incoming lists) whose approaches feed each cell,
    /// usize::MAX when none; derived from the route registry (not state), and the route count seen.
    pub up_node: Vec<usize>,
    pub up_routes: usize,
    pub t: f64,''')
sub(R, '''            admit_offer: cfg.admit_offer,
            t,
            cells,''', '''            admit_offer: cfg.admit_offer,
            source_weighted: cfg.source_weighted,
            up_node: Vec::new(),
            up_routes: 0,
            t,
            cells,''')
# cell field
sub(R, '''    /// v4 event-time sources: service still owed (veh) for the last source atom admitted into''', '''    /// Weighted sources: storage entitlement of this cell's source in contested apportionment.
    pub src_share: f64,
    /// v4 event-time sources: service still owed (veh) for the last source atom admitted into''')
print("part 1 ok")
