use crate::{file_sha, require, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashSet, fs::File, path::Path};

#[derive(Deserialize)]
struct Manifest {
    schema: String,
    osm_attribution: String,
    files: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    kind: String,
    bytes: u64,
    sha256: String,
}

pub fn verify(manifest: &Path, raw: &Path) -> Result<Value> {
    let source = File::open(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let corpus: Manifest = serde_json::from_reader(source).map_err(|e| e.to_string())?;
    require(
        corpus.schema == "metroflow_external_corpus_v1",
        "unknown corpus schema",
    )?;
    require(!corpus.files.is_empty(), "empty corpus")?;
    let root = raw
        .canonicalize()
        .map_err(|e| format!("{}: {e}", raw.display()))?;
    let mut seen = HashSet::new();
    for entry in &corpus.files {
        let name = &entry.path;
        require(
            !name.contains('\\')
                && !name.contains(':')
                && name.split('/').all(|s| !matches!(s, "" | "." | "..")),
            "expected relative corpus path",
        )?;
        require(seen.insert(name), "duplicate corpus path")?;
        match entry.kind.as_str() {
            "osm" => require(
                corpus
                    .osm_attribution
                    .contains("OpenStreetMap contributors")
                    && corpus.osm_attribution.contains("ODbL 1.0"),
                "missing OSM attribution or license",
            )?,
            "flagship" => (),
            _ => return Err(format!("{name}: unknown corpus kind")),
        }
        let file = root
            .join(name)
            .canonicalize()
            .map_err(|e| format!("{name}: {e}"))?;
        require(file.starts_with(&root), "corpus file outside raw directory")?;
        let meta = file.metadata().map_err(|e| format!("{name}: {e}"))?;
        require(
            meta.is_file() && meta.len() == entry.bytes,
            &format!("{name}: byte length mismatch"),
        )?;
        require(
            file_sha(&file)? == entry.sha256,
            &format!("{name}: SHA-256 mismatch"),
        )?;
    }
    Ok(
        json!({"status":"VERIFIED","files_verified":seen.len(),"manifest_sha256":file_sha(manifest)?}),
    )
}
