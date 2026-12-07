//! Persistent exact-identity calendar storage. No transport evolution is implied.
#[cfg(feature="python-extension")]
use pyo3::prelude::*;
use crate::core_error::{CoreError,CoreResult};
use std::collections::{HashMap, HashSet};

const NONE: u64 = u64::MAX;
const MASK: u64 = (1 << 62) - 1;
type Row = (
    String,
    Option<String>,
    Option<String>,
    Vec<u32>,
    (f64, f64, f64),
    f64,
);
// All inputs scale with marginal support. Cartesian OD pairs are generated here.
type HomeFactor = (u32, f64, u32); // activity label, mass, stationary cohort ID gaps
type TargetFactor = (u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>);
// purpose, outward/return profiles, total, support, external, destinations
type ModeFactor = (u32, u32, f64, f64, bool); // mode/class labels, share, occupancy, noncar
type FreightFactor = (String, u32, f64); // exact ID, destination label, cargo kg
// Absolute behavior weights, not changes to physical opportunity stock.
type ChoiceRow = (u32, u32, Vec<(u32, f64)>);
type ChoiceIndex = HashMap<(u32, u32), Vec<(usize, f64)>>;

fn choice_index(rows: &[ChoiceRow], homes: &[HomeFactor], targets: &[TargetFactor]) -> CoreResult<ChoiceIndex> {
    let mut result = HashMap::new();
    if rows.is_empty() { return Ok(result); }
    let home_ids: HashSet<_> = homes.iter().map(|h| h.0).collect();
    if home_ids.len() != homes.len() { return Err(CoreError::value("duplicate choice home")); }
    let mut support = HashMap::new();
    for t in targets {
        let mut positions = HashMap::new();
        for (i, &(d,w)) in t.6.iter().enumerate() {
            if !w.is_finite() || w < 0. || positions.insert(d,i).is_some() {
                return Err(CoreError::value("invalid choice stock support"));
            }
        }
        if !t.5 && t.3 > 0. && (sum(t.6.iter().map(|x|x.1))-t.4).abs() > 1e-12*t.4 {
            return Err(CoreError::value("choice stock sum differs from target support"));
        }
        if support.insert(t.0,(t,positions)).is_some() {
            return Err(CoreError::value("duplicate choice purpose"));
        }
    }
    for (h,g,weights) in rows {
        let (t,positions) = support.get(g).ok_or_else(|| CoreError::value("unknown choice purpose"))?;
        if !home_ids.contains(h) || t.5 || t.3<=0. || weights.is_empty() {
            return Err(CoreError::value("invalid choice row"));
        }
        let mut row = Vec::with_capacity(weights.len());
        for &(d,w) in weights {
            let i = *positions.get(&d).ok_or_else(|| CoreError::value("unknown choice destination"))?;
            if t.6[i].1 <= 0. || !w.is_finite() || w <= 0. {
                return Err(CoreError::value("choice must preserve positive stock support"));
            }
            row.push((i,w));
        }
        row.sort_unstable_by_key(|r|r.0);
        if row.windows(2).any(|r|r[0].0==r[1].0) {
            return Err(CoreError::value("duplicate choice destination"));
        }
        let before=sum(row.iter().map(|r|t.6[r.0].1));
        let after=sum(row.iter().map(|r|r.1));
        if !before.is_finite() || !after.is_finite() || (after-before).abs()>1e-12*before {
            return Err(CoreError::value("choice row mass differs from stock"));
        }
        if result.insert((*h,*g),row).is_some() { return Err(CoreError::value("duplicate choice row")); }
    }
    Ok(result)
}

fn visit_factorized(
    homes: &[HomeFactor],
    targets: &[TargetFactor],
    modes: &[ModeFactor],
    laws: &HashMap<(u32, u32, u32), u32>,
    freight: &[FreightFactor],
    config: (f64, f64, f64, f64, f64),
    labels: &[u32],
    freight_profile: u32,
    choice: &ChoiceIndex,
    mut emit: impl FnMut(Leg) -> CoreResult<()>,
) -> CoreResult<()> {
    let (population, service_fraction, external_fraction, dwell, freight_payload) = config;
    let mut cohort = 0_u64;
    let mut row = 0_u32;
    for &(home, home_mass, stationary) in homes {
        let ratio = home_mass / population;
        for (purpose, outward_profile, return_profile, total, support, external, destinations) in
            targets
        {
            if *total == 0.0 {
                continue;
            }
            let overrides = choice.get(&(home,*purpose)).map(Vec::as_slice).unwrap_or(&[]);
            let mut k = 0;
            for (di,&(destination,stock)) in destinations.iter().enumerate() {
                let destination_mass = if overrides.get(k).is_some_and(|r|r.0==di) {
                    let w=overrides[k].1; k+=1; w
                } else {stock};
                for &(mode, class, share, occupancy, noncar) in modes {
                    // Keep Python's explicit left-to-right operation order; no fast math.
                    let mass = if *external {
                        home_mass * service_fraction * external_fraction * share
                    } else {
                        total * ratio * destination_mass / support * share
                    };
                    if mass <= 0.0 {
                        if !overrides.is_empty() && destination_mass > 0. && home_mass > 0. && share > 0. {
                            return Err(CoreError::value("choice mass underflow"));
                        }
                        continue;
                    }
                    if cohort > MASK || row > u32::MAX - 2 {
                        return Err(CoreError::value("factorized calendar index overflow"));
                    }
                    let amounts = [mass, if noncar { 0.0 } else { mass / occupancy }, 0.0];
                    let law = laws
                        .get(&(home, destination, *purpose))
                        .copied()
                        .unwrap_or(labels[0]);
                    let endpoint = if *external {
                        labels[4]
                    } else if law != labels[0] {
                        labels[3]
                    } else {
                        labels[2]
                    };
                    let outward = Leg {
                        id: (1 << 62) | cohort,
                        cohort,
                        parent: None,
                        metadata: [
                            home,
                            destination,
                            *purpose,
                            mode,
                            class,
                            *outward_profile,
                            law,
                            endpoint,
                        ],
                        amounts,
                        dwell: 0.0,
                        released: 0.0,
                        completed: 0.0,
                    };
                    let back = Leg {
                        id: (2 << 62) | cohort,
                        cohort,
                        parent: Some(row),
                        metadata: [
                            destination,
                            home,
                            labels[1],
                            mode,
                            class,
                            *return_profile,
                            law,
                            endpoint,
                        ],
                        amounts,
                        dwell,
                        released: 0.0,
                        completed: 0.0,
                    };
                    emit(outward)?;
                    emit(back)?;
                    row += 2;
                    cohort += 1;
                }
            }
        }
        cohort = cohort
            .checked_add(stationary as u64)
            .ok_or_else(|| CoreError::value("factorized cohort index overflow"))?;
    }
    for (i, (_, destination, cargo)) in freight.iter().enumerate() {
        if row == u32::MAX {
            return Err(CoreError::value("factorized calendar index overflow"));
        }
        emit(Leg {
            id: (3 << 62) | i as u64,
            cohort: NONE,
            parent: None,
            metadata: [
                labels[0],
                *destination,
                labels[5],
                labels[6],
                labels[7],
                freight_profile,
                labels[0],
                labels[4],
            ],
            amounts: [0.0, cargo / freight_payload, *cargo],
            dwell: 0.0,
            released: 0.0,
            completed: 0.0,
        })?;
        row += 1;
    }
    Ok(())
}
#[derive(Clone)]
pub(crate) struct Leg {
    pub(crate) id: u64,
    pub(crate) cohort: u64,
    pub(crate) parent: Option<u32>,
    pub(crate) metadata: [u32; 8], // origin,destination,purpose,mode,class,profile,law,endpoint kind
    pub(crate) amounts: [f64; 3],
    pub(crate) dwell: f64,
    pub(crate) released: f64,
    pub(crate) completed: f64,
}

fn sum(values: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut c) = (0.0_f64, 0.0_f64);
    for x in values {
        let t = s + x;
        if !t.is_finite() {
            return t;
        }
        c += if s.abs() >= x.abs() {
            (s - t) + x
        } else {
            (x - t) + s
        };
        s = t;
    }
    s + c
}

#[cfg_attr(feature="python-extension", pyclass)]
pub struct NativeCalendar {
    byte_budget: usize,
    city_identity: String,
    schedule_identity: String,
    amount_sums: [f64; 3],
    amount_corrections: [f64; 3],
    legs: Vec<Leg>,
    indices: HashMap<u64, u32>,
    texts: Vec<String>,
    text_indices: HashMap<String, u64>,
    labels: Vec<String>,
    label_indices: HashMap<String, u32>,
    profiles: Vec<Vec<(f64, f64, f64)>>,
    profile_indices: HashMap<Vec<(u64, u64, u64)>, u32>,
}

impl NativeCalendar {
    pub(crate) fn owned_legs(&self) -> &[Leg] {
        &self.legs
    }
    pub(crate) fn owned_labels(&self) -> &[String] {
        &self.labels
    }
    pub(crate) fn owned_profiles(&self) -> &[Vec<(f64, f64, f64)>] {
        &self.profiles
    }
    pub(crate) fn owned_binding(&self) -> (&str, &str) {
        (&self.city_identity, &self.schedule_identity)
    }
    pub(crate) fn owned_bytes(&self) -> usize {
        self.estimate(self.legs.len(), 0)
    }
    fn key_existing(&self, text: &str) -> Option<u64> {
        if let Some(s) = text.strip_prefix('c') {
            let (digits, tag) = if let Some(x) = s.strip_suffix(":out") {
                (x, 1)
            } else if let Some(x) = s.strip_suffix(":home") {
                (x, 2)
            } else {
                (s, 0)
            };
            if let Ok(n) = digits.parse::<u64>() {
                if n <= MASK && n.to_string() == digits {
                    return Some((tag << 62) | n);
                }
            }
        }
        self.text_indices.get(text).map(|i| (3 << 62) | i)
    }
    fn key(&mut self, text: &str) -> u64 {
        if let Some(k) = self.key_existing(text) {
            return k;
        }
        let i = self.texts.len() as u64;
        self.texts.push(text.to_owned());
        self.text_indices.insert(text.to_owned(), i);
        (3 << 62) | i
    }
    pub(crate) fn text(&self, k: u64) -> Option<String> {
        if k == NONE {
            return None;
        }
        let n = k & MASK;
        Some(match k >> 62 {
            0 => format!("c{n}"),
            1 => format!("c{n}:out"),
            2 => format!("c{n}:home"),
            _ => self.texts[n as usize].clone(),
        })
    }
    // Persistent-storage accounting, not a hard RSS bound. Python/FFI pages,
    // allocation transients and unrelated process memory require an outer bound.
    fn estimate(&self, n: usize, extra_text_bytes: usize) -> usize {
        n.saturating_mul(std::mem::size_of::<Leg>() + 64)
            .saturating_add(self.texts.iter().map(|s| s.len() * 2 + 128).sum::<usize>())
            .saturating_add(self.labels.iter().map(|s| s.len() * 2 + 128).sum::<usize>())
            .saturating_add(
                self.profiles
                    .iter()
                    .map(|p| p.len() * 64 + 128)
                    .sum::<usize>(),
            )
            .saturating_add(extra_text_bytes)
    }
    fn budget(&self, n: usize, extra: usize) -> CoreResult<()> {
        if self.estimate(n, extra) > self.byte_budget {
            Err(CoreError::resource(
                "native calendar byte budget exceeded; page not committed",
            ))
        } else {
            Ok(())
        }
    }
}

crate::optional_binding::optional_pymethods!(NativeCalendar,
    [
    #[new]
    #[pyo3(signature = (byte_budget, city_identity=String::new(), schedule_identity=String::new()))]
    ] {
    fn new(byte_budget: usize, city_identity: String, schedule_identity: String) -> CoreResult<Self> {
        if byte_budget == 0 {
            return Err(CoreError::value("positive byte budget required"));
        }
        Ok(Self {
            byte_budget,
            city_identity,
            schedule_identity,
            amount_sums: [0.0; 3],
            amount_corrections: [0.0; 3],
            legs: Vec::new(),
            indices: HashMap::new(),
            texts: Vec::new(),
            text_indices: HashMap::new(),
            labels: Vec::new(),
            label_indices: HashMap::new(),
            profiles: Vec::new(),
            profile_indices: HashMap::new(),
        })
    }
    }
    [

    ] {

    fn binding(&self) -> (String, String) {
        (self.city_identity.clone(), self.schedule_identity.clone())
    }
    }
    [

    ] {

    fn intern_label(&mut self, text: String) -> CoreResult<u32> {
        if let Some(i) = self.label_indices.get(&text) {
            return Ok(*i);
        }
        self.budget(self.legs.len(), text.len() * 2 + 128)?;
        let i = u32::try_from(self.labels.len())
            .map_err(|_| CoreError::value("label index overflow"))?;
        self.labels.push(text.clone());
        self.label_indices.insert(text, i);
        Ok(i)
    }
    }
    [

    ] {

    fn label(&self, index: usize) -> CoreResult<String> {
        self.labels
            .get(index)
            .cloned()
            .ok_or_else(|| CoreError::index("label index"))
    }
    }
    [

    ] {

    fn intern_profile(&mut self, windows: Vec<(f64, f64, f64)>) -> CoreResult<u32> {
        let total = sum(windows.iter().map(|w| w.2));
        if windows.is_empty()
            || windows.iter().any(|&(a, b, p)| {
                !a.is_finite()
                    || !b.is_finite()
                    || !p.is_finite()
                    || a < 0.0
                    || b > 86400.0
                    || a >= b
                    || p <= 0.0
            })
            || !total.is_finite()
            || (total - 1.0).abs() > 1e-12
        {
            return Err(CoreError::value(
                "finite normalized departure profile required",
            ));
        }
        let mut ordered = windows.clone();
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
        if ordered.windows(2).any(|w| w[0].1 > w[1].0) {
            return Err(CoreError::value("overlapping departure windows"));
        }
        let key: Vec<_> = windows
            .iter()
            .map(|w| (w.0.to_bits(), w.1.to_bits(), w.2.to_bits()))
            .collect();
        if let Some(i) = self.profile_indices.get(&key) {
            return Ok(*i);
        }
        self.budget(self.legs.len(), windows.len() * 64 + 128)?;
        let i = self.profiles.len() as u32;
        self.profiles.push(windows);
        self.profile_indices.insert(key, i);
        Ok(i)
    }
    }
    [

    ] {

    fn profile(&self, index: usize) -> CoreResult<Vec<(f64, f64, f64)>> {
        self.profiles
            .get(index)
            .cloned()
            .ok_or_else(|| CoreError::index("profile index"))
    }
    }
    [

    ] {

    fn append(&mut self, rows: Vec<Row>) -> CoreResult<usize> {
        let next = self
            .legs
            .len()
            .checked_add(rows.len())
            .ok_or_else(|| CoreError::value("calendar index overflow"))?;
        if next >= u32::MAX as usize {
            return Err(CoreError::value("calendar index overflow"));
        }
        // Validate the whole page, including dependencies, before any leg/ID mutation.
        let mut seen = HashSet::new();
        let mut earlier: HashMap<&str, usize> = HashMap::new();
        let mut extra = 0;
        let mut sums = self.amount_sums;
        let mut corrections = self.amount_corrections;
        for (j, (id, cohort, parent, meta, amounts, dwell)) in rows.iter().enumerate() {
            if id.is_empty()
                || !seen.insert(id)
                || self
                    .key_existing(id)
                    .is_some_and(|k| self.indices.contains_key(&k))
            {
                return Err(CoreError::value("unique nonempty leg IDs required"));
            }
            if meta.len() != 8
                || meta[5] as usize >= self.profiles.len()
                || meta
                    .iter()
                    .enumerate()
                    .any(|(k, &v)| k != 5 && v as usize >= self.labels.len())
            {
                return Err(CoreError::value(
                    "registered metadata/profile required",
                ));
            }
            if [amounts.0, amounts.1, amounts.2, *dwell]
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0)
            {
                return Err(CoreError::value(
                    "finite nonnegative amounts/dwell required",
                ));
            }
            for (i, x) in [amounts.0, amounts.1, amounts.2].into_iter().enumerate() {
                let t = sums[i] + x;
                if !t.is_finite() {
                    return Err(CoreError::value("calendar amount total overflow"));
                }
                corrections[i] += if sums[i].abs() >= x.abs() {
                    (sums[i] - t) + x
                } else {
                    (x - t) + sums[i]
                };
                sums[i] = t;
                if !(sums[i] + corrections[i]).is_finite() {
                    return Err(CoreError::value("calendar amount total overflow"));
                }
            }
            if let Some(p) = parent {
                let valid = if let Some(&i) = earlier.get(p.as_str()) {
                    let r = &rows[i];
                    r.2.is_none() && r.1 == *cohort && r.4 == *amounts
                } else if let Some(i) = self.key_existing(p).and_then(|k| self.indices.get(&k)) {
                    let r = &self.legs[*i as usize];
                    r.parent.is_none()
                        && self.text(r.cohort) == *cohort
                        && r.amounts == [amounts.0, amounts.1, amounts.2]
                } else {
                    false
                };
                if !valid {
                    return Err(CoreError::value(
                        "dependent return requires earlier outward with same cohort and amounts",
                    ));
                }
            }
            for s in [Some(id), cohort.as_ref()].into_iter().flatten() {
                if self.key_existing(s).is_none() {
                    extra += s.len() * 2 + 128;
                }
            }
            earlier.insert(id.as_str(), j);
        }
        self.budget(next, extra)?;
        self.legs
            .try_reserve_exact(rows.len())
            .map_err(|_| CoreError::resource("calendar allocation failed"))?;
        self.indices
            .try_reserve(rows.len())
            .map_err(|_| CoreError::resource("calendar index allocation failed"))?;
        for (id, cohort, parent, meta, amounts, dwell) in rows {
            let id = self.key(&id);
            let cohort = cohort.as_deref().map(|s| self.key(s)).unwrap_or(NONE);
            let parent = parent
                .as_deref()
                .map(|p| self.indices[&self.key_existing(p).unwrap()]);
            let i = self.legs.len() as u32;
            self.indices.insert(id, i);
            self.legs.push(Leg {
                id,
                cohort,
                parent,
                metadata: meta.try_into().unwrap(),
                amounts: [amounts.0, amounts.1, amounts.2],
                dwell,
                released: 0.0,
                completed: 0.0,
            });
        }
        self.amount_sums = sums;
        self.amount_corrections = corrections;
        Ok(self.legs.len())
    }
    }
    [

    ] {

    /// Generate the exact Cartesian calendar without per-leg Python objects.
    /// Only an empty registry is accepted. Preflight visits the same scalar
    /// expressions and checks all totals/budgets before committing any leg.
    #[cfg(feature="python-extension")]
    fn build_factorized(
        &mut self,
        py: Python<'_>,
        homes: Vec<HomeFactor>,
        targets: Vec<TargetFactor>,
        modes: Vec<ModeFactor>,
        laws: Vec<(u32, u32, u32, u32)>,
        freight: Vec<FreightFactor>,
        config: (f64, f64, f64, f64, f64),
        labels: Vec<u32>,
        freight_profile: u32,
    ) -> CoreResult<usize> {
        py.allow_threads(|| self.build_factorized_owned(homes, targets, modes, laws, freight, config, labels, freight_profile, Vec::new()))
    }
    }
    [

    ] {

    fn __len__(&self) -> usize {
        self.legs.len()
    }
    }
    [

    ] {

    fn leg(&self, index: usize) -> CoreResult<Row> {
        let r = self
            .legs
            .get(index)
            .ok_or_else(|| CoreError::index("leg index"))?;
        Ok((
            self.text(r.id).unwrap(),
            self.text(r.cohort),
            r.parent.and_then(|i| self.text(self.legs[i as usize].id)),
            r.metadata.to_vec(),
            (r.amounts[0], r.amounts[1], r.amounts[2]),
            r.dwell,
        ))
    }
    }
    [

    ] {

    pub(crate) fn totals(&self) -> (f64, f64, f64) {
        (
            self.amount_sums[0] + self.amount_corrections[0],
            self.amount_sums[1] + self.amount_corrections[1],
            self.amount_sums[2] + self.amount_corrections[2],
        )
    }
    }
    [

    ] {

    fn requested_totals(&self, start_s: f64, end_s: f64) -> CoreResult<(f64, f64, f64)> {
        if !start_s.is_finite() || !end_s.is_finite() || end_s < start_s {
            return Err(CoreError::value("finite ordered interval required"));
        }
        let fractions: Vec<_> = self
            .profiles
            .iter()
            .map(|p| {
                sum(p
                    .iter()
                    .map(|&(a, b, w)| w * (end_s.min(b) - start_s.max(a)).max(0.0) / (b - a)))
            })
            .collect();
        Ok((
            sum(self
                .legs
                .iter()
                .map(|r| r.amounts[0] * fractions[r.metadata[5] as usize])),
            sum(self
                .legs
                .iter()
                .map(|r| r.amounts[1] * fractions[r.metadata[5] as usize])),
            sum(self
                .legs
                .iter()
                .map(|r| r.amounts[2] * fractions[r.metadata[5] as usize])),
        ))
    }
    }
    [

    ] {

    fn initial_ledger_totals(&self) -> (f64, f64) {
        (
            sum(self.legs.iter().map(|r| r.released)),
            sum(self.legs.iter().map(|r| r.completed)),
        )
    }
    }
    [

    ] {

    fn storage_report(&self) -> (usize, usize, usize, usize, usize) {
        (
            self.legs.len(),
            self.profiles.len(),
            self.labels.len(),
            self.estimate(self.legs.len(), 0),
            self.byte_budget,
        )
    }
    }
);

impl NativeCalendar {
    /// Input checks of a factorized declaration; returns the intrazonal-law map.
    #[allow(clippy::too_many_arguments)]
    fn checked_laws(
        &self,
        homes: &[HomeFactor],
        targets: &[TargetFactor],
        modes: &[ModeFactor],
        laws: &[(u32, u32, u32, u32)],
        freight: &[FreightFactor],
        config: (f64, f64, f64, f64, f64),
        labels: &[u32],
        freight_profile: u32,
    ) -> CoreResult<HashMap<(u32, u32, u32), u32>> {
        let label_ok = |i: u32| (i as usize) < self.labels.len();
        let profile_ok = |i: u32| (i as usize) < self.profiles.len();
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let nonnegative = |x: f64| x.is_finite() && x >= 0.0;
        if labels.len() != 8
            || labels.iter().any(|&i| !label_ok(i))
            || !profile_ok(freight_profile)
            || !positive(config.0)
            || !positive(config.4)
            || !nonnegative(config.1)
            || config.1 > 1.0
            || !nonnegative(config.2)
            || config.2 > 1.0
            || !nonnegative(config.3)
            || homes.is_empty()
            || modes.is_empty()
            || homes.iter().any(|&(label, mass, stationary)| {
                !label_ok(label) || !nonnegative(mass) || stationary > 3
            })
            || modes
                .iter()
                .any(|&(mode, class, share, occupancy, noncar)| {
                    !label_ok(mode)
                        || !label_ok(class)
                        || !positive(share)
                        || !positive(occupancy)
                        || (!noncar && occupancy < 1.0)
                })
        {
            return Err(CoreError::value("invalid registered factorized input"));
        }
        for (purpose, outward, back, total, support, external, destinations) in targets {
            if !label_ok(*purpose)
                || !profile_ok(*outward)
                || !profile_ok(*back)
                || !nonnegative(*total)
                || !nonnegative(*support)
                || (*total > 0.0 && !positive(*support))
                || (*external && (destinations.len() != 1 || destinations[0].0 != labels[0]))
                || destinations
                    .iter()
                    .any(|&(label, mass)| !label_ok(label) || !nonnegative(mass))
            {
                return Err(CoreError::value(
                    "invalid factorized destination/profile",
                ));
            }
        }
        let mut law_map = HashMap::new();
        for &(home, destination, purpose, law) in laws {
            if [home, destination, purpose, law]
                .iter()
                .any(|&i| !label_ok(i))
                || law_map.insert((home, destination, purpose), law).is_some()
            {
                return Err(CoreError::value(
                    "invalid or duplicate factorized intrazonal law",
                ));
            }
        }
        let mut freight_ids = HashSet::new();
        for (id, destination, cargo) in freight {
            if !id.starts_with("freight:")
                || !freight_ids.insert(id)
                || !label_ok(*destination)
                || !nonnegative(*cargo)
            {
                return Err(CoreError::value(
                    "invalid or duplicate factorized freight",
                ));
            }
        }
        Ok(law_map)
    }
    fn build_factorized_owned(
        &mut self,
        homes: Vec<HomeFactor>,
        targets: Vec<TargetFactor>,
        modes: Vec<ModeFactor>,
        laws: Vec<(u32, u32, u32, u32)>,
        freight: Vec<FreightFactor>,
        config: (f64, f64, f64, f64, f64),
        labels: Vec<u32>,
        freight_profile: u32,
        choice_rows: Vec<ChoiceRow>,
    ) -> CoreResult<usize> {
        if !self.legs.is_empty() || !self.texts.is_empty() {
            return Err(CoreError::value(
                "direct generation requires an empty calendar",
            ));
        }
        let law_map = self.checked_laws(&homes, &targets, &modes, &laws, &freight, config, &labels, freight_profile)?;
        let nonnegative = |x: f64| x.is_finite() && x >= 0.0;
        // Conservative transient charge for decoded rows, position maps and sorted index.
        let choice_bytes=if choice_rows.is_empty() {0} else {
            choice_rows.iter().try_fold(
                targets.iter().fold(homes.len().saturating_mul(64), |n,t| n.saturating_add(t.6.len().saturating_mul(64)).saturating_add(128)),
                |n,row| n.checked_add(row.2.len().saturating_mul(64)).and_then(|x|x.checked_add(128))
                    .ok_or_else(||CoreError::resource("choice storage overflow"))
            )?
        };
        self.budget(0, choice_bytes)?;
        let choice = choice_index(&choice_rows, &homes, &targets)?;
        let extra = freight.iter().try_fold(choice_bytes, |n, (id, _, _)| {
            n.checked_add(id.len().saturating_mul(2).saturating_add(128))
                .ok_or_else(|| CoreError::resource("factorized storage overflow"))
        })?;
        let base_bytes = self.estimate(0, extra);
        let per_leg = std::mem::size_of::<Leg>() + 64;
        let mut count = 0_usize;
        let mut sums = [0.0_f64; 3];
        let mut corrections = [0.0_f64; 3];
        visit_factorized(
            &homes,
            &targets,
            &modes,
            &law_map,
            &freight,
            config,
            &labels,
            freight_profile,
            &choice,
            |leg| {
                count = count
                    .checked_add(1)
                    .ok_or_else(|| CoreError::resource("factorized storage overflow"))?;
                if count >= u32::MAX as usize
                    || base_bytes.saturating_add(count.saturating_mul(per_leg))
                        > self.byte_budget
                {
                    return Err(CoreError::resource(
                        "native calendar byte budget exceeded; no generated leg committed",
                    ));
                }
                for (i, x) in leg.amounts.into_iter().enumerate() {
                    let next = sums[i] + x;
                    if !nonnegative(x) || !next.is_finite() {
                        return Err(CoreError::value(
                            "factorized calendar amount overflow",
                        ));
                    }
                    corrections[i] += if sums[i].abs() >= x.abs() {
                        (sums[i] - next) + x
                    } else {
                        (x - next) + sums[i]
                    };
                    sums[i] = next;
                    if !(sums[i] + corrections[i]).is_finite() {
                        return Err(CoreError::value(
                            "factorized calendar amount overflow",
                        ));
                    }
                }
                Ok(())
            },
        )?;
        self.budget(count, extra)?;
        self.legs
            .try_reserve_exact(count)
            .map_err(|_| CoreError::resource("calendar allocation failed"))?;
        self.indices
            .try_reserve(count)
            .map_err(|_| CoreError::resource("calendar index allocation failed"))?;
        self.texts
            .try_reserve_exact(freight.len())
            .map_err(|_| CoreError::resource("calendar text allocation failed"))?;
        self.text_indices
            .try_reserve(freight.len())
            .map_err(|_| CoreError::resource("calendar text index allocation failed"))?;
        // The first traversal checked every operation used below. This
        // traversal allocates no per-leg strings or temporary row arrays.
        visit_factorized(
            &homes,
            &targets,
            &modes,
            &law_map,
            &freight,
            config,
            &labels,
            freight_profile,
            &choice,
            |leg| {
                self.indices.insert(leg.id, self.legs.len() as u32);
                self.legs.push(leg);
                Ok(())
            },
        )?;
        for (i, (id, _, _)) in freight.into_iter().enumerate() {
            self.texts.push(id.clone());
            self.text_indices.insert(id, i as u64);
        }
        self.amount_sums = sums;
        self.amount_corrections = corrections;
        Ok(count)
    }
}

/// Name of the only integer realization.
pub(crate) const REALIZATION: &str = "systematic_integer_v1";
/// Integer realization made before the registry (QIM input only): which rows of the dense
/// calendar are kept and how many vehicles or persons the systematic sampling gave them.
/// The dense calendar has one leg per home, purpose, destination and mode, almost all of
/// them with a mass far below one traveller; memory then grows with blocks squared. The
/// sampling is the one the QIM engine applies to the dense calendar (`systematic`, same
/// order, same arithmetic), so the kept rows and their counts are the same.
pub struct SparseRealization {
    /// Row in the dense calendar of every kept leg: the phase key of the QIM samplers.
    pub(crate) ordinals: Vec<u32>,
    /// Vehicles (category 1) or persons (2, 3) of a kept outward leg; 0 for return and freight legs.
    pub(crate) counts: Vec<u32>,
    /// 1 car with a road route, 2 internal, 3 not carried by a car (multimodal), 4 freight, 0 return leg.
    pub(crate) category: Vec<u8>,
    pub(crate) dense_legs: usize,
    /// Fluid mass and integer total of categories 1 to 3 over the whole dense calendar.
    pub(crate) fluid: [f64; 3],
    pub(crate) integer: [u64; 3],
}
/// Running form of `v1_qim_engine::systematic`: the same operations in the same order.
#[derive(Clone, Copy)]
pub(crate) struct Systematic {
    acc: f64,
    comp: f64,
    prev: f64,
}
impl Systematic {
    pub(crate) fn new() -> Self {
        Self { acc: 0., comp: 0., prev: 0.5f64.floor() }
    }
    pub(crate) fn take(&mut self, m: f64) -> u32 {
        let m = if m.is_finite() && m > 0. { m } else { 0. };
        let y = m - self.comp;
        let t = self.acc + y;
        self.comp = (t - self.acc) - y;
        self.acc = t;
        let now = (self.acc + 0.5).floor();
        let n = (now - self.prev).max(0.) as u32;
        self.prev = now;
        n
    }
}
#[cfg(feature = "native-cli")]
impl NativeCalendar {
    #[allow(clippy::too_many_arguments)]
    fn build_factorized_sparse(
        &mut self,
        homes: Vec<HomeFactor>,
        targets: Vec<TargetFactor>,
        modes: Vec<ModeFactor>,
        laws: Vec<(u32, u32, u32, u32)>,
        freight: Vec<FreightFactor>,
        config: (f64, f64, f64, f64, f64),
        labels: Vec<u32>,
        freight_profile: u32,
        choice_rows: Vec<ChoiceRow>,
        car_node: &HashMap<String, Option<String>>,
    ) -> CoreResult<SparseRealization> {
        if !self.legs.is_empty() || !self.texts.is_empty() {
            return Err(CoreError::value("direct generation requires an empty calendar"));
        }
        let law_map = self.checked_laws(&homes, &targets, &modes, &laws, &freight, config, &labels, freight_profile)?;
        let choice = choice_index(&choice_rows, &homes, &targets)?;
        let extra = freight.iter().try_fold(0usize, |n, (id, _, _)| {
            n.checked_add(id.len().saturating_mul(2).saturating_add(128)).ok_or_else(|| CoreError::resource("factorized storage overflow"))
        })?;
        // The registry's own rule for the kind of a leg (v1_engine build), on label indices.
        let mut node_ids: HashMap<&str, u32> = HashMap::new();
        let node: Vec<Option<u32>> = self
            .labels
            .iter()
            .map(|label| {
                car_node.get(label).and_then(|n| n.as_deref()).map(|n| {
                    let next = node_ids.len() as u32;
                    *node_ids.entry(n).or_insert(next)
                })
            })
            .collect();
        let flag = |name: &str| -> Vec<bool> { self.labels.iter().map(|x| x == name).collect() };
        let (car, noncar, intra, inter) = (flag("\"car\""), flag("\"noncar\""), flag("\"intrazonal\""), flag("\"interzonal\""));
        let category = |leg: &Leg| -> usize {
            let m = leg.metadata;
            let (mode, endpoint) = (m[3] as usize, m[7] as usize);
            if intra[endpoint] && (car[mode] || noncar[mode]) {
                2
            } else if car[mode] && inter[endpoint] {
                match (node[m[0] as usize], node[m[1] as usize]) {
                    (Some(a), Some(b)) if a == b => 2,
                    (Some(_), Some(_)) => 1,
                    _ => 3,
                }
            } else {
                3
            }
        };
        let mut pick = [Systematic::new(); 3];
        let (mut fluid, mut integer) = ([0f64; 3], [0u64; 3]);
        let mut selected: Vec<(u32, u32, u8)> = Vec::new();
        let (mut dense, mut kept) = (0usize, 0usize);
        let mut sums = [0.0_f64; 3];
        let mut corrections = [0.0_f64; 3];
        let mut carried = false;
        let nonnegative = |x: f64| x.is_finite() && x >= 0.0;
        visit_factorized(&homes, &targets, &modes, &law_map, &freight, config, &labels, freight_profile, &choice, |leg| {
            if dense >= u32::MAX as usize - 1 {
                return Err(CoreError::resource("factorized storage overflow"));
            }
            for (i, x) in leg.amounts.into_iter().enumerate() {
                let next = sums[i] + x;
                if !nonnegative(x) || !next.is_finite() {
                    return Err(CoreError::value("factorized calendar amount overflow"));
                }
                corrections[i] += if sums[i].abs() >= x.abs() { (sums[i] - next) + x } else { (x - next) + sums[i] };
                sums[i] = next;
            }
            if leg.id >> 62 == 3 {
                kept += 1;
            } else if leg.parent.is_none() {
                let c = category(&leg);
                let mass = if c == 1 { leg.amounts[1] } else { leg.amounts[0] };
                let n = pick[c - 1].take(mass);
                fluid[c - 1] += mass;
                integer[c - 1] += n as u64;
                carried = n > 0;
                if carried {
                    selected.push((dense as u32, n, c as u8));
                    kept += 1;
                }
            } else if carried {
                kept += 1;
            }
            dense += 1;
            Ok(())
        })?;
        self.budget(kept, extra)?;
        self.legs.try_reserve_exact(kept).map_err(|_| CoreError::resource("calendar allocation failed"))?;
        self.indices.try_reserve(kept).map_err(|_| CoreError::resource("calendar index allocation failed"))?;
        self.texts.try_reserve_exact(freight.len()).map_err(|_| CoreError::resource("calendar text allocation failed"))?;
        self.text_indices.try_reserve(freight.len()).map_err(|_| CoreError::resource("calendar text index allocation failed"))?;
        let (mut ordinals, mut counts, mut cats) = (Vec::with_capacity(kept), Vec::with_capacity(kept), Vec::with_capacity(kept));
        let (mut row, mut next) = (0usize, 0usize);
        let mut parent: Option<u32> = None;
        visit_factorized(&homes, &targets, &modes, &law_map, &freight, config, &labels, freight_profile, &choice, |mut leg| {
            let here = row;
            row += 1;
            let (count, cat) = if leg.id >> 62 == 3 {
                (0, 4)
            } else if leg.parent.is_none() {
                if selected.get(next).is_some_and(|s| s.0 as usize == here) {
                    let s = selected[next];
                    next += 1;
                    parent = Some(self.legs.len() as u32);
                    (s.1, s.2)
                } else {
                    parent = None;
                    return Ok(());
                }
            } else {
                let Some(p) = parent.take() else { return Ok(()) };
                leg.parent = Some(p);
                (0, 0)
            };
            self.indices.insert(leg.id, self.legs.len() as u32);
            self.legs.push(leg);
            ordinals.push(here as u32);
            counts.push(count);
            cats.push(cat);
            Ok(())
        })?;
        if row != dense || next != selected.len() || self.legs.len() != kept {
            return Err(CoreError::value("integer realization is not reproducible"));
        }
        for (i, (id, _, _)) in freight.into_iter().enumerate() {
            self.texts.push(id.clone());
            self.text_indices.insert(id, i as u64);
        }
        // Totals stay those of the declared (dense) calendar.
        self.amount_sums = sums;
        self.amount_corrections = corrections;
        Ok(SparseRealization { ordinals, counts, category: cats, dense_legs: dense, fluid, integer })
    }
}

/// Language-neutral marginal declaration, not a Python TripLeg export.
#[cfg(feature = "native-cli")]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactorizedDeclaration {
    pub city_identity: String,
    pub schedule_identity: String,
    pub labels: Vec<String>,
    pub profiles: Vec<Vec<(f64,f64,f64)>>,
    pub homes: Vec<HomeFactor>,
    pub targets: Vec<TargetFactor>,
    pub modes: Vec<ModeFactor>,
    pub laws: Vec<(u32,u32,u32,u32)>,
    pub freight: Vec<FreightFactor>,
    pub config: (f64,f64,f64,f64,f64),
    pub constants: Vec<u32>,
    pub freight_profile: u32,
    #[serde(default)]
    pub destination_choice: Vec<ChoiceRow>,
    /// `systematic_integer_v1`: the integer realization is made before the registry and only
    /// legs that carry a vehicle or a person are stored (QIM input; absent in original manifests).
    #[serde(default)]
    pub realization: Option<String>,
}
#[cfg(feature = "native-cli")]
impl FactorizedDeclaration {
    pub(crate) fn compile(self, budget:usize)->CoreResult<NativeCalendar>{
        if self.realization.is_some(){return Err(CoreError::value("the calendar declares an integer realization; only the QIM runner reads it"))}
        let mut calendar=NativeCalendar::new(budget,self.city_identity,self.schedule_identity)?;
        for (i,label) in self.labels.into_iter().enumerate(){
            if calendar.intern_label(label)? as usize!=i{return Err(CoreError::value("duplicate declaration label"))}
        }
        for (i,profile) in self.profiles.into_iter().enumerate(){
            if calendar.intern_profile(profile)? as usize!=i{return Err(CoreError::value("duplicate declaration profile"))}
        }
        calendar.build_factorized_owned(self.homes,self.targets,self.modes,self.laws,self.freight,self.config,self.constants,self.freight_profile,self.destination_choice)?;
        Ok(calendar)
    }
    /// The calendar with its integer realization. `car_node` gives the road access node of every
    /// activity label (None: no car access), as the registry reads it from `static.activities`.
    pub(crate) fn compile_realized(self, budget: usize, car_node: &HashMap<String, Option<String>>) -> CoreResult<(NativeCalendar, SparseRealization)> {
        if self.realization.as_deref() != Some(REALIZATION) {
            return Err(CoreError::value("unknown calendar realization"));
        }
        let mut calendar = NativeCalendar::new(budget, self.city_identity, self.schedule_identity)?;
        for (i, label) in self.labels.into_iter().enumerate() {
            if calendar.intern_label(label)? as usize != i {
                return Err(CoreError::value("duplicate declaration label"));
            }
        }
        for (i, profile) in self.profiles.into_iter().enumerate() {
            if calendar.intern_profile(profile)? as usize != i {
                return Err(CoreError::value("duplicate declaration profile"));
            }
        }
        let realization = calendar.build_factorized_sparse(self.homes, self.targets, self.modes, self.laws, self.freight, self.config, self.constants,
            self.freight_profile, self.destination_choice, car_node)?;
        Ok((calendar, realization))
    }
}
/// Calendar of a native declaration as the registry and the multimodal layer read it: dense,
/// or realized when the declaration says so and the caller is the QIM runner.
#[cfg(feature = "native-cli")]
pub(crate) fn compile_manifest(manifest: &serde_json::Value, budget: usize, realized: bool) -> CoreResult<(NativeCalendar, Option<SparseRealization>)> {
    let decl: FactorizedDeclaration = serde_json::from_value(manifest.get("calendar").cloned().ok_or_else(|| CoreError::value("calendar missing"))?)
        .map_err(|e| CoreError::value(format!("calendar declaration: {e}")))?;
    if decl.realization.is_none() {
        return Ok((decl.compile(budget)?, None));
    }
    if !realized {
        return Err(CoreError::value("the calendar declares an integer realization; only the QIM runner reads it"));
    }
    let mut car = HashMap::new();
    for a in manifest["static"]["activities"].as_array().ok_or_else(|| CoreError::value("static activities missing"))? {
        let label = a[0].as_str().ok_or_else(|| CoreError::value("activity label"))?;
        car.insert(label.to_owned(), a[2].as_str().map(str::to_owned));
    }
    let (calendar, realization) = decl.compile_realized(budget, &car)?;
    Ok((calendar, Some(realization)))
}

#[cfg(all(test, feature = "native-cli"))]
mod destination_choice_tests {
    use super::*;
    fn fixture() -> serde_json::Value {
        serde_json::json!({
            "city_identity":"toy-city","schedule_identity":"toy-calendar",
            "labels":["none","h0","h1","work","d0","d1","car","home"],
            "profiles":[[[0.,3600.,1.]]],
            "homes":[[1,5.,0],[2,5.,0]],
            "targets":[[3,0,0,10.,10.,false,[[4,4.],[5,6.]]]],
            "modes":[[6,6,1.,1.,false]],"laws":[],"freight":[],
            "config":[10.,0.,0.,3600.,1000.],"constants":[0,7,2,2,2,2,6,6],
            "freight_profile":0
        })
    }
    #[test]
    fn destination_choice_changes_only_named_row() {
        let mut v = fixture();
        let baseline: FactorizedDeclaration = serde_json::from_value(v.clone()).unwrap();
        let old = baseline.compile(1024*1024).unwrap();
        v["destination_choice"] = serde_json::json!([[1,3,[[4,7.],[5,3.]]]]);
        let dec: FactorizedDeclaration = serde_json::from_value(v).expect("native sparse destination choice must be supported");
        let new = dec.compile(1024*1024).unwrap();
        assert_eq!(old.owned_legs().len(),new.owned_legs().len());
        assert_eq!(old.totals(),new.totals());
        assert_eq!(new.owned_legs().iter().filter(|l|l.parent.is_none()).map(|l|l.amounts[0]).collect::<Vec<_>>(),vec![3.5,1.5,2.,3.]);
        for (a,b) in old.owned_legs().iter().zip(new.owned_legs()) {
            assert_eq!(a.id,b.id);
            assert_eq!(a.metadata,b.metadata);
        }
        for pair in new.owned_legs().chunks_exact(2) {
            assert_eq!(pair[0].amounts,pair[1].amounts);
        }
    }
    #[test]
    fn destination_choice_rejects_unbalanced_or_unknown() {
        for weights in [serde_json::json!([[4,8.],[5,3.]]),serde_json::json!([[4,4.],[99,6.]]) ,serde_json::json!([[4,4.],[4,4.]])] {
            let mut v=fixture();
            v["destination_choice"]=serde_json::json!([[1,3,weights]]);
            if let Ok(dec)=serde_json::from_value::<FactorizedDeclaration>(v) {
                assert!(dec.compile(1024*1024).is_err());
            }
        }
    }
}

#[cfg(all(test, feature = "native-cli"))]
mod realization_tests {
    use super::*;
    /// Three homes, four destinations, car / bus / noncar. h0-d0 is a same-block pair
    /// (intrazonal law), h1 and d1 share a road access node, d3 has no car access.
    fn fixture() -> serde_json::Value {
        serde_json::json!({
            "city_identity":"toy-city","schedule_identity":"toy-calendar",
            "labels":["null","h0","h1","h2","d0","d1","d2","d3","\"work\"","\"car\"","\"bus\"","\"scheduled_bus\"","\"noncar\"",
                "\"return_home\"","\"interzonal\"","\"intrazonal\"","\"external\"","\"delivery\"","\"freight\"","law0","svc"],
            "profiles":[[[0.,3600.,1.]]],
            "homes":[[1,70.,0],[2,50.,1],[3,30.,0]],
            "targets":[[8,0,0,90.,120.,false,[[4,30.],[5,40.],[6,20.],[7,30.]]]],
            "modes":[[9,9,0.6,1.25,false],[10,11,0.25,25.,false],[12,0,0.15,1.,true]],
            "laws":[[1,4,8,19]],"freight":[["freight:a",20,4.]],
            "config":[150.,0.2,0.,3600.,1000.],"constants":[0,13,14,15,16,17,18,18],
            "freight_profile":0
        })
    }
    fn car_nodes() -> HashMap<String, Option<String>> {
        [("h0", Some("na")), ("h1", Some("nb")), ("h2", Some("nc")), ("d0", Some("nd")), ("d1", Some("nb")), ("d2", Some("ne")), ("d3", None)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.map(str::to_owned)))
            .collect()
    }
    /// Batch form written out again here: floor(C_i + 1/2) - floor(C_{i-1} + 1/2) with a compensated sum.
    fn batch(masses: &[f64]) -> Vec<u32> {
        let (mut acc, mut comp, mut prev, mut out) = (0f64, 0f64, 0f64, vec![]);
        for &m in masses {
            let y = m - comp;
            let t = acc + y;
            comp = (t - acc) - y;
            acc = t;
            let now = (acc + 0.5).floor();
            out.push((now - prev) as u32);
            prev = now;
        }
        out
    }
    #[test]
    fn realization_keeps_exactly_the_sampled_rows() {
        let dense = serde_json::from_value::<FactorizedDeclaration>(fixture()).unwrap().compile(1 << 20).unwrap();
        let mut v = fixture();
        v["realization"] = serde_json::json!(REALIZATION);
        assert!(serde_json::from_value::<FactorizedDeclaration>(v.clone()).unwrap().compile(1 << 20).is_err());
        let (sparse, real) = serde_json::from_value::<FactorizedDeclaration>(v).unwrap().compile_realized(1 << 20, &car_nodes()).unwrap();
        let rows = dense.owned_legs();
        let labels = dense.owned_labels();
        let nodes = car_nodes();
        // Reference classification from the label text, then the batch sampler per category.
        let class = |l: &Leg| -> usize {
            let (mode, end) = (labels[l.metadata[3] as usize].as_str(), labels[l.metadata[7] as usize].as_str());
            let node = |k: u32| nodes.get(&labels[k as usize]).cloned().flatten();
            if end == "\"intrazonal\"" && mode != "\"bus\"" {
                2
            } else if mode == "\"car\"" {
                match (node(l.metadata[0]), node(l.metadata[1])) {
                    (Some(a), Some(b)) => 1 + (a == b) as usize,
                    _ => 3,
                }
            } else {
                3
            }
        };
        let outward: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].parent.is_none() && rows[i].id >> 62 != 3).collect();
        let mut count = vec![0u32; rows.len()];
        let mut seen = [0usize; 3];
        for c in 1..=3 {
            let members: Vec<usize> = outward.iter().copied().filter(|&i| class(&rows[i]) == c).collect();
            seen[c - 1] = members.len();
            let masses: Vec<f64> = members.iter().map(|&i| rows[i].amounts[if c == 1 { 1 } else { 0 }]).collect();
            for (&i, n) in members.iter().zip(batch(&masses)) {
                count[i] = n;
            }
            assert_eq!(real.integer[c - 1], members.iter().map(|&i| count[i] as u64).sum::<u64>());
            assert!((real.fluid[c - 1] - masses.iter().sum::<f64>()).abs() < 1e-9);
            assert!((real.fluid[c - 1] - real.integer[c - 1] as f64).abs() <= 0.5 + 1e-9);
        }
        assert!(seen.iter().all(|&n| n > 0), "every category must occur in the fixture: {seen:?}");
        let mut expected = vec![];
        for &i in &outward {
            if count[i] > 0 {
                expected.push((i, count[i], class(&rows[i]) as u8));
                expected.push((i + 1, 0, 0));
            }
        }
        expected.push((rows.len() - 1, 0, 4));
        assert!(expected.len() < rows.len() && expected.len() > 3);
        let kept = sparse.owned_legs();
        assert_eq!(kept.len(), expected.len());
        assert_eq!(real.dense_legs, rows.len());
        let mut last_outward = None;
        for (k, &(i, n, c)) in expected.iter().enumerate() {
            assert_eq!((real.ordinals[k] as usize, real.counts[k], real.category[k]), (i, n, c));
            assert_eq!((kept[k].id, kept[k].cohort, kept[k].metadata, kept[k].amounts, kept[k].dwell), (rows[i].id, rows[i].cohort, rows[i].metadata, rows[i].amounts, rows[i].dwell));
            if c == 0 {
                assert_eq!(kept[k].parent, last_outward);
                assert_eq!(rows[i].parent, Some(i as u32 - 1));
            } else {
                assert_eq!(kept[k].parent, None);
                last_outward = Some(k as u32);
            }
        }
        assert_eq!(sparse.totals(), dense.totals());
    }
}
