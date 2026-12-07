//! Grown street fabric: the second generator of the morphology study (research identity).
//!
//! The lattice generator of `atlas_morph` reads as a planned town: one global lattice, equal
//! blocks, every street continuing across the city. Mapped towns of about 100,000 residents
//! look different in ways that can be counted (tools/research/street_fabric.py): three-way
//! junctions dominate, block areas are spread over two orders of magnitude, a third of the
//! segments are shorter than 50 m, the orientation changes from one neighbourhood to the next,
//! and dead ends are common. This module therefore grows the network by subdivision:
//!
//! 1. arms from the centre and ring roads make an irregular web of main roads;
//! 2. cells of the web are cut by further main roads until they have district size;
//! 3. every district gets a tissue (old core, narrow grid, square grid, estate, complex,
//!    works, open) and its own frame, and is cut down to blocks by chords that end on
//!    existing streets (a three-way junction unless the end falls on an existing junction);
//! 4. dead-end streets enter the blocks.
//!
//! Every cut is a chord inside one face, laid only where it stays clear of the streets of that
//! face; forks and dead ends are tested against the streets and dead ends of their block, and
//! the snapshot validator refuses any crossing that would remain.
//! No mapped geometry is read: the measured towns only fix the ranges that the result is
//! compared with. Coefficients are engineering priors, not calibrated physical values.
use crate::{
    atlas_morph::{bad, centroid, shoelace},
    core_error::CoreResult,
    v1_area::{crossing, dist, Point},
};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

/// Shortest street laid (m): a 1.25 s engine step needs links longer than 12.5 m. A junction
/// made later at an end of the street is displaced by up to 0.3 m in each coordinate
/// (`split_edge`), so a street can end up to 0.85 m shorter than laid.
pub(crate) const SHORT: f64 = 13.5;
/// A chord end closer than this to an existing junction joins it (m).
pub(crate) const SNAP: f64 = 16.;
/// Smallest distance between a new street and a junction it does not use (m).
pub(crate) const NEAR: f64 = 9.;
/// Smallest distance between the tip of a dead end and the streets of its block (m).
pub(crate) const TIP: f64 = 13.;
/// Smallest angle between a new street and the street it meets.
pub(crate) const ANGLE: f64 = 30. * PI / 180.;
/// Street class of the frame of the domain: not a street.
pub(crate) const FRAME: u8 = 9;

pub(crate) struct Rng(u64);
impl Rng {
    pub(crate) fn new(seed: u64, salt: u64) -> Self {
        Rng(seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub(crate) fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / 9007199254740992.
    }
    pub(crate) fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    /// Standard normal variate (sum of twelve uniforms: no transcendental call, bounded at 6).
    pub(crate) fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.unit()).sum::<f64>() - 6.
    }
    pub(crate) fn lognormal(&mut self, sigma: f64) -> f64 {
        (sigma * self.normal()).exp()
    }
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
pub(crate) fn add(a: Point, b: Point, t: f64) -> Point {
    [a[0] + t * b[0], a[1] + t * b[1]]
}
pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub(crate) fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub(crate) fn dir(angle: f64) -> Point {
    [angle.cos(), angle.sin()]
}
pub(crate) fn unit_of(v: Point) -> Point {
    let n = v[0].hypot(v[1]);
    [v[0] / n, v[1] / n]
}
pub(crate) fn point_segment(p: Point, a: Point, b: Point) -> f64 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0., 1.);
    dist(p, add(a, ab, t))
}
pub(crate) fn segment_segment(a: Point, b: Point, c: Point, d: Point) -> f64 {
    if crossing(a, b, c, d).is_some() {
        return 0.;
    }
    point_segment(a, c, d).min(point_segment(b, c, d)).min(point_segment(c, a, b)).min(point_segment(d, a, b))
}
pub(crate) fn inside(ps: &[Point], p: Point) -> bool {
    let mut odd = false;
    for k in 0..ps.len() {
        let (a, b) = (ps[k], ps[(k + 1) % ps.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
            odd = !odd;
        }
    }
    odd
}
/// Angle between two directions as lines (0 to pi/2).
pub(crate) fn line_angle(u: Point, v: Point) -> f64 {
    let (u, v) = (unit_of(u), unit_of(v));
    cross(u, v).abs().atan2(dot(u, v).abs())
}

/// One end of a new street: an existing junction, or a point on the edge (a, b) of the face.
#[derive(Clone, Copy)]
pub(crate) enum End {
    Node(u32),
    Edge(u32, u32, Point),
}

#[derive(Clone)]
pub(crate) struct Cell {
    /// Counter-clockwise ring of node indices.
    pub ring: Vec<u32>,
    pub alive: bool,
    /// Index of the district, or `u32::MAX` while the cell is cut by main roads.
    pub district: u32,
    /// Direction of the first axis of the cell's frame (rad).
    pub frame: f64,
    /// Size factor of this cell's blocks relative to the tissue module.
    pub factor: f64,
}

pub(crate) struct Mesh {
    pub xy: Vec<Point>,
    pub cells: Vec<Cell>,
    /// Cell on the left of every directed ring edge.
    pub(crate) left: HashMap<(u32, u32), u32>,
    /// Class of every undirected edge (smaller index first).
    pub class: BTreeMap<(u32, u32), u8>,
    /// Dead-end streets: (junction, tip).
    pub spurs: Vec<(u32, u32)>,
    /// Neighbours of every node over the classed edges (dead ends are not in it).
    pub(crate) adj: Vec<Vec<u32>>,
    /// Probability that a new junction on an existing street pulls that street into a fork.
    pub(crate) kink: f64,
    seed: u64,
    /// A fork also keeps `ANGLE` at the far ends of the two halves it moves, between each moved
    /// half and the other streets there (or loses no angle where one was smaller already), and
    /// keeps the cells that hold the junction at `MIN_BLOCK` or more (likewise).
    /// Off for this generator; the fabric generator (atlas_fabric) sets it.
    pub(crate) fork_guard: bool,
    /// Through deflections (degrees, a quantile function) that forks draw from: the junction
    /// moves along the new street until the crossed street turns by the drawn angle. Empty for
    /// this generator, whose forks move by a share of the shorter half.
    pub(crate) fork_deflection: Vec<f64>,
}

impl Mesh {
    pub(crate) fn new(l: f64, inset: f64, seed: u64) -> Self {
        let xy = vec![[inset, inset], [l - inset, inset], [l - inset, l - inset], [inset, l - inset]];
        let mut m = Mesh { xy, cells: vec![], left: HashMap::new(), class: BTreeMap::new(), spurs: vec![], adj: vec![], kink: 0., seed, fork_guard: false, fork_deflection: vec![] };
        m.cells.push(Cell { ring: vec![0, 1, 2, 3], alive: true, district: u32::MAX, frame: 0., factor: 1. });
        for k in 0..4u32 {
            m.left.insert((k, (k + 1) % 4), 0);
            m.class.insert((k.min((k + 1) % 4), k.max((k + 1) % 4)), FRAME);
            m.link(k, (k + 1) % 4);
        }
        m
    }
    pub(crate) fn link(&mut self, a: u32, b: u32) {
        if self.adj.len() < self.xy.len() {
            self.adj.resize(self.xy.len(), vec![]);
        }
        self.adj[a as usize].push(b);
        self.adj[b as usize].push(a);
    }
    /// Streets that end on the ring of cell `c` from outside: ring position of the junction,
    /// direction of the street continued into the cell, class of the street.
    pub(crate) fn stems(&self, c: usize) -> Vec<(usize, Point, u8)> {
        let ring = &self.cells[c].ring;
        let n = ring.len();
        let mut out = vec![];
        for i in 0..n {
            let k = ring[i];
            let (prev, next) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
            let Some(all) = self.adj.get(k as usize) else { continue };
            let mut others = all.iter().copied().filter(|&m| m != prev && m != next);
            let (Some(s), None) = (others.next(), others.next()) else { continue };
            let class = self.class[&Self::key(k, s)];
            if class != FRAME {
                out.push((i, unit_of(sub(self.xy[k as usize], self.xy[s as usize])), class));
            }
        }
        out
    }
    pub(crate) fn pts(&self, c: usize) -> Vec<Point> {
        self.cells[c].ring.iter().map(|&n| self.xy[n as usize]).collect()
    }
    pub(crate) fn area(&self, c: usize) -> f64 {
        shoelace(&self.pts(c))
    }
    pub(crate) fn centre(&self, c: usize) -> Point {
        let ps = self.pts(c);
        let a = shoelace(&ps);
        centroid(&ps, a)
    }
    pub(crate) fn key(a: u32, b: u32) -> (u32, u32) {
        (a.min(b), a.max(b))
    }
    /// New node on the edge (a, b), displaced by at most 0.3 m so that no three consecutive
    /// boundary nodes are exactly collinear and equally spaced (the door search needs that).
    pub(crate) fn split_edge(&mut self, a: u32, b: u32, p: Point) -> u32 {
        let m = self.xy.len() as u32;
        let h = |salt: i64| crate::atlas_morph::unit(self.seed, [91, salt, (p[0] * 16.) as i64, (p[1] * 16.) as i64]) - 0.5;
        self.xy.push([p[0] + 0.6 * h(1), p[1] + 0.6 * h(2)]);
        let class = self.class.remove(&Self::key(a, b)).expect("edge to split");
        self.class.insert(Self::key(a, m), class);
        self.class.insert(Self::key(m, b), class);
        self.adj[a as usize].retain(|&x| x != b);
        self.adj[b as usize].retain(|&x| x != a);
        self.link(a, m);
        self.link(m, b);
        for (u, v) in [(a, b), (b, a)] {
            if let Some(c) = self.left.remove(&(u, v)) {
                let ring = &mut self.cells[c as usize].ring;
                let i = (0..ring.len()).find(|&i| ring[i] == u && ring[(i + 1) % ring.len()] == v).expect("ring edge");
                ring.insert(i + 1, m);
                self.left.insert((u, m), c);
                self.left.insert((m, v), c);
            }
        }
        m
    }
    pub(crate) fn end_point(&self, e: End) -> Point {
        match e {
            End::Node(n) => self.xy[n as usize],
            End::Edge(_, _, p) => p,
        }
    }
    /// Whether the street from -> via -> to may be cut into cell `c`.
    pub(crate) fn admissible(&self, c: usize, from: End, via: &[Point], to: End, min_area: f64) -> bool {
        let ring = &self.cells[c].ring;
        let ps = self.pts(c);
        let n = ring.len();
        let mut line = vec![self.end_point(from)];
        line.extend_from_slice(via);
        line.push(self.end_point(to));
        if line.windows(2).any(|w| dist(w[0], w[1]) < SHORT) {
            return false;
        }
        match (from, to) {
            (End::Node(a), End::Node(b)) => {
                if a == b || self.class.contains_key(&Self::key(a, b)) && via.is_empty() {
                    return false;
                }
            }
            (End::Edge(a, b, _), End::Edge(x, y, _)) if Self::key(a, b) == Self::key(x, y) && via.len() < 2 => return false,
            (End::Node(k), End::Edge(a, b, _)) | (End::Edge(a, b, _), End::Node(k)) if via.is_empty() && (k == a || k == b) => return false,
            _ => {}
        }
        // angles at the two ends against the boundary there
        for (e, toward) in [(from, line[1]), (to, line[line.len() - 2])] {
            let p = self.end_point(e);
            let street = sub(toward, p);
            let sides: Vec<Point> = match e {
                End::Edge(a, b, _) => vec![sub(self.xy[b as usize], self.xy[a as usize])],
                End::Node(k) => {
                    let Some(i) = ring.iter().position(|&x| x == k) else { return false };
                    vec![sub(ps[(i + 1) % n], ps[i]), sub(ps[(i + n - 1) % n], ps[i])]
                }
            };
            if sides.iter().any(|&s| line_angle(street, s) < ANGLE) {
                return false;
            }
        }
        // every piece stays inside the face and clear of junctions it does not use
        let used: Vec<u32> = [from, to].iter().filter_map(|e| if let End::Node(k) = e { Some(*k) } else { None }).collect();
        let last = line.len() - 2;
        for (k, w) in line.windows(2).enumerate() {
            let d = unit_of(sub(w[1], w[0]));
            let a = if k == 0 { add(w[0], d, 0.75) } else { w[0] };
            let b = if k == last { add(w[1], d, -0.75) } else { w[1] };
            if !inside(&ps, [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]) || !inside(&ps, a) || !inside(&ps, b) {
                return false;
            }
            for i in 0..n {
                if crossing(a, b, ps[i], ps[(i + 1) % n]).is_some() {
                    return false;
                }
                if !used.contains(&ring[i]) && point_segment(ps[i], w[0], w[1]) < NEAR {
                    return false;
                }
            }
            for j in k + 2..line.len() - 1 {
                if crossing(w[0], w[1], line[j], line[j + 1]).is_some() {
                    return false;
                }
            }
        }
        for &v in via {
            if (0..n).any(|i| point_segment(v, ps[i], ps[(i + 1) % n]) < 1.6 * NEAR) {
                return false;
            }
        }
        // the two faces: area and mean width
        let Some((q, i, j)) = self.tentative(c, from, to) else { return false };
        let m = q.len();
        for (lo, hi, reversed) in [(i, j, true), (j, i, false)] {
            let mut face = vec![q[lo]];
            let mut k = lo;
            while k != hi {
                k = (k + 1) % m;
                face.push(q[k]);
            }
            if reversed {
                face.extend(via.iter().rev());
            } else {
                face.extend(via.iter());
            }
            let per: f64 = face.iter().zip(face.iter().cycle().skip(1)).map(|(a, b)| dist(*a, *b)).sum();
            let area = shoelace(&face);
            if area < min_area || 2. * area / per < 7. {
                return false;
            }
        }
        true
    }
    /// Ring of cell `c` as points with the two ends in place, and the positions of the ends.
    pub(crate) fn tentative(&self, c: usize, from: End, to: End) -> Option<(Vec<Point>, usize, usize)> {
        let ring = &self.cells[c].ring;
        let n = ring.len();
        let mut q: Vec<(Point, u8)> = Vec::with_capacity(n + 2);
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let mut mark = 0u8;
            for (e, bit) in [(from, 1u8), (to, 2u8)] {
                if matches!(e, End::Node(k) if k == a) {
                    mark |= bit;
                }
            }
            q.push((self.xy[a as usize], mark));
            // ends on this edge, in the order they lie along it
            let mut on: Vec<(f64, Point, u8)> = vec![];
            for (e, bit) in [(from, 1u8), (to, 2u8)] {
                if let End::Edge(x, y, p) = e {
                    if Self::key(x, y) == Self::key(a, b) {
                        on.push((dist(self.xy[a as usize], p), p, bit));
                    }
                }
            }
            on.sort_by(|u, v| u.0.total_cmp(&v.0));
            q.extend(on.into_iter().map(|(_, p, bit)| (p, bit)));
        }
        let i = q.iter().position(|x| x.1 & 1 != 0)?;
        let j = q.iter().position(|x| x.1 & 2 != 0)?;
        if i == j {
            return None;
        }
        Some((q.into_iter().map(|x| x.0).collect(), i, j))
    }
    /// Cut the street from -> via -> to into cell `c`. Returns the two new cells and the chain
    /// of node indices from `from` to `to`. The caller has checked `admissible`.
    pub(crate) fn commit(&mut self, c: usize, from: End, via: &[Point], to: End, class: u8) -> (usize, usize, Vec<u32>) {
        let mut ends = [0u32; 2];
        let mut fresh = [false; 2];
        let mut first: Option<(u32, u32, u32)> = None;
        for (k, e) in [from, to].into_iter().enumerate() {
            ends[k] = match e {
                End::Node(n) => n,
                End::Edge(a, b, p) => {
                    fresh[k] = true;
                    // both ends on one edge: the second falls on one of the halves the first made
                    let (x, y) = match first {
                        Some((fa, fb, m)) if Self::key(fa, fb) == Self::key(a, b) => {
                            if dist(self.xy[a as usize], p) < dist(self.xy[a as usize], self.xy[m as usize]) {
                                (a, m)
                            } else {
                                (m, b)
                            }
                        }
                        _ => (a, b),
                    };
                    let m = self.split_edge(x, y, p);
                    first.get_or_insert((a, b, m));
                    m
                }
            };
        }
        for k in 0..2 {
            if fresh[k] {
                let toward = if k == 0 { via.first().copied().unwrap_or(self.xy[ends[1] as usize]) } else { via.last().copied().unwrap_or(self.xy[ends[0] as usize]) };
                self.fork(c, ends[k], toward, self.kink, &[]);
            }
        }
        let mut chain = vec![ends[0]];
        for &p in via {
            chain.push(self.xy.len() as u32);
            self.xy.push(p);
        }
        chain.push(ends[1]);
        for w in chain.windows(2) {
            self.class.insert(Self::key(w[0], w[1]), class);
            self.link(w[0], w[1]);
        }
        let old = self.cells[c].clone();
        let n = old.ring.len();
        let i = old.ring.iter().position(|&x| x == ends[0]).expect("from on ring");
        let j = old.ring.iter().position(|&x| x == ends[1]).expect("to on ring");
        let walk = |lo: usize, hi: usize| -> Vec<u32> {
            let mut out = vec![old.ring[lo]];
            let mut k = lo;
            while k != hi {
                k = (k + 1) % n;
                out.push(old.ring[k]);
            }
            out
        };
        let mut first = walk(i, j);
        first.extend(chain[1..chain.len() - 1].iter().rev());
        let mut second = walk(j, i);
        second.extend(chain[1..chain.len() - 1].iter());
        self.cells[c].alive = false;
        let mut made = [0usize; 2];
        for (k, ring) in [first, second].into_iter().enumerate() {
            let id = self.cells.len();
            for t in 0..ring.len() {
                self.left.insert((ring[t], ring[(t + 1) % ring.len()]), id as u32);
            }
            self.cells.push(Cell { ring, alive: true, district: old.district, frame: old.frame, factor: old.factor });
            made[k] = id;
        }
        (made[0], made[1], chain)
    }
    /// A fork: the street through the new junction `m` (just made on an edge of cell `c`) bends
    /// toward the street that leaves it for `toward`. The junction moves along the new street
    /// by a part of the shorter half of the crossed street, and only where everything else on
    /// the ring stays clear, both halves stay at least `SHORT` long and the dead ends of the
    /// cell keep their clearance (`dead_ends_clear`): those already laid, and the one about to be
    /// laid from `m` through the points `planned` (empty when the new street is not a dead end).
    pub(crate) fn fork(&mut self, c: usize, m: u32, toward: Point, probability: f64, planned: &[Point]) {
        let p = self.xy[m as usize];
        let h = |salt: i64| crate::atlas_morph::unit(self.seed, [salt, (p[0] * 16.) as i64, (p[1] * 16.) as i64, 0]);
        let nb = self.adj[m as usize].clone();
        if probability <= 0. || h(93) >= probability || nb.len() != 2 || nb.iter().any(|&q| self.class[&Self::key(m, q)] == FRAME) {
            return;
        }
        let short = nb.iter().map(|&q| dist(p, self.xy[q as usize])).fold(f64::INFINITY, f64::min);
        let delta = if self.fork_deflection.is_empty() {
            ((0.08 + 0.14 * h(94)) * short.min(55.)).min(dist(p, toward) - SHORT - 2.)
        } else {
            // a move by d along the new street turns the crossed street by atan(d/s1) + atan(d/s2)
            let theta = crate::atlas_fabric::draw(&self.fork_deflection, h(94), false).to_radians();
            let (s1, s2) = (dist(p, self.xy[nb[0] as usize]), dist(p, self.xy[nb[1] as usize]));
            let (mut lo, mut hi) = (0., short);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if (mid / s1).atan() + (mid / s2).atan() < theta {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (0.5 * (lo + hi)).min(dist(p, toward) - SHORT - 2.)
        };
        if delta < 1.5 {
            return;
        }
        let q = add(p, unit_of(sub(toward, p)), delta);
        let (a, b) = (self.xy[nb[0] as usize], self.xy[nb[1] as usize]);
        let ps = self.pts(c);
        let clear = inside(&ps, q)
            && dist(a, q) >= SHORT
            && dist(q, b) >= SHORT
            && self.cells[c].ring.iter().all(|&r| {
                r == m || r == nb[0] || r == nb[1] || {
                    let x = self.xy[r as usize];
                    point_segment(x, a, q) >= NEAR + 1. && point_segment(x, q, b) >= NEAR + 1.
                }
            })
            && line_angle(sub(a, q), sub(toward, q)) >= ANGLE
            && line_angle(sub(b, q), sub(toward, q)) >= ANGLE
            && self.dead_ends_clear(&ps, [nb[0], nb[1]], p, q, planned)
            && (!self.fork_guard || self.far_ends_clear(m, [nb[0], nb[1]], p, q));
        if !clear {
            return;
        }
        // both cells that hold the junction stay simple polygons with the junction moved
        let mut cells: Vec<u32> = [(m, nb[0]), (nb[0], m), (m, nb[1]), (nb[1], m)].iter().filter_map(|k| self.left.get(k).copied()).collect();
        cells.sort_unstable();
        cells.dedup();
        // with the guard, no cell that holds the junction falls below MIN_BLOCK (or loses area
        // where it was smaller already)
        if cells.into_iter().all(|x| self.simple_with(x as usize, m, q) && (!self.fork_guard || self.area_with(x as usize, m, q) >= MIN_BLOCK.min(self.area(x as usize).abs()))) {
            self.xy[m as usize] = q;
        }
    }
    /// Area of cell `c` with node `m` moved to `q`.
    pub(crate) fn area_with(&self, c: usize, m: u32, q: Point) -> f64 {
        let ps: Vec<Point> = self.cells[c].ring.iter().map(|&n| if n == m { q } else { self.xy[n as usize] }).collect();
        shoelace(&ps).abs()
    }
    /// Whether the dead ends of the cell with ring `ps` keep the clearance they were laid with
    /// when the junction between the streets that end at `ends` moves from `p` to `q`: every
    /// piece stays `NEAR` from the two halves of the crossed street (a piece that starts at the
    /// far end of a half keeps `ANGLE` from it there instead), and every tip stays `TIP` from
    /// them. A rule that a dead end missed already before the move may not be missed by more.
    /// The dead end about to be laid from the junction through `planned` meets the halves at
    /// the junction with its first piece (the caller tests the angles there); its later pieces
    /// and its tip are held to the same rules. The dead ends of the neighbouring cell need no
    /// test: the halves move away from them.
    pub(crate) fn dead_ends_clear(&self, ps: &[Point], ends: [u32; 2], p: Point, q: Point, planned: &[Point]) -> bool {
        let (a, b) = (self.xy[ends[0] as usize], self.xy[ends[1] as usize]);
        let lo = [a[0].min(b[0]).min(q[0]) - TIP, a[1].min(b[1]).min(q[1]) - TIP];
        let hi = [a[0].max(b[0]).max(q[0]) + TIP, a[1].max(b[1]).max(q[1]) + TIP];
        let kept = |now: f64, then: f64, bound: f64| now >= bound.min(then);
        let own = planned.windows(2).all(|w| [a, b].iter().all(|&h| kept(segment_segment(w[0], w[1], h, q), segment_segment(w[0], w[1], h, p), NEAR)))
            && planned.last().is_none_or(|&t| [a, b].iter().all(|&h| kept(point_segment(t, h, q), point_segment(t, h, p), TIP)));
        own && self.spurs.iter().all(|&(u, v)| {
            let (x, y) = (self.xy[u as usize], self.xy[v as usize]);
            if x[0].max(y[0]) < lo[0] || x[0].min(y[0]) > hi[0] || x[1].max(y[1]) < lo[1] || x[1].min(y[1]) > hi[1] {
                return true;
            }
            let touches = ends.contains(&u) || ends.contains(&v);
            if !touches && ends.iter().all(|&r| segment_segment(x, y, self.xy[r as usize], q) >= TIP) {
                return true;
            }
            if !inside(ps, [(x[0] + y[0]) / 2., (x[1] + y[1]) / 2.]) {
                return true;
            }
            let tip = !self.spurs.iter().any(|&(s, _)| s == v);
            ends.iter().all(|&r| {
                let h = self.xy[r as usize];
                let piece = if r == u || r == v {
                    let o = if r == u { y } else { x };
                    kept(line_angle(sub(o, h), sub(q, h)), line_angle(sub(o, h), sub(p, h)), ANGLE)
                } else {
                    kept(segment_segment(x, y, h, q), segment_segment(x, y, h, p), NEAR)
                };
                piece && (!tip || kept(point_segment(y, h, q), point_segment(y, h, p), TIP))
            })
        })
    }
    /// Whether, when junction `m` moves from `p` to `q`, each moved half keeps `ANGLE` at its far
    /// end `r` to every other street there (classed streets and dead ends), or loses no angle
    /// where it was smaller before the move.
    pub(crate) fn far_ends_clear(&self, m: u32, ends: [u32; 2], p: Point, q: Point) -> bool {
        ends.iter().all(|&r| {
            let h = self.xy[r as usize];
            let others = self.adj[r as usize].iter().copied().filter(|&s| s != m).chain(self.spurs.iter().filter(|x| x.0 == r).map(|x| x.1)).chain(self.spurs.iter().filter(|x| x.1 == r).map(|x| x.0));
            others.into_iter().all(|s| {
                let o = sub(self.xy[s as usize], h);
                let (now, then) = (line_angle(sub(q, h), o), line_angle(sub(p, h), o));
                now >= ANGLE.min(then)
            })
        })
    }
    /// Whether the ring of cell `c` stays simple, with every vertex at least 1 m from the
    /// edges it is not on, when node `m` moves to `q`.
    pub(crate) fn simple_with(&self, c: usize, m: u32, q: Point) -> bool {
        let ring = &self.cells[c].ring;
        let ps: Vec<Point> = ring.iter().map(|&k| if k == m { q } else { self.xy[k as usize] }).collect();
        let n = ps.len();
        for i in 0..n {
            let (a, b) = (ps[i], ps[(i + 1) % n]);
            for j in i + 1..n {
                if j == i + 1 || (j + 1) % n == i {
                    continue;
                }
                if crossing(a, b, ps[j], ps[(j + 1) % n]).is_some() {
                    return false;
                }
            }
            for (k, &p) in ps.iter().enumerate() {
                if k != i && k != (i + 1) % n && point_segment(p, a, b) < 1. {
                    return false;
                }
            }
        }
        true
    }
    /// Try the street; `None` leaves the mesh untouched.
    pub(crate) fn carve(&mut self, c: usize, from: End, via: &[Point], to: End, class: u8, min_area: f64) -> Option<(usize, usize, Vec<u32>)> {
        if self.admissible(c, from, via, to, min_area) {
            Some(self.commit(c, from, via, to, class))
        } else {
            None
        }
    }
}

/// Smallest face a street may leave (m2).
pub(crate) const MIN_BLOCK: f64 = 520.;
pub(crate) const MIN_DISTRICT: f64 = 12_000.;

/// Rule of one tissue: the fabric of a neighbourhood.
#[derive(Clone, Copy)]
pub(crate) struct Tissue {
    /// Block size across and along the district frame (m), before the grain factor.
    pub mu: f64,
    pub mv: f64,
    /// Lognormal spread of the block size from cell to cell.
    pub spread: f64,
    /// 0: cuts on the lattice of the district; 1: free cut positions.
    pub free: f64,
    /// Standard deviation of a cut's direction about the frame, and frame drift per cut (rad).
    pub skew: f64,
    pub drift: f64,
    /// Probability of a bend in a block street and its largest offset relative to the length.
    pub bend_p: f64,
    pub bend: f64,
    /// Dead-end streets per hectare of block.
    pub stubs: f64,
    /// Probability that a cell within twice the block size is left uncut.
    pub coarse: f64,
    /// A street end closer than this to a junction joins it (m): larger values make more
    /// four-way junctions and longer continuous streets.
    pub snap: f64,
    /// Loop streets (both ends on one side of the block) per hectare of block.
    pub loops: f64,
    /// Probability that a block street forks the street it ends on.
    pub kink: f64,
    /// Probability that a street ending on a block from the far side is taken up: by a block
    /// street that continues it, or by a dead end that runs on past the junction.
    pub onward: f64,
}
pub(crate) const OLD: usize = 0;
pub(crate) const FINE: usize = 1;
pub(crate) const SQUARE: usize = 2;
pub(crate) const ESTATE: usize = 3;
pub(crate) const COMPLEX: usize = 4;
pub(crate) const WORKS: usize = 5;
pub(crate) const OPEN: usize = 6;
pub(crate) const TISSUE_NAMES: [&str; 7] = ["old", "fine", "square", "estate", "complex", "works", "open"];

pub(crate) struct District {
    pub tissue: usize,
    pub ring: Vec<Point>,
    pub centre: Point,
    /// Multiplier of the footprint metric (some sectors develop later than others).
    pub delay: f64,
}

pub(crate) fn rotate(v: Point, angle: f64) -> Point {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
/// Dominant edge direction of a polygon modulo a quarter turn (four-fold mean of its sides).
pub(crate) fn frame_of(ps: &[Point]) -> f64 {
    let (mut re, mut im) = (0., 0.);
    for k in 0..ps.len() {
        let e = sub(ps[(k + 1) % ps.len()], ps[k]);
        let (len, theta) = (e[0].hypot(e[1]), e[1].atan2(e[0]));
        re += len * (4. * theta).cos();
        im += len * (4. * theta).sin();
    }
    im.atan2(re) / 4.
}
/// Extents of a polygon along the axes of a frame through `origin`: (u0, u1, v0, v1).
pub(crate) fn extents(ps: &[Point], origin: Point, alpha: f64) -> [f64; 4] {
    let (e1, e2) = (dir(alpha), dir(alpha + PI / 2.));
    let mut x = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for &p in ps {
        let (u, v) = (dot(sub(p, origin), e1), dot(sub(p, origin), e2));
        x = [x[0].min(u), x[1].max(u), x[2].min(v), x[3].max(v)];
    }
    x
}
/// Distance along the ray (o, d) to the segment (a, b), if it is hit.
pub(crate) fn ray_hit(o: Point, d: Point, a: Point, b: Point) -> Option<f64> {
    let e = sub(b, a);
    let den = cross(d, e);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = cross(sub(a, o), e) / den;
    let s = cross(sub(a, o), d) / den;
    (t > 1e-9 && (0. ..=1.).contains(&s)).then_some(t)
}

impl Mesh {
    /// End of a street that reaches ring edge `i` of cell `c` at point `p`.
    pub(crate) fn end_on(&self, c: usize, i: usize, p: Point, snap: f64) -> End {
        let ring = &self.cells[c].ring;
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let (da, db) = (dist(p, self.xy[a as usize]), dist(p, self.xy[b as usize]));
        if da < snap && da <= db {
            End::Node(a)
        } else if db < snap {
            End::Node(b)
        } else {
            End::Edge(a, b, p)
        }
    }
    /// Cut cell `c` by the line through `o` with direction `u`; `pieces` > 1 bends the street.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn slice(&mut self, c: usize, o: Point, u: Point, class: u8, offset: f64, pieces: usize, min_area: f64, snap: f64, rng: &mut Rng) -> Option<(usize, usize, Vec<u32>)> {
        let ps = self.pts(c);
        let n = ps.len();
        let mut hits: Vec<(f64, usize, Point)> = vec![];
        for i in 0..n {
            let (a, b) = (ps[i], ps[(i + 1) % n]);
            let (da, db) = (cross(u, sub(a, o)), cross(u, sub(b, o)));
            if (da < 0.) != (db < 0.) {
                let p = add(a, sub(b, a), da / (da - db));
                hits.push((dot(u, sub(p, o)), i, p));
            }
        }
        hits.sort_by(|x, y| x.0.total_cmp(&y.0));
        if hits.len() < 2 || hits.len() % 2 != 0 {
            return None;
        }
        let pair = hits
            .chunks(2)
            .find(|w| w[0].0 <= 0. && w[1].0 >= 0.)
            .or_else(|| hits.chunks(2).max_by(|a, b| (a[1].0 - a[0].0).total_cmp(&(b[1].0 - b[0].0))))?;
        let (mut from, mut to) = (self.end_on(c, pair[0].1, pair[0].2, snap), self.end_on(c, pair[1].1, pair[1].2, snap));
        // a street that joins junctions at both ends may not be laid as it stands; fall back to the plain ends
        if snap > SNAP && !self.admissible(c, from, &[], to, min_area) {
            (from, to) = (self.end_on(c, pair[0].1, pair[0].2, SNAP), self.end_on(c, pair[1].1, pair[1].2, SNAP));
        }
        let (pa, pb) = (self.end_point(from), self.end_point(to));
        let length = dist(pa, pb);
        if offset > 0. && pieces >= 2 && length >= pieces as f64 * (SHORT + 5.) {
            let normal = [-(pb[1] - pa[1]) / length, (pb[0] - pa[0]) / length];
            let (phase, waves) = (rng.range(0., 2. * PI), (length / 1500.).max(0.5));
            let sign = if rng.unit() < 0.5 { -1. } else { 1. };
            let via: Vec<Point> = (1..pieces)
                .map(|k| {
                    let s = k as f64 / pieces as f64;
                    let shape = if pieces <= 3 { sign } else { (2. * PI * waves * s + phase).sin() };
                    add(add(pa, sub(pb, pa), s), normal, offset * (PI * s).sin() * shape)
                })
                .collect();
            if let Some(x) = self.carve(c, from, &via, to, class, min_area) {
                return Some(x);
            }
        }
        self.carve(c, from, &[], to, class, min_area)
    }
    /// Cut one district down to blocks. Finished cells are pushed to `done`, and those left
    /// large on purpose also to `large`. `scale` is the size
    /// factor of the district: its lattice has the spacing of the tissue times grain times scale,
    /// and the factor of a cell only moves the size at which that cell stops being cut.
    #[allow(clippy::too_many_arguments)]
    fn refine(&mut self, start: usize, t: &Tissue, grain: f64, origin: Point, phase: [f64; 2], scale: f64, rng: &mut Rng, done: &mut Vec<usize>, large: &mut Vec<usize>) -> usize {
        let (mu, mv) = (t.mu * grain * scale, t.mv * grain * scale);
        let mut continued = 0;
        self.kink = t.kink;
        let mut stack = vec![start];
        while let Some(c) = stack.pop() {
            let ps = self.pts(c);
            let alpha = self.cells[c].frame;
            let (e1, e2) = (dir(alpha), dir(alpha + PI / 2.));
            let x = extents(&ps, origin, alpha);
            let f = self.cells[c].factor;
            let (su, sv) = (x[1] - x[0], x[3] - x[2]);
            let (ru, rv) = (su / (mu * f), sv / (mv * f));
            // a block more than 4.2 times longer than wide is cut across even at block size
            let slender = [su > 4.2 * sv && su > 4. * SHORT, sv > 4.2 * su && sv > 4. * SHORT];
            let small = ru <= 1.6 && rv <= 1.6;
            // some cells stay large: a school, a works, a park, a field; never so large that the
            // cell could not be a developable block (half the largest block the city accepts)
            let roll = rng.unit();
            let coarse = (ru <= 2.4 && rv <= 2.4 && roll < t.coarse || ru <= 4. && rv <= 4. && roll < t.coarse / 4.) && shoelace(&ps) <= 0.5 * crate::atlas_morph::AMAX;
            if !slender[0] && !slender[1] && (small || coarse) {
                done.push(c);
                if !small {
                    large.push(c);
                }
                continue;
            }
            let mut cut = None;
            let stems = self.stems(c);
            for axis in if (ru >= rv || slender[0]) && !slender[1] { [0, 1] } else { [1, 0] } {
                let (lo, hi, m, ratio, ph, along, across, olo, ohi) =
                    if axis == 0 { (x[0], x[1], mu, ru, phase[0], e2, e1, x[2], x[3]) } else { (x[2], x[3], mv, rv, phase[1], e1, e2, x[0], x[1]) };
                if ratio <= 1.6 && !slender[axis] {
                    continue;
                }
                let mid = (lo + hi) / 2.;
                let lattice = ((mid - ph) / m).round() * m + ph;
                let regular = if (lattice - mid).abs() <= 0.25 * (hi - lo) { lattice } else { mid };
                let loose = mid + (hi - lo) * rng.range(-0.17, 0.17);
                let pos = regular * (1. - t.free) + loose * t.free;
                let u = rotate(along, rng.normal() * t.skew);
                let o = add(add(origin, across, pos), along, (olo + ohi) / 2.);
                // a street that ends on this cell from the far side of its boundary is continued
                // when it lies near the intended cut and runs in its direction
                let through = stems
                    .iter()
                    .filter(|&&(i, d, _)| {
                        let q = dot(sub(ps[i], origin), across);
                        line_angle(d, along) < 0.35 && (q - pos).abs() <= 0.36 * m && q > lo + 0.2 * (hi - lo) && q < hi - 0.2 * (hi - lo) && inside(&ps, add(ps[i], d, 2.5))
                    })
                    .min_by(|a, b| (dot(sub(ps[a.0], origin), across) - pos).abs().total_cmp(&(dot(sub(ps[b.0], origin), across) - pos).abs()));
                let bent = rng.unit() < t.bend_p;
                let offset = if bent { t.bend * (ohi - olo) * rng.range(0.45, 1.) } else { 0. };
                let pieces = if ohi - olo > 110. { 3 } else { 2 };
                if let Some(&(i, d, _)) = through.filter(|_| rng.unit() < t.onward) {
                    if let Some((a, b, _)) = self.slice(c, ps[i], d, 0, offset, pieces, MIN_BLOCK, t.snap, rng) {
                        cut = Some([a, b]);
                        continued += 1;
                        break;
                    }
                }
                if let Some((a, b, _)) = self.slice(c, o, u, 0, offset, pieces, MIN_BLOCK, t.snap, rng) {
                    cut = Some([a, b]);
                    break;
                }
            }
            match cut {
                Some(made) => {
                    for k in made {
                        self.cells[k].factor = rng.lognormal(t.spread);
                        self.cells[k].frame = alpha + rng.normal() * t.drift;
                        stack.push(k);
                    }
                }
                None => done.push(c),
            }
        }
        self.kink = 0.;
        continued
    }
    /// Dead-end streets and loop streets into finished blocks. Both grow with the block: `per_ha`
    /// dead ends and `loops_per_ha` loops per hectare. A dead end starts where a street from
    /// the far side ends on the block (that street then runs on into the block), on an earlier
    /// dead end of the block, or anywhere on its edge; two in five have an elbow. Returns the
    /// dead ends, the loops, and the dead ends that continue a street.
    fn stubs(&mut self, cells: &[usize], per_ha: f64, loops_per_ha: f64, kink: f64, onward: f64, rng: &mut Rng) -> (usize, usize, usize) {
        let (mut made, mut looped, mut beyond) = (0, 0, 0);
        let count = |x: f64, rng: &mut Rng| x.floor() as usize + (rng.unit() < x.fract()) as usize;
        for &start in cells {
            let mut c = start;
            let hectares = self.area(c) / 1e4;
            for _ in 0..count(loops_per_ha * hectares, rng) {
                let ring = self.cells[c].ring.clone();
                let ps = self.pts(c);
                let n = ring.len();
                let width = rng.range(46., 88.);
                let cand: Vec<usize> = (0..n)
                    .filter(|&i| dist(ps[i], ps[(i + 1) % n]) >= width + 2. * SNAP + 8. && self.class[&Self::key(ring[i], ring[(i + 1) % n])] != FRAME)
                    .collect();
                if cand.is_empty() {
                    break;
                }
                let i = cand[(rng.unit() * cand.len() as f64) as usize % cand.len()];
                let (a, b) = (ps[i], ps[(i + 1) % n]);
                let e = unit_of(sub(b, a));
                let normal = [-e[1], e[0]];
                let first = add(a, e, rng.range(SNAP + 3., dist(a, b) - width - SNAP - 3.));
                let second = add(first, e, width);
                let far = (0..n).filter(|&q| q != i).filter_map(|q| ray_hit(add(first, e, width / 2.), normal, ps[q], ps[(q + 1) % n])).fold(f64::INFINITY, f64::min);
                if !far.is_finite() {
                    continue;
                }
                let depth = (rng.range(0.4, 0.7) * far).min(105.);
                if depth < 38. {
                    continue;
                }
                // a crescent: four points of a half ellipse over the two ends
                let mid = add(first, e, width / 2.);
                let via = [(-0.87, 0.5), (-0.34, 0.94), (0.34, 0.94), (0.87, 0.5)].map(|(u, v)| add(add(mid, e, u * width / 2.), normal, v * depth));
                if let Some((x, y, _)) = self.carve(c, End::Edge(ring[i], ring[(i + 1) % n], first), &via, End::Edge(ring[i], ring[(i + 1) % n], second), 0, MIN_BLOCK) {
                    looped += 1;
                    // dead ends go into the larger of the two faces; the island is a block of its own
                    c = if self.area(x) >= self.area(y) { x } else { y };
                }
            }
            // pieces of the dead ends laid in this block, and the junctions already used as a base
            let mut placed: Vec<(u32, u32)> = vec![];
            let mut used: Vec<u32> = vec![];
            for _ in 0..count(per_ha * hectares, rng) {
                for _ in 0..5 {
                    let ring = self.cells[c].ring.clone();
                    let ps = self.pts(c);
                    let n = ring.len();
                    let side = |i: usize| dist(ps[i], ps[(i + 1) % n]);
                    let piece = |k: usize| (self.xy[placed[k].0 as usize], self.xy[placed[k].1 as usize]);
                    // the base: the end of a street on the far side, an earlier dead end of this block, or the edge
                    let hosts: Vec<usize> = (0..placed.len()).filter(|&k| dist(piece(k).0, piece(k).1) >= 2. * SHORT + 8.).collect();
                    let ahead: Vec<(usize, Point)> = self.stems(c).into_iter().filter(|&(i, d, _)| !used.contains(&ring[i]) && inside(&ps, add(ps[i], d, 2.5))).map(|x| (x.0, x.1)).collect();
                    let mut junction = None;
                    let (base, d, host, edge) = if !ahead.is_empty() && rng.unit() < onward {
                        let (i, d) = ahead[(rng.unit() * ahead.len() as f64) as usize % ahead.len()];
                        used.push(ring[i]);
                        junction = Some(i);
                        (ps[i], rotate(d, rng.normal() * 0.06), None, usize::MAX)
                    } else if !hosts.is_empty() && rng.unit() < 0.35 {
                        let k = hosts[(rng.unit() * hosts.len() as f64) as usize % hosts.len()];
                        let (a, b) = piece(k);
                        let e = unit_of(sub(b, a));
                        let base = add(a, e, rng.range(SHORT + 3., dist(a, b) - SHORT - 3.));
                        let turn = if rng.unit() < 0.5 { -1. } else { 1. };
                        (base, rotate([-e[1] * turn, e[0] * turn], rng.normal() * 0.22), Some(k), usize::MAX)
                    } else {
                        let cand: Vec<usize> = (0..n)
                            .filter(|&i| side(i) >= 2. * SNAP + 8. && self.class[&Self::key(ring[i], ring[(i + 1) % n])] != FRAME)
                            .collect();
                        if cand.is_empty() {
                            break;
                        }
                        let mut pick = rng.unit() * cand.iter().map(|&i| side(i)).sum::<f64>();
                        let mut i = cand[cand.len() - 1];
                        for &q in &cand {
                            if pick <= side(q) {
                                i = q;
                                break;
                            }
                            pick -= side(q);
                        }
                        let (a, b) = (ps[i], ps[(i + 1) % n]);
                        let e = unit_of(sub(b, a));
                        // the interior of a counter-clockwise ring lies on the left of its edges
                        (add(a, e, rng.range(SNAP + 3., side(i) - SNAP - 3.)), rotate([-e[1], e[0]], rng.normal() * 0.22), None, i)
                    };
                    // edges of the block that the first piece touches at its start
                    let own = |q: usize| q == edge || junction.is_some_and(|i| q == i || (q + 1) % n == i);
                    // free length ahead: the edges of the block and the other dead ends
                    let mut far = (0..n).filter(|&q| !own(q)).filter_map(|q| ray_hit(base, d, ps[q], ps[(q + 1) % n])).fold(f64::INFINITY, f64::min);
                    for k in (0..placed.len()).filter(|&k| Some(k) != host) {
                        let (a, b) = piece(k);
                        far = far.min(ray_hit(base, d, a, b).unwrap_or(f64::INFINITY));
                    }
                    if !far.is_finite() {
                        continue;
                    }
                    let length = (rng.range(0.42, 0.8) * far).min(if host.is_some() { 95. } else { 170. });
                    if length < SHORT + 3. {
                        continue;
                    }
                    // straight, or with an elbow: the second piece turns by 35 to 65 degrees
                    let mut line = vec![base, add(base, d, length)];
                    if length >= 2. * (SHORT + 4.) && rng.unit() < 0.4 {
                        let elbow = add(base, d, length * rng.range(0.45, 0.6));
                        let turn = rng.range(0.6, 1.15) * if rng.unit() < 0.5 { -1. } else { 1. };
                        let rest = length - dist(base, elbow);
                        line = vec![base, elbow, add(elbow, rotate(d, turn), rest.max(SHORT + 2.))];
                    }
                    let clear = |pieces: &[Point]| -> bool {
                        pieces.windows(2).enumerate().all(|(w, x)| {
                            let from = if w == 0 { add(x[0], unit_of(sub(x[1], x[0])), 1.) } else { x[0] };
                            inside(&ps, x[1])
                                && (0..n).all(|q| (own(q) && w == 0) || segment_segment(from, x[1], ps[q], ps[(q + 1) % n]) >= NEAR)
                                && (w > 0 || junction.is_none_or(|i| line_angle(sub(x[1], x[0]), sub(ps[(i + 1) % n], ps[i])) >= ANGLE && line_angle(sub(x[1], x[0]), sub(ps[(i + n - 1) % n], ps[i])) >= ANGLE))
                                && (0..placed.len()).all(|k| (Some(k) == host && w == 0) || segment_segment(from, x[1], piece(k).0, piece(k).1) >= 14.)
                        }) && (0..n).all(|q| point_segment(*pieces.last().unwrap(), ps[q], ps[(q + 1) % n]) >= TIP)
                    };
                    if !clear(&line) {
                        line.truncate(2);
                        line[1] = add(base, d, length);
                        if !clear(&line) {
                            continue;
                        }
                    }
                    let mut at = match (host, junction) {
                        (_, Some(i)) => {
                            beyond += 1;
                            ring[i]
                        }
                        (None, None) => {
                            let m = self.split_edge(ring[edge], ring[(edge + 1) % n], base);
                            self.fork(c, m, line[1], kink, &line[1..]);
                            m
                        }
                        (Some(k), None) => {
                            // the earlier dead end is cut in two at the new junction
                            let (a, b) = placed[k];
                            let m = self.xy.len() as u32;
                            self.xy.push(base);
                            let at = self.spurs.iter().position(|&x| x == (a, b)).expect("dead end of this block");
                            self.spurs[at] = (a, m);
                            self.spurs.push((m, b));
                            placed[k] = (a, m);
                            placed.push((m, b));
                            m
                        }
                    };
                    for &next in &line[1..] {
                        let tip = self.xy.len() as u32;
                        self.xy.push(next);
                        self.spurs.push((at, tip));
                        placed.push((at, tip));
                        at = tip;
                    }
                    made += 1;
                    break;
                }
            }
        }
        (made, looped, beyond)
    }
    /// Corridor rule: no junction-free street of the fabric is longer than `corridor` (m). A
    /// longer chain gets a junction near its middle and a short access street into each of
    /// the two cells beside it, where one fits. Returns the access streets laid.
    pub(crate) fn corridors(&mut self, corridor: f64, rng: &mut Rng) -> usize {
        let mut laid = 0;
        for _ in 0..4 {
            let mut degree = vec![0usize; self.xy.len()];
            for (&(a, b), &class) in &self.class {
                if class != FRAME {
                    degree[a as usize] += 1;
                    degree[b as usize] += 1;
                }
            }
            for &(a, b) in &self.spurs {
                degree[a as usize] += 1;
                degree[b as usize] += 1;
            }
            // junction-free chains of streets: (length, nodes in order)
            let mut seen: std::collections::BTreeSet<(u32, u32)> = Default::default();
            let mut long: Vec<(f64, Vec<u32>)> = vec![];
            for v in 0..self.xy.len() as u32 {
                if degree[v as usize] == 0 || degree[v as usize] == 2 {
                    continue;
                }
                let Some(around) = self.adj.get(v as usize) else { continue };
                for &w in around {
                    if self.class[&Self::key(v, w)] == FRAME || seen.contains(&Self::key(v, w)) {
                        continue;
                    }
                    let mut chain = vec![v, w];
                    seen.insert(Self::key(v, w));
                    let mut run = dist(self.xy[v as usize], self.xy[w as usize]);
                    while degree[*chain.last().unwrap() as usize] == 2 {
                        let (cur, prev) = (chain[chain.len() - 1], chain[chain.len() - 2]);
                        let Some(&next) = self.adj[cur as usize].iter().find(|&&x| x != prev && self.class[&Self::key(cur, x)] != FRAME) else { break };
                        if !seen.insert(Self::key(cur, next)) {
                            break;
                        }
                        run += dist(self.xy[cur as usize], self.xy[next as usize]);
                        chain.push(next);
                    }
                    if run > corridor {
                        long.push((run, chain));
                    }
                }
            }
            if long.is_empty() {
                break;
            }
            long.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut progress = false;
            for (run, chain) in long {
                // the point at half the length, and the edge it lies on
                let mut at = 0.;
                let mut place = None;
                for w in chain.windows(2) {
                    let (p, q) = (self.xy[w[0] as usize], self.xy[w[1] as usize]);
                    let step = dist(p, q);
                    if at + step >= run / 2. {
                        place = Some((w[0], w[1], add(p, sub(q, p), (run / 2. - at) / step)));
                        break;
                    }
                    at += step;
                }
                let Some((a, b, p)) = place else { continue };
                if !self.class.contains_key(&Self::key(a, b)) {
                    continue; // already split in this pass
                }
                let m = if dist(p, self.xy[a as usize]) < 40. && degree[a as usize] == 2 {
                    a
                } else if dist(p, self.xy[b as usize]) < 40. && degree[b as usize] == 2 {
                    b
                } else if dist(p, self.xy[a as usize]) >= SHORT + 2. && dist(p, self.xy[b as usize]) >= SHORT + 2. {
                    self.split_edge(a, b, p)
                } else {
                    continue;
                };
                let nb: Vec<u32> = self.adj[m as usize].iter().copied().filter(|&x| self.class[&Self::key(m, x)] != FRAME).collect();
                if nb.len() != 2 {
                    continue;
                }
                let e = unit_of(sub(self.xy[nb[1] as usize], self.xy[nb[0] as usize]));
                for (cell, normal) in [(self.left.get(&(nb[0], m)).copied(), [-e[1], e[0]]), (self.left.get(&(m, nb[0])).copied(), [e[1], -e[0]])] {
                    let Some(c) = cell else { continue };
                    let c = c as usize;
                    let ps = self.pts(c);
                    let n = ps.len();
                    let base = self.xy[m as usize];
                    let d = rotate(normal, rng.normal() * 0.1);
                    let mine = |i: usize| self.cells[c].ring[i] == m || self.cells[c].ring[(i + 1) % n] == m;
                    let far = (0..n).filter(|&i| !mine(i)).filter_map(|i| ray_hit(base, d, ps[i], ps[(i + 1) % n])).fold(f64::INFINITY, f64::min);
                    let length = (0.45 * far).min(rng.range(40., 60.));
                    if !far.is_finite() || length < SHORT + 3. {
                        continue;
                    }
                    let tip = add(base, d, length);
                    let from = add(base, d, 1.);
                    let clear = inside(&ps, tip)
                        && (0..n).all(|i| mine(i) || segment_segment(from, tip, ps[i], ps[(i + 1) % n]) >= NEAR)
                        && self.spurs.iter().all(|&(x, y)| x == m || segment_segment(from, tip, self.xy[x as usize], self.xy[y as usize]) >= 14.);
                    if clear {
                        let k = self.xy.len() as u32;
                        self.xy.push(tip);
                        self.spurs.push((m, k));
                        laid += 1;
                        progress = true;
                    }
                }
            }
            if !progress {
                break;
            }
        }
        laid
    }
    /// Node of a main road at point `p` of its edge (a, b): an end of the edge when near, else new.
    pub(crate) fn node_at(&mut self, a: u32, b: u32, p: Point) -> u32 {
        if dist(p, self.xy[a as usize]) < 1.5 * SNAP {
            a
        } else if dist(p, self.xy[b as usize]) < 1.5 * SNAP {
            b
        } else {
            self.split_edge(a, b, p)
        }
    }
    /// Alive cell whose ring holds both nodes.
    pub(crate) fn cell_with(&self, a: u32, b: u32) -> Option<usize> {
        (0..self.cells.len()).find(|&c| self.cells[c].alive && self.cells[c].ring.contains(&a) && self.cells[c].ring.contains(&b))
    }
    /// Alive cell that contains the point.
    pub(crate) fn cell_at(&self, p: Point) -> Option<usize> {
        (0..self.cells.len()).find(|&c| self.cells[c].alive && inside(&self.pts(c), p))
    }
    /// First ring edge of cell `c` crossed by the polyline that starts at `start` (a vertex of the
    /// ring or a point inside): the points kept before the crossing and the end on the ring.
    pub(crate) fn clip(&self, c: usize, start: Point, line: &[Point]) -> Option<(Vec<Point>, End)> {
        let ps = self.pts(c);
        let n = ps.len();
        let mut kept: Vec<Point> = vec![];
        let mut prev = start;
        for (k, &next) in line.iter().enumerate() {
            let from = if k == 0 { add(prev, unit_of(sub(next, prev)), 1.) } else { prev };
            let mut best: Option<(f64, usize, Point)> = None;
            for i in 0..n {
                let (a, b) = (ps[i], ps[(i + 1) % n]);
                if let Some(s) = crossing(from, next, a, b) {
                    if best.is_none_or(|x| s < x.0) {
                        best = Some((s, i, add(from, sub(next, from), s)));
                    }
                }
            }
            if let Some((_, i, p)) = best {
                while kept.last().is_some_and(|&q| dist(q, p) < SHORT + 4.) {
                    kept.pop();
                }
                return Some((kept, self.end_on(c, i, p, SNAP)));
            }
            kept.push(next);
            prev = next;
        }
        None
    }
}

/// One town type of the grown generator.
#[derive(Clone)]
pub(crate) struct Recipe {
    pub tissues: [Tissue; 7],
    /// Arms of main road from the centre.
    pub arms: usize,
    /// Ring roads: (radius as a fraction of the nominal radius, class, share of sectors left open).
    pub rings: [(f64, u8, f64); 2],
    /// District size (ha) at the centre and at the nominal radius.
    pub core_ha: f64,
    pub edge_ha: f64,
    /// A cell larger than this many districts is cut by a main road, a smaller one by an ordinary street.
    pub web: f64,
    /// Meander amplitude of main roads (m).
    pub meander: f64,
    /// Tissue weights in the core, the inner and the outer zone.
    pub mix: [[f64; 7]; 3],
    /// Zone bounds as fractions of the nominal radius.
    pub zones: [f64; 2],
    /// A survey town: main roads on one frame and one lattice for every grid district.
    pub global_frame: bool,
    /// Share of the grid districts that take the frame of the town instead of their own.
    pub town_frame: f64,
    /// Target share of housing capacity in use, and residents per km2 of footprint for the nominal radius.
    pub fill: f64,
    pub density_km2: f64,
    /// Residents per net hectare of ordinary, estate and complex housing.
    pub housing: [f64; 3],
    /// One housing block in `park` stays open.
    pub park: u64,
    pub bridge_gap: f64,
}

pub(crate) struct Fabric {
    pub xy: Vec<Point>,
    /// (a, b, class) with a < b; class 0 local, 1 collector, 2 arterial.
    pub edges: Vec<(usize, usize, u8)>,
    pub districts: Vec<District>,
    pub ledger: BTreeMap<&'static str, usize>,
}

/// Meandering main road from `start` in direction `theta`: points every 230 m out to `reach`.
fn road_points(start: Point, theta: f64, reach: f64, meander: f64, drift: f64, rng: &mut Rng) -> Vec<Point> {
    let (wave, phase, amp, turn) = (rng.range(1800., 3400.), rng.range(0., 2. * PI), meander * rng.range(0.45, 1.), drift * rng.range(-0.16, 0.16));
    let step = 230.;
    (1..=(reach / step) as usize)
        .map(|k| {
            let s = k as f64 * step;
            let heading = theta + turn * s / reach;
            let w = amp * (s / 700.).min(1.) * (2. * PI * s / wave + phase).sin();
            add(add(start, dir(heading), s), dir(heading + PI / 2.), w)
        })
        .collect()
}

/// The street network before terrain: nodes, classed edges and district polygons.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build(rec: &Recipe, l: f64, seed: u64, c0: Point, radius: f64, rot: f64, grain: f64, site: Point, blocked: &dyn Fn(Point) -> bool) -> CoreResult<Fabric> {
    let mut rng = Rng::new(seed, 7);
    let mut mesh = Mesh::new(l, crate::atlas_morph::MARGIN + 15., seed);
    let reach = 2.3 * radius + 500.;
    let mut ledger: BTreeMap<&'static str, usize> = BTreeMap::new();
    // 1. arms: the first two leave the centre in roughly opposite directions as one street
    let k = rec.arms.max(3);
    // a survey town keeps its main roads on the frame; elsewhere they wander
    let (spread, drift) = if rec.global_frame { (0.03, 0.1) } else { (0.27, 1.) };
    let mut angles: Vec<f64> = (0..k).map(|i| rot + 2. * PI * (i as f64 + rng.range(-spread, spread)) / k as f64).collect();
    let opposite = (1..k)
        .min_by(|&a, &b| {
            let off = |i: usize| ((angles[i] - angles[0] - PI + 3. * PI).rem_euclid(2. * PI) - PI).abs();
            off(a).total_cmp(&off(b))
        })
        .unwrap();
    angles.swap(1, opposite);
    let far = 1.6 * l;
    let first = road_points(c0, angles[0], far, rec.meander, drift, &mut rng);
    let second = road_points(c0, angles[1], far, rec.meander, drift, &mut rng);
    let (keep_a, end_a) = mesh.clip(0, c0, &first).ok_or_else(|| bad("first arm leaves no trace"))?;
    let (keep_b, end_b) = mesh.clip(0, c0, &second).ok_or_else(|| bad("second arm leaves no trace"))?;
    let mut via: Vec<Point> = keep_b.iter().rev().copied().collect();
    let at = via.len();
    via.push(c0);
    via.extend(keep_a.iter());
    let (_, _, chain) = match mesh.carve(0, end_b, &via, end_a, 2, MIN_DISTRICT) {
        Some(x) => x,
        None => {
            // straight fallback through the centre
            let (a, b) = (mesh.clip(0, c0, &[add(c0, dir(angles[0]), far)]), mesh.clip(0, c0, &[add(c0, dir(angles[0] + PI), far)]));
            let (a, b) = (a.ok_or_else(|| bad("no axis"))?.1, b.ok_or_else(|| bad("no axis"))?.1);
            mesh.carve(0, b, &[c0], a, 2, MIN_DISTRICT).ok_or_else(|| bad("the first main road cannot be laid"))?
        }
    };
    let centre = chain.iter().copied().find(|&n| dist(mesh.xy[n as usize], c0) < 1e-6).unwrap_or(chain[(at + 1).min(chain.len() - 1)]);
    let centre_at = chain.iter().position(|&n| n == centre).unwrap();
    // arm chains from the centre outwards, with their bearings
    let mut arms: Vec<(f64, Vec<u32>)> = vec![
        (angles[0], chain[centre_at..].to_vec()),
        (angles[1], chain[..=centre_at].iter().rev().copied().collect()),
    ];
    // The other arms leave the main street at junctions of their own, a few hundred metres
    // apart: the centre of a town is a street, not a point where every road meets.
    for (k, &theta) in angles[2..].iter().enumerate() {
        let side = if (theta - angles[0]).cos() >= (theta - angles[1]).cos() { 0 } else { 1 };
        let along = 130. + 115. * (k / 2) as f64 + rng.range(0., 70.);
        let mut start = centre;
        let mut run = 0.;
        for i in 0..arms[side].1.len() - 1 {
            let (a, b) = (arms[side].1[i], arms[side].1[i + 1]);
            let (pa, pb) = (mesh.xy[a as usize], mesh.xy[b as usize]);
            let step = dist(pa, pb);
            if run + step >= along {
                if mesh.class.contains_key(&Mesh::key(a, b)) {
                    start = mesh.node_at(a, b, add(pa, sub(pb, pa), (along - run) / step));
                    if start != a && start != b {
                        arms[side].1.insert(i + 1, start);
                    }
                }
                break;
            }
            run += step;
        }
        if start == centre {
            // the piece at that distance was split already, the arm is shorter, or the junction snapped to the centre
            *ledger.entry("arms_from_the_centre").or_default() += 1;
        }
        let p = mesh.xy[start as usize];
        let Some(c) = mesh.cell_at(add(p, dir(theta), 40.)) else {
            *ledger.entry("arms_not_laid").or_default() += 1;
            continue;
        };
        let line = road_points(p, theta, far, rec.meander, drift, &mut rng);
        let mut laid = None;
        if let Some((keep, end)) = mesh.clip(c, p, &line) {
            laid = mesh.carve(c, End::Node(start), &keep, end, 2, MIN_DISTRICT);
        }
        if laid.is_none() {
            if let Some((_, end)) = mesh.clip(c, p, &[add(p, dir(theta), far)]) {
                laid = mesh.carve(c, End::Node(start), &[], end, 2, MIN_DISTRICT);
            }
        }
        match laid {
            Some((_, _, chain)) => arms.push((theta, chain)),
            None => *ledger.entry("arms_not_laid").or_default() += 1,
        }
    }
    arms.sort_by(|a, b| a.0.rem_euclid(2. * PI).total_cmp(&b.0.rem_euclid(2. * PI)));
    // 2. ring roads through one node on every arm
    for &(fraction, class, open) in &rec.rings {
        if fraction <= 0. {
            continue;
        }
        let mut on: Vec<Option<u32>> = vec![];
        for arm in arms.iter_mut() {
            let rho = fraction * radius * rng.range(0.88, 1.12);
            let found = {
                let chain = &arm.1;
                (0..chain.len() - 1).find(|&i| dist(mesh.xy[chain[i] as usize], c0) < rho && dist(mesh.xy[chain[i + 1] as usize], c0) >= rho)
            };
            let Some(i) = found else {
                on.push(None);
                continue;
            };
            let (a, b) = (arm.1[i], arm.1[i + 1]);
            if !mesh.class.contains_key(&Mesh::key(a, b)) {
                // another street ended on this piece of the arm
                on.push(None);
                continue;
            }
            let (pa, pb) = (mesh.xy[a as usize], mesh.xy[b as usize]);
            let (da, db) = (dist(pa, c0), dist(pb, c0));
            let node = mesh.node_at(a, b, add(pa, sub(pb, pa), (rho - da) / (db - da)));
            if node != a && node != b {
                arm.1.insert(i + 1, node);
            }
            on.push(Some(node));
        }
        for i in 0..arms.len() {
            let j = (i + 1) % arms.len();
            let (Some(a), Some(b)) = (on[i], on[j]) else { continue };
            if a == b || rng.unit() < open {
                continue;
            }
            let Some(c) = mesh.cell_with(a, b) else {
                *ledger.entry("ring_sectors_not_laid").or_default() += 1;
                continue;
            };
            let (pa, pb) = (mesh.xy[a as usize], mesh.xy[b as usize]);
            let (ra, rb) = (dist(pa, c0), dist(pb, c0));
            let ta = (pa[1] - c0[1]).atan2(pa[0] - c0[0]);
            let sweep = ((pb[1] - c0[1]).atan2(pb[0] - c0[0]) - ta).rem_euclid(2. * PI);
            let pieces = ((sweep * (ra + rb) / 2.) / 260.).round().max(1.) as usize;
            let wobble = rng.range(-0.05, 0.05);
            let via: Vec<Point> = (1..pieces)
                .map(|q| {
                    let s = q as f64 / pieces as f64;
                    add(c0, dir(ta + sweep * s), (ra + (rb - ra) * s) * (1. + wobble * (PI * s).sin()))
                })
                .collect();
            let laid = mesh.carve(c, End::Node(a), &via, End::Node(b), class, MIN_DISTRICT).or_else(|| mesh.carve(c, End::Node(a), &[], End::Node(b), class, MIN_DISTRICT));
            if laid.is_none() {
                *ledger.entry("ring_sectors_not_laid").or_default() += 1;
            }
        }
    }
    // 3. main roads cut the cells of the web down to district size
    let mut queue: Vec<usize> = (0..mesh.cells.len()).filter(|&c| mesh.cells[c].alive).collect();
    let mut districts: Vec<District> = vec![];
    let mut homes: Vec<(usize, usize)> = vec![];
    while let Some(c) = queue.pop() {
        let ps = mesh.pts(c);
        let area = shoelace(&ps);
        let mid = centroid(&ps, area);
        let x = dist(mid, c0) / radius;
        // a cell lies beyond the town only when all of it does
        let near = if inside(&ps, c0) { 0. } else { (0..ps.len()).map(|i| point_segment(c0, ps[i], ps[(i + 1) % ps.len()])).fold(f64::INFINITY, f64::min) };
        let outside = near > reach;
        let goal = 1e4 * (rec.core_ha + (rec.edge_ha - rec.core_ha) * x.min(1.4)) * rng.lognormal(0.3);
        if !outside && area > 1.55 * goal {
            let alpha = if rec.global_frame { rot } else { frame_of(&ps) };
            let e = extents(&ps, mid, alpha);
            let long = if e[1] - e[0] >= e[3] - e[2] { alpha } else { alpha + PI / 2. };
            let span = (e[1] - e[0]).max(e[3] - e[2]);
            let pieces = ((e[1] - e[0]).min(e[3] - e[2]) / 240.).round().max(2.) as usize;
            // cells of the main web hold a few districts: the last cuts are ordinary streets
            let main = area > rec.web * goal;
            let mut made = None;
            // a street that ends on this cell near its middle is extended through it
            let across = dir(long + PI / 2.);
            let through = mesh
                .stems(c)
                .into_iter()
                .filter(|&(i, d, class)| {
                    (class >= 1 || !main) && line_angle(d, across) < 0.7 && dot(sub(ps[i], mid), dir(long)).abs() <= 0.3 * span && inside(&ps, add(ps[i], d, 2.5))
                })
                .min_by(|a, b| {
                    b.2.min(1).cmp(&a.2.min(1)).then(dot(sub(ps[a.0], mid), dir(long)).abs().total_cmp(&dot(sub(ps[b.0], mid), dir(long)).abs()))
                });
            if let Some((i, d, _)) = through {
                let u = rotate(d, rng.normal() * 0.04 * drift);
                let offset = if rec.global_frame { 0. } else { rec.meander * rng.range(0.15, 0.5) };
                if let Some((a, b, _)) = mesh.slice(c, ps[i], u, main as u8, offset, pieces, MIN_DISTRICT, 1.6 * SNAP, &mut rng) {
                    made = Some([a, b]);
                    *ledger.entry(if main { "main_roads_extended" } else { "district_streets_extended" }).or_default() += 1;
                }
            }
            for attempt in 0..4 {
                if made.is_some() {
                    break;
                }
                let o = add(mid, dir(long), span * rng.range(-0.13, 0.13) * (1. + attempt as f64 * 0.5));
                let u = dir(long + PI / 2. + rng.normal() * 0.11 * drift * (1. + attempt as f64));
                let offset = if attempt < 2 && !rec.global_frame { rec.meander * rng.range(0.3, 0.8) } else { 0. };
                if let Some((a, b, _)) = mesh.slice(c, o, u, main as u8, offset, pieces, MIN_DISTRICT, 1.6 * SNAP, &mut rng) {
                    made = Some([a, b]);
                    *ledger.entry(if main { "main_cuts" } else { "district_streets" }).or_default() += 1;
                }
            }
            if let Some(two) = made {
                queue.extend(two);
                continue;
            }
        }
        // the cell is a district
        let zone = (x >= rec.zones[0]) as usize + (x >= rec.zones[1]) as usize;
        let tissue = if outside || (blocked(mid) && ps.iter().all(|&p| blocked(p))) {
            OPEN
        } else if dist(mid, site) < 0.25 * radius {
            WORKS
        } else {
            let weights = &rec.mix[zone];
            let mut pick = rng.unit() * weights.iter().sum::<f64>();
            let mut chosen = OPEN;
            for (k, &w) in weights.iter().enumerate() {
                if pick < w {
                    chosen = k;
                    break;
                }
                pick -= w;
            }
            chosen
        };
        mesh.cells[c].district = districts.len() as u32;
        // grid districts may follow the frame of the town, the long side of the blocks either way
        mesh.cells[c].frame = if matches!(tissue, FINE | SQUARE) && rng.unit() < rec.town_frame { rot + if rng.unit() < 0.2 { PI / 2. } else { 0. } } else { frame_of(&ps) };
        districts.push(District { tissue, ring: ps, centre: mid, delay: rng.lognormal(0.22) });
        homes.push((c, tissue));
    }
    ledger.insert("districts", districts.len());
    // 4. blocks, then dead ends
    let mut stub_count = 0;
    for (c, tissue) in homes {
        if tissue == OPEN {
            continue;
        }
        let t = rec.tissues[tissue];
        // a survey grid shares one lattice across the town; elsewhere every district has its own
        let survey = rec.global_frame && matches!(tissue, FINE | SQUARE);
        let scale = if survey { 1. } else { rng.lognormal(0.2) };
        mesh.cells[c].factor = rng.lognormal(t.spread);
        let origin = if survey { c0 } else { mesh.centre(c) };
        let phase = if survey { [0., 0.] } else { [rng.range(0., t.mu * grain), rng.range(0., t.mv * grain)] };
        let (mut done, mut large) = (vec![], vec![]);
        *ledger.entry("streets_continued").or_default() += mesh.refine(c, &t, grain, origin, phase, scale, &mut rng, &mut done, &mut large);
        *ledger.entry("fabric_cells").or_default() += done.len();
        *ledger.entry("large_blocks").or_default() += large.len();
        // a block left large in a grid or in the old core is one site (a school, a works, a park):
        // no dead end or loop street enters it (the corridor rule may still lay an access street)
        if !matches!(tissue, ESTATE | COMPLEX) {
            done.retain(|x| !large.contains(x));
        }
        let (dead, looped, beyond) = mesh.stubs(&done, t.stubs, t.loops, t.kink, 0.8 * t.onward, &mut rng);
        stub_count += dead;
        *ledger.entry("loop_streets").or_default() += looped;
        *ledger.entry("dead_ends_continuing_a_street").or_default() += beyond;
    }
    ledger.insert("dead_end_streets", stub_count);
    // 5. no junction-free street longer than 650 m (the frozen corridor rule is 800 m)
    ledger.insert("corridor_access_streets", mesh.corridors(650., &mut rng));
    let mut edges: Vec<(usize, usize, u8)> = mesh.class.iter().filter(|x| *x.1 != FRAME).map(|(&(a, b), &class)| (a as usize, b as usize, class)).collect();
    edges.extend(mesh.spurs.iter().map(|&(a, b)| ((a.min(b)) as usize, (a.max(b)) as usize, 0)));
    edges.sort();
    if edges.windows(2).any(|w| (w[0].0, w[0].1) == (w[1].0, w[1].1)) {
        return Err(bad("duplicate street"));
    }
    for &(a, b, _) in &edges {
        if dist(mesh.xy[a], mesh.xy[b]) < SHORT - 1. {
            return Err(bad(format!("street n{a}-n{b} shorter than {} m", SHORT - 1.)));
        }
    }
    Ok(Fabric { xy: mesh.xy, edges, districts, ledger })
}

pub const STYLES: [&str; 5] = ["patch-compact", "patch-finegrain", "patch-estates", "patch-gridiron", "patch-mixed"];

#[allow(clippy::too_many_arguments)]
const fn tissue(mu: f64, mv: f64, spread: f64, free: f64, skew: f64, drift: f64, bend_p: f64, bend: f64, stubs: f64, coarse: f64, snap: f64, loops: f64, kink: f64, onward: f64) -> Tissue {
    Tissue { mu, mv, spread, free, skew, drift, bend_p, bend, stubs, coarse, snap, loops, kink, onward }
}
/// Tissue rules shared by the town types. A type scales them (dead ends, block size, curvature,
/// share of large blocks) and picks the mix.
const BASE: [Tissue; 7] = [
    tissue(56., 100., 0.50, 1.00, 0.13, 0.07, 0.50, 0.16, 0.45, 0.10, 24., 0.02, 0.50, 0.6),  // old core
    tissue(52., 120., 0.30, 0.10, 0.02, 0.00, 0.14, 0.09, 0.20, 0.12, 24., 0.00, 0.08, 0.7),  // narrow-block grid
    tissue(86., 108., 0.30, 0.12, 0.03, 0.00, 0.14, 0.09, 0.10, 0.12, 26., 0.00, 0.05, 0.7),  // square grid
    tissue(92., 180., 0.40, 0.85, 0.12, 0.08, 0.70, 0.20, 0.90, 0.15, 18., 0.07, 0.45, 0.2),  // estate
    tissue(210., 290., 0.35, 0.60, 0.08, 0.05, 0.30, 0.14, 0.35, 0.35, 20., 0.06, 0.20, 0.2), // complex
    tissue(170., 250., 0.40, 0.50, 0.04, 0.00, 0.08, 0.06, 0.12, 0.25, 20., 0.01, 0.05, 0.5), // works
    tissue(1e9, 1e9, 0., 0., 0., 0., 0., 0., 0., 1., 16., 0., 0., 0.),                        // open
];

fn recipe(name: &str) -> CoreResult<Recipe> {
    // dead ends, block size, curvature, share of large blocks
    let with = |stub: f64, size: f64, curve: f64, rough: f64| -> [Tissue; 7] {
        let mut t = BASE;
        for (k, x) in t.iter_mut().enumerate().take(6) {
            // the old core keeps most of its grain whatever the size of the later blocks
            let size = if k == OLD { 1. + 0.3 * (size - 1.) } else { size };
            x.stubs *= stub;
            x.mu *= size;
            x.mv *= size;
            x.bend_p = (x.bend_p * curve).min(0.95);
            x.bend *= curve.sqrt();
            x.kink = (x.kink * curve).min(0.9);
            x.coarse = (x.coarse * rough).min(0.6);
        }
        t
    };
    //            old   fine  square estate complex works open
    Ok(match name {
        // dense small town: an old core, narrow-block grids of many orientations, housing complexes
        "compact" => Recipe {
            tissues: with(0.6, 1.16, 1.3, 1.0),
            arms: 6,
            rings: [(0.5, 1, 0.15), (1.1, 2, 0.3)],
            core_ha: 9.,
            edge_ha: 22.,
            web: 1.5,
            meander: 70.,
            mix: [[0.70, 0.20, 0.10, 0., 0., 0., 0.], [0.16, 0.44, 0.15, 0.05, 0.12, 0.03, 0.05], [0.06, 0.29, 0.09, 0.14, 0.16, 0.10, 0.16]],
            zones: [0.3, 0.8],
            global_frame: false,
            town_frame: 0.25,
            fill: 0.75,
            density_km2: 8500.,
            housing: [190., 100., 520.],
            park: 25,
            bridge_gap: 450.,
        },
        // irregular narrow grid with many short dead ends, low rise, spread out
        "finegrain" => Recipe {
            tissues: with(2.3, 1.2, 1.5, 3.0),
            arms: 7,
            rings: [(0.45, 1, 0.3), (0.95, 1, 0.5)],
            core_ha: 7.,
            edge_ha: 15.,
            web: 3.5,
            meander: 50.,
            mix: [[0.50, 0.40, 0.10, 0., 0., 0., 0.], [0.30, 0.45, 0.10, 0.05, 0.02, 0.03, 0.05], [0.25, 0.35, 0.05, 0.10, 0.02, 0.08, 0.15]],
            zones: [0.3, 0.8],
            global_frame: false,
            town_frame: 0.6,
            fill: 0.75,
            density_km2: 4800.,
            housing: [115., 75., 300.],
            park: 30,
            bridge_gap: 450.,
        },
        // organic core, then large curvilinear estates full of culs-de-sac
        "estates" => Recipe {
            tissues: with(1.0, 1.6, 1.7, 4.0),
            arms: 6,
            rings: [(0.5, 1, 0.35), (1.05, 2, 0.4)],
            core_ha: 12.,
            edge_ha: 45.,
            web: 3.5,
            meander: 95.,
            mix: [[0.80, 0.05, 0.15, 0., 0., 0., 0.], [0.20, 0.08, 0.12, 0.42, 0.03, 0.05, 0.10], [0.04, 0.03, 0.05, 0.55, 0.03, 0.08, 0.22]],
            zones: [0.25, 0.7],
            global_frame: false,
            town_frame: 0.,
            fill: 0.75,
            density_km2: 4200.,
            housing: [130., 75., 300.],
            park: 14,
            bridge_gap: 450.,
        },
        // one survey grid of oblong blocks for the whole town, loops and culs-de-sac at the edge
        "gridiron" => Recipe {
            tissues: {
                let mut t = with(0.45, 1.35, 1.0, 1.8);
                for k in [FINE, SQUARE] {
                    t[k].bend_p = 0.03;
                    t[k].kink = 0.02;
                    t[k].skew = 0.008;
                    t[k].free = 0.04;
                }
                t
            },
            arms: 4,
            rings: [(0., 0, 0.), (0., 0, 0.)],
            core_ha: 10.,
            edge_ha: 20.,
            web: 2.4,
            meander: 10.,
            mix: [[0.05, 0.75, 0.20, 0., 0., 0., 0.], [0.02, 0.62, 0.13, 0.12, 0.03, 0.04, 0.04], [0., 0.27, 0.05, 0.43, 0.03, 0.08, 0.14]],
            zones: [0.3, 0.75],
            global_frame: true,
            town_frame: 1.,
            fill: 0.75,
            density_km2: 3000.,
            housing: [80., 45., 260.],
            park: 16,
            bridge_gap: 450.,
        },
        // continental town: organic core, grid extensions, estates, a fifth of the nodes dead ends
        "mixed" => Recipe {
            tissues: with(0.7, 1.45, 1.6, 3.0),
            arms: 6,
            rings: [(0.45, 1, 0.25), (1.0, 2, 0.35)],
            core_ha: 11.,
            edge_ha: 30.,
            web: 1.4,
            meander: 85.,
            mix: [[0.75, 0.10, 0.15, 0., 0., 0., 0.], [0.22, 0.14, 0.24, 0.20, 0.07, 0.05, 0.08], [0.06, 0.06, 0.10, 0.40, 0.08, 0.10, 0.20]],
            zones: [0.28, 0.75],
            global_frame: false,
            town_frame: 0.1,
            fill: 0.75,
            density_km2: 4600.,
            housing: [140., 80., 380.],
            park: 16,
            bridge_gap: 450.,
        },
        _ => return Err(bad(format!("unknown grown style; one of {STYLES:?} without the prefix"))),
    })
}

/// Checks of `atlas_morph::metrics` that every emitted grown city must pass: the frozen
/// thresholds of docs/PRD_REALISTIC_SYNTHETIC_CITY.md, the 1.25 s engine minimum, the
/// snapshot bound, one component and a placed population.
const FROZEN: [&str; 10] = [
    "median_segment_40_to_180_m",
    "segments_under_10_m_at_most_2_percent",
    "median_block_3000_to_30000_m2",
    "p95_block_at_most_120000_m2",
    "block_access_bound_at_most_400_m",
    "branch_free_corridor_at_most_800_m",
    "sections_longer_than_12_5_m",
    "directed_links_within_snapshot_bound",
    "single_component",
    "no_unplaced_residents",
];
/// Frozen checks that the morphology of a city does not pass: a check that is false, missing or
/// anything but `true` fails.
pub(crate) fn frozen_failures(morphology: &serde_json::Value) -> Vec<&'static str> {
    FROZEN.iter().copied().filter(|k| morphology["checks"][*k] != serde_json::Value::Bool(true)).collect()
}
/// Smallest developable block (m2) and smallest mean width (m) of the grown fabric.
pub(crate) const LOT_MIN: f64 = 600.;
pub(crate) const LOT_WIDTH: f64 = 9.;
/// Relative speed of local, collector and arterial streets in the footprint metric.
pub(crate) const SPEED: [f64; 3] = [1., 1.25, 1.6];

/// Generate one grown city as a native `metroflow_city_v1` snapshot and a receipt.
/// `name` is the style without its `patch-` prefix.
pub fn generate(name: &str, kind: &str, l: f64, seed: u64, population: u64, grain: f64) -> CoreResult<(serde_json::Value, serde_json::Value)> {
    use crate::atlas_morph::{admit, bridges, clear_point, faces, finish, keep_largest, metrics, perimeter, poly, ring_ids, steep, strip, unit, Edge, Finish, Lot, AMAX};
    use crate::terrain_validation::{bounds, segment_clear, Region};
    use serde_json::json;
    let started = std::time::Instant::now();
    let rec = recipe(name)?;
    if !(1000..=2_000_000).contains(&population) {
        return Err(bad("population domain"));
    }
    if !(0.6..=2.5).contains(&grain) {
        return Err(bad("grain must lie in 0.6..=2.5"));
    }
    let land = crate::atlas_seed::landscape(kind, l, seed)?;
    let radius = (population as f64 / (rec.density_km2 * 1e-6) / PI).sqrt();
    let target = match kind {
        "river" => [0.52 * l, 0.50 * l],
        "valley" => [0.50 * l, 0.548 * l],
        "coast" => [0.30 * l, 0.50 * l],
        "lake" => [0.378 * l, 0.485 * l],
        _ => [0.5 * l, 0.5 * l],
    };
    let c0 = clear_point(&land, l, target, 180.)?;
    let rot = 2. * PI * unit(seed, [11, 0, 0, 0]);
    let clear = |p: Point, margin: f64| {
        let q = [p[0] + 0.01, p[1]];
        segment_clear(p, q, &land.water, margin) && segment_clear(p, q, &land.protected, margin)
    };
    let site = (0..12)
        .map(|k| add(c0, dir(rot + 2.2 + 2. * PI * k as f64 / 12.), 0.85 * radius))
        .find(|&p| p.iter().all(|&v| v > 500. && v < l - 500.) && clear(p, 300.))
        .unwrap_or([f64::INFINITY; 2]);
    let fabric = build(&rec, l, seed, c0, radius, rot, grain, site, &|p| !clear(p, 0.))?;
    let xy = fabric.xy;
    let mut ledger = [0usize; 4];
    let mut edges: Vec<Edge> = fabric
        .edges
        .iter()
        .map(|&(a, b, class)| {
            let state = admit(&land, l, xy[a], xy[b], class);
            ledger[state as usize] += 1;
            Edge { a, b, class, state, deck: None }
        })
        .collect();
    let fabric_edges = edges.len();
    let spans = bridges(&xy, &mut edges, &land, rec.bridge_gap).map_err(|x| bad(format!("bridges: {x}")))?;
    let islands = keep_largest(xy.len(), &mut edges);
    let f = faces(&xy, &edges).map_err(|x| bad(format!("faces: {x}")))?;
    // footprint metric: travel cost from the centre over the admitted streets
    let mut near: Vec<Vec<(usize, f64)>> = vec![vec![]; xy.len()];
    for e in edges.iter().filter(|e| e.state == 0) {
        let cost = dist(xy[e.a], xy[e.b]) / SPEED[e.class.min(2) as usize];
        near[e.a].push((e.b, cost));
        near[e.b].push((e.a, cost));
    }
    let origin = (0..xy.len())
        .filter(|&k| !near[k].is_empty())
        .min_by(|&a, &b| dist(xy[a], c0).total_cmp(&dist(xy[b], c0)).then(a.cmp(&b)))
        .ok_or_else(|| bad("no street survives the terrain"))?;
    let mut cost = vec![f64::INFINITY; xy.len()];
    let mut heap = std::collections::BinaryHeap::from([std::cmp::Reverse((0u64, origin))]);
    cost[origin] = 0.;
    while let Some(std::cmp::Reverse((d, n))) = heap.pop() {
        if d > (cost[n] * 1000.) as u64 {
            continue;
        }
        for &(m, w) in &near[n] {
            if cost[n] + w < cost[m] {
                cost[m] = cost[n] + w;
                heap.push(std::cmp::Reverse(((cost[m] * 1000.) as u64, m)));
            }
        }
    }
    let class: HashMap<(usize, usize), u8> = edges.iter().filter(|e| e.state == 0).map(|e| ((e.a.min(e.b), e.a.max(e.b)), e.class)).collect();
    let mut lots: Vec<Lot> = vec![];
    let mut by_tissue = [0usize; 7];
    // a face whose centroid lies in no district ring (rings are taken before the blocks are cut) stays undeveloped
    let mut no_district = 0usize;
    for (face, cycle) in f.cycles.iter().enumerate() {
        if f.area[face] <= 1e-6 {
            continue;
        }
        let simple = strip(cycle);
        if simple.len() < 3 || simple.len() > 200 || simple.iter().collect::<std::collections::BTreeSet<_>>().len() != simple.len() {
            continue;
        }
        let ps = poly(&xy, &simple);
        let (area, per) = (shoelace(&ps), perimeter(&ps));
        if !(LOT_MIN..=AMAX).contains(&area) || 2. * area / per < LOT_WIDTH || steep(&land, &ps) || land.developed_face(&ps).is_err() {
            continue;
        }
        let c = centroid(&ps, area);
        let Some(district) = fabric.districts.iter().find(|d| inside(&d.ring, c)) else {
            no_district += 1;
            continue;
        };
        let front = ring_ids(&simple).map(|(a, b)| class[&(a.min(b), a.max(b))]).max().unwrap_or(0);
        let d = simple.iter().map(|&n| cost[n]).fold(f64::INFINITY, f64::min) * district.delay;
        let h = |salt: i64| unit(seed, [salt, (c[0] * 8.) as i64, (c[1] * 8.) as i64, 0]);
        let park = rec.park > 0 && h(13) * (rec.park as f64) < 1.;
        let (usage, tier) = match district.tissue {
            OPEN => ("open_space", 0),
            WORKS => ("industrial", 0),
            COMPLEX if h(21) < 0.72 => ("residential", 2),
            COMPLEX => ("commercial", 0),
            // a block several times the size of its neighbours: a park, a school or works, or flats
            OLD | FINE | SQUARE if area > 22_000. && h(15) < 0.30 => ("open_space", 0),
            OLD | FINE | SQUARE if area > 22_000. && h(15) < 0.60 => ("commercial", 0),
            OLD | FINE | SQUARE if area > 22_000. => ("residential", 2),
            OLD if dist(c, c0) < 0.14 * radius && h(12) < 0.30 => ("commercial", 0),
            OLD if front >= 1 && h(14) < 0.55 => ("mixed", 0),
            FINE | SQUARE if front == 2 && h(14) < 0.35 => ("mixed", 0),
            _ if park => ("open_space", 0),
            ESTATE => ("residential", 1),
            _ => ("residential", 0),
        };
        by_tissue[district.tissue] += 1;
        lots.push(Lot { face, simple, area, d, usage, front, tier });
    }
    // Original buffer rule: housing within 120 m of industry stays empty.
    let industrial: Vec<Region> = lots
        .iter()
        .filter(|x| x.usage == "industrial")
        .map(|x| {
            let points = poly(&xy, &x.simple);
            Region { bounds: bounds(&points), points }
        })
        .collect();
    for x in lots.iter_mut() {
        if matches!(x.usage, "mixed" | "residential") {
            let ps = poly(&xy, &x.simple);
            if (0..ps.len()).any(|k| !segment_clear(ps[k], ps[(k + 1) % ps.len()], &industrial, 120.)) {
                x.usage = "buffer";
            }
        }
    }
    let housing = rec.housing;
    let capacity = move |usage: &str, tier: u8, area: f64| -> (u64, u64) {
        let net = 0.65 * area / 10000.;
        let (h, j) = match usage {
            "residential" => (housing[tier.min(2) as usize], 0.),
            "mixed" => (320., 250.),
            "commercial" => (0., 450.),
            "industrial" => (0., 140.),
            _ => (0., 0.),
        };
        ((net * h).floor() as u64, (net * j).floor() as u64)
    };
    let cx = Finish {
        exits: true,
        ground_corridor: false,
        label: format!("grown:{name}"),
        kind,
        seed,
        population,
        land: &land,
        radius,
        fill: rec.fill,
        shortest: 12.6,
        capacity: &capacity,
        ledger: vec![("water", ledger[1]), ("protected", ledger[2]), ("grade_or_domain", ledger[3]), ("islands", islands)],
    };
    let lot_count = lots.len();
    let done = finish(&cx, &xy, &mut edges, &f, &mut lots)?;
    let morphology = metrics(&done.value)?;
    // The frozen thresholds of the PRD and the engine minimum hold for every emitted city:
    // a city outside any of them is refused, not emitted with a failed check.
    let failed = frozen_failures(&morphology);
    if !failed.is_empty() {
        let longest = morphology["street"]["max_bridge_free_segment_length_m"].as_f64().unwrap_or(f64::NAN);
        return Err(bad(format!("grown city outside frozen checks {failed:?} (longest junction-free surface segment {longest:.0} m)")));
    }
    let tissues: serde_json::Map<String, serde_json::Value> = TISSUE_NAMES.iter().zip(by_tissue).map(|(k, n)| (k.to_string(), json!(n))).collect();
    let receipt = json!({"schema":"metroflow_grown_city_receipt_v1","identity":done.value["identity"],"style":format!("patch-{name}"),"terrain":kind,"size_m":l,"seed":seed,
        "population":population,"grain":grain,"rotation_rad":rot,"nominal_radius_m":radius,"centre":c0,
        "industrial_site":if site[0].is_finite() { json!(site) } else { serde_json::Value::Null },
        "fabric":fabric.ledger,"fabric_nodes":xy.len(),"fabric_edges":fabric_edges,"blocked":{"water":ledger[1],"protected":ledger[2],"grade_or_domain":ledger[3]},
        "bridge_spans_found":spans,"island_edges":islands,"developable_faces":lot_count,"developable_faces_by_tissue":tissues,"faces_in_no_district":no_district,
        "outside_footprint_edges":done.outside,"exit_sections_kept":{"main":done.exits[0],"corridor_breaks":done.exits[1]},"footprint_faces":done.footprint_faces,"mixed_upgrades":done.upgraded,
        "nodes":done.nodes,"sections":done.sections,"bridges":done.bridges,"blocks":done.blocks,"registered_portals":done.portals,"backbone_links":done.backbone,"door_rounds":done.rounds,
        "housing_capacity":done.housing,"job_capacity":done.jobs,"shortest_section_m":morphology["street"]["min_section_length_m"],"design_shortest_section_m":SHORT,"engine_step_s":1.25,
        "morphology":morphology,"wall_s":started.elapsed().as_secs_f64(),
        "scope":"street fabric grown by subdivision; distinct research identity; engineering priors compared with, not fitted to, mapped towns; no mapped geometry is read; the native snapshot validator accepted the output"});
    Ok((done.value, receipt))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Smallest distance from a tip of the dead ends `tips` to any street, and from any
    /// dead-end piece to a street of its block that it does not touch. A tip lies inside its
    /// block, so no street is nearer to it than the ring of that block; a piece starts on the
    /// ring, where a street of the next block can be near, so only the ring of its own block
    /// counts. A piece that starts on a street is measured from 1 m in, as when it was laid.
    fn dead_end_clearance(mesh: &Mesh, tips: &[(u32, u32)]) -> (f64, f64) {
        let starts: std::collections::BTreeSet<u32> = mesh.spurs.iter().map(|x| x.0).collect();
        let bbox = |ps: &[Point]| ps.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
        let apart = |u: [f64; 4], v: [f64; 4], d: f64| u[0] > v[2] + d || v[0] > u[2] + d || u[1] > v[3] + d || v[1] > u[3] + d;
        let mut tip = f64::INFINITY;
        for &(a, b) in mesh.class.keys() {
            let (pa, pb) = (mesh.xy[a as usize], mesh.xy[b as usize]);
            let street = bbox(&[pa, pb]);
            for &(_, v) in tips {
                let y = mesh.xy[v as usize];
                if !starts.contains(&v) && !apart(bbox(&[y]), street, 20.) {
                    tip = tip.min(point_segment(y, pa, pb));
                }
            }
        }
        let blocks: Vec<(usize, Vec<Point>, [f64; 4])> = (0..mesh.cells.len())
            .filter(|&c| mesh.cells[c].alive)
            .map(|c| {
                let ps = mesh.pts(c);
                let b = bbox(&ps);
                (c, ps, b)
            })
            .collect();
        let mut piece = f64::INFINITY;
        for &(u, v) in &mesh.spurs {
            let (x, y) = (mesh.xy[u as usize], mesh.xy[v as usize]);
            let mid = [(x[0] + y[0]) / 2., (x[1] + y[1]) / 2.];
            let (c, ps, _) = blocks.iter().find(|(_, ps, b)| !apart(bbox(&[mid]), *b, 0.) && inside(ps, mid)).unwrap_or_else(|| panic!("dead end {u}-{v} lies in no block"));
            let ring = &mesh.cells[*c].ring;
            let from = if mesh.adj.get(u as usize).is_some_and(|n| !n.is_empty()) { add(x, unit_of(sub(y, x)), 1.) } else { x };
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                if ![a, b].contains(&u) && ![a, b].contains(&v) {
                    piece = piece.min(segment_segment(from, y, ps[i], ps[(i + 1) % ring.len()]));
                }
            }
        }
        (tip, piece)
    }

    /// Cuts, forks, loops, dead ends and corridor breaks keep the mesh a tiling of the frame and
    /// keep the rules the streets were laid with. Every alive ring is simple and counter-clockwise
    /// and every classed street is used once in each direction (a frame side once, from inside),
    /// so the winding numbers of the cells sum to one at every point of the frame: the cells tile
    /// it. Every dead end is at least `SHORT` long, and every street too up to the displacement
    /// of its end junctions; every dead-end tip stays `TIP` from the streets and every dead-end
    /// piece `NEAR` from the streets of its block that it does not touch, up to the displacement
    /// of split junctions (0.3 m in each coordinate): 0.5 m for a tip, whose nearest street may
    /// have a displaced end, and 1 m for a piece, whose own base may be displaced too. All six
    /// built tissues, eighteen seeds each.
    #[test]
    fn subdivision_keeps_the_mesh_a_tiling() {
        let l = 2400.;
        let (mut worst_tip, mut worst_piece, mut shortest) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
        for tissue in [OLD, FINE, SQUARE, ESTATE, COMPLEX, WORKS] {
            for seed in (0..16u64).chain([54, 100]) {
                let name = format!("{}/{seed}", TISSUE_NAMES[tissue]);
                let mut mesh = Mesh::new(l, 10., seed);
                let mut rng = Rng::new(seed, 1);
                let (mut done, mut large) = (vec![], vec![]);
                let t = BASE[tissue];
                mesh.refine(0, &t, 1., [l / 2., l / 2.], [0., 0.], 1., &mut rng, &mut done, &mut large);
                let (dead, _, _) = mesh.stubs(&done, 1.2, 0.2, 0.5, 0.5, &mut rng);
                assert!(done.len() > 50 && dead > 0, "{name}: {} blocks, {dead} dead ends", done.len());
                let laid = mesh.spurs.clone();
                let (tip, piece) = dead_end_clearance(&mesh, &laid);
                assert!(tip >= TIP - 0.5 && piece >= NEAR - 1., "{name}: after the dead ends a tip lies {tip:.2} m and a piece {piece:.2} m from a street");
                mesh.corridors(650., &mut rng);
                let (tip, piece) = dead_end_clearance(&mesh, &laid);
                assert!(tip >= TIP - 0.5 && piece >= NEAR - 1., "{name}: after the corridor breaks a tip lies {tip:.2} m and a piece {piece:.2} m from a street");
                (worst_tip, worst_piece) = (worst_tip.min(tip), worst_piece.min(piece));
                let alive: Vec<usize> = (0..mesh.cells.len()).filter(|&c| mesh.cells[c].alive).collect();
                let total: f64 = alive.iter().map(|&c| mesh.area(c)).sum();
                // the frame as it now lies (nodes split onto it are displaced by up to 0.3 m):
                // the directed frame edges of the rings enclose the area the cells must cover
                let mut frame = 0.;
                for &c in &alive {
                    let ring = &mesh.cells[c].ring;
                    for i in 0..ring.len() {
                        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                        if mesh.class[&Mesh::key(a, b)] == FRAME {
                            let (p, q) = (mesh.xy[a as usize], mesh.xy[b as usize]);
                            frame += 0.5 * (p[0] * q[1] - q[0] * p[1]);
                        }
                    }
                }
                assert!((frame - (l - 20.) * (l - 20.)).abs() < 2e-3 * frame, "{name}: frame {frame}");
                assert!((total - frame).abs() < 1e-9 * frame, "{name}: cells cover {total} of {frame}");
                for &c in &alive {
                    let m = mesh.cells[c].ring[0];
                    assert!(mesh.simple_with(c, m, mesh.xy[m as usize]), "{name}: ring {c} is not simple");
                }
                let mut edges = 0;
                for &c in &alive {
                    assert!(mesh.area(c) > 0., "{name}: ring {c} is not counter-clockwise");
                    let ring = &mesh.cells[c].ring;
                    for i in 0..ring.len() {
                        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                        assert_eq!(mesh.left[&(a, b)], c as u32, "{name}: edge {a}-{b}");
                        assert!(mesh.class.contains_key(&Mesh::key(a, b)));
                        edges += 1;
                    }
                }
                // each classed street has a cell on both sides; the four frame sides only inside
                assert_eq!(edges, 2 * mesh.class.len() - mesh.class.values().filter(|&&x| x == FRAME).count());
                // a street is laid at least SHORT long; a junction then made at one of its ends on
                // an existing edge is displaced by up to 0.3 m in each coordinate (split_edge), so
                // a street between two such junctions may end up to 2 x 0.3 x sqrt 2 m shorter
                let floor = SHORT - 0.6 * std::f64::consts::SQRT_2;
                for (&(a, b), &class) in &mesh.class {
                    if class != FRAME {
                        let length = dist(mesh.xy[a as usize], mesh.xy[b as usize]);
                        assert!(length >= floor, "{name}: street {a}-{b} {length:.3} m");
                        shortest = shortest.min(length);
                    }
                }
                for &(a, b) in &mesh.spurs {
                    assert!(dist(mesh.xy[a as usize], mesh.xy[b as usize]) >= SHORT - 1e-9, "{name}: dead end {a}-{b}");
                }
            }
        }
        eprintln!("108 meshes: smallest tip clearance {worst_tip:.2} m, piece clearance {worst_piece:.2} m, street {shortest:.3} m");
    }

    /// Each rule of `dead_ends_clear` on a constructed case: the junction made at (200, 0) on the
    /// lower side of a 400 m square moves to (200, 10), so that side becomes two halves that lean
    /// into the square. In every refused case the named rule is the only one that fails.
    #[test]
    fn a_fork_keeps_the_dead_ends_of_its_cell_clear() {
        // dead ends as (start, end, starts at the corner node 0 at the far end of a half)
        let case = |dead: &[(Point, Point, bool)], planned: &[Point]| -> bool {
            let mut mesh = Mesh::new(400., 0., 1);
            for &(x, y, corner) in dead {
                let u = if corner {
                    0
                } else {
                    mesh.xy.push(x);
                    mesh.xy.len() as u32 - 1
                };
                mesh.xy.push(y);
                let v = mesh.xy.len() as u32 - 1;
                mesh.spurs.push((u, v));
            }
            let ps = mesh.pts(0);
            mesh.dead_ends_clear(&ps, [0, 1], [200., 0.], [200., 10.], planned)
        };
        let towards = |deg: f64| [40. * deg.to_radians().cos(), 40. * deg.to_radians().sin()];
        // a piece 12 m from the side would come 7.0 m from the moved half (piece rule, 9 m)
        assert!(!case(&[([100., 12.], [100., 40.], false)], &[]));
        // a tip 15 m from the side would come 10.0 m from it (tip rule, 13 m)
        assert!(!case(&[([300., 60.], [300., 15.], false)], &[]));
        // a piece leaving the far end of a half at 32 deg would make 29 deg with it (angle rule)
        assert!(!case(&[([0., 0.], towards(32.), true)], &[]));
        assert!(case(&[([0., 0.], towards(36.), true)], &[]));
        // the dead end about to be laid from the junction: its elbow piece turns back to a tip
        // 10.2 m from the moved half (tip rule for the planned dead end)
        assert!(!case(&[], &[[200., 40.], [225., 19.]]));
        assert!(case(&[], &[[200., 40.], [240., 34.]]));
        // dead ends clear of the move pass, and so does one beyond the side, in the next cell
        assert!(case(&[([100., 30.], [100., 60.], false), ([100., -5.], [100., -30.], false)], &[]));
    }

    /// The gate refuses a city when any frozen check fails, is missing or is not `true`.
    #[test]
    fn a_city_outside_a_frozen_check_is_refused() {
        use serde_json::{json, Value};
        let passing = json!({"checks": FROZEN.iter().map(|k| (k.to_string(), json!(true))).collect::<serde_json::Map<String, Value>>()});
        assert!(frozen_failures(&passing).is_empty());
        for k in FROZEN {
            for wrong in [json!(false), json!("true"), json!(1), Value::Null] {
                let mut m = passing.clone();
                m["checks"][k] = wrong;
                assert_eq!(frozen_failures(&m), vec![k]);
            }
            let mut m = passing.clone();
            m["checks"].as_object_mut().unwrap().remove(k);
            assert_eq!(frozen_failures(&m), vec![k]);
        }
        assert_eq!(frozen_failures(&json!({})).len(), FROZEN.len());
    }

    /// Every town type yields a city that the snapshot validator accepts, reproducibly, and
    /// the city meets the frozen morphology checks of the PRD and the engine minimum for 1.25 s.
    #[test]
    fn every_grown_style_yields_an_accepted_city() {
        for (style, kind) in STYLES.iter().zip(["river", "flat", "lake", "coast", "valley"]) {
            let name = style.strip_prefix("patch-").unwrap();
            let (city, receipt) = generate(name, kind, 8000., 5, 30000, 1.).unwrap_or_else(|e| panic!("{style}/{kind}: {e}"));
            assert_eq!(city["identity"], generate(name, kind, 8000., 5, 30000, 1.).unwrap().0["identity"], "{style} is not deterministic");
            assert_ne!(city["identity"], generate(name, kind, 8000., 6, 30000, 1.).unwrap().0["identity"], "{style} ignores the seed");
            let checks = &receipt["morphology"]["checks"];
            for check in FROZEN {
                assert_eq!(checks[check], true, "{style}/{kind}: {check}");
            }
            assert_eq!(receipt["morphology"]["city"]["residents"], 30000);
            let active = city["blocks"].as_array().unwrap().iter().filter(|b| b["residents"].as_u64().unwrap() + b["jobs"].as_u64().unwrap() > 0).count();
            assert_eq!(city["portals"].as_array().unwrap().len(), active, "{style}/{kind}: doors");
        }
    }
}
