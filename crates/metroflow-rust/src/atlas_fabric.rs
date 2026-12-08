//! Fabric generator (v2, research identity): the subdivision engine of `atlas_grow` with every
//! morphology number drawn from street statistics measured on mapped towns.
//!
//! Calibration: tools/research/street_fabric_v2.py measures every OpenStreetMap study town and
//! tools/research/fabric_calibration.py combines the towns of a family by averaging their
//! quantile functions level by level (a typical town, not the pooled mixture of their blocks)
//! and keeps their 1 km tiles. The table is compiled in (data/fabric_calibration_v2.json);
//! `generate_with` takes another table, for held-out validation. No mapped geometry is read.
//!
//! 1. arterials: as many arms as the family's mean count of arterial crossings of the circle
//!    r = R (R: radius of a disc with the town's footprint at the family's density); an arm is a
//!    walk whose steps are main-road segment lengths and whose turns are through deflections at
//!    junctions, both drawn from the family's distributions;
//! 2. main roads cut the cells of the arms until each is no larger than sqrt 2 times a main-road
//!    cell drawn for its band of r / R from the family's face-equivalent main-cell areas: a cell
//!    wider than the long side of a drawn cell (with a drawn main-cell elongation) first gets a
//!    main road along its long side, a row that keeps the draw until its first cell is cut;
//!    otherwise a cell of the drawn area is peeled, or the cell is halved where the draw is half
//!    of it or more; a piece within the octave (a factor of sqrt 2) of the draw is a main-road
//!    cell at once; every other piece draws again; a cell whose cut fails stays a district,
//!    larger than the rule allows (counted in the ledger);
//! 3. every district draws a dominant land use for its band (water excepted: the terrain owns
//!    water), then a donor tile of its band, each
//!    tile weighted by its share of that use; the tile gives the district its block size and
//!    shape, junction mix, stem angles, sinuosity and dead ends (a list the tile lacks is the
//!    family's, and the districts given one are counted in the ledger); every fork moves its
//!    junction along the new street so that the street it meets turns by a through deflection
//!    drawn from the family (the drawn deflections hold the straight-through forks, so every fork
//!    draws one);
//! 4. blocks: a cell is planned as a row of blocks whose areas are successive draws from the
//!    tile, as many as bring their sum closest (in ratio) to the cell's area, scaled to fill it;
//!    one block: the cell is a block. Every cell (rows included, except the inner split of an
//!    already-peeled two-block pack) draws an elongation from the tile. Where a non-row cell is
//!    wider than the long side of a block of the first area and that elongation, a street is
//!    first laid along the long side that far in: a row, planned afresh the same way from that
//!    first block and only peeled, while the rest of the cell is planned afresh (the cell's other
//!    planned blocks are dropped); else, or where that street cannot be laid, `refine` checks
//!    whether peeling the next two planned blocks together across the cell and dividing that pair
//!    perpendicular to the peel street (where all resulting widths stay at least `SNAP`) brings
//!    their rectangle elongations closer in log-ratio to the drawn elongation than peeling the
//!    first block alone (or, for a two-block cell, dividing directly along the long side); where
//!    so it lays that two-block peel (and splits the peeled pair perpendicular to the peel street
//!    next), falling back to peeling the first planned block across the long side from an end
//!    chosen at random (failing that, from the other end; then a row is halved across, and
//!    another cell larger than twice the smallest block is halved along its long side). After
//!    every other cut the planned blocks are dealt to the two pieces, to the peeled piece as many
//!    as come closest (in ratio) to its area, each share scaled to its piece, and each piece
//!    keeps the row status of the cell (a piece of a cell that is not a row may still lay a row);
//!    a row ends on a planned block, and only a cell whose cut fails keeps several planned blocks
//!    as one; a street that ends on the cell is continued instead (a four-way junction, aligned
//!    within pi/4 of the intended cut) while the district's share of four-way junctions is below
//!    the tile's; every street is squared to the two sides it crosses, then deviates by a drawn
//!    stem angle and bends to a drawn sinuosity; draws continue a quantile function at its end
//!    slopes beyond its outermost levels;
//! 5. every block draws its land use from the family's mix for the district's dominant use;
//! 6. dead ends at the tile's density, with lengths drawn from the tile, into built blocks only;
//! 7. a face smaller than the smallest block joins a neighbour (its longest local street goes,
//!    where no dead end or corner sharper than `ANGLE` results), and a corner sharper than
//!    `ANGLE` loses a dead end or a local street on the same terms; junction-free streets longer
//!    than 650 m get a dead end, into a built block where one lies alongside the middle stretch,
//!    its stem angle and length drawn from the family.
//!
//! Fixed rules of the engine, declared and not calibrated: the shortest street (`SHORT`, set by
//! the 1.25 s engine step), the clearances `NEAR`, `TIP`, the smallest angle `ANGLE` and the
//! snapping distance `SNAP` of the subdivision, the smallest block `MIN_BLOCK` (520 m2: the
//! smallest piece a block cut leaves, and the face that step 7 joins to a neighbour) and the
//! smallest district `MIN_DISTRICT` (12,000 m2: the smallest piece an arm or main-road cut
//! leaves), the corridor break (650 m planar, below the frozen 800 m), bridges at least 450 m
//! apart, the 120 m housing buffer around industry of the original zoning, the developable lot
//! (600 m2 to 18 ha, 9 m mean width, an outline of at most 200 corners), the share of housing
//! capacity in use (0.75) and the job densities of the grown generator; and the frozen gate of
//! the PRD, which every emitted city passes. Also declared: the street network inside a frame
//! 75 m in from the map edge; the centre at a point set by the terrain (river 0.52 L, 0.50 L;
//! valley 0.50 L, 0.548 L; coast 0.30 L, 0.50 L; lake 0.378 L, 0.485 L; else the middle), or the
//! first point on rings 100 m apart about it (16 directions) at least 180 m from water and
//! protected land and more than 400 m inside the map edge; the reach of the town, 2.3 R + 500 m,
//! beyond which cells stay open land; at least two arms, their bearings uniform within k equal
//! sectors; the first two arms the first bearing and the one nearest its opposite, laid through
//! the centre as one street, or as a straight street along the first bearing and its opposite
//! where the walks cannot be laid; every further arm (j = 0, 1, ...) leaving the nearer of the
//! two at a junction j / 2 + 1 (integer division) drawn main-road lengths along it from the
//! centre (at the centre where the arm is shorter or its edge there is no longer a street, counted
//! in the ledger), from the cell found 40 m along its bearing
//! (no such cell: the arm is not laid, counted in the ledger), and laid straight where its walk
//! cannot be; every arm walked out to 1.6 L in steps of at least SHORT + 1 m, each turn back
//! towards its bearing; the main-road rule of step 2 (stop at sqrt 2 times the draw, a piece
//! within the octave of the draw is a main-road cell); a row at most half its cell deep, laid only
//! in a cell larger than twice the smallest piece the cut may leave; the octave within which a
//! continued street counts as the planned block; a new face at least 7 m wide on average (twice
//! its area over its perimeter, the engine's admissibility rule); five tries for each dead end,
//! placed on an edge at least 2 SNAP + 8 m long, at least SNAP + 3 m from its ends, at least
//! SHORT + 3 m long and at least TIP + 1 m from the other dead ends of its block; four passes of
//! corridor breaks, a break at an inner node of the junction-free stretch or at least SHORT + 2 m
//! from the ends of a street segment, tried every SHORT + NEAR m out from the middle of the
//! stretch; and the family's axis
//! alignment (the share of its tiles whose street axis follows the town's) used as the
//! probability that a district takes the town's axis (never, for a table without it). Fallbacks
//! are counted in the ledger: a band without tiles takes the first band with tiles (a table holds
//! one list of tiles for each of the three bands, or is refused), a band without main-cell areas
//! the family's areas, a band without district uses residential, and a district whose use no tile
//! of its band holds a tile drawn uniformly; a main-road cell whose cut fails is counted too.
use crate::{
    atlas_grow::{
        add, dir, dot, extents, frame_of, inside, line_angle, point_segment, ray_hit, rotate, segment_segment, sub, unit_of, District, End, Fabric, Mesh, Rng,
        ANGLE, FRAME, LOT_MIN, LOT_WIDTH, MIN_BLOCK, MIN_DISTRICT, NEAR, SHORT, SNAP, SPEED, TIP,
    },
    atlas_morph::{bad, centroid, shoelace},
    core_error::CoreResult,
    v1_area::{dist, Point},
};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{PI, SQRT_2};

pub const STYLES: [&str; 5] = ["fabric-compact", "fabric-finegrain", "fabric-estates", "fabric-gridiron", "fabric-mixed"];
/// Calibration table compiled into the generator.
pub const CALIBRATION: &str = include_str!("../data/fabric_calibration_v2.json");

/// One 1 km tile of a mapped town (aggregates only).
#[derive(Deserialize, Clone)]
pub(crate) struct Tile {
    pub town: String,
    /// Normalised radius r / R of the tile centre (the band is implied by the list it is in).
    #[allow(dead_code)]
    pub r: f64,
    pub face_q: Vec<f64>,
    pub face_elong_q: Vec<f64>,
    pub dead_ends_per_km2: f64,
    pub four_way_ratio: f64,
    pub stem_q: Vec<f64>,
    pub sinuosity_q: Vec<f64>,
    pub dead_end_length_q: Vec<f64>,
    #[serde(default)]
    pub landuse: BTreeMap<String, f64>,
    /// Share of the tile's blocks with mapped land use (the others count as residential).
    #[serde(default)]
    #[allow(dead_code)]
    pub landuse_cover: f64,
}

/// Statistics of one family of towns.
#[derive(Deserialize, Clone)]
pub(crate) struct Family {
    pub towns: Vec<String>,
    pub density_per_km2: f64,
    pub face_share_of_mask: f64,
    pub residential_face_share: f64,
    #[serde(rename = "arterial_crossings_R")]
    pub arterial_crossings: f64,
    pub face_q: Vec<f64>,
    /// Block elongation and local-street sinuosity of the family (they fill a tile's empty lists).
    #[serde(default)]
    pub face_elong_q: Vec<f64>,
    #[serde(default)]
    pub sinuosity_q: Vec<f64>,
    pub main_length_q: Vec<f64>,
    pub main_sinuosity_q: Vec<f64>,
    pub through_deflection_q: Vec<f64>,
    pub stem_q: Vec<f64>,
    pub dead_end_length_q: Vec<f64>,
    pub main_cell_face_ha_by_band: Vec<Vec<f64>>,
    pub main_cell_face_ha_q: Vec<f64>,
    /// Elongation of main-road cells (absent in early tables: main roads then only peel).
    #[serde(default)]
    pub main_cell_elong_q: Vec<f64>,
    pub axis_alignment: Option<f64>,
    pub district_use_by_band: Vec<BTreeMap<String, f64>>,
    pub block_mix: BTreeMap<String, BTreeMap<String, f64>>,
    pub tiles_by_band: Vec<Vec<Tile>>,
}

#[derive(Deserialize)]
pub(crate) struct Calibration {
    pub schema: String,
    #[serde(rename = "bands_r_over_R")]
    pub bands: Vec<f64>,
    pub families: BTreeMap<String, Family>,
    #[serde(default)]
    pub excluded: Vec<String>,
}

pub(crate) fn calibration(text: &str) -> CoreResult<Calibration> {
    let c: Calibration = serde_json::from_str(text).map_err(|e| bad(format!("calibration table: {e}")))?;
    if c.schema != "metroflow_fabric_calibration_v2" || c.bands.len() < 3 {
        return Err(bad("calibration table: wrong schema"));
    }
    // a list is drawn from, never silently skipped: the family's own lists must be there, and a
    // tile may lack one only where the family has it
    for (name, f) in &c.families {
        let own: [(&str, &Vec<f64>); 7] = [
            ("face_q", &f.face_q),
            ("main_length_q", &f.main_length_q),
            ("main_sinuosity_q", &f.main_sinuosity_q),
            ("through_deflection_q", &f.through_deflection_q),
            ("stem_q", &f.stem_q),
            ("dead_end_length_q", &f.dead_end_length_q),
            ("main_cell_face_ha_q", &f.main_cell_face_ha_q),
        ];
        if let Some((k, _)) = own.iter().find(|x| x.1.is_empty()) {
            return Err(bad(format!("calibration table: family {name} has no {k}")));
        }
        if f.tiles_by_band.iter().all(|b| b.is_empty()) {
            return Err(bad(format!("calibration table: family {name} has no tiles")));
        }
        // one list of tiles for each of the three bands of `band_of` (an empty one is a counted
        // fallback; a missing one would silently take another band)
        if f.tiles_by_band.len() != 3 {
            return Err(bad(format!("calibration table: family {name} has {} lists of tiles, not one for each of 3 bands", f.tiles_by_band.len())));
        }
        for t in f.tiles_by_band.iter().flatten() {
            let lists = [
                ("face_q", &t.face_q, &f.face_q),
                ("face_elong_q", &t.face_elong_q, &f.face_elong_q),
                ("stem_q", &t.stem_q, &f.stem_q),
                ("sinuosity_q", &t.sinuosity_q, &f.sinuosity_q),
                ("dead_end_length_q", &t.dead_end_length_q, &f.dead_end_length_q),
            ];
            if let Some((k, _, _)) = lists.iter().find(|x| x.1.is_empty() && x.2.is_empty()) {
                return Err(bad(format!("calibration table: a tile of {} lacks {k} and family {name} has none", t.town)));
            }
        }
    }
    Ok(c)
}

/// A tile with every empty list replaced by the family's; whether one of its block and street
/// lists was replaced, and whether its dead-end lengths were (the ledger counts the dead ends laid
/// with family lengths, where they are drawn).
fn completed(t: &Tile, fam: &Family) -> (Tile, bool, bool) {
    let mut t = t.clone();
    let mut lists = false;
    for (mine, family) in [(&mut t.face_q, &fam.face_q), (&mut t.face_elong_q, &fam.face_elong_q), (&mut t.stem_q, &fam.stem_q), (&mut t.sinuosity_q, &fam.sinuosity_q)] {
        if mine.is_empty() {
            mine.clone_from(family);
            lists = true;
        }
    }
    let lengths = t.dead_end_length_q.is_empty();
    if lengths {
        t.dead_end_length_q.clone_from(&fam.dead_end_length_q);
    }
    (t, lists, lengths)
}

/// Value at level `u` (0..1) of a quantile function given at the mid-mass levels (k + 1/2) / K:
/// linear between the given levels (in logarithm for a positive scale quantity) and continued at
/// the end slopes over the half interval beyond the outermost levels, out to levels 0 and 1.
pub(crate) fn draw(q: &[f64], u: f64, log: bool) -> f64 {
    let k = q.len();
    if k == 0 {
        return f64::NAN;
    }
    if k == 1 {
        return q[0];
    }
    let x = (u.clamp(0., 1.) * k as f64 - 0.5).clamp(-0.5, k as f64 - 0.5);
    let i = (x.floor().max(0.) as usize).min(k - 2);
    let t = x - i as f64;
    if log && q.iter().all(|&v| v > 0.) {
        (q[i].ln() * (1. - t) + q[i + 1].ln() * t).exp()
    } else {
        q[i] * (1. - t) + q[i + 1] * t
    }
}

/// Band of a normalised radius: equal-area thirds of the nominal disc, the last one open.
fn band_of(x: f64, bands: &[f64]) -> usize {
    if x < bands[1] {
        0
    } else if x < bands[2] {
        1
    } else {
        2
    }
}

/// A class drawn from a discrete distribution given as shares.
fn pick<'a>(shares: &'a BTreeMap<String, f64>, rng: &mut Rng) -> Option<&'a str> {
    let total: f64 = shares.values().filter(|v| v.is_finite() && **v > 0.).sum();
    if total <= 0. {
        return None;
    }
    let mut u = rng.unit() * total;
    for (k, &v) in shares {
        if !(v.is_finite() && v > 0.) {
            continue;
        }
        if u < v {
            return Some(k);
        }
        u -= v;
    }
    shares.iter().rev().find(|x| x.1.is_finite() && *x.1 > 0.).map(|x| x.0.as_str())
}

/// A signed angle (rad) whose size is drawn from a quantile function in degrees.
fn signed(q: &[f64], rng: &mut Rng) -> f64 {
    let a = draw(q, rng.unit(), false).max(0.).to_radians();
    if rng.unit() < 0.5 {
        -a
    } else {
        a
    }
}

/// Mid-point offset that gives a two-piece street of chord `chord` the sinuosity `s`, at most the
/// sinuosity whose bend keeps the smallest corner `ANGLE` (1 / sin(ANGLE / 2)).
fn bend_for(chord: f64, s: f64) -> f64 {
    if !(s > 1.) {
        return 0.;
    }
    let s = s.min(1. / (0.5 * ANGLE).sin());
    0.5 * chord * (s * s - 1.).sqrt()
}

/// Area of the part of polygon `ps` where (p - origin) . axis <= t (half-plane clip).
fn area_below(ps: &[Point], origin: Point, axis: Point, t: f64) -> f64 {
    let f = |p: Point| dot(sub(p, origin), axis) - t;
    let n = ps.len();
    let mut out: Vec<Point> = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (ps[i], ps[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa <= 0. {
            out.push(a);
        }
        if (fa <= 0.) != (fb <= 0.) {
            out.push(add(a, sub(b, a), fa / (fa - fb)));
        }
    }
    if out.len() < 3 {
        0.
    } else {
        shoelace(&out).abs()
    }
}

/// Position t along `axis` (between lo and hi) at which the part of the polygon below t has the
/// area `target` (bisection; the area below grows with t).
fn position_for(ps: &[Point], origin: Point, axis: Point, lo: f64, hi: f64, target: f64) -> f64 {
    let (mut a, mut b) = (lo, hi);
    for _ in 0..48 {
        let m = 0.5 * (a + b);
        if area_below(ps, origin, axis, m) < target {
            a = m;
        } else {
            b = m;
        }
    }
    0.5 * (a + b)
}

/// A main road leaving `start` in direction `theta` out to `reach`: steps drawn from the family's
/// main-road segment lengths, after every step a turn of a size drawn from its through
/// deflections, towards the arm's bearing (so that the arm keeps its bearing on the whole).
fn walk(start: Point, theta: f64, reach: f64, fam: &Family, rng: &mut Rng) -> Vec<Point> {
    let (mut p, mut h, mut run) = (start, theta, 0.);
    let mut out = vec![];
    while run < reach {
        let step = draw(&fam.main_length_q, rng.unit(), true).max(SHORT + 1.);
        p = add(p, dir(h), step);
        out.push(p);
        run += step;
        // a turn of drawn size, back towards the bearing of the arm (either way when on it)
        let turn = draw(&fam.through_deflection_q, rng.unit(), false).max(0.).to_radians();
        let off = (h - theta + PI).rem_euclid(2. * PI) - PI;
        h += if off > 0. || (off == 0. && rng.unit() < 0.5) { -turn } else { turn };
    }
    out
}

/// Kind of junction at each end of a new street: (new three-way, three-way made four-way).
fn ends_made(mesh: &Mesh, chain: &[u32], before: usize) -> (usize, usize) {
    let (mut three, mut four) = (0, 0);
    for &e in [chain[0], *chain.last().unwrap()].iter() {
        let degree = mesh.adj.get(e as usize).map_or(0, |x| x.len());
        if (e as usize) >= before || degree == 3 {
            three += 1;
        } else if degree >= 4 {
            four += 1;
        }
    }
    (three, four)
}

/// Nearest crossings of the line through `o` along `d` with the ring `ps`, ahead and behind:
/// (distance, edge index) each.
fn crossings_of(ps: &[Point], o: Point, d: Point) -> Option<((f64, usize), (f64, usize))> {
    let n = ps.len();
    let back = [-d[0], -d[1]];
    let (mut ahead, mut behind): (Option<(f64, usize)>, Option<(f64, usize)>) = (None, None);
    for i in 0..n {
        let (a, b) = (ps[i], ps[(i + 1) % n]);
        if let Some(s) = ray_hit(o, d, a, b) {
            if ahead.is_none_or(|x| s < x.0) {
                ahead = Some((s, i));
            }
        }
        if let Some(s) = ray_hit(o, back, a, b) {
            if behind.is_none_or(|x| s < x.0) {
                behind = Some((s, i));
            }
        }
    }
    Some((ahead?, behind?))
}

/// The line through `o` along `d` turned square to the two sides it crosses: across the mean of
/// their directions, each weighted by how squarely the line crosses it (at right angles to both
/// where they are parallel, at equal angles where they diverge symmetrically). Returns (line,
/// axis across it).
fn squared(ps: &[Point], o: Point, d: Point) -> (Point, Point) {
    let n = ps.len();
    let side = [-d[1], d[0]];
    let Some(((_, i), (_, j))) = crossings_of(ps, o, d) else { return (d, side) };
    let along = |k: usize| {
        let e = unit_of(sub(ps[(k + 1) % n], ps[k]));
        let e = if dot(e, side) < 0. { [-e[0], -e[1]] } else { e };
        let w = dot(e, side);
        [w * e[0], w * e[1]]
    };
    let m = add(along(i), along(j), 1.);
    let len = (m[0] * m[0] + m[1] * m[1]).sqrt();
    if !(len > 1e-6) {
        return (d, side);
    }
    let m = [m[0] / len, m[1] / len];
    let u = [m[1], -m[0]];
    (if dot(u, d) < 0. { [-u[0], -u[1]] } else { u }, m)
}

/// Extent of ring `ps` along `axis` about `o`: (lowest, highest).
fn span(ps: &[Point], o: Point, axis: Point) -> (f64, f64) {
    ps.iter().map(|&p| dot(sub(p, o), axis)).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

#[derive(Clone, Copy)]
enum CutKind {
    Strip(f64),
    Peel(f64, Option<Point>),
}

fn rect_elong(a: f64, b: f64) -> f64 {
    let (hi, lo) = (a.max(b), a.min(b));
    if lo > 0. {
        hi / lo
    } else {
        f64::INFINITY
    }
}

/// Whether peeling the next two planned blocks together (`plan[0] + plan[1]`) across the cell and
/// splitting that two-block pack perpendicular to the peel street brings block elongation closer
/// (in log-ratio) to the drawn `elong` than peeling `plan[0]` alone across the squared chord `w`.
/// Uses only existing `SNAP` clearance bounds; introduces no new parameter.
fn prefer_two_pack(ps: &[Point], mid: Point, across: Point, width_fallback: f64, area: f64, plan: &[f64], elong: f64) -> bool {
    if plan.len() < 2 {
        return false;
    }
    let (d, axis) = squared(ps, mid, across);
    let (lo, hi) = span(ps, mid, axis);
    let a1 = plan[0];
    let s2 = plan[0] + plan[1];
    if !(a1 > 0. && s2 > a1 && area > a1) {
        return false;
    }
    let o1 = add(mid, axis, position_for(ps, mid, axis, lo, hi, a1.min(0.5 * area)));
    let (d1, _) = squared(ps, o1, d);
    let w = crossings_of(ps, o1, d1).map_or(width_fallback, |((a, _), (b, _))| a + b);
    if !(w > SNAP) {
        return false;
    }
    let err1 = if plan.len() == 2 {
        0.5 * ((rect_elong(a1 / w, w) / elong).ln().abs() + (rect_elong((area - a1).max(0.) / w, w) / elong).ln().abs())
    } else {
        (rect_elong(a1 / w, w) / elong).ln().abs()
    };
    if plan.len() > 2 && s2 >= area {
        return false;
    }
    let pack_area = if plan.len() == 2 { area } else { s2 };
    let pack_l = pack_area / w;
    let wa = w * plan[0] / s2;
    let wb = w * plan[1] / s2;
    let rem_ok = plan.len() == 2 || (area - s2).max(0.) / w >= SNAP;
    if !(pack_l >= SNAP && wa >= SNAP && wb >= SNAP && rem_ok) {
        return false;
    }
    let err2 = 0.5 * ((rect_elong(pack_l, wa) / elong).ln().abs() + (rect_elong(pack_l, wb) / elong).ln().abs());
    err2 < err1
}

/// Cut cell `c` (frame `alpha`) towards blocks of area `target` and elongation `elong`: peel a
/// piece of that area across the long side of the cell; or, where the cell is wider than the long
/// side of such a block (sqrt(target x elong)), first lay a street along the long side that far
/// in from one edge: a row, whose first block is the drawn one. A row (`peel_only`) is only
/// peeled. With `exact` (block refinement), before peeling one block across the cell, checks
/// whether a two-block pack divided perpendicular to the peel street (`prefer_two_pack`) matches
/// `elong` better, and if `pack_dir` is set splits an already-peeled two-block pack along
/// `pack_dir`. Every street is squared to the two sides it crosses (`squared`), then deviates by
/// an angle drawn from `stem_q` (degrees) and bends to a sinuosity drawn from `sin_q`; the squared
/// street unbent is the fallback, then the other end, then a halving (across a row, along the long
/// side elsewhere).
/// Returns the two new cells, the chain of the street and its `CutKind`.
#[allow(clippy::too_many_arguments)]
fn cut(
    mesh: &mut Mesh, c: usize, alpha: f64, target: f64, elong: f64, class: u8, min_area: f64, stem_q: &[f64], sin_q: &[f64], rng: &mut Rng, peel_only: bool, exact: bool,
    plan: &[f64], pack_dir: Option<Point>,
) -> Option<(usize, usize, Vec<u32>, CutKind)> {
    let ps = mesh.pts(c);
    let signed_area = shoelace(&ps);
    let area = signed_area.abs();
    let mid = centroid(&ps, signed_area);
    let e = extents(&ps, mid, alpha);
    let (su, sv) = (e[1] - e[0], e[3] - e[2]);
    let (long_dir, width) = if su >= sv { (dir(alpha), sv) } else { (dir(alpha + PI / 2.), su) };
    let across = [-long_dir[1], long_dir[0]];
    // (direction of the street, area to leave behind it along its axis, cut kind)
    let mut tries: Vec<(Point, f64, CutKind)> = vec![];
    if let Some(pd) = pack_dir {
        let first = rng.unit() < 0.5;
        for end in [first, !first] {
            tries.push((pd, if end { target } else { area - target }, CutKind::Peel(target, None)));
        }
        tries.push((across, 0.5 * area, CutKind::Peel(0.5 * area, None)));
    } else {
        let deep = (target * elong).sqrt();
        if !peel_only && width > deep && area > 2. * min_area {
            let strip = (area * deep / width).min(0.5 * area);
            tries.push((long_dir, if rng.unit() < 0.5 { strip } else { area - strip }, CutKind::Strip(strip)));
        }
        let two_pack = exact && prefer_two_pack(&ps, mid, across, width, area, plan, elong);
        if two_pack && plan.len() == 2 {
            let first = rng.unit() < 0.5;
            for end in [first, !first] {
                tries.push((long_dir, if end { target } else { area - target }, CutKind::Peel(target, None)));
            }
            for end in [first, !first] {
                tries.push((across, if end { target } else { area - target }, CutKind::Peel(target, None)));
            }
            if peel_only {
                tries.push((across, 0.5 * area, CutKind::Peel(0.5 * area, None)));
            }
        } else if two_pack {
            let s2 = plan[0] + plan[1];
            let first = rng.unit() < 0.5;
            for end in [first, !first] {
                tries.push((across, if end { s2 } else { area - s2 }, CutKind::Peel(s2, Some([0., 0.]))));
            }
            for end in [first, !first] {
                tries.push((across, if end { target } else { area - target }, CutKind::Peel(target, None)));
            }
            if peel_only {
                tries.push((across, 0.5 * area, CutKind::Peel(0.5 * area, None)));
            }
        } else if target >= 0.5 * area && !exact {
            tries.push((across, 0.5 * area, CutKind::Peel(0.5 * area, None)));
        } else {
            // from either end, the other end next
            let first = rng.unit() < 0.5;
            for end in [first, !first] {
                tries.push((across, if end { target } else { area - target }, CutKind::Peel(target, None)));
            }
            if peel_only {
                tries.push((across, 0.5 * area, CutKind::Peel(0.5 * area, None)));
            }
        }
        if !peel_only && area > 2. * min_area {
            tries.push((long_dir, 0.5 * area, CutKind::Peel(0.5 * area, None)));
        }
    }
    for &(d0, below, kind) in &tries {
        // squared to the sides the street crosses where it runs: through the cut point found for
        // the line squared through the centroid, then placed again along the new axis
        let (d, axis) = squared(&ps, mid, d0);
        let (lo, hi) = span(&ps, mid, axis);
        let o = add(mid, axis, position_for(&ps, mid, axis, lo, hi, below));
        let (d, axis) = squared(&ps, o, d);
        let (lo, hi) = span(&ps, mid, axis);
        let o = add(mid, axis, position_for(&ps, mid, axis, lo, hi, below));
        let chord = crossings_of(&ps, o, d).map_or(width, |((a, _), (b, _))| a + b);
        let u = rotate(d, signed(stem_q, rng));
        let offset = bend_for(chord, draw(sin_q, rng.unit(), false));
        let made = mesh.slice(c, o, u, class, offset, 2, min_area, SNAP, rng).or_else(|| mesh.slice(c, o, d, class, 0., 2, min_area, SNAP, rng));
        if let Some((a, b, chain)) = made {
            let out_kind = match kind {
                CutKind::Strip(_) => CutKind::Strip(below.min(area - below)),
                CutKind::Peel(w, Some(_)) => CutKind::Peel(w, Some([-d[1], d[0]])),
                CutKind::Peel(w, None) => CutKind::Peel(w, None),
            };
            return Some((a, b, chain, out_kind));
        }
    }
    None
}

/// Continue into cell `c` the street that ends on it whose continuation leaves the piece closest
/// to `target`, within the octave about it (and aligned within pi/4 of `dir_filter` when given):
/// a four-way junction where a peel would go. Returns the two cells, the chain, and the stem's
/// unit direction.
#[allow(clippy::too_many_arguments)]
fn continue_stem(
    mesh: &mut Mesh, c: usize, target: f64, class: u8, min_area: f64, sin_q: &[f64], rng: &mut Rng, dir_filter: Option<Point>,
) -> Option<(usize, usize, Vec<u32>, Point)> {
    let ps = mesh.pts(c);
    let area = shoelace(&ps).abs();
    let n = ps.len();
    let mut best: Option<(f64, usize, Point)> = None;
    for (i, d, _) in mesh.stems(c) {
        if let Some(u) = dir_filter {
            if line_angle(d, u) >= PI / 4. {
                continue;
            }
        }
        let normal = [-d[1], d[0]];
        let below = area_below(&ps, ps[i], normal, 0.);
        let piece = below.min(area - below);
        if piece < target / SQRT_2 || piece > SQRT_2 * target {
            continue;
        }
        let score = (piece / target).ln().abs();
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, i, d));
        }
    }
    let (_, i, d) = best?;
    let chord = (0..n)
        .filter(|&q| q != i && (q + 1) % n != i)
        .filter_map(|q| ray_hit(ps[i], d, ps[q], ps[(q + 1) % n]))
        .fold(f64::INFINITY, f64::min);
    let offset = if chord.is_finite() { bend_for(chord, draw(sin_q, rng.unit(), false)) } else { 0. };
    mesh.slice(c, ps[i], d, class, offset, 2, min_area, SNAP, rng)
        .or_else(|| mesh.slice(c, ps[i], d, class, 0., 2, min_area, SNAP, rng))
        .map(|(a, b, chain)| (a, b, chain, d))
}

/// Areas of the blocks of a row of area `area`: successive draws from `q`, the first `first`, as
/// many as bring their sum closest in ratio to the area, scaled to fill it.
fn plan_row(area: f64, first: f64, q: &[f64], rng: &mut Rng) -> Vec<f64> {
    let mut ts = vec![first];
    let mut sum = first;
    let mut best = ((first / area).ln().abs(), 1usize);
    while sum < area {
        let t = draw(q, rng.unit(), true);
        if !(t > 0.) {
            break;
        }
        ts.push(t);
        sum += t;
        let off = (sum / area).ln().abs();
        if off < best.0 {
            best = (off, ts.len());
        }
    }
    ts.truncate(best.1);
    let f = area / ts.iter().sum::<f64>();
    ts.iter().map(|t| t * f).collect()
}

/// The planned blocks of a cut cell dealt to its pieces: to the peeled piece the first ones, as
/// many as come closest in ratio to its area (one at least, and one at least left), the rest to
/// the other piece; each share scaled to its piece.
fn deal(plan: &[f64], peeled: f64, other: f64) -> (Vec<f64>, Vec<f64>) {
    let mut best = (f64::INFINITY, 1usize);
    let mut sum = 0.;
    for j in 1..plan.len() {
        sum += plan[j - 1];
        let off = (sum / peeled).ln().abs();
        if off < best.0 {
            best = (off, j);
        }
    }
    let scaled = |v: &[f64], a: f64| {
        let s: f64 = v.iter().sum();
        v.iter().map(|x| x * a / s).collect::<Vec<f64>>()
    };
    (scaled(&plan[..best.1], peeled), scaled(&plan[best.1..], other))
}

/// Cut one district down to blocks from the statistics of its donor tile. Finished cells are
/// pushed to `done`. Returns the junctions made: (three-way, four-way).
fn refine(mesh: &mut Mesh, start: usize, alpha: f64, tile: &Tile, fam: &Family, rng: &mut Rng, done: &mut Vec<usize>, failed: &mut usize) -> (usize, usize) {
    let (mut t3, mut t4) = (0usize, 0usize);
    // every fork draws a deflection: the drawn distribution holds the straight-through forks
    mesh.kink = 1.;
    mesh.fork_deflection = fam.through_deflection_q.clone();
    let q: &[f64] = if tile.face_q.is_empty() { &fam.face_q } else { &tile.face_q };
    // (cell, its planned blocks: none yet for a cell to plan afresh, a row?, two-block pack split direction)
    let mut stack: Vec<(usize, Vec<f64>, bool, Option<Point>)> = vec![(start, vec![], false, None)];
    while let Some((c, plan, row, pack_dir)) = stack.pop() {
        let area = mesh.area(c).abs();
        let (plan, elong) = if plan.is_empty() {
            let t = draw(q, rng.unit(), true);
            let e = draw(&tile.face_elong_q, rng.unit(), true).max(1.);
            if !(t > 0. && area > 0.) {
                done.push(c);
                continue;
            }
            (plan_row(area, t, q, rng), e)
        } else if pack_dir.is_some() {
            (plan, 1.)
        } else {
            // both rows and non-row cells draw a block elongation for shape-aware two-block packing
            (plan, draw(&tile.face_elong_q, rng.unit(), true).max(1.))
        };
        if plan.len() <= 1 {
            done.push(c);
            continue;
        }
        let target = plan[0];
        let before = mesh.xy.len();
        let want_four = (t4 as f64) < tile.four_way_ratio * ((t3 + t4) as f64);
        let made = if want_four {
            let ps = mesh.pts(c);
            let sa = shoelace(&ps);
            let mid = centroid(&ps, sa);
            let ext = extents(&ps, mid, alpha);
            let (su, sv) = (ext[1] - ext[0], ext[3] - ext[2]);
            let (long_dir, width) = if su >= sv { (dir(alpha), sv) } else { (dir(alpha + PI / 2.), su) };
            let across = [-long_dir[1], long_dir[0]];
            let will_strip = pack_dir.is_none() && !row && width > (target * elong).sqrt() && area > 2. * MIN_BLOCK;
            let stem_choice: Option<(f64, Option<Point>, bool)> = if let Some(pd) = pack_dir {
                Some((target, Some(pd), false))
            } else if will_strip {
                None
            } else if prefer_two_pack(&ps, mid, across, width, area, &plan, elong) {
                if plan.len() == 2 {
                    Some((target, Some(long_dir), false))
                } else {
                    Some((plan[0] + plan[1], Some(across), true))
                }
            } else {
                Some((target, Some(across), false))
            };
            stem_choice.and_then(|(st_want, st_dir, is_pack)| {
                continue_stem(mesh, c, st_want, 0, MIN_BLOCK, &tile.sinuosity_q, rng, st_dir)
                    .map(|(a, b, x, d_used)| (a, b, x, CutKind::Peel(st_want, is_pack.then_some([-d_used[1], d_used[0]]))))
            })
        } else {
            None
        }
        .or_else(|| cut(mesh, c, alpha, target, elong, 0, MIN_BLOCK, &tile.stem_q, &tile.sinuosity_q, rng, row, true, &plan, pack_dir));
        match made {
            Some((a, b, chain, kind)) => {
                let (three, four) = ends_made(mesh, &chain, before);
                t3 = (t3 + three).saturating_sub(four);
                t4 += four;
                for k in [a, b] {
                    mesh.cells[k].frame = alpha;
                }
                match kind {
                    CutKind::Strip(want) => {
                        // a new row: planned from the block that set its depth; the rest plans afresh
                        let (s, o) = if (mesh.area(a).abs() - want).abs() <= (mesh.area(b).abs() - want).abs() { (a, b) } else { (b, a) };
                        let rows = plan_row(mesh.area(s).abs(), target, q, rng);
                        stack.push((o, vec![], row, None));
                        stack.push((s, rows, true, None));
                    }
                    CutKind::Peel(want, next_pack) => {
                        // the peeled piece is the one nearer the intended peel area (`want`: either
                        // the first planned block or the sum of the first two for a two-block pack);
                        // both pieces keep the row status of the cell
                        let (pa, pb) = (mesh.area(a).abs(), mesh.area(b).abs());
                        let (near, other) = if (pa / want).ln().abs() <= (pb / want).ln().abs() { (a, b) } else { (b, a) };
                        let (mine, rest) = deal(&plan, mesh.area(near).abs(), mesh.area(other).abs());
                        let keep_pack = if mine.len() == 2 { next_pack } else { None };
                        stack.push((other, rest, row, None));
                        stack.push((near, mine, row, keep_pack));
                    }
                }
            }
            None => {
                *failed += 1;
                done.push(c)
            }
        }
    }
    mesh.kink = 0.;
    mesh.fork_deflection.clear();
    (t3, t4)
}

/// Dead ends into the built blocks `cells` (weighted by area): `count` of them, each from a point
/// of the block's edge (a street that ends on the block is continued instead while the district's
/// share of four-way junctions is below the tile's), inward and deviating by a drawn stem angle,
/// with a length drawn from the tile and kept `TIP` short of the far side. Returns the dead ends
/// laid and those that continue a street.
#[allow(clippy::too_many_arguments)]
fn dead_ends(mesh: &mut Mesh, cells: &[usize], count: usize, tile: &Tile, fam: &Family, four: (usize, usize), rng: &mut Rng) -> (usize, usize) {
    let (mut made, mut beyond) = (0usize, 0usize);
    let (mut t3, mut t4) = four;
    if cells.is_empty() {
        return (0, 0);
    }
    let weights: Vec<f64> = cells.iter().map(|&c| mesh.area(c).abs()).collect();
    let total: f64 = weights.iter().sum();
    mesh.fork_deflection = fam.through_deflection_q.clone();
    let mut placed: HashMap<usize, Vec<(u32, u32)>> = HashMap::new();
    let mut used: Vec<u32> = vec![];
    for _ in 0..count {
        for _ in 0..5 {
            let mut pick_w = rng.unit() * total;
            let mut k = cells.len() - 1;
            for (i, &w) in weights.iter().enumerate() {
                if pick_w < w {
                    k = i;
                    break;
                }
                pick_w -= w;
            }
            let c = cells[k];
            let ring = mesh.cells[c].ring.clone();
            let ps = mesh.pts(c);
            let n = ring.len();
            let side = |i: usize| dist(ps[i], ps[(i + 1) % n]);
            let mine: Vec<(u32, u32)> = placed.get(&c).cloned().unwrap_or_default();
            let piece = |x: (u32, u32)| (mesh.xy[x.0 as usize], mesh.xy[x.1 as usize]);
            let want_four = (t4 as f64) < tile.four_way_ratio * ((t3 + t4) as f64);
            let ahead: Vec<(usize, Point)> = mesh.stems(c).into_iter().filter(|&(i, d, _)| !used.contains(&ring[i]) && inside(&ps, add(ps[i], d, 2.5))).map(|x| (x.0, x.1)).collect();
            let mut junction = None;
            let (base, d, edge) = if want_four && !ahead.is_empty() {
                let (i, d) = ahead[(rng.unit() * ahead.len() as f64) as usize % ahead.len()];
                junction = Some(i);
                (ps[i], d, usize::MAX)
            } else {
                let cand: Vec<usize> = (0..n).filter(|&i| side(i) >= 2. * SNAP + 8. && mesh.class[&Mesh::key(ring[i], ring[(i + 1) % n])] != FRAME).collect();
                if cand.is_empty() {
                    continue;
                }
                let mut at = rng.unit() * cand.iter().map(|&i| side(i)).sum::<f64>();
                let mut i = cand[cand.len() - 1];
                for &q in &cand {
                    if at <= side(q) {
                        i = q;
                        break;
                    }
                    at -= side(q);
                }
                let e = unit_of(sub(ps[(i + 1) % n], ps[i]));
                // the interior of a counter-clockwise ring lies on the left of its edges
                (add(ps[i], e, rng.range(SNAP + 3., side(i) - SNAP - 3.)), rotate([-e[1], e[0]], signed(&tile.stem_q, rng)), i)
            };
            let own = |q: usize| q == edge || junction.is_some_and(|i| q == i || (q + 1) % n == i);
            let mut far = (0..n).filter(|&q| !own(q)).filter_map(|q| ray_hit(base, d, ps[q], ps[(q + 1) % n])).fold(f64::INFINITY, f64::min);
            for &x in &mine {
                let (a, b) = piece(x);
                far = far.min(ray_hit(base, d, a, b).unwrap_or(f64::INFINITY));
            }
            if !far.is_finite() {
                continue;
            }
            let length = draw(&tile.dead_end_length_q, rng.unit(), true).min(far - TIP);
            if !(length >= SHORT + 3.) {
                continue;
            }
            let tip = add(base, d, length);
            let from = add(base, d, 1.);
            let at_edge_ok = edge == usize::MAX || line_angle(d, sub(ps[(edge + 1) % n], ps[edge])) >= ANGLE;
            let at_junction_ok = junction.is_none_or(|i| line_angle(d, sub(ps[(i + 1) % n], ps[i])) >= ANGLE && line_angle(d, sub(ps[(i + n - 1) % n], ps[i])) >= ANGLE);
            let clear = at_edge_ok
                && at_junction_ok
                && inside(&ps, tip)
                && (0..n).all(|q| own(q) || segment_segment(from, tip, ps[q], ps[(q + 1) % n]) >= NEAR)
                && mine.iter().all(|&x| {
                    let (a, b) = piece(x);
                    segment_segment(from, tip, a, b) >= TIP + 1.
                })
                && (0..n).all(|q| point_segment(tip, ps[q], ps[(q + 1) % n]) >= TIP);
            if !clear {
                continue;
            }
            let at = match junction {
                Some(i) => {
                    used.push(ring[i]);
                    beyond += 1;
                    t4 += 1;
                    t3 = t3.saturating_sub(1);
                    ring[i]
                }
                None => {
                    let m = mesh.split_edge(ring[edge], ring[(edge + 1) % n], base);
                    mesh.fork(c, m, tip, 1., &[tip]);
                    t3 += 1;
                    m
                }
            };
            let t = mesh.xy.len() as u32;
            mesh.xy.push(tip);
            mesh.spurs.push((at, t));
            placed.entry(c).or_default().push((at, t));
            made += 1;
            break;
        }
    }
    mesh.fork_deflection.clear();
    (made, beyond)
}

/// Whether node `v` keeps three streets, or two that meet at `ANGLE` or more, without its street
/// to `gone`.
fn keeps(mesh: &Mesh, v: u32, gone: u32) -> bool {
    let spurs = mesh.spurs.iter().filter(|x| x.0 == v || x.1 == v).count();
    let rest: Vec<u32> = mesh.adj[v as usize].iter().copied().filter(|&x| x != gone && mesh.class[&Mesh::key(v, x)] != FRAME).collect();
    match rest.len() + spurs {
        0 | 1 => false,
        2 if spurs == 0 => {
            let (p, a, b) = (mesh.xy[v as usize], mesh.xy[rest[0] as usize], mesh.xy[rest[1] as usize]);
            dot(unit_of(sub(a, p)), unit_of(sub(b, p))).clamp(-1., 1.).acos() >= ANGLE
        }
        _ => true,
    }
}

/// Corners sharper than `ANGLE` between two streets at a node (left by snapping and forks)
/// lose one of the two streets: a dead end first, else the shorter local street whose ends both
/// keep three streets or two at `ANGLE` or more. Returns the streets removed.
fn open_sharp_corners(mesh: &mut Mesh) -> usize {
    let mut removed = 0;
    for v in 0..mesh.xy.len() as u32 {
        if mesh.adj.get(v as usize).is_none() {
            continue;
        }
        loop {
            let p = mesh.xy[v as usize];
            // (bearing, other end, a dead end?)
            let mut around: Vec<(f64, u32, bool)> = mesh.adj[v as usize].iter().filter(|&&x| mesh.class[&Mesh::key(v, x)] != FRAME).map(|&x| (x, false)).chain(mesh.spurs.iter().filter(|s| s.0 == v || s.1 == v).map(|s| (if s.0 == v { s.1 } else { s.0 }, true))).map(|(x, spur)| {
                let d = sub(mesh.xy[x as usize], p);
                (d[1].atan2(d[0]), x, spur)
            }).collect();
            if around.len() < 2 {
                break;
            }
            around.sort_by(|a, b| a.0.total_cmp(&b.0));
            let n = around.len();
            let length = |x: u32| dist(p, mesh.xy[x as usize]);
            // the first sharp pair at the node that can lose one of its two streets
            let choice = (0..n)
                .filter(|&i| {
                    let gap = (around[(i + 1) % n].0 - around[i].0).rem_euclid(2. * PI);
                    (if n == 2 { gap.min(2. * PI - gap) } else { gap }) < ANGLE
                })
                .find_map(|i| {
                    let pair = [around[i], around[(i + 1) % n]];
                    let mut options: Vec<(bool, f64, u32)> = pair
                        .iter()
                        .filter(|o| o.2 || (mesh.class.get(&Mesh::key(v, o.1)) == Some(&0) && keeps(mesh, v, o.1) && keeps(mesh, o.1, v) && joined_without(mesh, v, o.1)))
                        .map(|o| (!o.2, length(o.1), o.1))
                        .collect();
                    options.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
                    options.first().copied()
                });
            let Some((street, _, x)) = choice else { break };
            if street {
                mesh.class.remove(&Mesh::key(v, x));
                mesh.adj[v as usize].retain(|&y| y != x);
                mesh.adj[x as usize].retain(|&y| y != v);
            } else {
                mesh.spurs.retain(|s| !(s.0 == v && s.1 == x || s.0 == x && s.1 == v));
            }
            removed += 1;
        }
    }
    removed
}

/// Whether nodes `a` and `b` stay joined by streets without the street between them.
fn joined_without(mesh: &Mesh, a: u32, b: u32) -> bool {
    let mut seen = vec![false; mesh.xy.len()];
    let mut stack = vec![a];
    seen[a as usize] = true;
    while let Some(v) = stack.pop() {
        if v == b {
            return true;
        }
        for &x in mesh.adj.get(v as usize).map_or(&[][..], |x| x.as_slice()) {
            if (v == a && x == b) || (v == b && x == a) || seen[x as usize] || mesh.class.get(&Mesh::key(v, x)) == Some(&FRAME) {
                continue;
            }
            seen[x as usize] = true;
            stack.push(x);
        }
    }
    false
}

/// Faces smaller than `MIN_BLOCK` (left where several streets meet near one point) join a
/// neighbour: the longest local street between the face and another goes, provided each of its
/// ends keeps three streets, or two that meet at `ANGLE` or more. Returns the faces joined.
fn join_small_faces(mesh: &mut Mesh) -> usize {
    let mut joined = 0;
    let mut stale = std::collections::HashSet::new();
    for c in 0..mesh.cells.len() {
        if !mesh.cells[c].alive || stale.contains(&c) || mesh.area(c).abs() >= MIN_BLOCK {
            continue;
        }
        let ring = mesh.cells[c].ring.clone();
        let n = ring.len();
        let mut best: Option<(f64, u32, u32)> = None;
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if mesh.class.get(&Mesh::key(a, b)) != Some(&0) || mesh.left.get(&(b, a)).is_none_or(|&o| o as usize == c) {
                continue;
            }
            if keeps(mesh, a, b) && keeps(mesh, b, a) && joined_without(mesh, a, b) {
                let length = dist(mesh.xy[a as usize], mesh.xy[b as usize]);
                if best.is_none_or(|x| length > x.0) {
                    best = Some((length, a, b));
                }
            }
        }
        if let Some((_, a, b)) = best {
            stale.insert(mesh.left[&(b, a)] as usize);
            mesh.class.remove(&Mesh::key(a, b));
            mesh.adj[a as usize].retain(|&x| x != b);
            mesh.adj[b as usize].retain(|&x| x != a);
            joined += 1;
        }
    }
    joined
}

/// Junction-free chains of streets longer than `corridor` (m, planar) get a dead end that breaks
/// them, within the stretch that leaves both parts no longer than `corridor` (on a chain longer
/// than twice that, no shorter, to be broken again in the next pass): at a bend or an
/// inner point of an edge, places beside a built block first, then nearest the middle; into the
/// built side (a side drawn where both or neither are built), squared to the street, deviating by
/// a stem angle and as long as a dead end, both drawn from the family, and kept `TIP` short of the
/// far side. Returns (dead ends laid, of them into unbuilt land).
fn corridors(mesh: &mut Mesh, corridor: f64, built: &dyn Fn(usize) -> bool, fam: &Family, rng: &mut Rng) -> (usize, usize) {
    let (mut laid, mut open) = (0usize, 0usize);
    for _ in 0..4 {
        let mut degree = vec![0usize; mesh.xy.len()];
        for (&(a, b), &class) in &mesh.class {
            if class != FRAME {
                degree[a as usize] += 1;
                degree[b as usize] += 1;
            }
        }
        for &(a, b) in &mesh.spurs {
            degree[a as usize] += 1;
            degree[b as usize] += 1;
        }
        let mut seen: std::collections::BTreeSet<(u32, u32)> = Default::default();
        let mut long: Vec<(f64, Vec<u32>)> = vec![];
        for v in 0..mesh.xy.len() as u32 {
            if degree[v as usize] == 0 || degree[v as usize] == 2 {
                continue;
            }
            let Some(around) = mesh.adj.get(v as usize) else { continue };
            for &w in around {
                if mesh.class[&Mesh::key(v, w)] == FRAME || seen.contains(&Mesh::key(v, w)) {
                    continue;
                }
                let mut chain = vec![v, w];
                seen.insert(Mesh::key(v, w));
                let mut run = dist(mesh.xy[v as usize], mesh.xy[w as usize]);
                while degree[*chain.last().unwrap() as usize] == 2 {
                    let (cur, prev) = (chain[chain.len() - 1], chain[chain.len() - 2]);
                    let Some(&next) = mesh.adj[cur as usize].iter().find(|&&x| x != prev && mesh.class[&Mesh::key(cur, x)] != FRAME) else { break };
                    if !seen.insert(Mesh::key(cur, next)) {
                        break;
                    }
                    run += dist(mesh.xy[cur as usize], mesh.xy[next as usize]);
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
            if chain.windows(2).any(|w| !mesh.class.contains_key(&Mesh::key(w[0], w[1]))) {
                continue; // changed in this pass
            }
            // the stretch whose points leave both parts no longer than `corridor`; on a chain
            // longer than twice that, the stretch whose points leave both parts no shorter (the
            // next pass breaks them again)
            let (lo, hi) = ((run - corridor).max(0.).min(corridor), (run - corridor).max(corridor).min(run));
            // places to break the chain: (no built block alongside, distance from the middle,
            // edge (a, b) and offset along it, offset 0 being the chain's node a)
            let mut places: Vec<(bool, f64, u32, u32, f64)> = vec![];
            let beside = |a: u32, b: u32| [mesh.left.get(&(a, b)), mesh.left.get(&(b, a))].iter().any(|c| c.is_some_and(|&c| built(c as usize)));
            let mut at = 0.;
            for (k, w) in chain.windows(2).enumerate() {
                let step = dist(mesh.xy[w[0] as usize], mesh.xy[w[1] as usize]);
                if k > 0 && (lo..=hi).contains(&at) {
                    places.push((!beside(w[0], w[1]), (at - 0.5 * run).abs(), w[0], w[1], 0.));
                }
                let (s0, s1) = ((lo - at).max(SHORT + 2.), (hi - at).min(step - SHORT - 2.));
                if s1 >= s0 {
                    // the point nearest the middle, then points every SHORT + NEAR from it
                    let centre = (0.5 * run - at).clamp(s0, s1);
                    let ways = (((centre - s0).max(s1 - centre)) / (SHORT + NEAR)).floor() as usize;
                    for j in 0..=ways {
                        for s in [centre - j as f64 * (SHORT + NEAR), centre + j as f64 * (SHORT + NEAR)] {
                            if (s0..=s1).contains(&s) && (j > 0 || s == centre) {
                                places.push((!beside(w[0], w[1]), (at + s - 0.5 * run).abs(), w[0], w[1], s));
                            }
                        }
                    }
                }
                at += step;
            }
            places.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
            for &(_, _, a, b, s) in &places {
                if !mesh.class.contains_key(&Mesh::key(a, b)) {
                    continue;
                }
                let (pa, pb) = (mesh.xy[a as usize], mesh.xy[b as usize]);
                let e = unit_of(sub(pb, pa));
                let (left, right) = (mesh.left.get(&(a, b)).copied(), mesh.left.get(&(b, a)).copied());
                let ok = |c: Option<u32>| c.is_some_and(|c| built(c as usize));
                let first = match (ok(left), ok(right)) {
                    (true, false) => 0,
                    (false, true) => 1,
                    _ => (rng.unit() < 0.5) as usize,
                };
                // the stub, tried on the preferred side first; the edge is split only for a stub
                let mut made = None;
                for k in [first, 1 - first] {
                    let (cell, normal) = if k == 0 { (left, [-e[1], e[0]]) } else { (right, [e[1], -e[0]]) };
                    let Some(c) = cell else { continue };
                    let c = c as usize;
                    let ps = mesh.pts(c);
                    let n = ps.len();
                    let base = add(pa, e, s);
                    let d = rotate(normal, signed(&fam.stem_q, rng));
                    let own = |i: usize| mesh.cells[c].ring[i] == a && mesh.cells[c].ring[(i + 1) % n] == b || mesh.cells[c].ring[i] == b && mesh.cells[c].ring[(i + 1) % n] == a || s == 0. && (mesh.cells[c].ring[i] == a || mesh.cells[c].ring[(i + 1) % n] == a);
                    let far = (0..n).filter(|&i| !own(i)).filter_map(|i| ray_hit(base, d, ps[i], ps[(i + 1) % n])).fold(f64::INFINITY, f64::min);
                    if !far.is_finite() {
                        continue;
                    }
                    let length = draw(&fam.dead_end_length_q, rng.unit(), true).min(far - TIP);
                    if !(length >= SHORT + 3.) {
                        continue;
                    }
                    let tip = add(base, d, length);
                    let from = add(base, d, 1.);
                    let clear = inside(&ps, tip)
                        && line_angle(d, e) >= ANGLE
                        && (0..n).all(|i| own(i) || segment_segment(from, tip, ps[i], ps[(i + 1) % n]) >= NEAR)
                        && (0..n).all(|i| own(i) || point_segment(tip, ps[i], ps[(i + 1) % n]) >= TIP)
                        && mesh.spurs.iter().all(|&(x, y)| segment_segment(from, tip, mesh.xy[x as usize], mesh.xy[y as usize]) >= TIP + 1.);
                    if clear {
                        made = Some((tip, c));
                        break;
                    }
                }
                let Some((tip, c)) = made else { continue };
                let m = if s == 0. { a } else { mesh.split_edge(a, b, add(pa, e, s)) };
                let t = mesh.xy.len() as u32;
                mesh.xy.push(tip);
                mesh.spurs.push((m, t));
                laid += 1;
                open += (!built(c)) as usize;
                progress = true;
                break;
            }
        }
        if !progress {
            break;
        }
    }
    (laid, open)
}

/// Land-use classes of the calibration as static names.
fn class_name(s: &str) -> &'static str {
    match s {
        "residential" => "residential",
        "commercial" => "commercial",
        "industrial" => "industrial",
        "civic" => "civic",
        "forest" => "forest",
        "farm" => "farm",
        "water" => "water",
        _ => "open",
    }
}
/// Whether blocks of a class are built on (and take dead ends).
fn built(class: &str) -> bool {
    matches!(class, "residential" | "commercial" | "industrial" | "civic")
}

/// One district of a generated town, for the zone map of the observatory.
pub(crate) struct Zone {
    pub ring: Vec<Point>,
    /// Dominant land-use class drawn for the district ("open" for land beyond the town).
    pub class: &'static str,
    /// Band of r / R (0, 1, 2) and the mapped town whose 1 km tile gave the fabric.
    pub band: usize,
    pub donor: Option<String>,
    pub blocks: usize,
}

pub(crate) struct Built {
    pub fabric: Fabric,
    /// Ring, land-use class and district of every block of the fabric.
    pub blocks: Vec<(Vec<Point>, &'static str, usize)>,
    pub zones: Vec<Zone>,
}

/// The street network before terrain, with block land use and districts.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build(cal: &Calibration, fam: &Family, l: f64, seed: u64, c0: Point, radius: f64, rot: f64, blocked: &dyn Fn(Point) -> bool) -> CoreResult<Built> {
    let mut rng = Rng::new(seed, 17);
    let mut mesh = Mesh::new(l, crate::atlas_morph::MARGIN + 15., seed);
    mesh.fork_guard = true;
    let reach = 2.3 * radius + 500.;
    let mut ledger: BTreeMap<&'static str, usize> = BTreeMap::new();
    // every fallback and failure counter is in the receipt, zero included
    for k in [
        "arms_not_laid",
        "arms_started_at_the_centre",
        "main_cells_from_family_areas",
        "main_cells_left_uncut",
        "districts_use_defaulted",
        "districts_tiles_from_another_band",
        "districts_tile_drawn_uniformly",
        "districts_with_family_lists",
        "dead_ends_with_family_lengths",
    ] {
        ledger.insert(k, 0);
    }
    // 1. arms: the first two leave the centre in opposite directions as one street
    let k = (fam.arterial_crossings.round().max(2.)) as usize;
    let mut angles: Vec<f64> = (0..k).map(|i| rot + 2. * PI * (i as f64 + rng.unit() - 0.5) / k as f64).collect();
    let opposite = (1..k)
        .min_by(|&a, &b| {
            let off = |i: usize| ((angles[i] - angles[0] - PI + 3. * PI).rem_euclid(2. * PI) - PI).abs();
            off(a).total_cmp(&off(b))
        })
        .unwrap();
    angles.swap(1, opposite);
    let far = 1.6 * l;
    let first = walk(c0, angles[0], far, fam, &mut rng);
    let second = walk(c0, angles[1], far, fam, &mut rng);
    let mut at = 0;
    let carved = match (mesh.clip(0, c0, &first), mesh.clip(0, c0, &second)) {
        (Some((keep_a, end_a)), Some((keep_b, end_b))) => {
            let mut via: Vec<Point> = keep_b.iter().rev().copied().collect();
            at = via.len();
            via.push(c0);
            via.extend(keep_a.iter());
            mesh.carve(0, end_b, &via, end_a, 2, MIN_DISTRICT)
        }
        _ => None,
    };
    let (_, _, chain) = match carved {
        Some(x) => x,
        None => {
            at = 0;
            let (a, b) = (mesh.clip(0, c0, &[add(c0, dir(angles[0]), far)]), mesh.clip(0, c0, &[add(c0, dir(angles[0] + PI), far)]));
            let (a, b) = (a.ok_or_else(|| bad("no axis"))?.1, b.ok_or_else(|| bad("no axis"))?.1);
            mesh.carve(0, b, &[c0], a, 2, MIN_DISTRICT).ok_or_else(|| bad("the first main road cannot be laid"))?
        }
    };
    let centre = chain.iter().copied().find(|&n| dist(mesh.xy[n as usize], c0) < 1e-6).unwrap_or(chain[(at + 1).min(chain.len() - 1)]);
    let centre_at = chain.iter().position(|&n| n == centre).unwrap();
    let mut arms: Vec<(f64, Vec<u32>)> = vec![(angles[0], chain[centre_at..].to_vec()), (angles[1], chain[..=centre_at].iter().rev().copied().collect())];
    // the other arms leave the main street at its junctions, spaced by main-road segment lengths
    for (j, &theta) in angles[2..].iter().enumerate() {
        let side = if (theta - angles[0]).cos() >= (theta - angles[1]).cos() { 0 } else { 1 };
        let along: f64 = (0..=j / 2).map(|_| draw(&fam.main_length_q, rng.unit(), true)).sum();
        let mut start = centre;
        let mut run = 0.;
        let mut placed = false;
        for i in 0..arms[side].1.len() - 1 {
            let (a, b) = (arms[side].1[i], arms[side].1[i + 1]);
            let (pa, pb) = (mesh.xy[a as usize], mesh.xy[b as usize]);
            let step = dist(pa, pb);
            if run + step >= along {
                if mesh.class.contains_key(&Mesh::key(a, b)) {
                    start = mesh.node_at(a, b, add(pa, sub(pb, pa), (along - run) / step));
                    placed = true;
                    if start != a && start != b {
                        arms[side].1.insert(i + 1, start);
                    }
                }
                break;
            }
            run += step;
        }
        if !placed {
            // the arm is shorter, or its edge there is no longer a street: the arm leaves the centre
            *ledger.entry("arms_started_at_the_centre").or_default() += 1;
        }
        let p = mesh.xy[start as usize];
        let Some(c) = mesh.cell_at(add(p, dir(theta), 40.)) else {
            *ledger.entry("arms_not_laid").or_default() += 1;
            continue;
        };
        let line = walk(p, theta, far, fam, &mut rng);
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
    ledger.insert("arms", arms.len());
    // 2. main roads cut the cells of the arms down to main-road cells of their band
    // (cell, draw kept by a row, row, finished)
    let mut queue: Vec<(usize, Option<(f64, f64)>, bool, bool)> = (0..mesh.cells.len()).filter(|&c| mesh.cells[c].alive).map(|c| (c, None, false, false)).collect();
    let mut districts: Vec<District> = vec![];
    let mut homes: Vec<(usize, &'static str, usize)> = vec![];
    while let Some((c, kept, row, last)) = queue.pop() {
        let ps = mesh.pts(c);
        let area = shoelace(&ps);
        let mid = centroid(&ps, area);
        let x = dist(mid, c0) / radius;
        let near = if inside(&ps, c0) { 0. } else { (0..ps.len()).map(|i| point_segment(c0, ps[i], ps[(i + 1) % ps.len()])).fold(f64::INFINITY, f64::min) };
        let outside = near > reach;
        let b = band_of(x, &cal.bands);
        let by_band = fam.main_cell_face_ha_by_band.get(b).filter(|q| !q.is_empty());
        let q = by_band.unwrap_or(&fam.main_cell_face_ha_q);
        let (goal, elong) = kept.unwrap_or_else(|| {
            let g = 1e4 * draw(q, rng.unit(), true);
            // without measured main-cell shapes a main road only peels
            (g, if fam.main_cell_elong_q.is_empty() { f64::INFINITY } else { draw(&fam.main_cell_elong_q, rng.unit(), true).max(1.) })
        });
        // a draw that decides nothing (the cell is finished or beyond the reach) is not counted
        if by_band.is_none() && kept.is_none() && !last && !outside {
            *ledger.entry("main_cells_from_family_areas").or_default() += 1;
        }
        if !last && !outside && area.abs() > SQRT_2 * goal {
            if let Some((a2, b2, _, kind)) = cut(&mut mesh, c, frame_of(&ps), goal, elong, 1, MIN_DISTRICT, &fam.stem_q, &fam.main_sinuosity_q, &mut rng, row, false, &[], None) {
                *ledger.entry("main_cuts").or_default() += 1;
                if let CutKind::Strip(want) = kind {
                    let (s2, o2) = if (mesh.area(a2).abs() - want).abs() <= (mesh.area(b2).abs() - want).abs() { (a2, b2) } else { (b2, a2) };
                    queue.push((o2, None, row, false));
                    queue.push((s2, Some((goal, elong)), true, false));
                    continue;
                }
                let off = |k: usize| (mesh.area(k).abs() / goal).ln().abs();
                let (near, other) = if off(a2) <= off(b2) { (a2, b2) } else { (b2, a2) };
                queue.push((other, None, row, false));
                queue.push((near, None, row, off(near) <= SQRT_2.ln()));
                continue;
            }
            // the cut failed: the cell stays a district larger than the rule of step 2 allows
            *ledger.entry("main_cells_left_uncut").or_default() += 1;
        }
        // the cell is a district: a dominant land use for its band, then a donor tile of the band
        let class = if outside || (blocked(mid) && ps.iter().all(|&p| blocked(p))) {
            "open"
        } else {
            match fam.district_use_by_band.get(b).map(|s| s.iter().filter(|x| x.0 != "water").map(|(k, v)| (k.clone(), *v)).collect::<BTreeMap<String, f64>>()).and_then(|s| pick(&s, &mut rng).map(class_name)) {
                Some(u) => u,
                None => {
                    *ledger.entry("districts_use_defaulted").or_default() += 1;
                    "residential"
                }
            }
        };
        mesh.cells[c].district = districts.len() as u32;
        mesh.cells[c].frame = if rng.unit() < fam.axis_alignment.unwrap_or(0.) { rot } else { frame_of(&ps) };
        districts.push(District { tissue: if class == "open" { crate::atlas_grow::OPEN } else { 0 }, ring: ps, centre: mid, delay: 1. });
        homes.push((c, class, b));
    }
    ledger.insert("districts", districts.len());
    // 3. blocks, land use, dead ends; a tile's empty lists are the family's
    let tiles: Vec<Vec<(Tile, bool, bool)>> = fam.tiles_by_band.iter().map(|b| b.iter().map(|t| completed(t, fam)).collect()).collect();
    let mut blocks: Vec<(usize, &'static str, usize)> = vec![];
    let mut zones: Vec<Zone> = vec![];
    let (mut dead, mut beyond, mut fours, mut failed) = (0usize, 0usize, 0usize, 0usize);
    for (d, &(c, class, b)) in homes.iter().enumerate() {
        let ring = districts[d].ring.clone();
        if class == "open" || matches!(class, "forest" | "farm" | "water") {
            blocks.push((c, class, d));
            zones.push(Zone { ring, class, band: b, donor: None, blocks: 1 });
            continue;
        }
        let pool = &tiles[b.min(tiles.len() - 1)];
        let pool: &Vec<(Tile, bool, bool)> = if pool.is_empty() {
            *ledger.entry("districts_tiles_from_another_band").or_default() += 1;
            tiles.iter().find(|x| !x.is_empty()).ok_or_else(|| bad("calibration without tiles"))?
        } else {
            pool
        };
        // a tile is chosen with weight equal to its share of the district's land use
        let weight = |t: &(Tile, bool, bool)| t.0.landuse.get(class).copied().unwrap_or(0.);
        let total: f64 = pool.iter().map(weight).sum();
        if !(total > 0.) {
            *ledger.entry("districts_tile_drawn_uniformly").or_default() += 1;
        }
        let (tile, lists, lengths) = if total > 0. {
            let mut u = rng.unit() * total;
            let mut chosen = &pool[pool.len() - 1];
            for t in pool {
                let w = weight(t);
                if u < w {
                    chosen = t;
                    break;
                }
                u -= w;
            }
            chosen
        } else {
            &pool[(rng.unit() * pool.len() as f64) as usize % pool.len()]
        };
        if *lists {
            *ledger.entry("districts_with_family_lists").or_default() += 1;
        }
        let alpha = mesh.cells[c].frame;
        let mut done = vec![];
        let (t3, t4) = refine(&mut mesh, c, alpha, tile, fam, &mut rng, &mut done, &mut failed);
        let mix = fam.block_mix.get(class);
        let mut built_cells = vec![];
        for &k in &done {
            let use_ = mix.and_then(|m| pick(m, &mut rng)).map(class_name).unwrap_or(class);
            if built(use_) {
                built_cells.push(k);
            }
            blocks.push((k, use_, d));
        }
        let hectares = shoelace(&districts[d].ring).abs() / 1e4;
        let count = tile.dead_ends_per_km2 * hectares / 100.;
        let count = count.floor() as usize + (rng.unit() < count.fract()) as usize;
        let (m, n) = dead_ends(&mut mesh, &built_cells, count, tile, fam, (t3, t4), &mut rng);
        if *lengths {
            *ledger.entry("dead_ends_with_family_lengths").or_default() += m;
        }
        dead += m;
        beyond += n;
        fours += t4;
        zones.push(Zone { ring, class, band: b, donor: Some(tile.town.clone()), blocks: done.len() });
    }
    ledger.insert("dead_end_streets", dead);
    ledger.insert("dead_ends_continuing_a_street", beyond);
    ledger.insert("four_way_continuations", fours);
    ledger.insert("blocks_left_uncut", failed);
    ledger.insert("small_faces_joined", join_small_faces(&mut mesh));
    ledger.insert("sharp_corners_opened", open_sharp_corners(&mut mesh));
    // 4. no junction-free street longer than 650 m planar (the frozen corridor rule is 800 m)
    let built_cells: HashMap<usize, bool> = blocks.iter().map(|&(c, u, _)| (c, built(u))).collect();
    let (laid, open) = corridors(&mut mesh, 650., &|c| built_cells.get(&c).copied().unwrap_or(false), fam, &mut rng);
    ledger.insert("corridor_access_streets", laid);
    ledger.insert("corridor_streets_into_unbuilt_land", open);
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
    let blocks = blocks.into_iter().map(|(c, u, d)| (mesh.pts(c), u, d)).collect();
    Ok(Built { fabric: Fabric { xy: mesh.xy, edges, districts, ledger }, blocks, zones })
}

/// Generate one fabric city from the compiled calibration table. `name` is the style without its
/// `fabric-` prefix.
pub fn generate(name: &str, kind: &str, l: f64, seed: u64, population: u64, grain: f64) -> CoreResult<(serde_json::Value, serde_json::Value)> {
    generate_with(CALIBRATION, name, kind, l, seed, population, grain)
}

/// Generate one fabric city as a native `metroflow_city_v1` snapshot and a receipt, from the
/// calibration table `table` (the compiled one, or a held-out fold).
pub fn generate_with(table: &str, name: &str, kind: &str, l: f64, seed: u64, population: u64, grain: f64) -> CoreResult<(serde_json::Value, serde_json::Value)> {
    use crate::atlas_morph::{admit, bridges, clear_point, faces, finish, keep_largest, metrics, perimeter, poly, ring_ids, steep, strip, unit, Edge, Finish, Lot, AMAX};
    use crate::terrain_validation::{bounds, segment_clear, Region};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    let started = std::time::Instant::now();
    let cal = calibration(table)?;
    let fam = cal.families.get(name).ok_or_else(|| bad(format!("unknown fabric style; one of {STYLES:?} without the prefix")))?;
    if !(1000..=2_000_000).contains(&population) {
        return Err(bad("population domain"));
    }
    if grain != 1. {
        return Err(bad("the fabric generator is calibrated at grain 1 only"));
    }
    if !(fam.density_per_km2 > 0. && fam.face_share_of_mask > 0. && fam.residential_face_share > 0.) {
        return Err(bad("calibration family without density or land use"));
    }
    let digest = format!("{:x}", Sha256::digest(table.as_bytes()));
    let land = crate::atlas_seed::landscape(kind, l, seed)?;
    let radius = 1000. * (population as f64 / fam.density_per_km2 / PI).sqrt();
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
    let made = build(&cal, fam, l, seed, c0, radius, rot, &|p| !clear(p, 0.))?;
    let fabric = made.fabric;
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
    let spans = bridges(&xy, &mut edges, &land, BRIDGE_GAP).map_err(|x| bad(format!("bridges: {x}")))?;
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
    let mut lot_class: Vec<&'static str> = vec![];
    let mut by_class: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut no_block = 0usize;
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
        let Some(&(_, block_class, _)) = made.blocks.iter().find(|b| inside(&b.0, c)) else {
            no_block += 1;
            continue;
        };
        let front = ring_ids(&simple).map(|(a, b)| class[&(a.min(b), a.max(b))]).max().unwrap_or(0);
        let d = simple.iter().map(|&n| cost[n]).fold(f64::INFINITY, f64::min);
        let usage = match block_class {
            "residential" => "residential",
            "commercial" | "civic" => "commercial",
            "industrial" => "industrial",
            _ => "open_space",
        };
        *by_class.entry(block_class).or_default() += 1;
        lots.push(Lot { face, simple, area, d, usage, front, tier: 0 });
        lot_class.push(block_class);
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
    // Housing at the family's measured density: residents per hectare of residential block (face
    // area) = residents per km2 of mask / (100 ha x block share of the mask x residential share of
    // block area), held at FILL of capacity.
    let residents_ha = fam.density_per_km2 / (100. * fam.face_share_of_mask * fam.residential_face_share);
    let housing_ha = residents_ha / FILL;
    let capacity = move |usage: &str, _tier: u8, area: f64| -> (u64, u64) {
        let ha = area / 10000.;
        let (h, j) = match usage {
            "residential" => (housing_ha, 0.),
            "mixed" => (housing_ha, 0.65 * 250.),
            "commercial" => (0., 0.65 * 450.),
            "industrial" => (0., 0.65 * 140.),
            _ => (0., 0.),
        };
        ((ha * h).floor() as u64, (ha * j).floor() as u64)
    };
    let cx = Finish {
        exits: true,
        ground_corridor: true,
        label: format!("fabric:{name}"),
        kind,
        seed,
        population,
        land: &land,
        radius,
        fill: FILL,
        shortest: 12.6,
        capacity: &capacity,
        ledger: vec![("water", ledger[1]), ("protected", ledger[2]), ("grade_or_domain", ledger[3]), ("islands", islands)],
    };
    let lot_count = lots.len();
    let done = finish(&cx, &xy, &mut edges, &f, &mut lots)?;
    let morphology = metrics(&done.value)?;
    let failed = crate::atlas_grow::frozen_failures(&morphology);
    if !failed.is_empty() {
        let longest = morphology["street"]["max_bridge_free_segment_length_m"].as_f64().unwrap_or(f64::NAN);
        return Err(bad(format!("fabric city outside frozen checks {failed:?} (longest junction-free surface segment {longest:.0} m)")));
    }
    let round = |p: Point| [(p[0] * 10.).round() / 10., (p[1] * 10.).round() / 10.];
    let zones: Vec<serde_json::Value> = made
        .zones
        .iter()
        .enumerate()
        .map(|(i, z)| json!({"id": i, "class": z.class, "band": z.band, "donor_town": z.donor, "blocks": z.blocks, "ring": z.ring.iter().map(|&p| round(p)).collect::<Vec<_>>()}))
        .collect();
    let receipt = json!({"schema":"metroflow_fabric_city_receipt_v1","identity":done.value["identity"],"style":format!("fabric-{name}"),"terrain":kind,"size_m":l,"seed":seed,
        "population":population,"rotation_rad":rot,"nominal_radius_m":radius,"centre":c0,
        "calibration":{"schema":cal.schema,"sha256":digest,"towns":fam.towns,"excluded":cal.excluded,"density_per_km2":fam.density_per_km2,
            "residents_per_residential_ha":residents_ha,"arms":fam.arterial_crossings},
        "fabric":fabric.ledger,"fabric_nodes":xy.len(),"fabric_edges":fabric_edges,"blocked":{"water":ledger[1],"protected":ledger[2],"grade_or_domain":ledger[3]},
        "bridge_spans_found":spans,"island_edges":islands,"developable_faces":lot_count,"developable_faces_by_class":by_class,"faces_in_no_block":no_block,
        "outside_footprint_edges":done.outside,"exit_sections_kept":{"main":done.exits[0],"corridor_breaks":done.exits[1]},"footprint_faces":done.footprint_faces,"mixed_upgrades":done.upgraded,
        "nodes":done.nodes,"sections":done.sections,"bridges":done.bridges,"blocks":done.blocks,"registered_portals":done.portals,"backbone_links":done.backbone,"door_rounds":done.rounds,
        "housing_capacity":done.housing,"job_capacity":done.jobs,"shortest_section_m":morphology["street"]["min_section_length_m"],"design_shortest_section_m":SHORT,"engine_step_s":1.25,
        "zones":zones,"morphology":morphology,"wall_s":started.elapsed().as_secs_f64(),
        "scope":"street fabric by subdivision whose morphology distributions are drawn from OpenStreetMap town statistics (aggregates; no mapped geometry is read), under the declared fixed rules of the engine; distinct research identity; the native snapshot validator accepted the output"});
    let _ = lot_class;
    Ok((done.value, receipt))
}

/// Bridges at least this far apart (m): an engineering prior of the grown generator.
const BRIDGE_GAP: f64 = 450.;
/// Share of housing capacity in use: the population prior of the grown generator.
const FILL: f64 = 0.75;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_interpolate_and_continue_at_the_end_slopes() {
        let q = [1., 2., 3., 4.];
        assert!((draw(&q, 0.125, false) - 1.).abs() < 1e-12);
        assert!((draw(&q, 0.5, false) - 2.5).abs() < 1e-12);
        assert!((draw(&q, 0., false) - 0.5).abs() < 1e-12);
        assert!((draw(&q, 1., false) - 4.5).abs() < 1e-12);
        assert!((draw(&[1., 100.], 0.5, true) - 10.).abs() < 1e-9);
        let mut last = f64::NEG_INFINITY;
        for k in 0..=200 {
            let x = draw(&[3., 3., 7., 20., 21.], k as f64 / 200., true);
            assert!(x >= last - 1e-12);
            last = x;
        }
    }

    #[test]
    fn a_peel_leaves_the_drawn_area() {
        let square = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
        assert!((area_below(&square, [0., 0.], [1., 0.], 3.) - 30.).abs() < 1e-9);
        assert!((position_for(&square, [0., 0.], [1., 0.], 0., 10., 25.) - 2.5).abs() < 1e-9);
        let quad = [[0., 0.], [40., -5.], [52., 30.], [-6., 26.]];
        let axis = unit_of([1., 0.2]);
        let (lo, hi) = span(&quad, [0., 0.], axis);
        let t = position_for(&quad, [0., 0.], axis, lo, hi, 600.);
        assert!((area_below(&quad, [0., 0.], axis, t) - 600.).abs() < 1e-6);
    }

    #[test]
    fn a_squared_street_meets_its_sides_square() {
        // parallel sides: at right angles, whatever the first direction
        let strip = [[0., 0.], [200., 0.], [200., 60.], [0., 60.]];
        let (u, _) = squared(&strip, [100., 30.], unit_of([0.3, 1.]));
        assert!(u[0].abs() < 1e-12 && (u[1] - 1.).abs() < 1e-12);
        // sides diverging symmetrically by 20 degrees: equal angles with both
        let (a, b) = (10f64.to_radians(), 60.);
        let fan = [[0., 0.], [100. * a.cos(), -100. * a.sin()], [100. * a.cos(), b + 100. * a.sin()], [0., b]];
        let (u, _) = squared(&fan, [50., 30.], [0., 1.]);
        let (bottom, top) = (sub(fan[1], fan[0]), sub(fan[2], fan[3]));
        assert!((line_angle(u, bottom) - line_angle(u, top)).abs() < 1e-9);
    }

    #[test]
    fn a_bend_keeps_the_smallest_corner() {
        let chord = 100.;
        let apex = 2. * ((0.5 * chord) / bend_for(chord, 50.)).atan();
        assert!((apex - ANGLE).abs() < 1e-9);
        assert_eq!(bend_for(chord, 1.), 0.);
        assert!((bend_for(chord, 1.25) - 50. * (1.25f64 * 1.25 - 1.).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn a_moved_junction_changes_the_area_of_its_cells() {
        let mesh = Mesh::new(100., 0., 1);
        assert!((mesh.area_with(0, 0, [0., 0.]) - 10_000.).abs() < 1e-9);
        assert!((mesh.area_with(0, 0, [10., 10.]) - shoelace(&[[10., 10.], [100., 0.], [100., 100.], [0., 100.]]).abs()).abs() < 1e-9);
    }

    #[test]
    fn the_compiled_table_holds_every_style() {
        let cal = calibration(CALIBRATION).unwrap();
        assert!(cal.excluded.is_empty());
        for style in STYLES {
            let f = &cal.families[style.trim_start_matches("fabric-")];
            assert!(f.density_per_km2 > 0. && f.towns.len() >= 10, "{style}");
            assert_eq!(f.tiles_by_band.len(), 3);
            assert!(f.tiles_by_band.iter().all(|b| !b.is_empty()));
            assert!(!f.dead_end_length_q.is_empty() && !f.main_cell_elong_q.is_empty());
        }
    }

    /// Every style on flat land: the frozen gate passes (generate refuses otherwise), no face is
    /// smaller than the smallest block, zones cover the developed blocks, and the receipt names
    /// the compiled table.
    #[test]
    fn every_fabric_style_yields_an_accepted_city() {
        use sha2::{Digest, Sha256};
        for style in STYLES {
            let name = style.trim_start_matches("fabric-");
            let (city, receipt) = generate(name, "flat", 12_000., 11, 100_000, 1.).unwrap_or_else(|e| panic!("{style}: {e:?}"));
            let small = city["blocks"].as_array().unwrap().iter().filter(|b| b["area_m2"].as_f64().unwrap() < MIN_BLOCK).count();
            assert_eq!(small, 0, "{style}: faces under {MIN_BLOCK} m2");
            assert!(!receipt["zones"].as_array().unwrap().is_empty());
            assert_eq!(receipt["calibration"]["sha256"].as_str().unwrap(), format!("{:x}", Sha256::digest(CALIBRATION.as_bytes())));
        }
    }

    /// A table without one town is another calibration: the same seed makes another city, and
    /// its receipt records the town left out.
    #[test]
    fn a_held_out_table_makes_another_city() {
        let mut v: serde_json::Value = serde_json::from_str(CALIBRATION).unwrap();
        let town = v["families"]["compact"]["towns"][0].as_str().unwrap().to_string();
        for band in v["families"]["compact"]["tiles_by_band"].as_array_mut().unwrap() {
            band.as_array_mut().unwrap().retain(|t| t["town"] != town.as_str());
        }
        v["excluded"] = serde_json::json!([town]);
        let other = serde_json::to_string(&v).unwrap();
        let (a, _) = generate_with(CALIBRATION, "compact", "flat", 12_000., 11, 100_000, 1.).unwrap();
        let (b, rb) = generate_with(&other, "compact", "flat", 12_000., 11, 100_000, 1.).unwrap();
        assert_ne!(a["identity"], b["identity"]);
        assert_eq!(rb["calibration"]["excluded"][0].as_str(), Some(town.as_str()));
    }

    #[test]
    fn empty_lists_are_filled_from_the_family_or_refused() {
        let cal = calibration(CALIBRATION).unwrap();
        let fam = &cal.families["compact"];
        let mut t = fam.tiles_by_band.iter().flatten().next().unwrap().clone();
        t.dead_end_length_q.clear();
        t.dead_ends_per_km2 = 0.;
        let (done, lists, lengths) = completed(&t, fam);
        assert!(!lists && lengths);
        assert_eq!(done.dead_end_length_q, fam.dead_end_length_q);
        let (again, lists, lengths) = completed(&done, fam);
        assert!(!lists && !lengths && again.face_q == done.face_q);
        // a tile may lack a list only where its family has it, and a family needs its own lists
        let mut v: serde_json::Value = serde_json::from_str(CALIBRATION).unwrap();
        v["families"]["compact"]["tiles_by_band"][0][0]["sinuosity_q"] = serde_json::json!([]);
        assert!(calibration(&v.to_string()).is_ok());
        v["families"]["compact"]["sinuosity_q"] = serde_json::json!([]);
        assert!(calibration(&v.to_string()).is_err());
        let mut w: serde_json::Value = serde_json::from_str(CALIBRATION).unwrap();
        w["families"]["mixed"]["stem_q"] = serde_json::json!([]);
        assert!(calibration(&w.to_string()).is_err());
        // one list of tiles for each of the three bands: a band may be empty, not missing
        let mut x: serde_json::Value = serde_json::from_str(CALIBRATION).unwrap();
        x["families"]["gridiron"]["tiles_by_band"][2] = serde_json::json!([]);
        assert!(calibration(&x.to_string()).is_ok());
        x["families"]["gridiron"]["tiles_by_band"].as_array_mut().unwrap().pop();
        assert!(calibration(&x.to_string()).is_err());
    }

    #[test]
    fn a_row_is_planned_from_draws_and_dealt_to_its_pieces() {
        let q = [400., 800., 1600., 3200.];
        let mut rng = Rng::new(5, 1);
        for &(area, first) in &[(9000., 1500.), (1200., 1500.), (50_000., 300.)] {
            let plan = plan_row(area, first, &q, &mut rng);
            assert!((plan.iter().sum::<f64>() - area).abs() < 1e-6 * area);
            assert!(plan.iter().all(|&x| x > 0.));
            if first >= area {
                assert_eq!(plan.len(), 1);
            }
        }
        // three planned blocks, a peeled piece of about the first two
        let (mine, rest) = deal(&[1000., 1100., 900.], 2050., 950.);
        assert_eq!((mine.len(), rest.len()), (2, 1));
        assert!((mine.iter().sum::<f64>() - 2050.).abs() < 1e-9 && (rest[0] - 950.).abs() < 1e-9);
        // never all to one piece
        let (mine, rest) = deal(&[1000., 1000.], 1990., 10.);
        assert_eq!((mine.len(), rest.len()), (1, 1));
        // the count is the one whose sum is closest in ratio: 3 x 1000 for 3400 m2, 4 x 1000 for 3600
        let flat = [1000., 1000.];
        let three = plan_row(3400., 1000., &flat, &mut rng);
        assert!(three.len() == 3 && three.iter().all(|&x| (x - 3400. / 3.).abs() < 1e-9));
        let four = plan_row(3600., 1000., &flat, &mut rng);
        assert!(four.len() == 4 && four.iter().all(|&x| (x - 900.).abs() < 1e-9));
    }

    #[test]
    fn a_refined_district_keeps_its_blocks_compact() {
        // a sanity bound on the planned refine: six square districts of 700 m cut with compact
        // tiles keep their blocks compact (elongation from extents along the frame); the slab
        // regression of the second review shows in held-out cities, not in this setting
        let cal = calibration(CALIBRATION).unwrap();
        let fam = &cal.families["compact"];
        let mut all = vec![];
        for (k, t) in fam.tiles_by_band[0].iter().take(6).enumerate() {
            let (tile, _, _) = completed(t, fam);
            let mut mesh = Mesh::new(700., 0., 3 + k as u64);
            let mut rng = Rng::new(3 + k as u64, 1);
            let (mut done, mut failed) = (vec![], 0usize);
            refine(&mut mesh, 0, 0., &tile, fam, &mut rng, &mut done, &mut failed);
            for &c in &done {
                let ps = mesh.pts(c);
                let e = extents(&ps, centroid(&ps, shoelace(&ps)), 0.);
                let (u, v) = (e[1] - e[0], e[3] - e[2]);
                all.push(u.max(v) / u.min(v));
            }
        }
        all.sort_by(|a, b| a.total_cmp(b));
        let p = |f: f64| all[((all.len() - 1) as f64 * f) as usize];
        eprintln!("ELONG n {} p50 {:.2} p90 {:.2} p99 {:.2} max {:.2}", all.len(), p(0.5), p(0.9), p(0.99), all[all.len() - 1]);
        assert!(p(0.9) < 3.5 && p(0.99) < 8., "elongation p90 {} p99 {}", p(0.9), p(0.99));
    }

    #[test]
    fn refine_follows_the_tile_block_elongation() {
        let cal = calibration(CALIBRATION).unwrap();
        let fam = &cal.families["gridiron"];
        let (base_tile, _, _) = completed(&fam.tiles_by_band[0][0], fam);
        let run_with = |elong_target: f64| -> (f64, f64) {
            let mut tile = base_tile.clone();
            tile.face_q = vec![3500.; 10];
            tile.face_elong_q = vec![elong_target; 10];
            tile.stem_q = vec![0.; 10];
            tile.sinuosity_q = vec![1.; 10];
            let mut all = vec![];
            for seed in 11..17u64 {
                let mut mesh = Mesh::new(600., 0., seed);
                let mut rng = Rng::new(seed, 1);
                let (mut done, mut failed) = (vec![], 0usize);
                refine(&mut mesh, 0, 0., &tile, fam, &mut rng, &mut done, &mut failed);
                for &c in &done {
                    let ps = mesh.pts(c);
                    let e = extents(&ps, centroid(&ps, shoelace(&ps)), 0.);
                    let (u, v) = (e[1] - e[0], e[3] - e[2]);
                    all.push(u.max(v) / u.min(v));
                }
            }
            all.sort_by(|a, b| a.total_cmp(b));
            let p = |f: f64| all[((all.len() - 1) as f64 * f) as usize];
            (p(0.5), p(0.99))
        };
        let (med_low, p99_low) = run_with(1.3);
        let (med_high, p99_high) = run_with(2.6);
        assert!(
            med_high - med_low >= 0.35 && p99_low < 8. && p99_high < 8.,
            "expected higher tile elongation to produce more elongated blocks: low med={med_low:.3} p99={p99_low:.3}, high med={med_high:.3} p99={p99_high:.3}"
        );
    }

    /// The main-road fallbacks are counted: a family without main-cell areas for its bands draws
    /// its own areas, and main-road cells drawn below the smallest district leave cuts that fail.
    #[test]
    fn the_main_road_fallbacks_are_counted() {
        let cal = calibration(CALIBRATION).unwrap();
        let base = cal.families["compact"].clone();
        let radius = 1000. * (100_000. / base.density_per_km2 / PI).sqrt();
        let ledger = |fam: &Family| build(&cal, fam, 12_000., 11, [6000., 6000.], radius, 0., &|_| false).unwrap().fabric.ledger;
        let mut own = base.clone();
        own.main_cell_face_ha_by_band = vec![vec![], vec![], vec![]];
        let l = ledger(&own);
        assert!(l["main_cells_from_family_areas"] > 0, "{l:?}");
        let mut small = own.clone();
        small.main_cell_face_ha_q = vec![0.6; 20];
        let l = ledger(&small);
        assert!(l["main_cells_left_uncut"] > 0, "{l:?}");
        let l = ledger(&base);
        assert_eq!(l["main_cells_from_family_areas"], 0, "{l:?}");
    }

    #[test]
    fn a_sharp_corner_never_cuts_the_network() {
        let mut m = Mesh::new(400., 0., 1);
        let base = m.xy.len() as u32;
        // v, a1, a2, y, x, b1, b2, a3: the street v-x is the only link to the triangle x-b1-b2
        // and meets v-y at 8.5 degrees; v-y can go, v-x cannot
        m.xy.extend([[100., 100.], [60., 200.], [20., 100.], [200., 115.], [200., 100.], [240., 140.], [240., 60.], [230., 200.]]);
        m.adj = vec![vec![]; m.xy.len()];
        let (v, a1, a2, y, x, b1, b2, a3) = (base, base + 1, base + 2, base + 3, base + 4, base + 5, base + 6, base + 7);
        for (p, q) in [(v, a1), (v, a2), (a1, a2), (v, y), (y, a1), (y, a3), (a3, a1), (v, x), (x, b1), (x, b2), (b1, b2)] {
            m.class.insert(Mesh::key(p, q), 0);
            m.adj[p as usize].push(q);
            m.adj[q as usize].push(p);
        }
        assert!(!joined_without(&m, v, x) && joined_without(&m, v, y));
        assert_eq!(open_sharp_corners(&mut m), 1);
        assert!(m.class.contains_key(&Mesh::key(v, x)));
        assert!(!m.class.contains_key(&Mesh::key(v, y)));
        assert!(joined_without(&m, a3, b2));
    }
}
