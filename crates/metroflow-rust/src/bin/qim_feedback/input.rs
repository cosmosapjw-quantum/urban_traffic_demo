use _metroflow_rust::qim_access_audit::count;
use _metroflow_rust::qim_luti::{spec_without_mm, Stock};
use serde::Deserialize;
use serde_json::Number;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct ChainLink {
    city_identity: String,
    next_city_identity: String,
    access_record_sha256: String,
}
#[derive(Deserialize)]
struct StockFile {
    schema: String,
    epoch: usize,
    city_identity: String,
    run_city_identity: String,
    manifest_static_identity: String,
    stocks: Vec<Stock>,
    chain: Vec<ChainLink>,
    #[serde(default)]
    mm_identity: String,
    #[serde(default)]
    run_spec: String,
}
#[derive(Deserialize)]
struct Access {
    binding: Binding,
    full: Full,
}
#[derive(Deserialize)]
struct Binding {
    city_identity: String,
    manifest_static_identity: String,
    run_spec: String,
    end_s: f64,
}
#[derive(Deserialize)]
struct Full {
    schema: String,
    end_s: f64,
    tau_s: f64,
    rows: Vec<Row>,
    totals: Requested,
}
#[derive(Deserialize)]
struct Requested {
    requested: Number,
}
#[derive(Deserialize)]
struct Row {
    block: String,
    no_observation: bool,
    requested: Number,
    residents: Number,
    impedance_mean: Option<f64>,
}

pub struct Block {
    pub score: Option<f64>,
    pub added: u64,
    pub inmigrants: u64,
}
pub struct Day {
    pub epoch: usize,
    pub blocks: BTreeMap<String, Block>,
    pub access_sha: String,
    city: String,
    chain: Vec<ChainLink>,
    access_path: PathBuf,
    pub tau_s: f64,
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

impl Day {
    pub fn read(state: &Path, access: &Path) -> Result<Self, String> {
        let s: StockFile = serde_json::from_slice(&read(state)?)
            .map_err(|e| format!("{}: {e}", state.display()))?;
        let bytes = read(access)?;
        let a: Access =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", access.display()))?;
        let spec = &a.binding.run_spec;
        if s.schema != "qim_luti_state_v1"
            || a.full.schema != "qim_access_full_v1"
            || s.chain.len() != s.epoch
            || s.city_identity.is_empty()
            || s.run_city_identity.is_empty()
            || s.manifest_static_identity.is_empty()
            || s.run_city_identity != a.binding.city_identity
            || s.manifest_static_identity != a.binding.manifest_static_identity
            || !s.mm_identity.is_empty()
                && !spec
                    .split(';')
                    .filter_map(|v| v.strip_prefix("mm="))
                    .eq(std::iter::once(s.mm_identity.as_str()))
            || !s.run_spec.is_empty() && s.run_spec != spec_without_mm(spec)
            || ![a.full.end_s, a.binding.end_s]
                .iter()
                .all(|t| (t - 86400.).abs() <= 1e-6)
            || !(a.full.tau_s > 0. && a.full.tau_s.is_finite())
        {
            return Err(format!(
                "{}: incompatible day binding/schema",
                access.display()
            ));
        }
        let mut stocks = BTreeMap::new();
        for stock in s.stocks {
            if stock.id.is_empty() || stocks.insert(stock.id.clone(), stock).is_some() {
                return Err("duplicate or empty stock id".into());
            }
        }
        let mut blocks = BTreeMap::new();
        let mut requests = 0u64;
        for row in a.full.rows {
            let stock = stocks
                .remove(&row.block)
                .ok_or_else(|| format!("unknown block {}", row.block))?;
            let residents = stock
                .original
                .checked_add(stock.inmigrants)
                .ok_or("resident overflow")?;
            let requested = count(&row.requested)?;
            requests = requests
                .checked_add(requested)
                .ok_or("daily request overflow")?;
            if residents != count(&row.residents)?
                || row.no_observation != (requested == 0)
                || row.no_observation != row.impedance_mean.is_none()
                || row
                    .impedance_mean
                    .is_some_and(|v| !(0.0..=1.0).contains(&v))
            {
                return Err(format!(
                    "invalid observation or stock in block {}",
                    row.block
                ));
            }
            if blocks
                .insert(
                    row.block,
                    Block {
                        score: row.impedance_mean,
                        added: stock.added,
                        inmigrants: stock.inmigrants,
                    },
                )
                .is_some()
            {
                return Err("duplicate access block".into());
            }
        }
        if requests != count(&a.full.totals.requested)?
            || stocks
                .values()
                .any(|v| v.original != 0 || v.inmigrants != 0)
        {
            return Err("incomplete resident-origin or request ledger".into());
        }
        Ok(Self {
            epoch: s.epoch,
            city: s.city_identity,
            blocks,
            access_sha: format!("{:x}", Sha256::digest(bytes)),
            access_path: access.to_owned(),
            chain: s.chain,
            tau_s: a.full.tau_s,
        })
    }

    pub fn follows(&self, old: &Self) -> Result<(), String> {
        let link = self.chain.last().ok_or("missing previous growth")?;
        if old.epoch.checked_add(1) != Some(self.epoch)
            || link.city_identity != old.city
            || link.next_city_identity != self.city
            || self.tau_s != old.tau_s
        {
            return Err("incompatible growth lineage or impedance scale".into());
        }
        if link.access_record_sha256 != old.access_sha {
            // The producer hashes the canonical serialized JSON value. Accept whitespace/key order changes.
            let bytes = read(&old.access_path)?;
            if format!("{:x}", Sha256::digest(&bytes)) != old.access_sha {
                return Err("access file changed during scan".into());
            }
            let value: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let canonical = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
            if link.access_record_sha256 != format!("{:x}", Sha256::digest(canonical)) {
                return Err("growth step consumed a different access record".into());
            }
        }
        Ok(())
    }
}
