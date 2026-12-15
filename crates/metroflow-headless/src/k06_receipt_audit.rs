//! Independent port of the frozen K06 C09 receipt oracle.
//! All source candidates are visited. Only the selected stable subsequences are
//! retained. No production timetable, source constructor, or finite audit import.
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

type R<T> = Result<T, String>;
const Q: u64 = 16_000_000_000;
const HZ: u64 = 32;
const DAY: u64 = 86_400 * HZ;
const ARMS: [&str; 6] = [
    "RobustClear",
    "RobustRed",
    "TightClear",
    "TightRed",
    "ScarceRed",
    "OutOnlyRed",
];
const SOURCE_SHA: &str = "2088b2df7a0bb0503adea24bfcdec196758171d5d52f64f42b03269dcb008bd3";
const HISTORICAL_SHA: &str = "f1099411bba2b56e0c1672b2c5e6db162d5aeded9a4bbb125fbba7c9464f5175";
const DELAY_SHA: &str = "96e70c586082c3f9f29158f54fdc182319a01165785400b15defc5127dfbc7b6";

fn need(ok: bool, context: impl Into<String>) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(context.into())
    }
}
fn array(v: &Value) -> R<&Vec<Value>> {
    v.as_array().ok_or_else(|| "expected array".into())
}
fn text(v: &Value) -> R<&str> {
    v.as_str().ok_or_else(|| "expected string".into())
}
fn boolean(v: &Value) -> R<bool> {
    v.as_bool().ok_or_else(|| "expected boolean".into())
}
fn add(a: u64, b: u64) -> R<u64> {
    a.checked_add(b)
        .ok_or_else(|| "integer addition overflow".into())
}
fn mul(a: u64, b: u64) -> R<u64> {
    a.checked_mul(b)
        .ok_or_else(|| "integer multiplication overflow".into())
}
fn sub(a: u64, b: u64) -> R<u64> {
    a.checked_sub(b)
        .ok_or_else(|| "integer subtraction underflow".into())
}
fn sum(values: impl IntoIterator<Item = u64>) -> R<u64> {
    values.into_iter().try_fold(0, add)
}
fn ticks(seconds: u64) -> R<u64> {
    mul(seconds, HZ)
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn parse(bytes: &[u8]) -> R<Value> {
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}
fn exact_object_keys(v: &Value, keys: &[&str], context: &str) -> R<()> {
    let object = v
        .as_object()
        .ok_or_else(|| format!("{context}: expected object"))?;
    need(
        object.len() == keys.len() && keys.iter().all(|key| object.contains_key(*key)),
        format!("{context}: field set differs from the supported schema"),
    )
}

/// Reconstruct the original registry identity from the already hash-pinned
/// manifest; G06 cross-checks route identity only. K06 hashes path costs rebuilt
/// from the manifest's binary64 arc costs in path order. Archived G06 cost totals
/// predate the float_roundtrip parser change and are not its hash inputs.
/// This sequential nominal sum is a provenance operation, not a threshold
/// certificate; the audit's cost decisions still use outward intervals.
/// No part of the reconstructed digest is read from target.
fn trusted_original_registry(s: &Value, old: &Value) -> R<String> {
    let mut runs = Vec::<([String; 2], u64, String, u64)>::new();
    for row in array(&s["corridors"])? {
        need(array(row)?.len() == 6, "original registry corridor tuple")?;
        runs.push((
            [text(&row[1])?.into(), text(&row[2])?.into()],
            integer(&row[3])?,
            text(&row[0])?.into(),
            mul(integer(&row[4])?, Q)?,
        ));
    }
    runs.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let mut declared_paths = BTreeMap::new();
    for row in array(&s["corridor_routes"])? {
        need(array(row)?.len() == 2, "original registry route tuple")?;
        need(
            declared_paths.insert(text(&row[0])?, &row[1]).is_none(),
            "duplicate original declared route",
        )?;
    }
    let checks = array(&old["original_route_checks"])?;
    need(
        runs.len() == 24 && checks.len() == runs.len() && declared_paths.len() == runs.len(),
        "original registry run/path cardinality",
    )?;
    let mut costs = BTreeMap::new();
    for row in array(&s["route_costs"])? {
        need(array(row)?.len() == 2, "original registry arc cost tuple")?;
        need(
            costs.insert(text(&row[0])?, finite(&row[1])?).is_none(),
            "duplicate original registry arc cost",
        )?;
    }
    let mut encoded_runs = Vec::with_capacity(runs.len());
    let mut encoded_paths = Vec::with_capacity(runs.len());
    for ((od, departure, id, capacity), check) in runs.iter().zip(checks) {
        need(
            check["id"] == json!(id)
                && check["od"] == json!(od)
                && declared_paths
                    .get(id.as_str())
                    .is_some_and(|path| **path == check["path"]),
            "historical original route differs from pinned manifest",
        )?;
        encoded_runs.push(json!({
            "od":od,
            "slot":{"id":id,"departure_s":departure,"capacity_q":capacity}
        }));
        let path = declared_paths[id.as_str()];
        let mut nominal_cost_s = 0.0f64;
        for arc in array(path)? {
            // Deliberately preserve the original manifest -> ordered add -> JSON
            // hash construction. Do not substitute the archived G06 total.
            nominal_cost_s += *costs
                .get(text(arc)?)
                .ok_or("original registry path has no arc cost")?;
        }
        need(
            nominal_cost_s.is_finite(),
            "original registry nominal sum overflow",
        )?;
        encoded_paths.push(json!({
            "id":id,"od":od,"path":path,"nominal_cost_s":nominal_cost_s
        }));
    }
    let payload = json!({
        "manifest_sha256":SOURCE_SHA,"runs":encoded_runs,"paths":encoded_paths
    });
    Ok(sha(
        &serde_json::to_vec(&payload).map_err(|e| e.to_string())?
    ))
}

fn matrix_header(result: &Value, old: &Value, original_registry: &str) -> R<()> {
    exact_object_keys(
        result,
        &[
            "arms",
            "base_ticks_per_second",
            "cut_gate",
            "fleet_gate",
            "k05_delays",
            "model_identity",
            "native_service_unsupported_legs",
            "original",
            "original_registry_sha256",
            "original_transport_ticks",
            "original_v03",
            "quanta_per_person",
            "release_accepted",
            "schedule_gate",
            "schema",
            "scope",
            "source_calendar_legs",
            "source_cohorts",
            "source_sha256",
            "status",
        ],
        "matrix header",
    )?;
    // Successful detailed checks below establish the three scoped gates.
    // They never authorize a release or any claim of dynamic completion.
    let expected = json!({
        "schema":"metroflow_akm3_k06_matrix_v0",
        "status":"CONDITIONAL_TIMETABLE_WITNESS_SCOPED",
        "scope":"fixed dedicated schedules and legal Valley paths, K05 stress samples only; not actual Valley dynamics or unrestricted assignment",
        "model_identity":"akm3-k06-timed-transfer-registry-v0",
        "original_v03":"BLOCKED_UNCHANGED",
        "release_accepted":false,
        "original_transport_ticks":0,
        "quanta_per_person":Q,
        "base_ticks_per_second":HZ,
        "source_sha256":SOURCE_SHA,
        "original_registry_sha256":original_registry,
        "source_cohorts":153036,
        "source_calendar_legs":old["calendar_legs"],
        "native_service_unsupported_legs":old["source_unsupported_legs_native"],
        "schedule_gate":true,"fleet_gate":true,"cut_gate":true
    });
    for (key, wanted) in expected.as_object().unwrap() {
        need(
            result.get(key) == Some(wanted),
            format!("matrix header {key}: unsupported claim, source, unit, or identity"),
        )?;
    }
    Ok(())
}

fn integer(v: &Value) -> R<u64> {
    if let Some(n) = v.as_u64() {
        return Ok(n);
    }
    let f = v.as_f64().ok_or("expected nonnegative integer")?;
    need(
        f.is_finite() && f >= 0.0 && f.fract() == 0.0 && f < 18_446_744_073_709_551_616.0,
        "nonintegral, negative, or overflowing integer",
    )?;
    Ok(f as u64)
}
fn index(v: &Value) -> R<usize> {
    usize::try_from(integer(v)?).map_err(|e| e.to_string())
}
fn finite(v: &Value) -> R<f64> {
    let f = v.as_f64().ok_or("expected finite nonnegative number")?;
    need(f.is_finite() && f >= 0.0, "negative or nonfinite number")?;
    Ok(f)
}
fn ceil_clock(f: f64) -> R<u64> {
    need(
        f.is_finite() && f >= 0.0 && f < 18_446_744_073_709_551_616.0,
        "invalid floating clock",
    )?;
    let c = f.ceil();
    need(c < 18_446_744_073_709_551_616.0, "ceiling clock overflow")?;
    Ok(c as u64)
}

/// Exact nonnegative decimal-to-grams floor; bounded coefficient and exponent.
/// The source is pinned and its 234 values are in the <=3 decimal-place domain.
/// This does not claim arbitrary JSON float/decimal lexical equivalence.
fn decimal_text_grams(s: &str) -> R<u64> {
    need(
        !s.is_empty() && s.len() <= 128 && !s.starts_with('-'),
        "invalid kilogram decimal",
    )?;
    let (mantissa, exponent) = if let Some(i) = s.find(['e', 'E']) {
        (
            &s[..i],
            s[i + 1..]
                .parse::<i32>()
                .map_err(|_| "invalid decimal exponent")?,
        )
    } else {
        (s, 0)
    };
    need(
        (-38..=38).contains(&exponent),
        "decimal exponent outside bounded domain",
    )?;
    let mut coefficient = 0u128;
    let mut fraction_digits = 0i32;
    let mut dot = false;
    let mut before = 0usize;
    let mut after = 0usize;
    for b in mantissa.bytes() {
        if b == b'.' {
            need(!dot, "duplicate decimal point")?;
            dot = true;
        } else {
            need(b.is_ascii_digit(), "invalid decimal digit")?;
            coefficient = coefficient
                .checked_mul(10)
                .and_then(|v| v.checked_add((b - b'0') as u128))
                .ok_or("decimal coefficient overflow")?;
            if dot {
                fraction_digits += 1;
                after += 1;
            } else {
                before += 1;
            }
        }
    }
    need(before > 0 && (!dot || after > 0), "empty decimal component")?;
    let shift = exponent
        .checked_add(3)
        .and_then(|v| v.checked_sub(fraction_digits))
        .ok_or("decimal scale overflow")?;
    let grams = if coefficient == 0 {
        0
    } else if shift >= 0 {
        let power = 10u128
            .checked_pow(shift as u32)
            .ok_or("decimal scale overflow")?;
        coefficient
            .checked_mul(power)
            .ok_or("gram multiplication overflow")?
    } else if shift < -38 {
        0 // denominator >=10^39 is larger than every u128 coefficient.
    } else {
        coefficient
            / 10u128
                .checked_pow((-shift) as u32)
                .ok_or("decimal divisor overflow")?
    };
    u64::try_from(grams).map_err(|_| "gram conversion overflow".into())
}
fn grams(v: &Value) -> R<u64> {
    let number = v.as_number().ok_or("kilograms must be a number")?;
    decimal_text_grams(&number.to_string())
}

fn avx2_available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn product_avx2(base: u32, destination: [u32; 4]) -> [u64; 4] {
    use std::arch::x86_64::*;
    let input = destination.map(u64::from);
    let mut output = [0u64; 4];
    // SAFETY: four initialized u64 lanes, unaligned operations. Each low32
    // operand is exact; their product is strictly below 2^64.
    let a = _mm256_set1_epi64x(i64::from(base));
    let b = _mm256_loadu_si256(input.as_ptr().cast());
    let c = _mm256_mul_epu32(a, b);
    _mm256_storeu_si256(output.as_mut_ptr().cast(), c);
    output
}
fn products(base: u64, destination: [u64; 4], simd: bool) -> R<([u64; 4], bool)> {
    #[cfg(target_arch = "x86_64")]
    if simd && base <= u32::MAX as u64 && destination.iter().all(|d| *d <= u32::MAX as u64) {
        // SAFETY: callers obtain simd only through runtime AVX2 detection.
        return Ok((
            unsafe { product_avx2(base as u32, destination.map(|d| d as u32)) },
            true,
        ));
    }
    let _ = simd;
    let mut out = [0; 4];
    for i in 0..4 {
        out[i] = mul(base, destination[i])?;
    }
    Ok((out, false))
}

#[derive(Clone)]
struct Block {
    id: String,
    node: usize,
}
struct ArcRow {
    id: String,
    from: usize,
    to: usize,
    cost: f64,
}
struct Graph {
    blocks: Vec<Block>,
    block_index: HashMap<String, usize>,
    arcs: Vec<ArcRow>,
    arc_index: HashMap<String, usize>,
    outgoing: Vec<Vec<usize>>,
    next: Vec<Vec<usize>>,
    turns: HashSet<(usize, usize)>,
}
#[derive(Clone, Serialize)]
struct CostDecision {
    context: String,
    path: Vec<String>,
    ride_s: u64,
    lower_s: f64,
    upper_s: f64,
    accepted: bool,
    certified_margin_s: f64,
}
impl Graph {
    fn block(&self, id: &str) -> R<usize> {
        self.block_index
            .get(id)
            .copied()
            .ok_or_else(|| format!("unknown block {id}"))
    }
    fn ids(&self, path: &[usize]) -> Vec<String> {
        path.iter().map(|i| self.arcs[*i].id.clone()).collect()
    }
    fn path(&self, value: &Value) -> R<Vec<usize>> {
        array(value)?
            .iter()
            .map(|v| {
                let id = text(v)?;
                self.arc_index
                    .get(id)
                    .copied()
                    .ok_or_else(|| format!("unknown arc {id}"))
            })
            .collect()
    }
    fn cost(
        &self,
        path: &[usize],
        ride: u64,
        context: String,
        log: &mut Vec<CostDecision>,
    ) -> R<bool> {
        need(
            ride <= (1u64 << 53),
            "ride outside exact integer-to-f64 range",
        )?;
        let (mut lower, mut upper) = (0.0f64, 0.0f64);
        for &i in path {
            let c = self.arcs.get(i).ok_or("arc index outside graph")?.cost;
            let lo = lower + c;
            let hi = upper + c;
            need(
                lo.is_finite() && hi.is_finite(),
                "nominal cost sum overflow",
            )?;
            lower = lo.next_down().max(0.0);
            upper = hi.next_up();
            need(upper.is_finite(), "nominal cost enclosure overflow")?;
        }
        let limit = ride as f64;
        let accepted = if upper <= limit {
            true
        } else if lower > limit {
            false
        } else {
            return Err(format!(
                "ambiguous nominal cost threshold {context}: [{lower},{upper}] versus {ride}"
            ));
        };
        let margin = if accepted {
            limit - upper
        } else {
            lower - limit
        };
        log.push(CostDecision {
            context,
            path: self.ids(path),
            ride_s: ride,
            lower_s: lower,
            upper_s: upper,
            accepted,
            certified_margin_s: margin.next_down().max(0.0),
        });
        Ok(accepted)
    }
    fn check_path(
        &self,
        path: &[usize],
        origin: usize,
        destination: usize,
        ride: u64,
        context: String,
        log: &mut Vec<CostDecision>,
    ) -> R<()> {
        need(!path.is_empty(), "empty directed path")?;
        need(
            self.arcs[path[0]].from == self.blocks[origin].node
                && self.arcs[*path.last().unwrap()].to == self.blocks[destination].node,
            format!("directed path endpoints {context}"),
        )?;
        for pair in path.windows(2) {
            need(
                self.turns.contains(&(pair[0], pair[1]))
                    && self.arcs[pair[0]].to == self.arcs[pair[1]].from,
                format!("illegal directed turn {context}"),
            )?;
        }
        need(
            self.cost(path, ride, context.clone(), log)?,
            format!("nominal path exceeds ride {context}"),
        )
    }
    fn bfs(&self, origin: usize, destination: usize) -> Option<Vec<usize>> {
        let source = self.blocks[origin].node;
        let target = self.blocks[destination].node;
        if source == target {
            return None;
        }
        let mut queue = VecDeque::new();
        let mut seen = vec![false; self.arcs.len()];
        let mut parent = vec![None; self.arcs.len()];
        for &i in &self.outgoing[source] {
            seen[i] = true;
            queue.push_back(i);
        }
        while let Some(i) = queue.pop_front() {
            if self.arcs[i].to == target {
                let mut path = vec![i];
                let mut p = i;
                while let Some(before) = parent[p] {
                    path.push(before);
                    p = before;
                }
                path.reverse();
                return Some(path);
            }
            for &j in &self.next[i] {
                if !seen[j] {
                    seen[j] = true;
                    parent[j] = Some(i);
                    queue.push_back(j);
                }
            }
        }
        None
    }
}

fn graph(s: &Value) -> R<Graph> {
    let mut block_nodes = BTreeMap::<String, String>::new();
    for activity in array(&s["activities"])? {
        need(array(activity)?.len() >= 7, "activity tuple length")?;
        block_nodes.insert(text(&activity[1])?.into(), text(&activity[3])?.into());
    }
    let mut raw_arcs = BTreeMap::<String, (String, String)>::new();
    let mut node_names = BTreeSet::<String>::new();
    for node in block_nodes.values() {
        node_names.insert(node.clone());
    }
    for row in array(&s["route_arcs"])? {
        need(array(row)?.len() == 3, "arc tuple length")?;
        let from = text(&row[1])?.to_owned();
        let to = text(&row[2])?.to_owned();
        node_names.insert(from.clone());
        node_names.insert(to.clone());
        raw_arcs.insert(text(&row[0])?.to_owned(), (from, to));
    }
    let nodes: HashMap<String, usize> = node_names
        .into_iter()
        .enumerate()
        .map(|(i, s)| (s, i))
        .collect();
    let blocks: Vec<Block> = block_nodes
        .into_iter()
        .map(|(id, node)| Block {
            id,
            node: nodes[&node],
        })
        .collect();
    let block_index = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id.clone(), i))
        .collect();
    let mut costs = HashMap::<String, f64>::new();
    for row in array(&s["route_costs"])? {
        need(array(row)?.len() == 2, "cost tuple length")?;
        costs.insert(text(&row[0])?.into(), finite(&row[1])?);
    }
    let mut arcs = Vec::with_capacity(raw_arcs.len());
    for (id, (from, to)) in raw_arcs {
        let cost = *costs.get(&id).ok_or("arc missing nominal cost")?;
        arcs.push(ArcRow {
            id,
            from: nodes[&from],
            to: nodes[&to],
            cost,
        });
    }
    let arc_index: HashMap<String, usize> = arcs
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.clone(), i))
        .collect();
    let mut outgoing = vec![Vec::new(); nodes.len()];
    for (i, a) in arcs.iter().enumerate() {
        outgoing[a.from].push(i);
    }
    let mut ordered_turns = BTreeSet::new();
    for row in array(&s["allowed_turns"])? {
        need(array(row)?.len() == 2, "turn tuple length")?;
        let a = *arc_index
            .get(text(&row[0])?)
            .ok_or("turn source arc missing")?;
        let b = *arc_index
            .get(text(&row[1])?)
            .ok_or("turn destination arc missing")?;
        ordered_turns.insert((a, b));
    }
    let mut next = vec![Vec::new(); arcs.len()];
    for &(a, b) in &ordered_turns {
        next[a].push(b);
    }
    Ok(Graph {
        blocks,
        block_index,
        arcs,
        arc_index,
        outgoing,
        next,
        turns: ordered_turns.into_iter().collect(),
    })
}

#[derive(Clone, Copy)]
struct Activity {
    block: usize,
    native_access: f64,
    access: u64,
}
#[derive(Clone)]
struct GroupPlan {
    od: [usize; 2],
    hub: usize,
    paths: [Vec<usize>; 4],
}
#[derive(Clone)]
struct Cohort {
    id: u64,
    mass: u64,
    out: u64,
    home: u64,
    oa: u64,
    za: u64,
}
#[derive(Clone)]
struct Freight {
    id: String,
    destination: usize,
    grams: u64,
}
struct Choice {
    request: usize,
    paths: [Vec<usize>; 2],
}
#[derive(Clone)]
struct Slot {
    depart: u64,
    id: String,
    capacity: u64,
    ordinal: usize,
}
struct SourceFold {
    candidates: u64,
    cohorts: u64,
    mass: u64,
    selected: Vec<Vec<Cohort>>,
    compatible: u64,
    supported: u64,
    direct_ceiling: u64,
    outward_ceiling: u64,
    simd_batches: u64,
    scalar_batches: u64,
}
fn activities(c: &Value, s: &Value, g: &Graph) -> R<Vec<Option<Activity>>> {
    let mut acts = HashMap::<String, Activity>::new();
    for row in array(&s["activities"])? {
        let native = finite(&row[6])?;
        let mut access = native;
        for entry in array(&row[5])? {
            access = access.max(finite(&entry[0])?);
        }
        acts.insert(
            text(&row[0])?.to_owned(),
            Activity {
                block: g.block(text(&row[1])?)?,
                native_access: native,
                access: ceil_clock(access)?,
            },
        );
    }
    array(&c["labels"])?
        .iter()
        .map(|label| Ok(acts.get(text(label)?).copied()))
        .collect()
}
fn activity(acts: &[Option<Activity>], i: usize) -> R<Activity> {
    acts.get(i)
        .and_then(|a| *a)
        .ok_or_else(|| format!("activity label {i} unavailable"))
}
fn group_plans(old: &Value, g: &Graph, log: &mut Vec<CostDecision>) -> R<Vec<GroupPlan>> {
    let groups = array(&old["alternative"]["selected_groups"])?;
    need(
        groups.len() == 12,
        "historical selected groups must contain 12",
    )?;
    let mut result = Vec::with_capacity(12);
    let mut used = HashSet::new();
    for (group_index, group) in groups.iter().enumerate() {
        need(
            array(&group["od"])?.len() == 2,
            "historical group OD length",
        )?;
        let od = [
            g.block(text(&group["od"][0])?)?,
            g.block(text(&group["od"][1])?)?,
        ];
        need(used.insert(od), "duplicate selected group OD")?;
        let a = g.path(&group["outward"]["path"])?;
        let b = g.path(&group["home"]["path"])?;
        need(
            a.len() >= 2 && b.len() >= 2,
            "hub requires two nonempty path segments",
        )?;
        let mut found = None;
        for (hub, block) in g.blocks.iter().enumerate() {
            if od.contains(&hub) {
                continue;
            }
            let ia = a[..a.len() - 1]
                .iter()
                .position(|i| g.arcs[*i].to == block.node);
            let ib = b[..b.len() - 1]
                .iter()
                .position(|i| g.arcs[*i].to == block.node);
            if let (Some(i), Some(j)) = (ia, ib) {
                let paths = [
                    a[..i + 1].to_vec(),
                    a[i + 1..].to_vec(),
                    b[..j + 1].to_vec(),
                    b[j + 1..].to_vec(),
                ];
                let mut eligible = true;
                for (leg, p) in paths.iter().enumerate() {
                    if !g.cost(
                        p,
                        1800,
                        format!("hub_candidate:{group_index}:{}:{leg}", block.id),
                        log,
                    )? {
                        eligible = false;
                        break;
                    }
                }
                if eligible {
                    for (leg, (u, v)) in [(od[0], hub), (hub, od[1]), (od[1], hub), (hub, od[0])]
                        .into_iter()
                        .enumerate()
                    {
                        g.check_path(
                            &paths[leg],
                            u,
                            v,
                            1800,
                            format!("hub_selected:{group_index}:{leg}"),
                            log,
                        )?;
                    }
                    found = Some(GroupPlan { od, hub, paths });
                    break;
                }
            }
        }
        result.push(found.ok_or_else(|| format!("no legal common hub for group {group_index}"))?);
    }
    Ok(result)
}

fn source_fold(
    c: &Value,
    s: &Value,
    g: &Graph,
    acts: &[Option<Activity>],
    groups: &[GroupPlan],
    simd: bool,
) -> R<SourceFold> {
    let mut slots = BTreeMap::<[usize; 2], Vec<Slot>>::new();
    let corridors = array(&s["corridors"])?;
    let mut capacity = Vec::with_capacity(corridors.len());
    for (i, row) in corridors.iter().enumerate() {
        need(array(row)?.len() >= 6, "corridor tuple length")?;
        let od = [g.block(text(&row[1])?)?, g.block(text(&row[2])?)?];
        let cap = mul(integer(&row[4])?, Q)?;
        capacity.push(cap);
        slots.entry(od).or_default().push(Slot {
            depart: integer(&row[3])?,
            id: text(&row[0])?.into(),
            capacity: cap,
            ordinal: i,
        });
    }
    for values in slots.values_mut() {
        values.sort_by(|a, b| (a.depart, &a.id).cmp(&(b.depart, &b.id)));
    }
    need(
        slots.len() == 4 && slots.keys().all(|od| !slots.contains_key(&[od[1], od[0]])),
        "original directed OD contract",
    )?;
    need(
        sum(capacity.iter().copied())? == mul(960, Q)?,
        "original run capacity",
    )?;
    let mut assigned = vec![0u64; corridors.len()];
    let mut outward = vec![0u64; corridors.len()];
    let mut laws = HashSet::new();
    for row in array(&c["laws"])? {
        need(array(row)?.len() >= 4, "intrazonal law tuple length")?;
        laws.insert((index(&row[0])?, index(&row[1])?, index(&row[2])?));
    }
    let group_index: HashMap<[usize; 2], usize> =
        groups.iter().enumerate().map(|(i, g)| (g.od, i)).collect();
    let mut out = SourceFold {
        candidates: 0,
        cohorts: 0,
        mass: 0,
        selected: vec![Vec::new(); 12],
        compatible: 0,
        supported: 0,
        direct_ceiling: 0,
        outward_ceiling: 0,
        simd_batches: 0,
        scalar_batches: 0,
    };
    let profiles = array(&c["profiles"])?;
    let targets = array(&c["targets"])?;
    let mut next_id = 0u64;
    for home in array(&c["homes"])? {
        need(array(home)?.len() == 3, "home tuple length")?;
        let h = index(&home[0])?;
        let home_mass = integer(&home[1])?;
        let origin = activity(acts, h)?;
        for target in targets {
            need(array(target)?.len() == 7, "target tuple length")?;
            let purpose = index(&target[0])?;
            let po = index(&target[1])?;
            let pr = index(&target[2])?;
            let total = integer(&target[3])?;
            need(
                integer(&target[4])? == 40000 && !boolean(&target[5])?,
                "original target support",
            )?;
            let out_time = integer(&profiles.get(po).ok_or("out profile index")?[0][1])?;
            let home_time = integer(&profiles.get(pr).ok_or("home profile index")?[0][1])?;
            need(
                out_time <= (1u64 << 53) && home_time <= (1u64 << 53),
                "profile clock exact-f64 domain",
            )?;
            let destinations = array(&target[6])?;
            let base = mul(total, home_mass)?;
            for chunk in destinations.chunks(4) {
                let mut ds = [0u64; 4];
                let mut labels = [0usize; 4];
                for (lane, row) in chunk.iter().enumerate() {
                    need(array(row)?.len() == 2, "destination tuple length")?;
                    labels[lane] = index(&row[0])?;
                    ds[lane] = integer(&row[1])?;
                }
                let (masses, used_simd) = products(base, ds, simd)?;
                if used_simd {
                    out.simd_batches = add(out.simd_batches, 1)?;
                } else {
                    out.scalar_batches = add(out.scalar_batches, 1)?;
                }
                for lane in 0..chunk.len() {
                    out.candidates = add(out.candidates, 1)?;
                    let mass = masses[lane];
                    if mass == 0 {
                        continue;
                    }
                    let destination = activity(acts, labels[lane])?;
                    let id = add(next_id, 1)?;
                    next_id = add(next_id, 3)?;
                    out.cohorts = add(out.cohorts, 1)?;
                    out.mass = add(out.mass, mass)?;
                    let od = [origin.block, destination.block];
                    for (pair, ready, is_out) in [
                        (
                            od,
                            ceil_clock(out_time as f64 + origin.native_access)?,
                            true,
                        ),
                        (
                            [od[1], od[0]],
                            ceil_clock(home_time as f64 + destination.native_access)?,
                            false,
                        ),
                    ] {
                        if let Some(runs) = slots.get(&pair) {
                            out.compatible = add(out.compatible, mass)?;
                            if let Some(run) = runs.iter().find(|r| r.depart >= ready) {
                                assigned[run.ordinal] = add(assigned[run.ordinal], mass)?;
                                out.supported = add(out.supported, 1)?;
                                if is_out {
                                    outward[run.ordinal] = add(outward[run.ordinal], mass)?;
                                }
                            }
                        }
                    }
                    if !laws.contains(&(h, labels[lane], purpose)) {
                        if let Some(&i) = group_index.get(&od) {
                            out.selected[i].push(Cohort {
                                id,
                                mass,
                                out: out_time,
                                home: home_time,
                                oa: origin.access,
                                za: destination.access,
                            });
                        }
                    }
                }
            }
        }
        next_id = add(next_id, integer(&home[2])?)?;
    }
    for runs in slots.values() {
        for run in runs {
            out.direct_ceiling = add(out.direct_ceiling, assigned[run.ordinal].min(run.capacity))?;
            out.outward_ceiling = add(out.outward_ceiling, outward[run.ordinal].min(run.capacity))?;
        }
    }
    need(
        out.candidates == 153036 && out.cohorts == 153036 && mul(2, out.mass)? == mul(30000, Q)?,
        "complete source cohort count or mass mismatch",
    )?;
    need(
        out.selected.iter().map(Vec::len).sum::<usize>() == 36,
        "selected source cohort count",
    )?;
    need(
        out.compatible == 26_831_400_000
            && out.supported == 18
            && out.direct_ceiling == 26_831_400_000
            && out.outward_ceiling == 8_988_060_000,
        "original direct-service reconstructed totals",
    )?;
    Ok(out)
}

fn freight_source(
    c: &Value,
    s: &Value,
    g: &Graph,
    acts: &[Option<Activity>],
    log: &mut Vec<CostDecision>,
) -> R<(usize, Vec<Freight>, Vec<Choice>, BTreeMap<String, String>)> {
    let depot = g.block(text(&s["depot_block_id"])?)?;
    let node_name = text(&s["depot_node_or_None"])?;
    let activity_node = array(&s["activities"])?
        .iter()
        .filter(|a| a[1].as_str() == Some(g.blocks[depot].id.as_str()))
        .last()
        .ok_or("depot activity unavailable")?;
    need(text(&activity_node[3])? == node_name, "depot node mismatch")?;
    let mut requests = Vec::new();
    for row in array(&c["freight"])? {
        need(array(row)?.len() == 3, "freight tuple length")?;
        requests.push(Freight {
            id: text(&row[0])?.into(),
            destination: activity(acts, index(&row[1])?)?.block,
            grams: grams(&row[2])?,
        });
    }
    need(
        requests.len() == 234 && sum(requests.iter().map(|r| r.grams))? == 1_000_000,
        "source freight count or gram total",
    )?;
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by(|a, b| {
        requests[*b]
            .grams
            .cmp(&requests[*a].grams)
            .then_with(|| requests[*a].id.cmp(&requests[*b].id))
    });
    let mut choices = Vec::with_capacity(8);
    let mut rejected = BTreeMap::new();
    for i in order {
        if choices.len() == 8 {
            break;
        }
        let request = &requests[i];
        let a = g.bfs(depot, request.destination);
        let b = g.bfs(request.destination, depot);
        let mut selected = false;
        if let (Some(a), Some(b)) = (a, b) {
            if g.cost(
                &a,
                900,
                format!("freight_candidate:{}:out", request.id),
                log,
            )? && g.cost(
                &b,
                900,
                format!("freight_candidate:{}:return", request.id),
                log,
            )? {
                choices.push(Choice {
                    request: i,
                    paths: [a, b],
                });
                selected = true;
            }
        }
        if !selected {
            rejected.insert(request.id.clone(), "NO_LEGAL_FIXED_SLOT_PATH".into());
        }
    }
    need(
        choices.len() == 8,
        "fewer than eight selected freight requests",
    )?;
    Ok((depot, requests, choices, rejected))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delay {
    red: bool,
    completed: u64,
    max_ticks: u64,
    trace_sha256: String,
}
fn delay_evidence(previous: &Value) -> R<[Delay; 2]> {
    let mut found: [Option<Delay>; 2] = [None, None];
    for row in array(&previous["network_rows"])? {
        if integer(&row["spec"]["segments"])? == 4 && integer(&row["spec"]["step"])? == 1 {
            let red = boolean(&row["spec"]["red"])?;
            let physical = &row["physical"];
            let mut completed = 0;
            let mut maximum = 0;
            for owner in array(&physical["progress"])? {
                if !owner["arrival"].is_null() {
                    maximum = maximum.max(sub(
                        integer(&owner["arrival"])?,
                        integer(&owner["released"])?,
                    )?);
                    completed = add(completed, 1)?;
                }
            }
            need(
                completed > 0 && found[usize::from(red)].is_none(),
                "missing or duplicate K05 delay row",
            )?;
            found[usize::from(red)] = Some(Delay {
                red,
                completed,
                max_ticks: maximum,
                trace_sha256: text(&physical["trace_sha256"])?.into(),
            });
        }
    }
    let [clear, red] = found;
    let result = [
        clear.ok_or("missing clear delay")?,
        red.ok_or("missing red delay")?,
    ];
    need(
        result[0].max_ticks == 270 && result[1].max_ticks == 846,
        "K05 completed-owner delay maximum",
    )?;
    Ok(result)
}

/// Field declarations deliberately reproduce the independent Python reorder
/// contract. These types do not reuse the production Registry representation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Connection {
    id: String,
    vehicle: String,
    from: String,
    to: String,
    depart: u64,
    scheduled_arrive: u64,
    arrive: u64,
    seat_q: u64,
    cargo_g: u64,
    path: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    od: [String; 2],
    hub: String,
    connections: Vec<Connection>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fleet {
    vehicle: String,
    initial_stop: String,
    final_stop: String,
    runs: usize,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    schema: String,
    arm: String,
    original_registry_sha256: String,
    source_sha256: String,
    delay: Delay,
    groups: Vec<Group>,
    freight_connections: Vec<Connection>,
    fleet: Vec<Fleet>,
}
fn registry_digest(r: &Registry) -> R<String> {
    Ok(sha(&serde_json::to_vec(r).map_err(|e| e.to_string())?))
}
struct Context {
    graph: Graph,
    groups: Vec<GroupPlan>,
    source: SourceFold,
    depot: usize,
    requests: Vec<Freight>,
    choices: Vec<Choice>,
    rejected: BTreeMap<String, String>,
    delays: [Delay; 2],
    dwell: u64,
    decisions: Vec<CostDecision>,
}
fn connection(
    c: &Context,
    id: String,
    vehicle: String,
    origin: usize,
    destination: usize,
    depart_s: u64,
    ride_s: u64,
    delay: u64,
    seats: u64,
    cargo: u64,
    path: &[usize],
    log: &mut Vec<CostDecision>,
) -> R<Connection> {
    c.graph.check_path(
        path,
        origin,
        destination,
        ride_s,
        format!("connection:{id}"),
        log,
    )?;
    let scheduled = ticks(add(depart_s, ride_s)?)?;
    Ok(Connection {
        id,
        vehicle,
        from: c.graph.blocks[origin].id.clone(),
        to: c.graph.blocks[destination].id.clone(),
        depart: ticks(depart_s)?,
        scheduled_arrive: scheduled,
        arrive: add(scheduled, delay)?,
        seat_q: seats,
        cargo_g: cargo,
        path: c.graph.ids(path),
    })
}
fn legal_change(a: &Connection, b: &Connection) -> bool {
    a.to == b.from
        && b.depart
            .checked_sub(a.arrive)
            .is_some_and(|lag| lag >= 5 * HZ)
}

#[derive(Default, Clone, Serialize)]
struct Checks {
    passenger_cohort_eligibility: u64,
    group_cut_checks: u64,
    assigned_owner_rows: u64,
    cargo_rows: u64,
    directed_connections: u64,
    road_arcs: u64,
    fleet_successor_checks: u64,
}
impl Checks {
    fn combine(&mut self, b: &Self) -> R<()> {
        self.passenger_cohort_eligibility = add(
            self.passenger_cohort_eligibility,
            b.passenger_cohort_eligibility,
        )?;
        self.group_cut_checks = add(self.group_cut_checks, b.group_cut_checks)?;
        self.assigned_owner_rows = add(self.assigned_owner_rows, b.assigned_owner_rows)?;
        self.cargo_rows = add(self.cargo_rows, b.cargo_rows)?;
        self.directed_connections = add(self.directed_connections, b.directed_connections)?;
        self.road_arcs = add(self.road_arcs, b.road_arcs)?;
        self.fleet_successor_checks = add(self.fleet_successor_checks, b.fleet_successor_checks)?;
        Ok(())
    }
}
struct ArmResult {
    row: Value,
    checks: Checks,
    decisions: Vec<CostDecision>,
}

fn audit_arm(c: &Context, i: usize, row: &Value, original_registry: &str) -> R<ArmResult> {
    let arm = ARMS[i];
    exact_object_keys(
        row,
        &["arm", "exact_scan_equal", "index_work", "receipt"],
        "arm summary",
    )?;
    need(text(&row["arm"])? == arm, format!("arm {i} name/order"))?;
    need(
        boolean(&row["exact_scan_equal"])?
            && row["index_work"]
                == json!({
                    "inspected":c.source.candidates,
                    "matched_entries":c.source.selected.iter().map(Vec::len).sum::<usize>()
                }),
        "arm scan/index summary",
    )?;
    let receipt = &row["receipt"];
    exact_object_keys(
        receipt,
        &[
            "actual_cargo_delivered_g",
            "actual_completed_trip_q",
            "bus_physical_vehicles",
            "conditional_only",
            "freight",
            "original_runs_retained_not_used",
            "original_unchanged",
            "other_modes",
            "passenger",
            "registry",
            "registry_sha256",
        ],
        "receipt summary",
    )?;
    exact_object_keys(
        &receipt["freight"],
        &[
            "conditional_assigned_g",
            "physical_trucks",
            "requested_g",
            "rows",
            "scope",
            "selected",
            "source_rows",
            "unassigned_g",
        ],
        "freight summary",
    )?;
    let registry: Registry = serde_json::from_value(receipt["registry"].clone())
        .map_err(|e| format!("registry shape {arm}: {e}"))?;
    need(
        registry.groups.len() == 12,
        "registry group cardinality must be 12",
    )?;
    let passenger_groups = array(&receipt["passenger"]["groups"])?;
    need(
        passenger_groups.len() == 12,
        "passenger group cardinality must be 12",
    )?;
    let cargo_rows = array(&receipt["freight"]["rows"])?;
    need(cargo_rows.len() == 234, "cargo row cardinality must be 234")?;
    need(
        registry.freight_connections.len() == 16 && registry.fleet.len() == 25,
        "freight connection or fleet cardinality",
    )?;
    let red = !matches!(arm, "RobustClear" | "TightClear");
    let delay = &c.delays[usize::from(red)];
    let gap = if arm.starts_with("Tight") { 20 } else { 60 };
    let seats = mul(if arm == "ScarceRed" { 5 } else { 40 }, Q)?;
    let out_only = arm == "OutOnlyRed";
    need(
        registry.schema == "akm3-k06-timed-transfer-registry-v0"
            && registry.arm == arm
            && registry.source_sha256 == SOURCE_SHA
            && registry.delay == *delay
            && registry.original_registry_sha256 == original_registry,
        "registry provenance/delay",
    )?;
    let digest = registry_digest(&registry)?;
    need(
        text(&receipt["registry_sha256"])? == digest,
        "registry digest mismatch",
    )?;
    let mut checks = Checks::default();
    let mut log = Vec::new();
    let mut runs = Vec::<Connection>::new();
    let mut passenger_expected = Vec::with_capacity(12);
    let (mut full, mut outward_total, mut selected_mass) = (0u64, 0u64, 0u64);
    for j in 0..12 {
        let plan = &c.groups[j];
        let od = plan.od;
        let prefix = format!("k06-g{:02}", j + 1);
        let endpoints = [
            (od[0], plan.hub),
            (plan.hub, od[1]),
            (od[1], plan.hub),
            (plan.hub, od[0]),
        ];
        let departures = [43200, add(45000, gap)?, 75600, add(77400, gap)?];
        let mut connections = Vec::with_capacity(4);
        for leg in 0..if out_only { 2 } else { 4 } {
            let vehicle = format!("{prefix}-{}", if matches!(leg, 0 | 3) { "A" } else { "B" });
            connections.push(connection(
                c,
                format!("{prefix}-{leg}"),
                vehicle,
                endpoints[leg].0,
                endpoints[leg].1,
                departures[leg],
                1800,
                delay.max_ticks,
                seats,
                0,
                &plan.paths[leg],
                &mut log,
            )?);
        }
        let expected_group = Group {
            od: [
                c.graph.blocks[od[0]].id.clone(),
                c.graph.blocks[od[1]].id.clone(),
            ],
            hub: c.graph.blocks[plan.hub].id.clone(),
            connections: connections.clone(),
        };
        need(
            registry.groups[j] == expected_group,
            format!("passenger registry group {j}"),
        )?;
        let cohorts = &c.source.selected[j];
        let mut eligible = Vec::new();
        let mut out_mass = 0;
        for cohort in cohorts {
            let out_end = add(connections[1].arrive, ticks(cohort.za)?)?;
            let outbound = ticks(add(cohort.out, cohort.oa)?)? <= connections[0].depart
                && legal_change(&connections[0], &connections[1])
                && out_end <= DAY;
            if outbound {
                out_mass = add(out_mass, cohort.mass)?;
            }
            if !out_only {
                let ready = add(
                    ticks(cohort.home)?.max(add(out_end, ticks(c.dwell)?.max(1))?),
                    ticks(cohort.za)?,
                )?;
                let end = add(connections[3].arrive, ticks(cohort.oa)?)?;
                if outbound
                    && ready <= connections[2].depart
                    && connections[2].depart > out_end
                    && legal_change(&connections[2], &connections[3])
                    && end <= DAY
                {
                    eligible.push((cohort, out_end, end));
                }
            }
        }
        let full_mass = sum(eligible.iter().map(|(x, _, _)| x.mass))?;
        let bound = if out_only { 0 } else { full_mass.min(seats) };
        let mut left = bound;
        let mut allocations = Vec::new();
        let mut assigned = Vec::<[u64; 2]>::new();
        for (owner, out_arrival, home_arrival) in eligible {
            let q = left.min(owner.mass);
            if q > 0 {
                allocations.push(json!({"cohort_id":owner.id,"mass_q":q,
                    "out_arrival_tick":out_arrival,"home_arrival_tick":home_arrival}));
                assigned.push([owner.id, q]);
            }
            left = sub(left, q)?;
        }
        need(left == 0, "cut construction incomplete")?;
        let out_upper = out_mass.min(seats);
        full = add(full, bound)?;
        outward_total = add(outward_total, out_upper)?;
        let demand = sum(cohorts.iter().map(|x| x.mass))?;
        selected_mass = add(selected_mass, demand)?;
        let run_load: Vec<Value> = connections.iter().map(|r| json!([r.id, bound])).collect();
        need(
            connections.iter().all(|r| bound <= r.seat_q),
            "passenger run over capacity",
        )?;
        let expected = json!({
            "od":expected_group.od,"cohort_count":cohorts.len(),"demand_q":demand,
            "cut":{"outbound_eligible_q":out_mass,"full_eligible_q":full_mass,
                "outbound_upper_q":out_upper,"full_cut_q":bound,"assigned":assigned},
            "allocations":allocations,"run_load_q":run_load
        });
        need(
            passenger_groups[j] == expected,
            format!("passenger allocation/cut group {j}"),
        )?;
        checks.passenger_cohort_eligibility =
            add(checks.passenger_cohort_eligibility, cohorts.len() as u64)?;
        checks.group_cut_checks = add(checks.group_cut_checks, 1)?;
        checks.assigned_owner_rows = add(
            checks.assigned_owner_rows,
            array(&expected["allocations"])?.len() as u64,
        )?;
        passenger_expected.push(expected);
        runs.extend(connections);
    }
    let requested = mul(30000, Q)?;
    let trips = mul(2, full)?;
    let expected_passenger = json!({
        "groups":passenger_expected,"source_cohorts":153036,"source_trip_q":requested,
        "conditional_chain_q":full,"conditional_trip_q":trips,"unallocated_trip_q":sub(requested,trips)?,
        "outbound_relaxed_q":outward_total,"selected_group_mass_q":selected_mass
    });
    need(
        receipt["passenger"] == expected_passenger,
        "passenger complete totals",
    )?;

    let mut freight_connections = Vec::with_capacity(16);
    let mut chosen = HashMap::<String, usize>::new();
    for (slot, choice) in c.choices.iter().enumerate() {
        let request = &c.requests[choice.request];
        let depart = add(57660, mul(1920, slot as u64)?)?;
        freight_connections.push(connection(
            c,
            format!("k06-f{slot:02}-load"),
            "k06-truck".into(),
            c.depot,
            request.destination,
            depart,
            900,
            delay.max_ticks,
            0,
            1_000_000,
            &choice.paths[0],
            &mut log,
        )?);
        freight_connections.push(connection(
            c,
            format!("k06-f{slot:02}-return"),
            "k06-truck".into(),
            request.destination,
            c.depot,
            add(depart, 960)?,
            900,
            delay.max_ticks,
            0,
            0,
            &choice.paths[1],
            &mut log,
        )?);
        need(
            chosen.insert(request.id.clone(), slot).is_none(),
            "duplicate selected freight ID",
        )?;
    }
    need(
        registry.freight_connections == freight_connections,
        "freight registry connections",
    )?;
    let mut cargo = 0u64;
    for (request, actual) in c.requests.iter().zip(cargo_rows) {
        let expected_request = json!({"id":request.id,"destination":c.graph.blocks[request.destination].id,"grams":request.grams});
        need(
            actual["request"] == expected_request,
            "freight request identity",
        )?;
        need(
            add(
                integer(&actual["assigned_g"])?,
                integer(&actual["unassigned_g"])?,
            )? == request.grams,
            "freight ledger conservation",
        )?;
        if let Some(&slot) = chosen.get(&request.id) {
            exact_object_keys(
                actual,
                &[
                    "request",
                    "status",
                    "assigned_g",
                    "unassigned_g",
                    "loaded_run",
                    "empty_return_run",
                    "arrival_tick",
                ],
                "selected freight row",
            )?;
            let loaded = &freight_connections[2 * slot];
            let empty = &freight_connections[2 * slot + 1];
            need(
                integer(&actual["assigned_g"])? == request.grams
                    && text(&actual["loaded_run"])? == loaded.id
                    && text(&actual["empty_return_run"])? == empty.id
                    && integer(&actual["arrival_tick"])? == loaded.arrive
                    && text(&actual["status"])? == "CONDITIONAL_SERVICE_NODE_DELIVERY",
                "freight assignment witness",
            )?;
            cargo = add(cargo, request.grams)?;
        } else {
            exact_object_keys(
                actual,
                &["request", "status", "assigned_g", "unassigned_g"],
                "unselected freight row",
            )?;
            let status = c
                .rejected
                .get(&request.id)
                .map(String::as_str)
                .unwrap_or("UNSELECTED_LOWER_PRIORITY_NOT_ROUTE_CHECKED");
            need(
                integer(&actual["assigned_g"])? == 0 && text(&actual["status"])? == status,
                "unselected freight disposition",
            )?;
        }
        checks.cargo_rows = add(checks.cargo_rows, 1)?;
    }
    let freight = &receipt["freight"];
    need(
        integer(&freight["requested_g"])? == 1_000_000
            && integer(&freight["conditional_assigned_g"])? == cargo
            && integer(&freight["unassigned_g"])? == sub(1_000_000, cargo)?
            && integer(&freight["physical_trucks"])? == 1
            && integer(&freight["source_rows"])? == c.requests.len() as u64
            && integer(&freight["selected"])? == c.choices.len() as u64
            && text(&freight["scope"])?
                == "conditional service-node delivery, no doorstep or actual traffic completion",
        "freight complete totals/scope",
    )?;
    runs.extend(freight_connections);
    let mut run_ids = HashSet::new();
    let mut fleet = BTreeMap::<String, Vec<&Connection>>::new();
    for run in &runs {
        need(run_ids.insert(run.id.as_str()), "duplicate connection ID")?;
        need(
            run.depart < run.scheduled_arrive
                && run.scheduled_arrive <= run.arrive
                && run.arrive <= DAY,
            "connection clock range",
        )?;
        need(
            run.seat_q == 0 || run.cargo_g == 0,
            "mixed passenger/cargo connection",
        )?;
        fleet.entry(run.vehicle.clone()).or_default().push(run);
        checks.directed_connections = add(checks.directed_connections, 1)?;
        checks.road_arcs = add(checks.road_arcs, run.path.len() as u64)?;
    }
    let mut expected_fleet = Vec::with_capacity(fleet.len());
    for (vehicle, mut vehicle_runs) in fleet {
        vehicle_runs.sort_by(|a, b| (a.depart, &a.id).cmp(&(b.depart, &b.id)));
        for pair in vehicle_runs.windows(2) {
            need(
                legal_change(pair[0], pair[1]),
                format!("fleet successor {vehicle}"),
            )?;
            checks.fleet_successor_checks = add(checks.fleet_successor_checks, 1)?;
        }
        expected_fleet.push(Fleet {
            vehicle,
            initial_stop: vehicle_runs[0].from.clone(),
            final_stop: vehicle_runs.last().unwrap().to.clone(),
            runs: vehicle_runs.len(),
        });
    }
    need(
        expected_fleet.len() == 25 && registry.fleet == expected_fleet,
        "fleet location/itinerary",
    )?;
    need(
        integer(&receipt["actual_completed_trip_q"])? == 0
            && integer(&receipt["actual_cargo_delivered_g"])? == 0
            && boolean(&receipt["conditional_only"])?
            && boolean(&receipt["original_unchanged"])?
            && integer(&receipt["original_runs_retained_not_used"])? == 24
            && integer(&receipt["bus_physical_vehicles"])?
                == expected_fleet
                    .iter()
                    .filter(|vehicle| vehicle.vehicle != "k06-truck")
                    .count() as u64,
        "conditional-only completion boundary or receipt summary",
    )?;
    need(
        receipt["other_modes"]
            == json!({"car_person_trips_unassessed":72000,"noncar_person_trips_unassessed":18000}),
        "unassessed mode contract",
    )?;
    Ok(ArmResult {
        row: json!({"arm":arm,"chain_q":full,"trip_q":trips,"cargo_g":cargo,"registry_sha256":digest}),
        checks,
        decisions: log,
    })
}

struct Report {
    compatible: Value,
    coverage: Value,
}
fn run(
    manifest: &[u8],
    historical: &[u8],
    delays: &[u8],
    target: &[u8],
    workers: usize,
    mode: &str,
) -> R<Report> {
    need(
        [1, 2, 4].contains(&workers),
        "K06 receipt workers must be 1, 2, or 4",
    )?;
    let simd = match mode {
        "scalar" => false,
        "auto" => avx2_available(),
        _ => return Err("K06 receipt mode scalar|auto".into()),
    };
    for (bytes, expected, label) in [
        (manifest, SOURCE_SHA, "manifest"),
        (historical, HISTORICAL_SHA, "historical G06"),
        (delays, DELAY_SHA, "K05 delays"),
    ] {
        need(
            sha(bytes) == expected,
            format!("source pin mismatch: {label}"),
        )?;
    }
    let m = parse(manifest)?;
    let old = parse(historical)?;
    let previous = parse(delays)?;
    let result = parse(target)?;
    let c = &m["calendar"];
    let s = &m["static"];
    let original_registry = trusted_original_registry(s, &old)?;
    matrix_header(&result, &old, &original_registry)?;
    let g = graph(s)?;
    let acts = activities(c, s, &g)?;
    let mut decisions = Vec::new();
    let groups = group_plans(&old, &g, &mut decisions)?;
    let source = source_fold(c, s, &g, &acts, &groups, simd)?;
    let (depot, requests, choices, rejected) = freight_source(c, s, &g, &acts, &mut decisions)?;
    let delay = delay_evidence(&previous)?;
    need(
        result["original"] == old["original"],
        "original historical receipt changed",
    )?;
    let original = &result["original"];
    need(
        integer(&original["od_compatible_q"])? == source.compatible
            && integer(&original["original_direct_supported_legs"])? == source.supported
            && integer(&original["original_fixed_capacity_ceiling_q"])? == source.direct_ceiling
            && integer(&original["parent_aware_fixed_ceiling_q"])? == source.outward_ceiling
            && integer(&original["full_bus_activity_chain_ceiling_q"])? == 0,
        "original receipt reconstructed bounds",
    )?;
    need(
        result["k05_delays"] == serde_json::to_value(&delay).map_err(|e| e.to_string())?,
        "K05 delay receipt mismatch",
    )?;
    let arm_rows = array(&result["arms"])?;
    need(arm_rows.len() == 6, "arm cardinality must be six")?;
    for (i, row) in arm_rows.iter().enumerate() {
        need(text(&row["arm"])? == ARMS[i], format!("arm {i} name/order"))?;
    }
    let context = Context {
        graph: g,
        groups,
        source,
        depot,
        requests,
        choices,
        rejected,
        delays: delay,
        dwell: integer(&c["config"][3])?,
        decisions,
    };
    let arm_results: Vec<R<ArmResult>> = if workers == 1 {
        (0..6)
            .map(|i| audit_arm(&context, i, &arm_rows[i], &original_registry))
            .collect()
    } else {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .map_err(|e| e.to_string())?;
        pool.install(|| {
            (0..6usize)
                .into_par_iter()
                .map(|i| audit_arm(&context, i, &arm_rows[i], &original_registry))
                .collect()
        })
    };
    let arm_results = arm_results.into_iter().collect::<R<Vec<_>>>()?;
    let mut checks = Checks::default();
    let mut rows = Vec::with_capacity(6);
    let mut all_decisions = context.decisions.clone();
    let mut hashes = HashSet::new();
    for arm in arm_results {
        checks.combine(&arm.checks)?;
        hashes.insert(text(&arm.row["registry_sha256"])?.to_owned());
        rows.push(arm.row);
        all_decisions.extend(arm.decisions);
    }
    need(hashes.len() == 6, "registry hashes must be distinct")?;
    let expected_chain = [
        1_587_025_920_000u64,
        1_587_025_920_000,
        1_587_025_920_000,
        0,
        960_000_000_000,
        0,
    ];
    for i in 0..6 {
        need(
            integer(&rows[i]["chain_q"])? == expected_chain[i],
            format!("registered chain result {i}"),
        )?;
    }
    need(
        checks.passenger_cohort_eligibility == 216
            && checks.group_cut_checks == 72
            && checks.assigned_owner_rows == 126
            && checks.cargo_rows == 1404
            && checks.directed_connections == 360
            && checks.road_arcs == 4924
            && checks.fleet_successor_checks == 210,
        "complete receipt coverage counts",
    )?;
    let top_grams = sum(context
        .choices
        .iter()
        .map(|choice| context.requests[choice.request].grams))?;
    let compatible = json!({
        "status":"VERIFIED_SCOPED","source_sha256":SOURCE_SHA,"original_cohorts":context.source.cohorts,
        "original_parent_aware_q":context.source.outward_ceiling,"original_chain_q":0,
        "checks":checks,"freight_top8_g":top_grams,"freight_rejected_higher_priority":context.rejected,"arms":rows
    });
    let min_margin = all_decisions
        .iter()
        .map(|d| d.certified_margin_s)
        .reduce(f64::min)
        .ok_or("no cost decisions")?;
    let gram_rows: Vec<Value> = context
        .requests
        .iter()
        .map(|r| json!({"id":r.id,"grams":r.grams}))
        .collect();
    let selected_ids: Vec<Vec<u64>> = context
        .source
        .selected
        .iter()
        .map(|group| group.iter().map(|c| c.id).collect())
        .collect();
    let coverage = json!({
        "schema":"metroflow_k06_receipt_native_coverage_v1","status":"FINITE_ASSERTIONS_VERIFIED",
        "compatibility":compatible,"target_sha256":sha(target),
        "source_candidate_visits":context.source.candidates,"source_cohorts":context.source.cohorts,
        "source_mass_q":context.source.mass,"retained_selected_cohorts":36,
        "selected_cohort_ids":selected_ids,
        "simd_product_batches":context.source.simd_batches,"scalar_product_batches":context.source.scalar_batches,
        "source_freight_grams":gram_rows,"directed_arcs":context.graph.arcs.len(),
        "allowed_turns":context.graph.turns.len(),"cost_decisions":all_decisions,
        "minimum_certified_cost_margin_s":min_margin,
        "scope":"Pinned source static conditional schedule receipt; actual dynamic completion remains zero"
    });
    Ok(Report {
        compatible,
        coverage,
    })
}

/// Frozen C09-compatible output; all scientific computation is native.
pub fn audit(
    manifest: &[u8],
    historical: &[u8],
    delays: &[u8],
    target: &[u8],
    workers: usize,
    mode: &str,
) -> R<Value> {
    Ok(run(manifest, historical, delays, target, workers, mode)?.compatible)
}
/// Explicit finite coverage and cost certificates. SIMD counters are mode-specific.
pub fn coverage(
    manifest: &[u8],
    historical: &[u8],
    delays: &[u8],
    target: &[u8],
    workers: usize,
    mode: &str,
) -> R<Value> {
    Ok(run(manifest, historical, delays, target, workers, mode)?.coverage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::OnceLock;
    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned()
    }
    fn fixture() -> &'static [Vec<u8>; 4] {
        static INPUTS: OnceLock<[Vec<u8>; 4]> = OnceLock::new();
        INPUTS.get_or_init(|| {
            [
                "artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json",
                "artifacts/akm2_g06_service_certificate_20261129/C07_service.json",
                "artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json",
                "artifacts/akm3_k06_timetable_20261129/C07_matrix.json",
            ]
            .map(|p| std::fs::read(root().join(p)).unwrap())
        })
    }
    fn invoke(target: &Value) -> R<Value> {
        let f = fixture();
        audit(
            &f[0],
            &f[1],
            &f[2],
            &serde_json::to_vec(target).unwrap(),
            1,
            "scalar",
        )
    }
    fn rehash(target: &mut Value, arm: usize) {
        let r: Registry =
            serde_json::from_value(target["arms"][arm]["receipt"]["registry"].clone()).unwrap();
        target["arms"][arm]["receipt"]["registry_sha256"] = json!(registry_digest(&r).unwrap());
    }
    #[test]
    fn numeric_domain_decimal_product_and_clock_boundaries() {
        assert_eq!(integer(&json!(40000.0)).unwrap(), 40000);
        assert_eq!(integer(&json!(u64::MAX)).unwrap(), u64::MAX);
        for v in [json!(-1), json!(0.5), json!(18_446_744_073_709_551_616.0)] {
            assert!(integer(&v).is_err());
        }
        for (s, want) in [
            ("6.225", 6225),
            ("39.75", 39750),
            ("1e-3", 1),
            ("0.0009", 0),
            ("1.000", 1000),
            ("18446744073709551.615", u64::MAX),
        ] {
            assert_eq!(decimal_text_grams(s).unwrap(), want);
        }
        for s in ["-1", "NaN", "1e100", "1..2", "18446744073709551.616"] {
            assert!(decimal_text_grams(s).is_err());
        }
        assert!(add(u64::MAX, 1).is_err());
        assert!(ticks(u64::MAX).is_err());
        assert!(ceil_clock(f64::INFINITY).is_err());
        for base in [0, 1, u32::MAX as u64, u32::MAX as u64 + 1] {
            let ds = [0, 1, u32::MAX as u64 - 1, u32::MAX as u64];
            let expected = ds.map(|d| u64::try_from((base as u128) * (d as u128)).unwrap());
            assert_eq!(products(base, ds, false).unwrap().0, expected);
            if avx2_available() {
                assert_eq!(products(base, ds, true).unwrap().0, expected);
            }
        }
        assert!(products(u64::MAX, [2, 0, 0, 0], false).is_err());
        assert!(products(u64::MAX, [2, 0, 0, 0], avx2_available()).is_err());
    }
    // Detect omitted source rows, unstable IDs, SIMD product errors, changed
    // field-order hashes, wrong integer ledgers and reordered parallel outputs.
    #[test]
    fn complete_frozen_receipt_and_stable_worker_modes() {
        let f = fixture();
        let frozen = parse(
            &std::fs::read(
                root().join("artifacts/akm3_k06_timetable_20261129/C09_independent.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let base = audit(&f[0], &f[1], &f[2], &f[3], 1, "scalar").unwrap();
        assert_eq!(base, frozen);
        let bytes = serde_json::to_vec(&base).unwrap();
        for workers in [1, 2, 4] {
            for mode in ["scalar", "auto"] {
                assert_eq!(
                    serde_json::to_vec(&audit(&f[0], &f[1], &f[2], &f[3], workers, mode).unwrap())
                        .unwrap(),
                    bytes
                );
            }
        }
        let cov = coverage(&f[0], &f[1], &f[2], &f[3], 1, "scalar").unwrap();
        assert_eq!(cov["source_candidate_visits"], 153036);
        assert_eq!(cov["source_cohorts"], 153036);
        assert_eq!(cov["retained_selected_cohorts"], 36);
        assert_eq!(cov["source_mass_q"], 240_000_000_000_000u64);
        assert_eq!(cov["source_freight_grams"].as_array().unwrap().len(), 234);
        assert!(cov["minimum_certified_cost_margin_s"].as_f64().unwrap() > 0.0);
    }
    // Detect silent zip truncation, reordered arms, and missing cargo records.
    #[test]
    fn rejects_incomplete_or_reordered_domains() {
        let original = parse(&fixture()[3]).unwrap();
        let mut bad = original.clone();
        bad["arms"].as_array_mut().unwrap().pop();
        assert!(invoke(&bad).unwrap_err().contains("arm cardinality"));
        let mut bad = original.clone();
        bad["arms"].as_array_mut().unwrap().swap(0, 1);
        assert!(invoke(&bad).unwrap_err().contains("name/order"));
        let mut bad = original.clone();
        bad["arms"][0]["receipt"]["registry"]["groups"]
            .as_array_mut()
            .unwrap()
            .pop();
        rehash(&mut bad, 0);
        assert!(invoke(&bad)
            .unwrap_err()
            .contains("registry group cardinality"));
        let mut bad = original.clone();
        bad["arms"][0]["receipt"]["passenger"]["groups"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(invoke(&bad)
            .unwrap_err()
            .contains("passenger group cardinality"));
        let mut bad = original;
        bad["arms"][0]["receipt"]["freight"]["rows"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(invoke(&bad).unwrap_err().contains("cargo row cardinality"));
    }
    // Selected registry corruptions are rehashed so the scientific witness
    // comparisons, rather than the checksum alone, must reject them.
    #[test]
    fn rejects_semantic_corruptions_after_rehash() {
        let original = parse(&fixture()[3]).unwrap();
        let mut bad = original.clone();
        let q = integer(
            &bad["arms"][0]["receipt"]["passenger"]["groups"][0]["allocations"][0]["mass_q"],
        )
        .unwrap();
        bad["arms"][0]["receipt"]["passenger"]["groups"][0]["allocations"][0]["mass_q"] =
            json!(q + 1);
        assert!(invoke(&bad).unwrap_err().contains("allocation/cut"));
        let mut bad = original.clone();
        let arrive = integer(
            &bad["arms"][0]["receipt"]["registry"]["groups"][0]["connections"][0]["arrive"],
        )
        .unwrap();
        bad["arms"][0]["receipt"]["registry"]["groups"][0]["connections"][1]["depart"] =
            json!(arrive - 1);
        rehash(&mut bad, 0);
        assert!(invoke(&bad)
            .unwrap_err()
            .contains("passenger registry group"));
        let mut bad = original.clone();
        bad["arms"][0]["receipt"]["registry"]["groups"][0]["connections"][0]["path"][0] =
            json!("not-a-directed-arc");
        rehash(&mut bad, 0);
        assert!(invoke(&bad)
            .unwrap_err()
            .contains("passenger registry group"));
        let mut bad = original.clone();
        bad["arms"][0]["receipt"]["registry"]["fleet"][0]["final_stop"] = json!("wrong-stop");
        rehash(&mut bad, 0);
        assert!(invoke(&bad).unwrap_err().contains("fleet location"));
        let mut bad = original;
        bad["arms"][0]["receipt"]["registry_sha256"] = json!("0".repeat(64));
        assert!(invoke(&bad).unwrap_err().contains("digest"));
    }
    #[test]
    fn rejects_header_claims_units_and_unknown_fields() {
        let original = parse(&fixture()[3]).unwrap();
        for (key, value) in [
            ("release_accepted", json!(true)),
            ("source_sha256", json!("0".repeat(64))),
            ("schema", json!("metroflow_akm3_k06_matrix_v1")),
            ("base_ticks_per_second", json!(64)),
            ("quanta_per_person", json!(Q + 1)),
            ("original_transport_ticks", json!(1)),
            ("model_identity", json!("different-timetable")),
            ("status", json!("ACTUAL_COMPLETION_VERIFIED")),
            ("scope", json!("unrestricted actual traffic completion")),
            ("original_v03", json!("PASSED")),
            ("source_cohorts", json!(153035)),
            ("source_calendar_legs", json!(918449)),
            ("native_service_unsupported_legs", json!(0)),
            ("schedule_gate", json!(false)),
            ("fleet_gate", json!(false)),
            ("cut_gate", json!(false)),
        ] {
            let mut bad = original.clone();
            bad[key] = value;
            let error = invoke(&bad).unwrap_err();
            assert!(error.contains(key), "{key}: {error}");
        }
        let mut bad = original.clone();
        bad["actual_delivery_accepted"] = json!(true);
        assert!(invoke(&bad).unwrap_err().contains("matrix header"));
        let mut bad = original;
        bad.as_object_mut().unwrap().remove("release_accepted");
        assert!(invoke(&bad).unwrap_err().contains("matrix header"));
    }

    #[test]
    fn original_registry_identity_comes_only_from_pinned_sources() {
        let inputs = fixture();
        let manifest = parse(&inputs[0]).unwrap();
        let historical = parse(&inputs[1]).unwrap();
        assert_eq!(
            trusted_original_registry(&manifest["static"], &historical).unwrap(),
            "037abbd31863880f986674d86fcc3c0ee0433e3e118152d158d5bc7ac4910720"
        );
        let mut bad = parse(&inputs[3]).unwrap();
        bad["original_registry_sha256"] = json!("f".repeat(64));
        for arm in 0..6 {
            bad["arms"][arm]["receipt"]["registry"]["original_registry_sha256"] =
                json!("f".repeat(64));
            rehash(&mut bad, arm);
        }
        // Every target registry remains internally hash-consistent. Its claimed
        // ancestry must nevertheless fail against the independently trusted data.
        assert!(invoke(&bad)
            .unwrap_err()
            .contains("original_registry_sha256"));
    }

    #[test]
    fn rejects_summary_claims_and_phantom_cargo_fields() {
        let original = parse(&fixture()[3]).unwrap();
        for (pointer, value) in [
            ("/arms/0/exact_scan_equal", json!(false)),
            ("/arms/0/index_work/inspected", json!(153035)),
            ("/arms/0/index_work/matched_entries", json!(37)),
            ("/arms/0/receipt/original_unchanged", json!(false)),
            ("/arms/0/receipt/bus_physical_vehicles", json!(25)),
            ("/arms/0/receipt/freight/source_rows", json!(233)),
            ("/arms/0/receipt/freight/selected", json!(9)),
            (
                "/arms/0/receipt/freight/scope",
                json!("actual doorstep delivery"),
            ),
        ] {
            let mut bad = original.clone();
            *bad.pointer_mut(pointer).unwrap() = value;
            assert!(invoke(&bad).is_err(), "accepted altered summary {pointer}");
        }
        for pointer in ["/arms/0", "/arms/0/receipt", "/arms/0/receipt/freight"] {
            let mut bad = original.clone();
            bad.pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert("release_accepted".into(), json!(true));
            assert!(invoke(&bad).is_err(), "accepted extra claim in {pointer}");
        }
        let rows = array(&original["arms"][0]["receipt"]["freight"]["rows"]).unwrap();
        let unselected = rows
            .iter()
            .position(|row| row["assigned_g"] == json!(0))
            .unwrap();
        for (key, value) in [
            ("loaded_run", json!("phantom-load")),
            ("empty_return_run", json!("phantom-return")),
            ("arrival_tick", json!(123)),
            ("actual_delivery_accepted", json!(true)),
        ] {
            let mut bad = original.clone();
            bad["arms"][0]["receipt"]["freight"]["rows"][unselected][key] = value;
            assert!(invoke(&bad).unwrap_err().contains("unselected freight row"));
        }
        let selected = rows
            .iter()
            .position(|row| row["assigned_g"] != json!(0))
            .unwrap();
        let mut bad = original;
        bad["arms"][0]["receipt"]["freight"]["rows"][selected]["actual_delivery_accepted"] =
            json!(true);
        assert!(invoke(&bad).unwrap_err().contains("selected freight row"));
    }

    #[test]
    fn rejects_source_pin_and_invalid_execution_arguments() {
        let f = fixture();
        let mut source = f[0].clone();
        source.push(b' ');
        assert!(audit(&source, &f[1], &f[2], &f[3], 1, "scalar")
            .unwrap_err()
            .contains("source pin"));
        assert!(audit(&f[0], &f[1], &f[2], &f[3], 3, "auto").is_err());
        assert!(audit(&f[0], &f[1], &f[2], &f[3], 1, "forced").is_err());
    }
}
