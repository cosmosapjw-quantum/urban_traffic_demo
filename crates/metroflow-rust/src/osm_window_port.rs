//! Native Rust port of the geometric projection, place selection, tag filtering,
//! and 8-class land-use classification rules from `tools/research/osm_extract.py`
//! and `tools/research/osm_landuse.py`.
//!
//! Pure standard library (zero Python / PyO3 / scientific-Python dependencies).
//! Operates on decoded OSM tag maps and WGS-84 coordinates without touching
//! raw `.osm.pbf` archives or committing raw geometry.

use std::cmp::Ordering;
use std::collections::BTreeMap;

pub const EARTH_M: f64 = 6_371_008.8;

pub const WAY_KEYS: [&str; 4] = ["highway", "railway", "waterway", "natural"];

pub const KEEP_WAY_TAGS: [&str; 16] = [
    "highway",
    "service",
    "access",
    "motor_vehicle",
    "junction",
    "oneway",
    "bridge",
    "tunnel",
    "layer",
    "lanes",
    "area",
    "footway",
    "railway",
    "waterway",
    "natural",
    "water",
];

pub const POINT_HIGHWAY_VALUES: [&str; 3] = [
    "traffic_signals",
    "mini_roundabout",
    "turning_circle",
];

/// Land-use drawing order (later classes override earlier classes where polygons overlap).
pub const LANDUSE_ORDER: [&str; 8] = [
    "farm",
    "forest",
    "residential",
    "commercial",
    "industrial",
    "civic",
    "open",
    "water",
];

#[derive(Clone, Debug, PartialEq)]
pub struct WindowBox {
    pub lat0: f64,
    pub lon0: f64,
    pub cos_lat0: f64,
    pub half_m: f64,
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl WindowBox {
    /// Equirectangular square window with the 400 m extraction margin of `osm_extract.py`.
    pub fn new(lat0: f64, lon0: f64, half_m: f64) -> Option<Self> {
        if !(lat0.is_finite()
            && lon0.is_finite()
            && half_m.is_finite()
            && half_m > 0.0
            && lat0.abs() < 89.5)
        {
            return None;
        }
        let cos_lat0 = lat0.to_radians().cos();
        let dlat = ((half_m + 400.0) / EARTH_M).to_degrees();
        let dlon = dlat / cos_lat0;
        Some(Self {
            lat0,
            lon0,
            cos_lat0,
            half_m,
            west: lon0 - dlon,
            south: lat0 - dlat,
            east: lon0 + dlon,
            north: lat0 + dlat,
        })
    }

    /// Local equirectangular meters `(x, y)` rounded to `decimals` digits using round-half-to-even
    /// (matching Python's built-in `round(val, ndigits)`).
    pub fn local_xy(&self, lon: f64, lat: f64, decimals: u32) -> (f64, f64) {
        let x = EARTH_M * (lon - self.lon0).to_radians() * self.cos_lat0;
        let y = EARTH_M * (lat - self.lat0).to_radians();
        (round_ties_even(x, decimals), round_ties_even(y, decimals))
    }

    pub fn contains_point(&self, lon: f64, lat: f64) -> bool {
        self.west <= lon && lon <= self.east && self.south <= lat && lat <= self.north
    }

    pub fn intersects_bbox(&self, lo: f64, hi: f64, la: f64, ha: f64) -> bool {
        !(hi < self.west || lo > self.east || ha < self.south || la > self.north)
    }
}

/// Round to `decimals` decimal digits with exact single-rounding ties-to-even
/// (matching Python's built-in `round(value, decimals)` without scaling double-rounding).
pub fn round_ties_even(value: f64, decimals: u32) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let y: f64 = format!("{value:.prec$}", prec = decimals as usize)
        .parse()
        .unwrap_or(value);
    if y == 0.0 {
        0.0
    } else {
        y
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceCandidate {
    pub node: i64,
    pub lat: f64,
    pub lon: f64,
    pub place: String,
    pub name: String,
    pub population: Option<String>,
}

fn parse_population(pop: Option<&str>) -> f64 {
    match pop {
        Some(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'.') => {
            s.parse::<f64>().unwrap_or(0.0)
        }
        _ => 0.0,
    }
}

/// Select the primary place node using the exact sort key of `osm_extract.py`:
/// `place=city` before `place=town`, descending numeric population, ascending node ID.
pub fn select_place(candidates: &[PlaceCandidate]) -> Option<&PlaceCandidate> {
    candidates.iter().min_by(|a, b| {
        let a_not_city = a.place != "city";
        let b_not_city = b.place != "city";
        let a_pop = -parse_population(a.population.as_deref());
        let b_pop = -parse_population(b.population.as_deref());
        a_not_city
            .cmp(&b_not_city)
            .then_with(|| a_pop.total_cmp(&b_pop))
            .then_with(|| a.node.cmp(&b.node))
    })
}

/// Way eligibility predicate matching `osm_extract.py` lines 89-91.
pub fn is_retained_way(tags: &BTreeMap<String, String>) -> bool {
    if tags.contains_key("highway") {
        return true;
    }
    if matches!(
        tags.get("railway").map(String::as_str),
        Some("rail" | "light_rail" | "subway" | "tram")
    ) {
        return true;
    }
    if matches!(
        tags.get("waterway").map(String::as_str),
        Some("river" | "canal" | "stream")
    ) {
        return true;
    }
    matches!(
        tags.get("natural").map(String::as_str),
        Some("water" | "coastline")
    )
}

/// Retain only the declared `KEEP_WAY_TAGS` keys from a raw OSM tag map.
pub fn filter_way_tags(tags: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for k in KEEP_WAY_TAGS {
        if let Some(v) = tags.get(k) {
            out.insert(k.to_owned(), v.clone());
        }
    }
    out
}

/// Point node eligibility predicate matching `osm_extract.py` line 80.
pub fn is_retained_point(tags: &BTreeMap<String, String>) -> bool {
    tags.get("highway")
        .is_some_and(|v| POINT_HIGHWAY_VALUES.contains(&v.as_str()))
}

/// 8-class land-use tag classifier matching `osm_landuse.py::classify` precedence verbatim:
/// `water > open > civic > industrial > commercial > residential > forest > farm`.
pub fn classify_landuse(tags: &BTreeMap<String, String>) -> Option<&'static str> {
    let lu = tags.get("landuse").map(String::as_str);
    let le = tags.get("leisure").map(String::as_str);
    let am = tags.get("amenity").map(String::as_str);
    let na = tags.get("natural").map(String::as_str);
    let mm = tags.get("man_made").map(String::as_str);

    if matches!(na, Some("water" | "wetland")) || matches!(lu, Some("reservoir" | "basin")) {
        return Some("water");
    }
    if matches!(
        le,
        Some(
            "park"
                | "garden"
                | "pitch"
                | "playground"
                | "sports_centre"
                | "stadium"
                | "golf_course"
                | "recreation_ground"
                | "nature_reserve"
                | "common"
                | "track"
                | "dog_park"
        )
    ) || matches!(
        lu,
        Some("grass" | "recreation_ground" | "cemetery" | "village_green" | "allotments")
    ) {
        return Some("open");
    }
    if matches!(
        am,
        Some(
            "school"
                | "university"
                | "college"
                | "hospital"
                | "kindergarten"
                | "townhall"
                | "courthouse"
                | "prison"
                | "clinic"
        )
    ) || matches!(lu, Some("education" | "institutional" | "religious" | "military"))
    {
        return Some("civic");
    }
    if matches!(
        lu,
        Some("industrial" | "railway" | "port" | "quarry" | "landfill" | "depot")
    ) || mm == Some("works")
    {
        return Some("industrial");
    }
    if matches!(lu, Some("commercial" | "retail")) || am == Some("marketplace") {
        return Some("commercial");
    }
    if lu == Some("residential") {
        return Some("residential");
    }
    if lu == Some("forest") || matches!(na, Some("wood" | "scrub" | "heath" | "grassland")) {
        return Some("forest");
    }
    if matches!(
        lu,
        Some(
            "farmland"
                | "farmyard"
                | "meadow"
                | "orchard"
                | "vineyard"
                | "greenhouse_horticulture"
                | "plant_nursery"
        )
    ) {
        return Some("farm");
    }
    None
}

/// Precedence rank in `LANDUSE_ORDER` (higher wins when polygons overlap).
pub fn landuse_rank(class_name: &str) -> Option<usize> {
    LANDUSE_ORDER.iter().position(|&c| c == class_name)
}

/// Deterministic comparison of two land-use classes by drawing order.
pub fn compare_landuse_precedence(a: &str, b: &str) -> Option<Ordering> {
    Some(landuse_rank(a)?.cmp(&landuse_rank(b)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    }

    #[test]
    fn equirectangular_window_and_ties_even_rounding_match_python() {
        let w = WindowBox::new(48.4011, 9.9876, 4000.0).unwrap();
        assert_eq!(w.local_xy(9.9876, 48.4011, 2), (0.0, 0.0));
        let (x, y) = w.local_xy(10.0011, 48.4101, 2);
        let expected_x =
            round_ties_even(EARTH_M * (10.0011_f64 - 9.9876).to_radians() * 48.4011_f64.to_radians().cos(), 2);
        let expected_y = round_ties_even(EARTH_M * (48.4101_f64 - 48.4011).to_radians(), 2);
        assert_eq!((x, y), (expected_x, expected_y));
        assert!((x - 996.62).abs() < 0.05, "x={x}");
        assert!((y - 1000.76).abs() < 0.05, "y={y}");
        assert_eq!(round_ties_even(0.625, 2), 0.62);
        assert_eq!(round_ties_even(0.375, 2), 0.38);
        assert_eq!(round_ties_even(1.225, 2), 1.23);
        assert_eq!(round_ties_even(-0.0, 1), 0.0);
        assert!(WindowBox::new(90.0, 0.0, 4000.0).is_none());
        assert!(WindowBox::new(37.0, 127.0, 0.0).is_none());
        assert!(w.contains_point(9.9876, 48.4011));
        assert!(w.intersects_bbox(9.98, 10.0, 48.4, 48.41));
        assert!(!w.intersects_bbox(12.0, 12.1, 48.4, 48.41));
    }

    #[test]
    fn place_selection_prefers_city_then_population_then_node_id() {
        let rows = vec![
            PlaceCandidate {
                node: 10,
                lat: 37.5,
                lon: 127.0,
                place: "town".into(),
                name: "A".into(),
                population: Some("900000".into()),
            },
            PlaceCandidate {
                node: 30,
                lat: 37.5,
                lon: 127.0,
                place: "city".into(),
                name: "A".into(),
                population: Some("100000".into()),
            },
            PlaceCandidate {
                node: 20,
                lat: 37.5,
                lon: 127.0,
                place: "city".into(),
                name: "A".into(),
                population: Some("100000".into()),
            },
        ];
        assert_eq!(select_place(&rows).unwrap().node, 20);
        assert!(select_place(&[]).is_none());
    }

    #[test]
    fn way_point_filtering_and_landuse_precedence_match_osm_scripts() {
        let w = map(&[
            ("highway", "primary"),
            ("lanes", "2"),
            ("name", "Ignored"),
        ]);
        assert!(is_retained_way(&w));
        let kept = filter_way_tags(&w);
        assert_eq!(kept.len(), 2);
        assert!(!kept.contains_key("name"));
        assert!(!is_retained_way(&map(&[("building", "yes")])));
        assert!(is_retained_point(&map(&[("highway", "traffic_signals")])));
        assert!(!is_retained_point(&map(&[("highway", "bus_stop")])));

        // Precedence: water > open > civic > industrial > commercial > residential > forest > farm.
        assert_eq!(
            classify_landuse(&map(&[("natural", "water"), ("leisure", "park")])),
            Some("water")
        );
        assert_eq!(
            classify_landuse(&map(&[("leisure", "park"), ("amenity", "school")])),
            Some("open")
        );
        assert_eq!(
            classify_landuse(&map(&[("amenity", "hospital"), ("landuse", "industrial")])),
            Some("civic")
        );
        assert_eq!(
            classify_landuse(&map(&[("man_made", "works"), ("landuse", "commercial")])),
            Some("industrial")
        );
        assert_eq!(
            classify_landuse(&map(&[("amenity", "marketplace"), ("landuse", "residential")])),
            Some("commercial")
        );
        assert_eq!(
            classify_landuse(&map(&[("landuse", "residential"), ("natural", "wood")])),
            Some("residential")
        );
        assert_eq!(
            classify_landuse(&map(&[("natural", "scrub"), ("landuse", "meadow")])),
            Some("forest")
        );
        assert_eq!(classify_landuse(&map(&[("landuse", "orchard")])), Some("farm"));
        assert_eq!(classify_landuse(&map(&[("building", "yes")])), None);
        assert_eq!(
            compare_landuse_precedence("water", "farm"),
            Some(Ordering::Greater)
        );
    }
}
