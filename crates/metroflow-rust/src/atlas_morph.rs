//! Morphology-typed synthetic city generator (research identity, separate from the
//! original atlas styles; no original map is read or changed).
//!
//! The ground network is planar by construction: a logical skeleton lattice
//! (Cartesian or polar) of arterial/collector lines, a block lattice inside every
//! skeleton cell, terrain admissibility through the validator's own clearance
//! function, bridges where skeleton lines cross water, face-preserving thinning
//! (an edge is removed only while its two faces differ, so connectivity holds),
//! a connected urban footprint grown by capacity, and capped integer stock.
//! `frozen_city::bind_snapshot` stays the acceptance authority for every city.
//! Coefficients are engineering priors; none is calibrated to observations.
use crate::{
    atlas_portals,
    atlas_roads::{ground, Node, Road},
    atlas_seed::landscape,
    atlas_zoning::{apportion, Block},
    core_error::{CoreError, CoreResult},
    frozen_city,
    terrain_validation::{bounds, segment_clear, Landscape, Region},
    v1_area::{crossing, dist, Point},
    v1_journey::fsum,
};
use serde_json::{json, Value};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap},
    f64::consts::PI,
    time::Instant,
};

pub(crate) type P3 = [f64; 3];
/// Domain inset for every node (m).
pub(crate) const MARGIN: f64 = 60.;
/// Side nodes of two cells closer than this along a skeleton side are one junction (m).
const SNAP: f64 = 32.;
/// Every non-corner node is displaced by at most this much per axis (m), so that no block
/// side holds exactly collinear, equally spaced nodes: the door search of `atlas_portals`
/// takes the centroid of an ear triangle, which would coincide with such a node.
const MICRO: f64 = 0.3;
/// Shortest admissible section (m): a 2.5 s engine step needs links longer than 25 m.
const SHORTEST: f64 = 26.;
/// Clearance added to the validator's footprint half-width (m).
pub(crate) const CLEAR: f64 = 3.;
/// Developable block area band (m2); the upper bound is the original zoning bound.
const AMIN: f64 = 2000.;
pub(crate) const AMAX: f64 = 180_000.;
/// Housing capacity per km2 of footprint used only to size the nominal radius.
const NOMINAL_CAPACITY_KM2: f64 = 9000.;
pub const STYLES: [&str; 8] = [
    "grid",
    "radial",
    "organic",
    "linear",
    "polycentric",
    "superblock",
    "suburban",
    "composite",
];

pub(crate) fn bad(s: impl Into<String>) -> CoreError {
    CoreError::value(s)
}
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Order-independent uniform variate in [0, 1) from the seed and an integer key (SplitMix64).
pub(crate) fn unit(seed: u64, key: [i64; 4]) -> f64 {
    let mut z = mix(seed);
    for v in key {
        z = mix(z ^ (v as u64));
    }
    (z >> 11) as f64 / 9007199254740992.
}

/// Block lattice rule of one concentric zone.
#[derive(Clone, Copy)]
struct Zone {
    /// Block size along and across the cell's first axis (m).
    bw: f64,
    bh: f64,
    /// Interior node displacement as a fraction of the lattice spacing.
    jitter: f64,
    /// Share of local edges offered to thinning, and share of those allowed to end a street.
    thin: f64,
    dead: f64,
    /// Largest merged face as a multiple of the nominal block area.
    merge: f64,
    /// Running-bond rows (three-way junctions) instead of through cross streets.
    stagger: bool,
    /// Equal subdivision, so equal neighbour cells meet in four-way junctions.
    regular: bool,
    /// Curved local streets: midpoint offset as a fraction of the street length (0 = straight).
    bend: f64,
}
struct Style {
    polar: bool,
    /// Skeleton spacing (m): arterial/collector lines; ring spacing for polar.
    cw: f64,
    ch: f64,
    skel_jitter: f64,
    /// Amplitude of the smooth displacement field (m).
    warp: f64,
    /// Core, inner and outer zone; radii as fractions of the nominal radius.
    zones: [Zone; 3],
    core: f64,
    inner: f64,
    centers: usize,
    /// Elongation of the footprint metric along the main axis.
    aniso: f64,
    /// Every n-th skeleton line is arterial, the others collector.
    arterial_every: i64,
    /// Target share of housing capacity in use; sets the footprint size.
    fill: f64,
    /// One developable face in `park` stays open space (0 = none).
    park: u64,
    /// Smallest distance between two bridges (m).
    bridge_gap: f64,
}
#[allow(clippy::too_many_arguments)]
fn preset(name: &str) -> CoreResult<Style> {
    let z = |bw: f64, bh: f64, jitter: f64, thin: f64, dead: f64, merge: f64, stagger: bool, regular: bool| Zone {
        bw,
        bh,
        jitter,
        thin,
        dead,
        merge,
        stagger,
        regular,
        bend: 0.,
    };
    let curved = |mut zone: Zone, bend: f64| {
        zone.bend = bend;
        zone
    };
    let s = |polar: bool, cw: f64, ch: f64, skel_jitter: f64, warp: f64, zones: [Zone; 3], centers: usize, aniso: f64, arterial_every: i64, fill: f64, park: u64| Style {
        polar,
        cw,
        ch,
        skel_jitter,
        warp,
        zones,
        core: 0.22,
        inner: 0.62,
        centers,
        aniso,
        arterial_every,
        fill,
        park,
        bridge_gap: 450.,
    };
    Ok(match name {
        // Rectangular gridiron: 100 m x 200 m blocks, arterials every 800 m, few street ends.
        "grid" => s(false, 400., 400., 0., 0., [z(100., 200., 0., 0.20, 0.35, 2.2, false, true); 3], 1, 1., 2, 0.70, 23),
        // Planned rings and radials around one centre.
        "radial" => s(
            true,
            420.,
            340.,
            0.03,
            0.,
            [
                z(80., 85., 0.03, 0.10, 0.55, 2.2, false, true),
                z(100., 113., 0.03, 0.14, 0.55, 2.2, false, true),
                z(115., 170., 0.04, 0.18, 0.60, 2.2, false, true),
            ],
            1,
            1.,
            2,
            0.70,
            19,
        ),
        // Irregular fine-grained fabric grown round a centre: displaced rings and radials,
        // staggered rows (three-way junctions), bent streets.
        "organic" => s(
            true,
            400.,
            300.,
            0.22,
            60.,
            [
                curved(z(110., 60., 0.10, 0.16, 0.60, 2.2, true, false), 0.08),
                curved(z(120., 75., 0.10, 0.18, 0.60, 2.2, true, false), 0.10),
                curved(z(130., 95., 0.10, 0.22, 0.60, 2.5, true, false), 0.12),
            ],
            1,
            1.,
            2,
            0.85,
            29,
        ),
        // Ribbon city along one axis.
        "linear" => s(
            false,
            380.,
            360.,
            0.03,
            25.,
            [
                z(95., 120., 0.02, 0.12, 0.55, 2.2, false, true),
                z(95., 180., 0.02, 0.14, 0.55, 2.2, false, true),
                z(95., 180., 0.03, 0.18, 0.60, 2.2, false, true),
            ],
            1,
            2.6,
            2,
            0.70,
            23,
        ),
        // Several centres with their own fine cores.
        "polycentric" => s(
            false,
            400.,
            400.,
            0.14,
            45.,
            [
                z(80., 100., 0.08, 0.12, 0.55, 2.2, false, false),
                z(100., 133., 0.06, 0.16, 0.55, 2.2, false, false),
                curved(z(114., 160., 0.08, 0.24, 0.60, 2.6, false, false), 0.08),
            ],
            3,
            1.,
            2,
            0.65,
            21,
        ),
        // Arterial grid at 500 m with broken internal streets and street ends.
        "superblock" => s(
            false,
            500.,
            500.,
            0.,
            0.,
            [
                z(100., 125., 0.03, 0.30, 0.40, 4., false, true),
                z(100., 125., 0.03, 0.42, 0.50, 4., false, true),
                z(100., 125., 0.03, 0.42, 0.50, 4., false, true),
            ],
            1,
            1.,
            1,
            0.90,
            17,
        ),
        // Low-density loops and culs-de-sac on a curvilinear collector frame.
        "suburban" => s(
            false,
            560.,
            480.,
            0.20,
            150.,
            [
                curved(z(93., 120., 0.08, 0.24, 0.60, 2.2, false, false), 0.12),
                curved(z(105., 135., 0.10, 0.60, 0.76, 4., false, false), 0.20),
                curved(z(105., 135., 0.10, 0.66, 0.78, 4., false, false), 0.20),
            ],
            1,
            1.,
            2,
            0.50,
            13,
        ),
        // Irregular core, regular extension, loose fringe.
        "composite" => s(
            false,
            420.,
            420.,
            0.10,
            45.,
            [
                z(120., 70., 0.10, 0.07, 0.30, 2.2, true, false),
                z(105., 140., 0.02, 0.05, 0.40, 2.2, false, true),
                curved(z(105., 140., 0.10, 0.36, 0.50, 3.5, false, false), 0.12),
            ],
            1,
            1.,
            2,
            0.70,
            19,
        ),
        _ => return Err(bad(format!("style must be one of {STYLES:?}"))),
    })
}

pub(crate) struct Edge {
    pub a: usize,
    pub b: usize,
    /// 0 local, 1 collector, 2 arterial.
    pub class: u8,
    /// 0 admissible, 1 water, 2 protected, 3 grade or domain, 4 retired.
    pub state: u8,
    pub deck: Option<Vec<P3>>,
}
pub(crate) fn poly(xy: &[Point], ids: &[usize]) -> Vec<Point> {
    ids.iter().map(|&k| xy[k]).collect()
}
pub(crate) fn ring(ps: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    ps.iter().copied().zip(ps.iter().copied().cycle().skip(1)).take(ps.len())
}
pub(crate) fn shoelace(ps: &[Point]) -> f64 {
    0.5 * fsum(ring(ps).map(|(a, b)| a[0] * b[1] - b[0] * a[1]))
}
pub(crate) fn perimeter(ps: &[Point]) -> f64 {
    fsum(ring(ps).map(|(a, b)| dist(a, b)))
}
pub(crate) fn centroid(ps: &[Point], area: f64) -> Point {
    std::array::from_fn(|k| fsum(ring(ps).map(|(a, b)| (a[k] + b[k]) * (a[0] * b[1] - b[0] * a[1]))) / (6. * area))
}
/// Land point nearest to `target` that keeps `clearance` from water and reserve.
pub(crate) fn clear_point(land: &Landscape, l: f64, target: Point, clearance: f64) -> CoreResult<Point> {
    for r in 0..40 {
        for k in 0..if r == 0 { 1 } else { 16 } {
            let a = 2. * PI * k as f64 / 16.;
            let p = [target[0] + 100. * r as f64 * a.cos(), target[1] + 100. * r as f64 * a.sin()];
            let q = [p[0] + 0.01, p[1]];
            if p.iter().all(|&v| v > 400. && v < l - 400.)
                && segment_clear(p, q, &land.water, clearance)
                && segment_clear(p, q, &land.protected, clearance)
            {
                return Ok(p);
            }
        }
    }
    Err(bad("no clear centre"))
}
/// Simple boundary of a face walk: dead-end spurs (x, tip, x) are removed.
pub(crate) fn strip(cycle: &[usize]) -> Vec<usize> {
    let mut s: Vec<usize> = Vec::with_capacity(cycle.len());
    for &v in cycle {
        if s.len() >= 2 && s[s.len() - 2] == v {
            s.pop();
        } else {
            s.push(v);
        }
    }
    loop {
        let n = s.len();
        if n >= 3 && s[n - 2] == s[0] {
            s.truncate(n - 2);
        } else if n >= 3 && s[1] == s[n - 1] {
            s.remove(0);
            s.pop();
        } else {
            break;
        }
    }
    s
}
/// Original zoning slope rule: every terrain cell under the bounding box at most 0.12.
pub(crate) fn steep(land: &Landscape, ps: &[Point]) -> bool {
    let t = &land.terrain;
    let b = bounds(ps);
    let x0 = (b[0] / t.spacing_m) as usize;
    let x1 = ((b[2] / t.spacing_m).ceil() as usize).min(t.n);
    let y0 = (b[1] / t.spacing_m) as usize;
    let y1 = ((b[3] / t.spacing_m).ceil() as usize).min(t.n);
    (x0..x1).any(|x| {
        (y0..y1).any(|y| {
            let i = y * (t.n + 1) + x;
            let (a, bb, c, d) = (t.heights_m[i], t.heights_m[i + 1], t.heights_m[i + t.n + 1], t.heights_m[i + t.n + 2]);
            let mut m = 0f64;
            for dx in [bb - a, d - c] {
                for dy in [c - a, d - bb] {
                    m = m.max(dx.hypot(dy));
                }
            }
            m / t.spacing_m > 0.12
        })
    })
}
fn find(p: &mut [usize], mut x: usize) -> usize {
    while p[x] != x {
        p[x] = p[p[x]];
        x = p[x];
    }
    x
}
/// Keep the largest connected component over admissible edges; retire the rest.
pub(crate) fn keep_largest(n: usize, edges: &mut [Edge]) -> usize {
    let mut parent: Vec<usize> = (0..n).collect();
    for e in edges.iter().filter(|e| e.state == 0) {
        let (a, b) = (find(&mut parent, e.a), find(&mut parent, e.b));
        if a != b {
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut size: BTreeMap<usize, usize> = BTreeMap::new();
    for e in edges.iter().filter(|e| e.state == 0) {
        *size.entry(find(&mut parent, e.a)).or_default() += 1;
    }
    let Some(best) = size.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|x| *x.0) else {
        return 0;
    };
    let mut dropped = 0;
    for e in edges.iter_mut().filter(|e| e.state == 0) {
        if find(&mut parent, e.a) != best {
            e.state = 4;
            dropped += 1;
        }
    }
    dropped
}
pub(crate) struct Faces {
    pub cycles: Vec<Vec<usize>>,
    pub area: Vec<f64>,
    /// Face on the left of each directed half-edge.
    pub of: HashMap<(usize, usize), usize>,
}
/// Half-edge face walk over admissible edges of one connected planar graph, with Euler ledger.
pub(crate) fn faces(xy: &[Point], edges: &[Edge]) -> CoreResult<Faces> {
    let mut adj = vec![Vec::new(); xy.len()];
    let mut count = 0usize;
    for e in edges.iter().filter(|e| e.state == 0) {
        adj[e.a].push(e.b);
        adj[e.b].push(e.a);
        count += 1;
    }
    let mut at = HashMap::with_capacity(2 * count);
    for (u, ns) in adj.iter_mut().enumerate() {
        ns.sort_by(|&a, &b| {
            (xy[a][1] - xy[u][1])
                .atan2(xy[a][0] - xy[u][0])
                .total_cmp(&(xy[b][1] - xy[u][1]).atan2(xy[b][0] - xy[u][0]))
                .then(a.cmp(&b))
        });
        if ns.windows(2).any(|w| w[0] == w[1]) {
            return Err(bad("parallel street edge"));
        }
        for (k, &v) in ns.iter().enumerate() {
            at.insert((u, v), k);
        }
    }
    let mut of = HashMap::with_capacity(2 * count);
    let (mut cycles, mut area) = (vec![], vec![]);
    for a in 0..xy.len() {
        for &b in &adj[a] {
            if of.contains_key(&(a, b)) {
                continue;
            }
            let id = cycles.len();
            let (mut u, mut v) = (a, b);
            let mut cycle = vec![];
            loop {
                if of.insert((u, v), id).is_some() || cycle.len() > 2 * count {
                    return Err(bad("half-edge walk not closed"));
                }
                cycle.push(u);
                let i = at[&(v, u)];
                let w = adj[v][(i + adj[v].len() - 1) % adj[v].len()];
                (u, v) = (v, w);
                if (u, v) == (a, b) {
                    break;
                }
            }
            area.push(shoelace(&poly(xy, &cycle)));
            cycles.push(cycle);
        }
    }
    let nodes = adj.iter().filter(|x| !x.is_empty()).count();
    let inner = area.iter().filter(|&&x| x > 1e-6).count();
    if inner + nodes != count + 1 {
        return Err(bad(format!("Euler ledger: {inner} faces, {nodes} nodes, {count} edges")));
    }
    Ok(Faces { cycles, area, of })
}

/// Structured multi-block lattice: skeleton nodes at integer indices in a parameter
/// plane (local metres, or angle/radius), block lattices inside the skeleton cells.
struct Lattice<'a> {
    st: &'a Style,
    /// Block size multiplier (documented grain control).
    grain: f64,
    seed: u64,
    c0: Point,
    subs: Vec<Point>,
    rot: f64,
    axis: f64,
    radius: f64,
    /// Radial line count of the polar skeleton (period of the first index); 0 = Cartesian.
    ni: i64,
    r0: f64,
    xy: Vec<Point>,
    edges: Vec<Edge>,
    seen: BTreeSet<(usize, usize)>,
    skel: BTreeMap<(i64, i64), usize>,
    sides: BTreeMap<(u8, i64, i64), Vec<(f64, usize)>>,
}
impl Lattice<'_> {
    fn wrap(&self, i: i64) -> i64 {
        if self.ni > 0 {
            i.rem_euclid(self.ni)
        } else {
            i
        }
    }
    /// Footprint metric: elongated distance to the main centre, sub-centres count 0.7.
    fn metric(&self, p: Point) -> f64 {
        let (c, s) = (self.axis.cos(), self.axis.sin());
        let (dx, dy) = (p[0] - self.c0[0], p[1] - self.c0[1]);
        let main = ((c * dx + s * dy) / self.st.aniso).hypot(c * dy - s * dx);
        self.subs.iter().fold(main, |m, &q| m.min(dist(p, q) / 0.7))
    }
    fn zone(&self, p: Point) -> Zone {
        let d = self.metric(p) / self.radius;
        let mut z = self.st.zones[if d < self.st.core {
            0
        } else if d < self.st.inner {
            1
        } else {
            2
        }];
        z.bw *= self.grain;
        z.bh *= self.grain;
        z
    }
    /// Skeleton parameter of lattice index (i, j), with its bounded displacement.
    fn param(&self, i: i64, j: i64) -> Point {
        let (w, s) = (self.wrap(i), self.st.skel_jitter);
        let a = 2. * unit(self.seed, [1, w, j, 0]) - 1.;
        let b = 2. * unit(self.seed, [2, w, j, 0]) - 1.;
        if self.ni > 0 {
            let dt = 2. * PI / self.ni as f64;
            [self.rot + dt * (i as f64 + 0.5 * s * a), self.r0 + self.st.ch * (j as f64 + s * b)]
        } else {
            [self.st.cw * (i as f64 + s * a), self.st.ch * (j as f64 + s * b)]
        }
    }
    /// Plane position of a parameter point, smooth displacement field included.
    fn place(&self, q: Point) -> Point {
        let p = if self.ni > 0 {
            [self.c0[0] + q[1] * q[0].cos(), self.c0[1] + q[1] * q[0].sin()]
        } else {
            let (c, s) = (self.rot.cos(), self.rot.sin());
            [self.c0[0] + c * q[0] - s * q[1], self.c0[1] + s * q[0] + c * q[1]]
        };
        if self.st.warp == 0. {
            return p;
        }
        let wave = |k: i64| {
            let dir = PI * unit(self.seed, [3, k, 0, 0]);
            let phase = 2. * PI * unit(self.seed, [3, k, 1, 0]);
            let (lambda, gain) = if k % 2 == 0 { (2600., 1.) } else { (1400., 0.5) };
            gain * (2. * PI * (p[0] * dir.cos() + p[1] * dir.sin()) / lambda + phase).sin()
        };
        [
            p[0] + self.st.warp * (wave(0) + wave(1)) / 1.5,
            p[1] + self.st.warp * (wave(2) + wave(3)) / 1.5,
        ]
    }
    fn push(&mut self, p: Point) -> usize {
        self.xy.push(p);
        self.xy.len() - 1
    }
    /// New non-corner node: position plus the micro displacement keyed by the node index.
    fn node(&mut self, p: Point) -> usize {
        let k = self.xy.len() as i64;
        let dx = MICRO * (2. * unit(self.seed, [16, k, 0, 0]) - 1.);
        let dy = MICRO * (2. * unit(self.seed, [17, k, 0, 0]) - 1.);
        self.push([p[0] + dx, p[1] + dy])
    }
    fn corner(&mut self, i: i64, j: i64) -> usize {
        let key = (self.wrap(i), j);
        if let Some(&k) = self.skel.get(&key) {
            return k;
        }
        let k = self.push(self.place(self.param(i, j)));
        self.skel.insert(key, k);
        k
    }
    /// Node on skeleton side (o = 0 along the first index, 1 along the second) at parameter t.
    fn side(&mut self, o: u8, i: i64, j: i64, t: f64) -> usize {
        let a = self.param(i, j);
        let b = if o == 0 { self.param(i + 1, j) } else { self.param(i, j + 1) };
        let len = dist(self.place(a), self.place(b));
        if t * len < SNAP {
            return self.corner(i, j);
        }
        if (1. - t) * len < SNAP {
            return if o == 0 { self.corner(i + 1, j) } else { self.corner(i, j + 1) };
        }
        let key = (o, self.wrap(i), j);
        if let Some(k) = self
            .sides
            .get(&key)
            .and_then(|v| v.iter().find(|x| (x.0 - t).abs() * len < SNAP))
            .map(|x| x.1)
        {
            return k;
        }
        let k = self.node(self.place([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]));
        let v = self.sides.entry(key).or_default();
        v.push((t, k));
        v.sort_by(|x, y| x.0.total_cmp(&y.0));
        k
    }
    fn edge(&mut self, a: usize, b: usize, class: u8) {
        if a != b && self.seen.insert((a.min(b), a.max(b))) {
            self.edges.push(Edge {
                a,
                b,
                class,
                state: 0,
                deck: None,
            });
        }
    }
    /// Block lattice of skeleton cell (i, j): m by n blocks, rows optionally staggered.
    fn cell(&mut self, i: i64, j: i64, p: &[Point; 4]) {
        let q = [self.param(i, j), self.param(i + 1, j), self.param(i, j + 1), self.param(i + 1, j + 1)];
        let mut z = self.zone([(p[0][0] + p[1][0] + p[2][0] + p[3][0]) / 4., (p[0][1] + p[1][1] + p[2][1] + p[3][1]) / 4.]);
        if !z.regular {
            // Irregular fabric: the block size differs from cell to cell (0.8 to 1.3).
            z.bw *= 0.8 + 0.5 * unit(self.seed, [18, self.wrap(i), j, 0]);
            z.bh *= 0.8 + 0.5 * unit(self.seed, [19, self.wrap(i), j, 0]);
        }
        let w = (dist(p[0], p[1]) + dist(p[2], p[3])) / 2.;
        let h = (dist(p[0], p[2]) + dist(p[1], p[3])) / 2.;
        let m = if z.stagger { 2 * ((w / z.bw + 0.25).floor() as usize).max(1) } else { ((w / z.bw).round() as usize).max(1) };
        let n = ((h / z.bh).round() as usize).max(1);
        let (wi, seed) = (self.wrap(i), self.seed);
        let cut = |salt: i64, k: usize, parts: usize| {
            let t = k as f64 / parts as f64;
            if z.regular || k == 0 || k == parts {
                t
            } else {
                t + 0.12 / parts as f64 * (2. * unit(seed, [salt, wi, j, k as i64]) - 1.)
            }
        };
        let us: Vec<f64> = (0..=m).map(|k| cut(4, k, m)).collect();
        let vs: Vec<f64> = (0..=n).map(|k| cut(5, k, n)).collect();
        // Piece of column line k inside row band r.
        let vertical = |k: usize, r: usize| !z.stagger || (k + r) % 2 == 0;
        for key in [(0u8, i, j), (0, i, j + 1), (1, i, j), (1, i + 1, j)] {
            self.sides.entry((key.0, self.wrap(key.1), key.2)).or_default();
        }
        let spread = z.jitter * (w / m as f64).min(h / n as f64);
        let mut grid = vec![vec![usize::MAX; n + 1]; m + 1];
        for k in 0..=m {
            for r in 0..=n {
                let (ek, er) = (k == 0 || k == m, r == 0 || r == n);
                grid[k][r] = if ek && er {
                    self.corner(i + (k == m) as i64, j + (r == n) as i64)
                } else if er {
                    if !vertical(k, if r == 0 { 0 } else { n - 1 }) {
                        continue;
                    }
                    self.side(0, i, j + (r == n) as i64, us[k])
                } else if ek {
                    self.side(1, i + (k == m) as i64, j, vs[r])
                } else {
                    let (u, v) = (us[k], vs[r]);
                    let b: Point = std::array::from_fn(|c| {
                        (1. - u) * (1. - v) * q[0][c] + u * (1. - v) * q[1][c] + (1. - u) * v * q[2][c] + u * v * q[3][c]
                    });
                    let mut x = self.place(b);
                    let id = (k * 1000 + r) as i64;
                    x[0] += spread * (2. * unit(seed, [6, wi, j, id]) - 1.);
                    x[1] += spread * (2. * unit(seed, [7, wi, j, id]) - 1.);
                    self.node(x)
                };
            }
        }
        for r in 1..n {
            for k in 0..m {
                self.edge(grid[k][r], grid[k + 1][r], 0);
            }
        }
        for k in 1..m {
            for r in 0..n {
                if vertical(k, r) {
                    self.edge(grid[k][r], grid[k][r + 1], 0);
                }
            }
        }
    }
    /// Build every skeleton cell inside the domain and the reach, then the skeleton sides.
    fn build(&mut self, l: f64) {
        let reach = 2.3 * self.radius;
        let cells: Vec<(i64, i64)> = if self.ni > 0 {
            let nj = ((reach - self.r0) / self.st.ch).ceil() as i64;
            (0..nj).flat_map(|j| (0..self.ni).map(move |i| (i, j))).collect()
        } else {
            let k = (reach * self.st.aniso / self.st.cw.min(self.st.ch)).ceil() as i64 + 1;
            (-k..k).flat_map(|j| (-k..k).map(move |i| (i, j))).collect()
        };
        for (i, j) in cells {
            let p = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(a, b)| self.place(self.param(a, b)));
            let c = [(p[0][0] + p[1][0] + p[2][0] + p[3][0]) / 4., (p[0][1] + p[1][1] + p[2][1] + p[3][1]) / 4.];
            // Quadrilateral p0 p1 p3 p2 must be convex with one orientation.
            let turn = [(p[0], p[1], p[3]), (p[1], p[3], p[2]), (p[3], p[2], p[0]), (p[2], p[0], p[1])]
                .map(|(a, b, c)| (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]));
            let convex = turn.iter().all(|&t| t > 1.) || turn.iter().all(|&t| t < -1.);
            if convex && self.metric(c) <= reach && p.iter().flatten().all(|&v| v >= MARGIN && v <= l - MARGIN) {
                self.cell(i, j, &p);
            }
        }
        let sides = std::mem::take(&mut self.sides);
        for (&(o, i, j), mid) in &sides {
            let a = self.corner(i, j);
            let b = if o == 0 { self.corner(i + 1, j) } else { self.corner(i, j + 1) };
            let line = if o == 0 { j } else { i };
            let class = if line.rem_euclid(self.st.arterial_every) == 0 { 2 } else { 1 };
            let mut prev = a;
            for &(_, k) in mid {
                self.edge(prev, k, class);
                prev = k;
            }
            self.edge(prev, b, class);
        }
    }
}

/// Terrain admissibility of a straight ground edge with the validator's clearance test.
pub(crate) fn admit(land: &Landscape, l: f64, a: Point, b: Point, class: u8) -> u8 {
    if [a, b].iter().flatten().any(|&v| !(MARGIN..=l - MARGIN).contains(&v)) {
        return 3;
    }
    let width = if class == 2 { 8. } else { 4.5 } + CLEAR;
    if !segment_clear(a, b, &land.water, width) {
        return 1;
    }
    if !segment_clear(a, b, &land.protected, width) {
        return 2;
    }
    match ground(&land.terrain, a, b) {
        Ok((_, len, grade)) if len > 0. && grade <= 0.12 => 0,
        _ => 3,
    }
}
/// Uniform grid index of admissible segments for crossing tests.
struct Hash {
    cell: f64,
    map: HashMap<(i64, i64), Vec<usize>>,
}
impl Hash {
    fn keys(&self, a: Point, b: Point) -> Vec<(i64, i64)> {
        let bb = bounds(&[a, b]);
        let mut out = vec![];
        for x in (bb[0] / self.cell).floor() as i64..=(bb[2] / self.cell).floor() as i64 {
            for y in (bb[1] / self.cell).floor() as i64..=(bb[3] / self.cell).floor() as i64 {
                out.push((x, y));
            }
        }
        out
    }
    fn new(xy: &[Point], edges: &[Edge]) -> Self {
        let mut h = Hash {
            cell: 300.,
            map: HashMap::new(),
        };
        for (k, e) in edges.iter().enumerate().filter(|x| x.1.state == 0) {
            for key in h.keys(xy[e.a], xy[e.b]) {
                h.map.entry(key).or_default().push(k);
            }
        }
        h
    }
    /// Does segment (a, b) between nodes (u, v) meet an indexed edge away from shared nodes?
    fn hits(&self, xy: &[Point], edges: &[Edge], u: usize, v: usize) -> bool {
        self.keys(xy[u], xy[v]).iter().any(|key| {
            self.map.get(key).is_some_and(|ks| {
                ks.iter().any(|&k| {
                    let e = &edges[k];
                    e.a != u && e.a != v && e.b != u && e.b != v && crossing(xy[u], xy[v], xy[e.a], xy[e.b]).is_some()
                })
            })
        })
    }
}
/// Bridges where a skeleton line crosses water: straight arched deck between the two
/// land nodes that end the blocked run (same deck profile and limits as the original).
pub(crate) fn bridges(xy: &[Point], edges: &mut Vec<Edge>, land: &Landscape, gap: f64) -> CoreResult<usize> {
    let mut adj = vec![Vec::new(); xy.len()];
    for (k, e) in edges.iter().enumerate() {
        adj[e.a].push(k);
        adj[e.b].push(k);
    }
    let shore: Vec<bool> = adj.iter().map(|es| es.iter().any(|&k| edges[k].state == 0)).collect();
    let other = |k: usize, u: usize| if edges[k].a == u { edges[k].b } else { edges[k].a };
    let hash = Hash::new(xy, edges);
    let mut found: BTreeMap<(usize, usize), (u8, f64, Vec<P3>)> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        if e.state != 1 || e.class == 0 {
            continue;
        }
        for (u, first) in [(e.a, e.b), (e.b, e.a)] {
            if !shore[u] {
                continue;
            }
            let (mut prev, mut cur, mut last, mut run) = (u, first, k, dist(xy[u], xy[first]));
            let mut open = true;
            for _ in 0..12 {
                if shore[cur] {
                    break;
                }
                let d0 = [xy[cur][0] - xy[prev][0], xy[cur][1] - xy[prev][1]];
                let next = adj[cur]
                    .iter()
                    .filter(|&&f| f != last && edges[f].state == 1 && edges[f].class > 0)
                    .map(|&f| {
                        let x = other(f, cur);
                        let d1 = [xy[x][0] - xy[cur][0], xy[x][1] - xy[cur][1]];
                        let cosine = (d0[0] * d1[0] + d0[1] * d1[1]) / (d0[0].hypot(d0[1]) * d1[0].hypot(d1[1]));
                        (cosine, f, x)
                    })
                    .filter(|t| t.0 > 0.82)
                    .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
                let Some((_, f, x)) = next else {
                    open = false;
                    break;
                };
                run += dist(xy[cur], xy[x]);
                (prev, cur, last) = (cur, x, f);
            }
            if !open || !shore[cur] || cur == u {
                continue;
            }
            let (p, q) = (xy[u], xy[cur]);
            let chord = dist(p, q);
            let key = (u.min(cur), u.max(cur));
            if found.contains_key(&key)
                || !(40. < chord && chord < 900.)
                || run / chord >= 1.12
                || !segment_clear(p, q, &land.protected, 14.)
                || hash.hits(xy, edges, u, cur)
            {
                continue;
            }
            let (za, zb) = (land.terrain.elevation(p)?, land.terrain.elevation(q)?);
            // Deck points run from the smaller to the larger node index, as the stored edge does.
            let (p, q, za, zb) = if u < cur { (p, q, za, zb) } else { (q, p, zb, za) };
            let pts: Vec<P3> = (0..=8)
                .map(|i| {
                    let s = i as f64 / 8.;
                    [p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1]), za + (zb - za) * s + 8. * (PI * s).sin()]
                })
                .collect();
            let grade = pts
                .windows(2)
                .map(|w| (w[1][2] - w[0][2]).abs() / dist([w[0][0], w[0][1]], [w[1][0], w[1][1]]))
                .fold(0f64, f64::max);
            if grade <= 0.08 && land.terrain.ground_gap(&pts)? >= -1e-7 {
                found.insert(key, (e.class, chord, pts));
            }
        }
    }
    let mut order: Vec<_> = found.into_iter().collect();
    order.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.1 .1.total_cmp(&b.1 .1)).then(a.0.cmp(&b.0)));
    let mut placed: Vec<(Point, usize, usize)> = vec![];
    for ((u, v), (class, _, pts)) in order {
        let mid = [(xy[u][0] + xy[v][0]) / 2., (xy[u][1] + xy[v][1]) / 2.];
        if placed
            .iter()
            .any(|&(m, a, b)| dist(m, mid) < gap || crossing(xy[u], xy[v], xy[a], xy[b]).is_some())
        {
            continue;
        }
        placed.push((mid, u, v));
        edges.push(Edge {
            a: u,
            b: v,
            class,
            state: 0,
            deck: Some(pts),
        });
    }
    Ok(placed.len())
}
/// Face-preserving thinning of local streets. An edge goes only while its two faces
/// differ, so the graph stays connected and every face stays simply connected. With the
/// zone's probability the street is cut back to a stub (a dead-end street reaching half
/// way into the merged block) instead of being removed. Returns (removed, stubs).
fn thin(lat: &Lattice<'_>, xy: &mut Vec<Point>, edges: &mut [Edge]) -> CoreResult<(usize, usize)> {
    let f = faces(xy, edges)?;
    let mut parent: Vec<usize> = (0..f.cycles.len()).collect();
    let mut area: Vec<f64> = f.area.iter().map(|&a| if a > 1e-6 { a } else { f64::INFINITY }).collect();
    let mut degree = vec![0usize; xy.len()];
    for e in edges.iter().filter(|e| e.state == 0) {
        degree[e.a] += 1;
        degree[e.b] += 1;
    }
    // Nodes on arterial or collector lines: their junctions must keep a local branch.
    let mut main = vec![false; xy.len()];
    for e in edges.iter().filter(|e| e.state == 0 && e.class > 0) {
        main[e.a] = true;
        main[e.b] = true;
    }
    let key = |e: &Edge| [e.a.min(e.b) as i64, e.a.max(e.b) as i64];
    let mut order: Vec<usize> = (0..edges.len())
        .filter(|&k| edges[k].state == 0 && edges[k].class == 0 && edges[k].deck.is_none())
        .collect();
    order.sort_by(|&a, &b| {
        let (ka, kb) = (key(&edges[a]), key(&edges[b]));
        unit(lat.seed, [8, ka[0], ka[1], 0])
            .total_cmp(&unit(lat.seed, [8, kb[0], kb[1], 0]))
            .then(ka.cmp(&kb))
    });
    let (mut removed, mut stubs) = (0, 0);
    for k in order {
        let (a, b) = (edges[k].a, edges[k].b);
        let id = key(&edges[k]);
        let z = lat.zone([(xy[a][0] + xy[b][0]) / 2., (xy[a][1] + xy[b][1]) / 2.]);
        if unit(lat.seed, [9, id[0], id[1], 0]) >= z.thin {
            continue;
        }
        let (fa, fb) = (find(&mut parent, f.of[&(a, b)]), find(&mut parent, f.of[&(b, a)]));
        if fa == fb || area[fa] + area[fb] > z.merge * z.bw * z.bh {
            continue;
        }
        // A node may lose this street if it stays a junction, or a bend off the main lines.
        let spare = |x: usize| degree[x] >= 4 || degree[x] == 3 && !main[x];
        // The stub stays on the main line when only one end lies on it.
        let (keep, lose) = match (main[a], main[b]) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ if unit(lat.seed, [15, id[0], id[1], 0]) < 0.5 => (a, b),
            _ => (b, a),
        };
        if unit(lat.seed, [10, id[0], id[1], 0]) < z.dead && spare(lose) && dist(xy[a], xy[b]) >= 2. * SHORTEST + 6. {
            xy.push([(xy[a][0] + xy[b][0]) / 2., (xy[a][1] + xy[b][1]) / 2.]);
            degree.push(1);
            main.push(false);
            degree[lose] -= 1;
            (edges[k].a, edges[k].b) = (keep, xy.len() - 1);
            stubs += 1;
        } else if spare(a) && spare(b) {
            edges[k].state = 4;
            degree[a] -= 1;
            degree[b] -= 1;
            removed += 1;
        } else {
            continue;
        }
        parent[fa.max(fb)] = fa.min(fb);
        area[fa.min(fb)] = area[fa] + area[fb];
    }
    Ok((removed, stubs))
}
/// Curved local streets: a surviving straight local street of at least 90 m is replaced by
/// two sections through a midpoint displaced sideways (at most 24 m), when both halves are
/// admissible and cross nothing. Returns the number of streets bent.
fn bend(lat: &Lattice<'_>, land: &Landscape, l: f64, xy: &mut Vec<Point>, edges: &mut Vec<Edge>) -> usize {
    let mut hash = Hash::new(xy, edges);
    let mut bent = 0;
    for k in 0..edges.len() {
        let (a, b) = (edges[k].a, edges[k].b);
        if edges[k].state != 0 || edges[k].class != 0 || edges[k].deck.is_some() {
            continue;
        }
        let (p, q) = (xy[a], xy[b]);
        let len = dist(p, q);
        let z = lat.zone([(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.]);
        if z.bend == 0. || len < 90. {
            continue;
        }
        let id = [a.min(b) as i64, a.max(b) as i64];
        // Offset between half and all of the zone's share of the length, at most 24 m, either side.
        let draw = unit(lat.seed, [20, id[0], id[1], 0]);
        let side = if draw < 0.5 { -1. } else { 1. } * (0.5 + (2. * draw).fract() * 0.5) * (z.bend * len).min(24.);
        let m = [(p[0] + q[0]) / 2. - side * (q[1] - p[1]) / len, (p[1] + q[1]) / 2. + side * (q[0] - p[0]) / len];
        if side.abs() < 3. || admit(land, l, p, m, 0) != 0 || admit(land, l, m, q, 0) != 0 {
            continue;
        }
        xy.push(m);
        let mid = xy.len() - 1;
        // The halves may meet other streets only at shared end nodes (the street itself shares one).
        if hash.hits(xy, edges, a, mid) || hash.hits(xy, edges, mid, b) {
            xy.pop();
            continue;
        }
        edges[k].b = mid;
        edges.push(Edge {
            a: mid,
            b,
            class: 0,
            state: 0,
            deck: None,
        });
        for (index, (u, v)) in [(k, (a, mid)), (edges.len() - 1, (mid, b))] {
            for key in hash.keys(xy[u], xy[v]) {
                hash.map.entry(key).or_default().push(index);
            }
        }
        bent += 1;
    }
    bent
}

pub(crate) struct Lot {
    pub face: usize,
    pub simple: Vec<usize>,
    pub area: f64,
    pub d: f64,
    pub usage: &'static str,
    /// Highest street class on the boundary.
    pub front: u8,
    /// Density tier read by the capacity rule of the generator.
    pub tier: u8,
}
pub(crate) fn ring_ids(c: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    c.iter().copied().zip(c.iter().copied().cycle().skip(1)).take(c.len())
}
/// Stock capacity per net hectare (0.65 of the face), original zoning coefficients except
/// that residential faces hold no jobs: employment sits in mixed, commercial and
/// industrial faces, which bounds the factorized origin-destination product.
fn capacity(usage: &str, area: f64) -> (u64, u64) {
    let (h, j) = match usage {
        "residential" => (170., 0.),
        "mixed" => (320., 250.),
        "commercial" => (0., 450.),
        "industrial" => (0., 140.),
        _ => (0., 0.),
    };
    let net = 0.65 * area / 10000.;
    ((net * h).floor() as u64, (net * j).floor() as u64)
}

/// What the shared tail needs from a generator.
pub(crate) struct Finish<'a> {
    /// `roadmap.style` of the snapshot.
    pub label: String,
    pub kind: &'a str,
    pub seed: u64,
    pub population: u64,
    pub land: &'a Landscape,
    /// Length scale of the stock weights exp(-d / radius).
    pub radius: f64,
    /// Target share of housing capacity in use.
    pub fill: f64,
    /// Shortest admissible surface section (m).
    pub shortest: f64,
    /// Stock capacity of a face: (use, density tier, area in m2) -> (housing, jobs).
    pub capacity: &'a dyn Fn(&str, u8, f64) -> (u64, u64),
    /// Rejection ledger rows that precede `outside_footprint`.
    pub ledger: Vec<(&'static str, usize)>,
    /// Streets that leave the footprint keep their first section (see `exits`).
    pub exits: bool,
    /// `exits` measures junction-free runs along the ground, as the frozen corridor check does
    /// (false: planar, the rule of the generators that predate this field).
    pub ground_corridor: bool,
}
pub(crate) struct Finished {
    pub value: Value,
    pub outside: usize,
    /// Sections kept beyond the footprint: main roads that leave it, then corridor breaks
    /// (leaving local streets, or streets of any class across an undeveloped hole).
    pub exits: [usize; 2],
    pub footprint_faces: usize,
    pub upgraded: usize,
    pub nodes: usize,
    pub sections: usize,
    pub bridges: usize,
    pub blocks: usize,
    pub portals: usize,
    pub backbone: usize,
    pub rounds: usize,
    pub housing: u64,
    pub jobs: u64,
}
/// Streets that left the footprint (state 4) and keep their first section. Pruning turns the
/// junctions where such streets met the footprint into bends, so the edge of a town would
/// otherwise be ringed by long junction-free segments. "Leaving" means one end on the
/// footprint: a road out of town, and also a road into an undeveloped hole inside the town,
/// whose open-space block then holds the kept section as a spur of its boundary. Every main
/// road that leaves keeps its first section; then, while a junction-free surface segment of
/// the footprint is longer than 800 m planar (the frozen corridor rule measures along the
/// ground), the leaving local street nearest to the middle of that segment keeps its first
/// section too, or a pruned street of any class and at most 400 m that crosses an undeveloped
/// hole between two footprint nodes is kept. Of two leaving sections with one outer end only
/// the first is kept; a kept crossing street splits a face outside the footprint, which
/// becomes open space. Returns the kept main sections and the kept corridor breaks.
/// `length` gives the length of an edge for the run and crossing bounds: the planar length for
/// the generators that predate `Finish::ground_corridor`, the length along the ground for those
/// that set it (the frozen corridor check measures along the ground).
fn exits(xy: &[Point], edges: &mut [Edge], length: &dyn Fn(&Edge) -> f64) -> [usize; 2] {
    let len_of: Vec<f64> = edges.iter().map(length).collect();
    let mut inside = vec![false; xy.len()];
    for e in edges.iter().filter(|e| e.state == 0) {
        inside[e.a] = true;
        inside[e.b] = true;
    }
    let mut far = vec![false; xy.len()];
    let mut kept = [0usize; 2];
    let leaving = |e: &Edge| e.state == 4 && e.deck.is_none() && inside[e.a] != inside[e.b];
    let keep = |k: usize, edges: &mut [Edge], far: &mut Vec<bool>| -> bool {
        if inside[edges[k].a] && inside[edges[k].b] {
            edges[k].state = 0; // a street across a hole of the footprint
            return true;
        }
        let outer = if inside[edges[k].a] { edges[k].b } else { edges[k].a };
        if far[outer] {
            return false;
        }
        far[outer] = true;
        edges[k].state = 0;
        true
    };
    for k in 0..edges.len() {
        if edges[k].class >= 1 && leaving(&edges[k]) && keep(k, edges, &mut far) {
            kept[0] += 1;
        }
    }
    // leaving local streets by footprint node, then streets across an undeveloped hole of the
    // footprint (both ends on it, at most 400 m): either may break a long segment
    let mut local: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, e) in edges.iter().enumerate() {
        if e.class == 0 && leaving(e) {
            local.entry(if inside[e.a] { e.a } else { e.b }).or_default().push(k);
        }
    }
    for (k, e) in edges.iter().enumerate() {
        if e.state == 4 && e.deck.is_none() && inside[e.a] && inside[e.b] && len_of[k] <= 400. {
            local.entry(e.a).or_default().push(k);
            local.entry(e.b).or_default().push(k);
        }
    }
    for _ in 0..400 {
        // the longest junction-free surface segment of the footprint network
        let mut adj: Vec<Vec<usize>> = vec![vec![]; xy.len()];
        for (k, e) in edges.iter().enumerate().filter(|x| x.1.state == 0) {
            adj[e.a].push(k);
            adj[e.b].push(k);
        }
        let mut best: (f64, Vec<(usize, f64)>) = (800., vec![]);
        let mut seen = vec![false; edges.len()];
        for v in 0..xy.len() {
            if adj[v].is_empty() || adj[v].len() == 2 {
                continue;
            }
            for &k in &adj[v] {
                if seen[k] {
                    continue;
                }
                seen[k] = true;
                let (mut cur, mut last, mut run, mut deck) = (if edges[k].a == v { edges[k].b } else { edges[k].a }, k, len_of[k], edges[k].deck.is_some());
                let mut interior: Vec<(usize, f64)> = vec![];
                while adj[cur].len() == 2 {
                    interior.push((cur, run));
                    let next = if adj[cur][0] == last { adj[cur][1] } else { adj[cur][0] };
                    if seen[next] {
                        break;
                    }
                    seen[next] = true;
                    run += len_of[next];
                    deck |= edges[next].deck.is_some();
                    cur = if edges[next].a == cur { edges[next].b } else { edges[next].a };
                    last = next;
                }
                if !deck && run > best.0 {
                    best = (run, interior.into_iter().map(|(n, d)| (n, (d - run / 2.).abs())).collect());
                }
            }
        }
        if best.1.is_empty() {
            break;
        }
        let mut order = best.1;
        order.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut done = false;
        for (n, _) in order {
            for &k in local.get(&n).map(|x| x.as_slice()).unwrap_or(&[]) {
                if edges[k].state == 4 && keep(k, edges, &mut far) {
                    kept[1] += 1;
                    done = true;
                    break;
                }
            }
            if done {
                break;
            }
        }
        if !done {
            break;
        }
    }
    kept
}
/// Shared tail of the generators: connected footprint by capacity, pruning, snapshot
/// assembly, stock and doors. `frozen_city::bind_snapshot` accepts or refuses the result.
pub(crate) fn finish(cx: &Finish<'_>, xy: &[Point], edges: &mut Vec<Edge>, f: &Faces, lots: &mut [Lot]) -> CoreResult<Finished> {
    let (land, kind, seed, population, radius) = (cx.land, cx.kind, cx.seed, cx.population, cx.radius);
    // Connected footprint: best-first growth over faces that share a node (or a bridge)
    // with the footprint, ordered by the footprint metric, until the stock fits.
    let mut touch: Vec<Vec<usize>> = vec![vec![]; xy.len()];
    for (k, x) in lots.iter().enumerate() {
        for &n in &f.cycles[x.face] {
            if !touch[n].contains(&k) {
                touch[n].push(k);
            }
        }
    }
    // A bridge serves the footprint through its approaches: the shortest admissible path
    // (at most 700 m) from each bridge head to a node that touches a developable face.
    let mut near: Vec<Vec<(usize, usize)>> = vec![vec![]; xy.len()];
    for (k, e) in edges.iter().enumerate().filter(|x| x.1.state == 0 && x.1.deck.is_none()) {
        near[e.a].push((k, e.b));
        near[e.b].push((k, e.a));
    }
    let approach = |from: usize| -> Option<(usize, Vec<usize>)> {
        let mut best: HashMap<usize, (f64, Option<(usize, usize)>)> = HashMap::from([(from, (0., None))]);
        let mut heap = BinaryHeap::from([Reverse((0i64, from))]);
        while let Some(Reverse((d, n))) = heap.pop() {
            let dn = best[&n].0;
            if d > (dn * 1000.) as i64 {
                continue;
            }
            if !touch[n].is_empty() {
                let (mut path, mut cur) = (vec![], n);
                while let Some((back, e)) = best[&cur].1 {
                    path.push(e);
                    cur = back;
                }
                return Some((n, path));
            }
            for &(e, m) in &near[n] {
                let nd = dn + dist(xy[n], xy[m]);
                if nd <= 700. && best.get(&m).is_none_or(|x| nd < x.0) {
                    best.insert(m, (nd, Some((n, e))));
                    heap.push(Reverse(((nd * 1000.) as i64, m)));
                }
            }
        }
        None
    };
    let mut span: Vec<Vec<usize>> = vec![vec![]; xy.len()];
    let mut links: Vec<(usize, usize, usize, Vec<usize>)> = vec![];
    for (k, e) in edges.iter().enumerate().filter(|x| x.1.state == 0 && x.1.deck.is_some()) {
        if let (Some((a, mut path)), Some((b, other))) = (approach(e.a), approach(e.b)) {
            if a != b {
                path.extend(other);
                span[a].push(b);
                span[b].push(a);
                links.push((k, a, b, path));
            }
        }
    }
    let need_h = (population as f64 / cx.fill).ceil() as u64;
    let need_j = (0.4 * population as f64 / 0.75).ceil() as u64;
    let start = lots
        .iter()
        .enumerate()
        .filter(|x| x.1.usage != "open_space" && x.1.usage != "buffer")
        .min_by(|a, b| a.1.d.total_cmp(&b.1.d))
        .map(|x| x.0)
        .ok_or_else(|| bad("no developable face"))?;
    let mut chosen = vec![false; lots.len()];
    let mut queued = vec![false; lots.len()];
    let mut reached = vec![false; xy.len()];
    let mut heap = BinaryHeap::new();
    heap.push(Reverse(((lots[start].d * 1000.) as i64, start)));
    queued[start] = true;
    let (mut have_h, mut have_j) = (0u64, 0u64);
    let mut upgraded = 0usize;
    loop {
        if have_h >= need_h {
            if have_j < need_j {
                // Employment top-up: housing faces on main streets become mixed, centre first.
                let mut order: Vec<usize> = (0..lots.len())
                    .filter(|&k| chosen[k] && lots[k].usage == "residential" && lots[k].front > 0)
                    .collect();
                order.sort_by(|&a, &b| {
                    lots[b].front.cmp(&lots[a].front).then(lots[a].d.total_cmp(&lots[b].d)).then(a.cmp(&b))
                });
                for k in order {
                    if have_j >= need_j {
                        break;
                    }
                    let (old, new) = ((cx.capacity)("residential", lots[k].tier, lots[k].area), (cx.capacity)("mixed", lots[k].tier, lots[k].area));
                    lots[k].usage = "mixed";
                    have_h = have_h - old.0 + new.0;
                    have_j += new.1;
                    upgraded += 1;
                }
            }
            if have_j >= need_j {
                break;
            }
        }
        let Some(Reverse((_, k))) = heap.pop() else {
            // what the connected footprint reached against what the whole domain holds
            let total = lots.iter().map(|x| (cx.capacity)(x.usage, x.tier, x.area)).fold((0u64, 0u64), |a, b| (a.0 + b.0, a.1 + b.1));
            let taken = chosen.iter().filter(|&&x| x).count();
            return Err(bad(format!(
                "insufficient developable capacity inside the domain: housing {have_h} of {need_h}, jobs {have_j} of {need_j} over {taken} connected faces; all {} developable faces hold housing {} and jobs {}",
                lots.len(),
                total.0,
                total.1
            )));
        };
        chosen[k] = true;
        let (h, j) = (cx.capacity)(lots[k].usage, lots[k].tier, lots[k].area);
        have_h += h;
        have_j += j;
        let mut stack: Vec<usize> = f.cycles[lots[k].face].clone();
        while let Some(n) = stack.pop() {
            if std::mem::replace(&mut reached[n], true) {
                continue;
            }
            for &t in &touch[n] {
                if !std::mem::replace(&mut queued[t], true) {
                    heap.push(Reverse(((lots[t].d * 1000.) as i64, t)));
                }
            }
            stack.extend(span[n].iter().copied());
        }
    }
    // Streets with no footprint face on either side leave; a bridge stays with its two
    // approaches when both of them end at the footprint.
    let mut urban = vec![false; f.cycles.len()];
    for (k, x) in lots.iter().enumerate() {
        urban[x.face] = chosen[k];
    }
    let mut protect = vec![false; edges.len()];
    for (k, a, b, path) in &links {
        if touch[*a].iter().any(|&t| chosen[t]) && touch[*b].iter().any(|&t| chosen[t]) {
            protect[*k] = true;
            for &e in path {
                protect[e] = true;
            }
        }
    }
    let mut outside = 0usize;
    for (k, e) in edges.iter_mut().enumerate().filter(|x| x.1.state == 0) {
        if !(protect[k] || e.deck.is_none() && (urban[f.of[&(e.a, e.b)]] || urban[f.of[&(e.b, e.a)]])) {
            e.state = 4;
            outside += 1;
        }
    }
    let plan = |e: &Edge| dist(xy[e.a], xy[e.b]);
    // a street whose length along the ground cannot be had stops the city, not the gate's check
    let unmeasured = std::cell::Cell::new(false);
    let along = |e: &Edge| match crate::atlas_roads::ground(&land.terrain, xy[e.a], xy[e.b]) {
        Ok(x) => x.1,
        Err(_) => {
            unmeasured.set(true);
            dist(xy[e.a], xy[e.b])
        }
    };
    let kept = match (cx.exits, cx.ground_corridor) {
        (false, _) => [0, 0],
        (true, false) => exits(xy, edges, &plan),
        (true, true) => exits(xy, edges, &along),
    };
    if unmeasured.get() {
        return Err(bad("a street has no length along the ground"));
    }
    outside -= kept[0] + kept[1];
    if keep_largest(xy.len(), edges) > 0 {
        return Err(bad("urban footprint not connected"));
    }
    let g = faces(&xy, &edges).map_err(|x| bad(format!("footprint faces: {x}")))?;
    let key_of = |cycle: &[usize]| ring_ids(cycle).min().unwrap();
    let by_key: HashMap<(usize, usize), usize> = lots
        .iter()
        .enumerate()
        .filter(|x| chosen[x.0])
        .map(|(k, x)| (key_of(&f.cycles[x.face]), k))
        .collect();
    let ids: Vec<String> = (0..xy.len()).map(|k| format!("n{k}")).collect();
    let mut blocks: Vec<Block> = vec![];
    let mut weight: Vec<f64> = vec![];
    let mut matched = 0usize;
    for (face, cycle) in g.cycles.iter().enumerate() {
        if g.area[face] <= 1e-6 {
            continue;
        }
        let (boundary, usage, d, tier) = match by_key.get(&key_of(cycle)) {
            Some(&k) => {
                matched += 1;
                (lots[k].simple.clone(), lots[k].usage, lots[k].d, lots[k].tier)
            }
            None => (cycle.clone(), "open_space", f64::INFINITY, 0),
        };
        let ps = poly(&xy, &boundary);
        let area = shoelace(&ps);
        let (h, j) = (cx.capacity)(usage, tier, area);
        blocks.push(Block {
            id: blocks.len().to_string(),
            boundary: boundary.iter().map(|&n| ids[n].clone()).collect(),
            xy: centroid(&ps, area),
            area_m2: area,
            perimeter_m: perimeter(&ps),
            r#use: usage.into(),
            housing_capacity: h,
            job_capacity: j,
            residents: 0,
            jobs: 0,
        });
        weight.push((-d / radius).exp());
    }
    if matched != by_key.len() {
        return Err(bad("urban face lost in pruning"));
    }
    let mut used = vec![false; xy.len()];
    let mut sections: Vec<Road> = vec![];
    let mut decks = 0usize;
    for e in edges.iter().filter(|e| e.state == 0) {
        used[e.a] = true;
        used[e.b] = true;
        let lanes = if e.class == 2 { 2 } else { 1 };
        let (id, facility, points, length_m, max_grade, failure_group) = match &e.deck {
            Some(deck) => {
                let mut pts = deck.clone();
                let (first, last) = (xy[e.a], xy[e.b]);
                pts[0] = [first[0], first[1], land.terrain.elevation(first)?];
                *pts.last_mut().unwrap() = [last[0], last[1], land.terrain.elevation(last)?];
                let (mut length, mut grade) = (0., 0f64);
                for w in pts.windows(2) {
                    let run = dist([w[0][0], w[0][1]], [w[1][0], w[1][1]]);
                    length += run.hypot(w[1][2] - w[0][2]);
                    grade = grade.max((w[1][2] - w[0][2]).abs() / run);
                }
                decks += 1;
                (format!("b{}-{}", e.a, e.b), "bridge", pts, length, grade, Some(format!("bridge:{decks}")))
            }
            None => {
                let (sampled, length, grade) = ground(&land.terrain, xy[e.a], xy[e.b])
                    .map_err(|x| bad(format!("section n{}-n{} {:?} {:?}: {x}", e.a, e.b, xy[e.a], xy[e.b])))?;
                // Terrain samples closer than 1 mm (two raster lines crossed almost at once) are
                // merged: the consumer's curvature test rejects near-coincident triples. The
                // end points, the declared length and the declared grade are unchanged.
                let end = *sampled.last().unwrap();
                let mut points: Vec<P3> = Vec::with_capacity(sampled.len());
                for p in sampled {
                    if points.last().is_none_or(|q| dist([q[0], q[1]], [p[0], p[1]]) >= 1e-3) {
                        points.push(p);
                    }
                }
                *points.last_mut().unwrap() = end;
                (format!("s{}-{}", e.a, e.b), "surface", points, length, grade, None)
            }
        };
        if e.deck.is_none() && dist(xy[e.a], xy[e.b]) < cx.shortest {
            return Err(bad(format!("section n{}-n{} shorter than {} m", e.a, e.b, cx.shortest)));
        }
        sections.push(Road {
            id,
            start: ids[e.a].clone(),
            end: ids[e.b].clone(),
            points,
            hierarchy: ["local", "collector", "arterial"][e.class as usize].into(),
            facility: facility.into(),
            forward_lanes: lanes,
            backward_lanes: lanes,
            length_m,
            max_grade,
            failure_group,
            ramp_purpose: None,
        });
    }
    let nodes: Vec<Node> = (0..xy.len())
        .filter(|&k| used[k])
        .map(|k| {
            Ok(Node {
                id: ids[k].clone(),
                xyz: [xy[k][0], xy[k][1], land.terrain.elevation(xy[k])?],
                layer: 0,
            })
        })
        .collect::<CoreResult<_>>()?;
    let mut landscape = serde_json::to_value(&land).map_err(|e| bad(e.to_string()))?;
    landscape["kind"] = json!(kind);
    landscape["seed"] = json!(seed);
    let name = match kind {
        "river" => "river",
        "valley" => "valley_river",
        "coast" => "sea",
        "lake" => "lake",
        _ => "",
    };
    for p in landscape["water"].as_array_mut().unwrap() {
        p["name"] = json!(name)
    }
    for p in landscape["protected"].as_array_mut().unwrap() {
        p["name"] = json!("reserve")
    }
    let mut rejected: Vec<Value> = cx.ledger.iter().map(|(name, n)| json!([name, n])).collect();
    rejected.push(json!(["outside_footprint", outside]));
    let rejected = Value::Array(rejected);
    // Stock, then one door per active block; a block without a legal door loses its
    // capacity and the stock is apportioned again (bounded rounds).
    let mut rounds = 0;
    let (value, entries, backbone) = loop {
        rounds += 1;
        let (cap_h, cap_j): (Vec<u64>, Vec<u64>) = blocks.iter().map(|b| (b.housing_capacity, b.job_capacity)).unzip();
        if cap_h.iter().sum::<u64>() < population {
            return Err(bad("housing capacity below population after door assignment"));
        }
        let scale = |cap: &[u64]| cap.iter().zip(&weight).map(|(&c, &w)| c as f64 * w).collect::<Vec<_>>();
        let employed = ((0.4 * population as f64).round_ties_even() as u64).min(cap_j.iter().sum());
        let residents = apportion(population, &cap_h, &scale(&cap_h))?;
        let jobs = apportion(employed, &cap_j, &scale(&cap_j))?;
        for ((b, r), j) in blocks.iter_mut().zip(residents).zip(jobs) {
            b.residents = r;
            b.jobs = j;
        }
        let mut sorted = blocks.clone();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        let draft = json!({"schema":"metroflow_city_v1","identity_scheme":"metroflow_native_city_v1","identity":"","roadmap":{"style":cx.label,"terrain":land.terrain,"nodes":nodes,"sections":sections,"rejected":rejected},"landscape":landscape,"blocks":sorted,"portals":[],"requested_population":population,"unplaced_residents":0});
        let (mut bound, city) = frozen_city::bind_snapshot(draft).map_err(|x| bad(format!("snapshot validation: {x}")))?;
        let (entries, backbone) = atlas_portals::generate(&city, &land).map_err(|x| bad(format!("door assignment: {x}")))?;
        let served: BTreeSet<&str> = entries.iter().map(|e| e.block_id.as_str()).collect();
        let unserved: Vec<usize> = blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| (b.residents > 0 || b.jobs > 0) && !served.contains(b.id.as_str()))
            .map(|x| x.0)
            .collect();
        if unserved.is_empty() {
            bound["portals"] = json!(entries.iter().map(|e| json!({"id":e.id,"block_id":e.block_id,"node_id":e.node_id})).collect::<Vec<_>>());
            bound["identity"] = json!("");
            break (frozen_city::bind_snapshot(bound)?.0, entries, backbone);
        }
        if rounds == 4 {
            return Err(bad("blocks without a legal door remain"));
        }
        for k in unserved {
            blocks[k].housing_capacity = 0;
            blocks[k].job_capacity = 0;
            blocks[k].r#use = "open_space".into();
        }
    };
    Ok(Finished {
        value,
        outside,
        exits: kept,
        footprint_faces: by_key.len(),
        upgraded,
        nodes: nodes.len(),
        sections: sections.len(),
        bridges: decks,
        blocks: blocks.len(),
        portals: entries.len(),
        backbone,
        rounds,
        housing: blocks.iter().map(|b| b.housing_capacity).sum(),
        jobs: blocks.iter().map(|b| b.job_capacity).sum(),
    })
}
/// Generate one morphology-typed city as a native `metroflow_city_v1` snapshot and a receipt.
pub fn generate(style: &str, kind: &str, l: f64, seed: u64, population: u64, grain: f64) -> CoreResult<(Value, Value)> {
    if let Some(name) = style.strip_prefix("patch-") {
        return crate::atlas_grow::generate(name, kind, l, seed, population, grain);
    }
    if let Some(name) = style.strip_prefix("fabric-prod-") {
        return crate::atlas_fabric_prod::generate(name, kind, l, seed, population, grain);
    }
    if let Some(name) = style.strip_prefix("fabric-") {
        return crate::atlas_fabric::generate(name, kind, l, seed, population, grain);
    }
    let started = Instant::now();
    let st = preset(style)?;
    if !(1000..=2_000_000).contains(&population) {
        return Err(bad("population domain"));
    }
    if !(0.6..=2.5).contains(&grain) {
        return Err(bad("grain must lie in 0.6..=2.5"));
    }
    let land = landscape(kind, l, seed)?;
    let radius = (population as f64 / (st.fill * NOMINAL_CAPACITY_KM2 * 1e-6) / PI).sqrt();
    let target = match kind {
        "river" => [0.52 * l, 0.50 * l],
        "valley" => [0.50 * l, 0.548 * l],
        "coast" => [0.26 * l, 0.50 * l],
        "lake" => [0.378 * l, 0.485 * l],
        _ => [0.5 * l, 0.5 * l],
    };
    let c0 = clear_point(&land, l, target, 180.)?;
    let axis = if st.aniso > 1. && matches!(kind, "river" | "coast") { PI / 2. } else { 0. };
    let turn = unit(seed, [11, 0, 0, 0]);
    let rot = axis + if st.polar { 2. * PI * turn } else { 0.3 * turn - 0.15 };
    let mut subs = vec![];
    for k in 1..st.centers {
        let a = rot + 0.9 + 2. * PI * (k as f64 - 1.) / (st.centers - 1) as f64;
        if let Ok(p) = clear_point(&land, l, [c0[0] + 0.72 * radius * a.cos(), c0[1] + 0.72 * radius * a.sin()], 150.) {
            subs.push(p);
        }
    }
    let ni = if st.polar { ((PI * 0.55 * radius / st.cw).round() as i64 * 2).max(8) } else { 0 };
    let mut lat = Lattice {
        st: &st,
        grain,
        seed,
        c0,
        subs,
        rot,
        axis,
        radius,
        ni,
        r0: 180.,
        xy: vec![],
        edges: vec![],
        seen: BTreeSet::new(),
        skel: BTreeMap::new(),
        sides: BTreeMap::new(),
    };
    lat.build(l);
    let mut xy = std::mem::take(&mut lat.xy);
    let mut edges = std::mem::take(&mut lat.edges);
    if edges.is_empty() {
        return Err(bad("empty lattice"));
    }
    let lattice_edges = edges.len();
    let mut ledger = [0usize; 4];
    for e in edges.iter_mut() {
        e.state = admit(&land, l, xy[e.a], xy[e.b], e.class);
        ledger[e.state as usize] += 1;
    }
    let spans = bridges(&xy, &mut edges, &land, st.bridge_gap).map_err(|x| bad(format!("bridges: {x}")))?;
    let islands = keep_largest(xy.len(), &mut edges);
    let (thinned, stubs) = thin(&lat, &mut xy, &mut edges).map_err(|x| bad(format!("thinning: {x}")))?;
    let bent = bend(&lat, &land, l, &mut xy, &mut edges);
    let f = faces(&xy, &edges).map_err(|x| bad(format!("faces: {x}")))?;
    let class: HashMap<(usize, usize), u8> = edges
        .iter()
        .filter(|e| e.state == 0)
        .map(|e| ((e.a.min(e.b), e.a.max(e.b)), e.class))
        .collect();
    // Industrial district: first clear bearing at 0.85 of the nominal radius.
    let site = (0..12)
        .map(|k| {
            let a = rot + 2.2 + 2. * PI * k as f64 / 12.;
            [c0[0] + 0.85 * radius * a.cos(), c0[1] + 0.85 * radius * a.sin()]
        })
        .find(|p| {
            let q = [p[0] + 0.01, p[1]];
            p.iter().all(|&v| v > 500. && v < l - 500.)
                && segment_clear(*p, q, &land.water, 300.)
                && segment_clear(*p, q, &land.protected, 300.)
        })
        .unwrap_or([f64::INFINITY; 2]);
    let mut lots: Vec<Lot> = vec![];
    for (face, cycle) in f.cycles.iter().enumerate() {
        if f.area[face] <= 1e-6 {
            continue;
        }
        let simple = strip(cycle);
        if simple.len() < 3 || simple.len() > 200 || simple.iter().collect::<BTreeSet<_>>().len() != simple.len() {
            continue;
        }
        let ps = poly(&xy, &simple);
        let (area, per) = (shoelace(&ps), perimeter(&ps));
        if !(AMIN..=AMAX).contains(&area) || 2. * area / per < 20. || steep(&land, &ps) || land.developed_face(&ps).is_err() {
            continue;
        }
        let c = centroid(&ps, area);
        let d = lat.metric(c);
        let front = ring_ids(&simple).map(|(a, b)| class[&(a.min(b), a.max(b))]).max().unwrap_or(0);
        let h = |salt: i64| unit(seed, [salt, (c[0] * 8.) as i64, (c[1] * 8.) as i64, 0]);
        let usage = if st.polar && dist(c, c0) < 0.6 * lat.r0 {
            "open_space"
        } else if dist(c, site) < 0.24 * radius {
            "industrial"
        } else if d < 0.16 * radius || lat.subs.iter().any(|&q| dist(c, q) < 0.13 * radius) {
            if h(12) < 0.3 {
                "commercial"
            } else {
                "mixed"
            }
        } else if st.park > 0 && h(13) * (st.park as f64) < 1. {
            "open_space"
        } else if front == 2 && d < 0.8 * radius && h(14) < 0.35 {
            "mixed"
        } else {
            "residential"
        };
        lots.push(Lot {
            face,
            simple,
            area,
            d,
            usage,
            front,
            tier: 0,
        });
    }
    // Original buffer rule: housing within 120 m of industry stays empty.
    let industrial: Vec<Region> = lots
        .iter()
        .filter(|x| x.usage == "industrial")
        .map(|x| {
            let points = poly(&xy, &x.simple);
            Region {
                bounds: bounds(&points),
                points,
            }
        })
        .collect();
    for x in lots.iter_mut() {
        if matches!(x.usage, "mixed" | "residential")
            && ring(&poly(&xy, &x.simple)).any(|(a, b)| !segment_clear(a, b, &industrial, 120.))
        {
            x.usage = "buffer";
        }
    }
    let cx = Finish {
        exits: false,
        ground_corridor: false,
        label: format!("morph:{style}"),
        kind,
        seed,
        population,
        land: &land,
        radius,
        fill: st.fill,
        shortest: SHORTEST,
        capacity: &|usage, _tier, area| capacity(usage, area),
        ledger: vec![("water", ledger[1]), ("protected", ledger[2]), ("grade_or_domain", ledger[3]), ("islands", islands), ("thinned", thinned), ("cut_to_stub", stubs)],
    };
    let done = finish(&cx, &xy, &mut edges, &f, &mut lots)?;
    let value = done.value;
    let morphology = metrics(&value)?;
    let receipt = json!({"schema":"metroflow_morphology_city_receipt_v1","identity":value["identity"],"style":style,"terrain":kind,"size_m":l,"seed":seed,"population":population,"grain":grain,"axis_rad":lat.axis,"rotation_rad":lat.rot,
        "nominal_radius_m":radius,"centre":c0,"sub_centres":lat.subs,"industrial_site":if site[0].is_finite() { json!(site) } else { Value::Null },"polar_radials":ni,
        "lattice_nodes":xy.len(),"lattice_edges":lattice_edges,"blocked":{"water":ledger[1],"protected":ledger[2],"grade_or_domain":ledger[3]},"bridge_spans_found":spans,"island_edges":islands,
        "thinned_edges":thinned,"stub_streets":stubs,"bent_streets":bent,"outside_footprint_edges":done.outside,"developable_faces":lots.len(),"footprint_faces":done.footprint_faces,"mixed_upgrades":done.upgraded,
        "nodes":done.nodes,"sections":done.sections,"bridges":done.bridges,"blocks":done.blocks,"registered_portals":done.portals,"backbone_links":done.backbone,"door_rounds":done.rounds,
        "housing_capacity":done.housing,"job_capacity":done.jobs,
        "morphology":morphology,"wall_s":started.elapsed().as_secs_f64(),
        "scope":"morphology-typed terrain city generator; distinct research identity; engineering priors, not calibrated to an observed city; the native snapshot validator accepted the output"});
    Ok((value, receipt))
}

/// Street-network values of Boeing (2019), doi:10.1007/s41109-019-0189-1, as transcribed in
/// `src/metroflow/city/morphology_reference.py`: orientation order, orientation entropy,
/// median segment length (m), circuity, mean node degree, dead-end share, four-way share.
/// Comparison only; generation never reads them.
const REFERENCE: [(&str, [f64; 7]); 8] = [
    ("Chicago", [0.899, 2.083, 105.3, 1.016, 3.343, 0.074, 0.507]),
    ("Detroit", [0.582, 2.807, 101.2, 1.012, 3.352, 0.053, 0.482]),
    ("Seattle", [0.723, 2.542, 97.2, 1.028, 3.107, 0.136, 0.369]),
    ("Boston", [0.026, 3.554, 77.0, 1.039, 2.945, 0.135, 0.211]),
    ("Charlotte", [0.002, 3.582, 117.2, 1.067, 2.546, 0.288, 0.139]),
    ("Seoul", [0.009, 3.573, 53.5, 1.048, 3.011, 0.101, 0.205]),
    ("Hong Kong", [0.012, 3.571, 61.0, 1.137, 2.932, 0.114, 0.174]),
    ("Buenos Aires", [0.151, 3.411, 104.8, 1.011, 3.548, 0.027, 0.576]),
];
fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let x = q * (sorted.len() - 1) as f64;
    let i = x.floor() as usize;
    sorted[i] + (x - i as f64) * (sorted[(i + 1).min(sorted.len() - 1)] - sorted[i])
}
/// Morphology metrics of any `metroflow_city_v1` snapshot. Street statistics use the
/// simplified graph (nodes of degree two are interior points of a segment), the
/// convention of the street-network literature the reference values come from.
pub fn metrics(city: &Value) -> CoreResult<Value> {
    let list = |v: &Value, name: &str| v.as_array().cloned().ok_or_else(|| bad(format!("{name} missing")));
    let num = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let nodes = list(&city["roadmap"]["nodes"], "nodes")?;
    let sections = list(&city["roadmap"]["sections"], "sections")?;
    let blocks = list(&city["blocks"], "blocks")?;
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut xy: Vec<Point> = vec![];
    for n in &nodes {
        index.insert(n["id"].as_str().unwrap_or("").to_owned(), xy.len());
        xy.push([num(&n["xyz"][0]), num(&n["xyz"][1])]);
    }
    let mut adj: Vec<Vec<(usize, usize)>> = vec![vec![]; xy.len()];
    let mut parent: Vec<usize> = (0..xy.len()).collect();
    let mut length = vec![];
    let mut by_class: BTreeMap<String, f64> = BTreeMap::new();
    let mut bridges = 0usize;
    let mut deck = vec![];
    for (k, s) in sections.iter().enumerate() {
        let end = |name: &str| {
            s[name].as_str().and_then(|x| index.get(x)).copied().ok_or_else(|| bad("section endpoint missing"))
        };
        let (a, b) = (end("start")?, end("end")?);
        adj[a].push((k, b));
        adj[b].push((k, a));
        length.push(num(&s["length_m"]));
        *by_class.entry(s["hierarchy"].as_str().unwrap_or("").to_owned()).or_default() += num(&s["length_m"]) / 1000.;
        bridges += (s["facility"] == "bridge") as usize;
        deck.push(s["facility"] == "bridge");
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        parent[ra.max(rb)] = ra.min(rb);
    }
    let components = (0..xy.len()).filter(|&i| !adj[i].is_empty() && find(&mut parent, i) == i).count();
    // Segments between nodes whose degree is not two.
    let degree: Vec<usize> = adj.iter().map(Vec::len).collect();
    let mut used = vec![false; sections.len()];
    let mut segments: Vec<(usize, usize, f64)> = vec![];
    // Longest segment that contains no bridge: a bridge with its approaches has no branch by nature.
    let mut longest_surface = 0f64;
    for u in 0..xy.len() {
        if degree[u] == 2 || degree[u] == 0 {
            continue;
        }
        for &(s, v) in &adj[u] {
            if std::mem::replace(&mut used[s], true) {
                continue;
            }
            let (mut total, mut last, mut cur, mut spans) = (length[s], s, v, deck[s]);
            while degree[cur] == 2 && cur != u {
                let &(next, far) = adj[cur].iter().find(|x| x.0 != last).unwrap();
                if std::mem::replace(&mut used[next], true) {
                    break;
                }
                total += length[next];
                spans |= deck[next];
                (last, cur) = (next, far);
            }
            if !spans {
                longest_surface = longest_surface.max(total);
            }
            segments.push((u, cur, total));
        }
    }
    for s in 0..sections.len() {
        if std::mem::replace(&mut used[s], true) {
            continue;
        }
        // A closed ring of degree-two nodes is one segment.
        let start = index[sections[s]["start"].as_str().unwrap_or("")];
        let (mut total, mut last, mut cur, mut spans) = (length[s], s, index[sections[s]["end"].as_str().unwrap_or("")], deck[s]);
        while cur != start {
            let Some(&(next, far)) = adj[cur].iter().find(|x| x.0 != last && !used[x.0]) else { break };
            used[next] = true;
            total += length[next];
            spans |= deck[next];
            (last, cur) = (next, far);
        }
        if !spans {
            longest_surface = longest_surface.max(total);
        }
        segments.push((start, start, total));
    }
    let true_nodes: Vec<usize> = (0..xy.len()).filter(|&i| degree[i] != 2 && degree[i] != 0).collect();
    let share = |test: &dyn Fn(usize) -> bool| {
        true_nodes.iter().filter(|&&i| test(degree[i])).count() as f64 / true_nodes.len().max(1) as f64
    };
    let mut lens: Vec<f64> = segments.iter().map(|s| s.2).collect();
    lens.sort_by(f64::total_cmp);
    let (mut along, mut straight) = (0., 0.);
    let mut bins = [0u64; 36];
    for &(u, v, len) in &segments {
        let (dx, dy) = (xy[v][0] - xy[u][0], xy[v][1] - xy[u][1]);
        let chord = dx.hypot(dy);
        if u == v || chord <= 0. {
            continue;
        }
        along += len;
        straight += chord;
        let bearing = dx.atan2(dy).to_degrees().rem_euclid(360.);
        for b in [bearing, (bearing + 180.).rem_euclid(360.)] {
            bins[(((b + 5.).rem_euclid(360.)) / 10.).floor() as usize % 36] += 1;
        }
    }
    let total: f64 = bins.iter().sum::<u64>() as f64;
    let entropy = -bins
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / total;
            p * p.ln()
        })
        .sum::<f64>();
    let order = 1. - ((entropy - 4f64.ln()) / (36f64.ln() - 4f64.ln())).powi(2);
    let street_km = fsum(length.iter().copied()) / 1000.;
    // Blocks and stock.
    let footprint_km2 = fsum(blocks.iter().map(|b| num(&b["area_m2"]))) / 1e6;
    let developed: Vec<&Value> = blocks
        .iter()
        .filter(|b| b["housing_capacity"].as_u64().unwrap_or(0) + b["job_capacity"].as_u64().unwrap_or(0) > 0)
        .collect();
    let mut areas: Vec<f64> = developed.iter().map(|b| num(&b["area_m2"])).collect();
    areas.sort_by(f64::total_cmp);
    let access = developed
        .iter()
        .map(|b| 2. * num(&b["area_m2"]) / num(&b["perimeter_m"]))
        .fold(0f64, f64::max);
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    for b in &blocks {
        *uses.entry(b["use"].as_str().unwrap_or("").to_owned()).or_default() += 1;
    }
    let count = |name: &str| blocks.iter().map(|b| b[name].as_u64().unwrap_or(0)).sum::<u64>();
    let holders = |name: &str| blocks.iter().filter(|b| b[name].as_u64().unwrap_or(0) > 0).count();
    let (homes, works) = (holders("residents"), holders("jobs"));
    let junctions = true_nodes.iter().filter(|&&i| degree[i] >= 3).count();
    let median = quantile(&lens, 0.5);
    let circuity = if straight > 0. { along / straight } else { f64::NAN };
    let mean_degree = true_nodes.iter().map(|&i| degree[i]).sum::<usize>() as f64 / true_nodes.len().max(1) as f64;
    let (dead, four) = (share(&|d| d == 1), share(&|d| d == 4));
    let mean_len = fsum(lens.iter().copied()) / lens.len().max(1) as f64;
    let cv = |values: &[f64], mean: f64| (fsum(values.iter().map(|x| (x - mean).powi(2))) / values.len().max(1) as f64).sqrt() / mean;
    let curved = segments.iter().filter(|s| s.0 != s.1 && s.2 > 1.02 * dist(xy[s.0], xy[s.1])).count() as f64 / segments.len().max(1) as f64;
    let shortest = length.iter().copied().fold(f64::INFINITY, f64::min);
    // Resident-weighted straight distance from the block centroid to its door.
    let door: HashMap<&str, Point> = city["portals"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter_map(|p| Some((p["block_id"].as_str()?, xy[*index.get(p["node_id"].as_str()?)?])))
                .collect()
        })
        .unwrap_or_default();
    let (mut walk, mut weight, mut far) = (0., 0., 0f64);
    for b in &blocks {
        let (Some(&d), Some(r)) = (b["id"].as_str().and_then(|k| door.get(k)), b["residents"].as_u64()) else { continue };
        if r == 0 || !b["xy"].is_array() {
            continue;
        }
        let gap = dist([num(&b["xy"][0]), num(&b["xy"][1])], d);
        walk += gap * r as f64;
        weight += r as f64;
        far = far.max(gap);
    }
    let mean_area = fsum(areas.iter().copied()) / areas.len().max(1) as f64;
    let values = [order, entropy, median, circuity, mean_degree, dead, four];
    let names = ["orientation_order", "orientation_entropy", "median_segment_length_m", "circuity", "mean_node_degree", "dead_end_share", "four_way_share"];
    let mut envelope = serde_json::Map::new();
    for (k, name) in names.iter().enumerate() {
        let lo = REFERENCE.iter().map(|r| r.1[k]).fold(f64::INFINITY, f64::min) * 0.8;
        let mut hi = REFERENCE.iter().map(|r| r.1[k]).fold(f64::NEG_INFINITY, f64::max) * 1.2;
        let mut lo = lo;
        if k == 0 || k >= 5 {
            hi = hi.min(1.);
        }
        if k == 3 {
            lo = lo.max(1.);
        }
        envelope.insert((*name).to_owned(), json!({"value":values[k],"low":lo,"high":hi,"inside":values[k] >= lo && values[k] <= hi}));
    }
    let checks = json!({
        "single_component": components == 1,
        "directed_links_within_10000": 2 * sections.len() <= 10000,
        "directed_links_within_snapshot_bound": 2 * sections.len() <= crate::frozen_city::SNAPSHOT_LINK_BOUND,
        "median_segment_40_to_180_m": (40. ..=180.).contains(&median),
        "segments_under_10_m_at_most_2_percent": lens.iter().filter(|&&x| x < 10.).count() as f64 <= 0.02 * lens.len() as f64,
        "branch_free_corridor_at_most_800_m": longest_surface <= 800.,
        "median_block_3000_to_30000_m2": (3000. ..=30000.).contains(&quantile(&areas, 0.5)),
        "p95_block_at_most_120000_m2": quantile(&areas, 0.95) <= 120000.,
        "block_access_bound_at_most_400_m": access <= 400.,
        "no_unplaced_residents": city["unplaced_residents"].as_u64() == Some(0),
        "sections_longer_than_25_m": shortest > 25.,
        "sections_longer_than_12_5_m": shortest > 12.5,
    });
    Ok(json!({
        "schema":"metroflow_morphology_metrics_v1",
        "network":{"sections":sections.len(),"directed_links":2 * sections.len(),"components":components,"bridges":bridges,"true_nodes":true_nodes.len(),"segments":segments.len(),"length_km":street_km,"hierarchy_length_km":by_class},
        "street":{"mean_node_degree":mean_degree,"dead_end_share":dead,"three_way_share":share(&|d| d == 3),"four_way_share":four,"more_way_share":share(&|d| d >= 5),
            "median_segment_length_m":median,"mean_segment_length_m":mean_len,"segment_length_cv":cv(&lens, mean_len),"curved_segment_share":curved,"min_section_length_m":shortest,"p10_segment_length_m":quantile(&lens, 0.1),"p90_segment_length_m":quantile(&lens, 0.9),
            "max_segment_length_m":lens.last(),"max_bridge_free_segment_length_m":longest_surface,"circuity":circuity,"orientation_entropy":entropy,"orientation_order":order,"orientation_bins":bins.to_vec()},
        "blocks":{"faces":blocks.len(),"developed":developed.len(),"median_area_m2":quantile(&areas, 0.5),"p95_area_m2":quantile(&areas, 0.95),"min_area_m2":areas.first(),"max_area_m2":areas.last(),"area_cv":cv(&areas, mean_area),"access_bound_m":access,
            "door_distance_mean_m":if weight > 0. { walk / weight } else { f64::NAN },"door_distance_max_m":far,"use":uses},
        "city":{"residents":count("residents"),"jobs":count("jobs"),"home_blocks":homes,"job_blocks":works,"footprint_km2":footprint_km2,
            "gross_density_per_km2":count("residents") as f64 / footprint_km2,"intersection_density_per_km2":junctions as f64 / footprint_km2,"street_density_km_per_km2":street_km / footprint_km2,"arterial_km_per_km2":by_class.get("arterial").copied().unwrap_or(0.) / footprint_km2,
            "factorized_legs":18 * homes * works + works},
        "checks":checks,
        "reference_envelope":envelope,
        "reference_note":"envelope = [0.8 min, 1.2 max] of eight cities in Boeing (2019); diagnostic, not an acceptance rule"
    }))
}

/// Geometry audit of a generated `metroflow_city_v1` snapshot (native Rust port of
/// `tools/research/city_fabric_audit.py`).
pub fn fabric_audit(city: &Value, label: Option<&str>) -> CoreResult<Value> {
    let r = &city["roadmap"];
    let sections = r["sections"]
        .as_array()
        .ok_or_else(|| bad("city.roadmap.sections missing"))?;
    let blocks = city["blocks"]
        .as_array()
        .ok_or_else(|| bad("city.blocks missing"))?;
    let direction = |pts: &[[f64; 2]]| -> f64 {
        let (x0, y0) = (pts[0][0], pts[0][1]);
        let mut run = 0.0_f64;
        for w in pts.windows(2) {
            run += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            if run >= 15.0 {
                return (w[1][1] - y0).atan2(w[1][0] - x0);
            }
        }
        let q = *pts.last().unwrap();
        (q[1] - y0).atan2(q[0] - x0)
    };

    // Equal minima retain the first junction seen in the section stream.
    // Traverse chains in that order as well, including bridge interruptions.
    let mut node_order = Vec::new();
    let mut arms: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut degree: HashMap<String, usize> = HashMap::new();
    let mut inc: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut sec_meta: Vec<(String, String, f64, bool)> = Vec::with_capacity(sections.len());
    for (i, s) in sections.iter().enumerate() {
        let start = s["start"].as_str().ok_or_else(|| bad("section.start"))?.to_owned();
        let end = s["end"].as_str().ok_or_else(|| bad("section.end"))?.to_owned();
        let length_m = s["length_m"].as_f64().unwrap_or(0.0);
        let is_bridge = s["facility"].as_str() == Some("bridge");
        let pts_arr = s["points"].as_array().ok_or_else(|| bad("section.points"))?;
        let mut pts: Vec<[f64; 2]> = Vec::with_capacity(pts_arr.len());
        for p in pts_arr {
            let pa = p.as_array().ok_or_else(|| bad("point"))?;
            pts.push([pa[0].as_f64().unwrap_or(0.0), pa[1].as_f64().unwrap_or(0.0)]);
        }
        if !arms.contains_key(&start) { node_order.push(start.clone()); }
        arms.entry(start.clone()).or_default().push(direction(&pts));
        let rev: Vec<[f64; 2]> = pts.iter().copied().rev().collect();
        if !arms.contains_key(&end) { node_order.push(end.clone()); }
        arms.entry(end.clone()).or_default().push(direction(&rev));
        *degree.entry(start.clone()).or_insert(0) += 1;
        *degree.entry(end.clone()).or_insert(0) += 1;
        inc.entry(start.clone()).or_default().push(i);
        inc.entry(end.clone()).or_default().push(i);
        sec_meta.push((start, end, length_m, is_bridge));
    }

    let (mut smallest, mut under30, mut under20) = (180.0_f64, 0usize, 0usize);
    let mut worst: Option<String> = None;
    for n in &node_order {
        let a = &arms[n];
        if a.len() < 2 {
            continue;
        }
        let mut b: Vec<f64> = a.iter().map(|&x| x.to_degrees().rem_euclid(360.0)).collect();
        b.sort_by(f64::total_cmp);
        let mut g = 360.0_f64;
        for k in 0..b.len() {
            let gap = if k + 1 < b.len() {
                b[k + 1] - b[k]
            } else {
                b[0] + 360.0 - b[b.len() - 1]
            };
            if gap < 30.0 {
                under30 += 1;
            }
            if gap < 20.0 {
                under20 += 1;
            }
            if gap < g {
                g = gap;
            }
        }
        if g < smallest {
            smallest = g;
            worst = Some(n.clone());
        }
    }

    let mut small_count = 0usize;
    let mut smallest_face: Option<f64> = None;
    let mut open_spurs = 0usize;
    for b in blocks {
        let area = b["area_m2"].as_f64().unwrap_or(0.0);
        if area < 520.0 {
            small_count += 1;
            smallest_face = Some(smallest_face.map_or(area, |m| m.min(area)));
        }
        if b["use"].as_str() == Some("open_space") {
            if let Some(ids) = b["boundary"].as_array() {
                let k = ids.len();
                for i in 0..k {
                    let cur = ids[i].as_str().unwrap_or("");
                    if degree.get(cur) == Some(&1)
                        && ids[(i + k - 1) % k].as_str() == ids[(i + 1) % k].as_str()
                    {
                        open_spurs += 1;
                    }
                }
            }
        }
    }

    let mut seen = vec![false; sections.len()];
    let mut longest = 0.0_f64;
    for n in &node_order {
        let ks = &inc[n];
        if ks.len() == 2 {
            continue;
        }
        for &k in ks {
            if seen[k] {
                continue;
            }
            seen[k] = true;
            let (ref s_start, ref s_end, s_len, s_bridge) = sec_meta[k];
            if s_bridge {
                continue;
            }
            let mut run = s_len;
            let mut cur = if s_start == n { s_end.as_str() } else { s_start.as_str() };
            let mut last = k;
            while inc.get(cur).is_some_and(|v| v.len() == 2) {
                let v = &inc[cur];
                let nxt = if v[1] == last { v[0] } else { v[1] };
                if seen[nxt] {
                    break;
                }
                seen[nxt] = true;
                let (ref t_start, ref t_end, t_len, t_bridge) = sec_meta[nxt];
                if t_bridge {
                    run = 0.0;
                    break;
                }
                run += t_len;
                cur = if t_start == cur { t_end.as_str() } else { t_start.as_str() };
                last = nxt;
            }
            if run > longest {
                longest = run;
            }
        }
    }

    let ident = city["identity"].as_str().unwrap_or("");
    let lbl = label.unwrap_or_else(|| &ident[..ident.len().min(16)]);
    let round2 = |x: f64| format!("{x:.2}").parse::<f64>().unwrap();
    let round1 = |x: f64| format!("{x:.1}").parse::<f64>().unwrap();
    Ok(json!({
        "label": lbl,
        "identity": ident,
        "style": r.get("style").cloned().unwrap_or(Value::Null),
        "sections": sections.len(),
        "blocks": blocks.len(),
        "corner_min_deg": round2(smallest),
        "corners_under_30": under30,
        "corners_under_20": under20,
        "worst_node": worst,
        "small_faces": small_count,
        "smallest_face_m2": smallest_face.map(round1),
        "open_spurs": open_spurs,
        "corridor_ground_m": round1(longest),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spurs_are_stripped_across_the_wrap() {
        assert_eq!(strip(&[0, 1, 9, 1, 2, 3]), vec![0, 1, 2, 3]);
        assert_eq!(strip(&[9, 1, 2, 3, 0, 1]), vec![1, 2, 3, 0]);
        assert_eq!(strip(&[1, 2, 3, 0, 1, 9]), vec![1, 2, 3, 0]);
        assert_eq!(strip(&[0, 1, 8, 9, 8, 1, 2]), vec![0, 1, 2]);
    }
    #[test]
    fn hash_variates_are_uniform_and_keyed() {
        let xs: Vec<f64> = (0..4000).map(|k| unit(7, [1, k, 0, 0])).collect();
        let mean = xs.iter().sum::<f64>() / xs.len() as f64;
        assert!(xs.iter().all(|x| (0. ..1.).contains(x)) && (mean - 0.5).abs() < 0.02);
        assert_ne!(unit(7, [1, 2, 3, 4]), unit(8, [1, 2, 3, 4]));
        assert_ne!(unit(7, [1, 2, 3, 4]), unit(7, [1, 2, 4, 3]));
    }
    #[test]
    fn hash_pattern_metrics_are_exact() {
        // Two by two lines at 100 m with 100 m stubs; one stub carries a degree-two point.
        let at = |x: i32, y: i32| format!("{x}:{y}");
        let mut nodes = vec![json!({"id":"mid","xyz":[50., 100., 0.]})];
        let mut sections = vec![];
        let mut link = |a: String, b: String, len: f64| sections.push(json!({"start":a,"end":b,"length_m":len,"hierarchy":"local","facility":"surface"}));
        for x in 0..4 {
            for y in 0..4 {
                if (x == 0 || x == 3) && (y == 0 || y == 3) {
                    continue;
                }
                nodes.push(json!({"id":at(x, y),"xyz":[100. * x as f64, 100. * y as f64, 0.]}));
            }
        }
        for k in 1..3 {
            for s in 0..3 {
                if (k, s) == (1, 0) {
                    link(at(0, 1), "mid".into(), 50.);
                    link("mid".into(), at(1, 1), 50.);
                } else {
                    link(at(s, k), at(s + 1, k), 100.);
                }
                link(at(k, s), at(k, s + 1), 100.);
            }
        }
        let m = metrics(&json!({"roadmap":{"nodes":nodes,"sections":sections},"blocks":[],"unplaced_residents":0})).unwrap();
        let value = |a: &str, b: &str| m[a][b].as_f64().unwrap();
        assert_eq!((m["network"]["sections"].as_u64(), m["network"]["true_nodes"].as_u64(), m["network"]["segments"].as_u64()), (Some(13), Some(12), Some(12)));
        assert_eq!(m["network"]["components"], 1);
        assert!((value("street", "orientation_entropy") - 4f64.ln()).abs() < 1e-12);
        assert!((value("street", "orientation_order") - 1.).abs() < 1e-12);
        assert!((value("street", "four_way_share") - 4. / 12.).abs() < 1e-12);
        assert!((value("street", "dead_end_share") - 8. / 12.).abs() < 1e-12);
        assert!((value("street", "mean_node_degree") - 2.).abs() < 1e-12);
        assert!((value("street", "median_segment_length_m") - 100.).abs() < 1e-12);
        assert!((value("street", "circuity") - 1.).abs() < 1e-12);
    }
    #[test]
    fn every_style_yields_an_accepted_city() {
        for (style, kind) in STYLES.iter().zip(["flat", "lake", "coast", "valley", "river", "flat", "lake", "river"]) {
            let (city, receipt) = generate(style, kind, 8000., 5, 30000, 1.).unwrap_or_else(|e| panic!("{style}/{kind}: {e}"));
            let again = generate(style, kind, 8000., 5, 30000, 1.).unwrap().0;
            assert_eq!(city["identity"], again["identity"], "{style} is not deterministic");
            assert_ne!(city["identity"], generate(style, kind, 8000., 6, 30000, 1.).unwrap().0["identity"]);
            let checks = &receipt["morphology"]["checks"];
            for name in ["single_component", "directed_links_within_10000", "no_unplaced_residents"] {
                assert_eq!(checks[name], true, "{style}/{kind}: {name}");
            }
            assert_eq!(receipt["morphology"]["city"]["residents"], 30000);
            let active = city["blocks"].as_array().unwrap().iter().filter(|b| b["residents"].as_u64().unwrap() + b["jobs"].as_u64().unwrap() > 0).count();
            assert_eq!(city["portals"].as_array().unwrap().len(), active, "{style}/{kind}: doors");
        }
    }
}
