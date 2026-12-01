"""Write the machine-readable evidence manifest of the QIM structural audit.

Usage: python3 -I make_manifest.py WORKTREE OUT_JSON
Claims carry one status from STATUS; artifacts are hashed from the committed copies.
"""
import hashlib
import json
import os
import subprocess
import sys

WT, OUT = sys.argv[1], sys.argv[2]
STATUS = ["established", "literature-supported", "derived", "numerically checked",
          "implementation-verified", "conjectural", "unresolved", "blocked"]
A = "artifacts/qim_audit_20261201"


def git(*args):
    return subprocess.check_output(["git", "-C", WT, *args], text=True).strip()


def sha(path):
    h = hashlib.sha256()
    with open(os.path.join(WT, path), "rb") as fh:
        for block in iter(lambda: fh.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


CLAIMS = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "manifest_claims.json")))
for c in CLAIMS:
    assert c["status"] in STATUS, c
artifacts = []
for root, _, files in os.walk(os.path.join(WT, A)):
    for f in sorted(files):
        p = os.path.relpath(os.path.join(root, f), WT)
        artifacts.append({"path": p, "sha256": sha(p), "bytes": os.path.getsize(os.path.join(WT, p))})
for p in ["docs/research/QIM_STRUCTURAL_AUDIT_20261201.md", "docs/research/qim_audit_20261201/HISTORY_AUDIT.md",
          "crates/metroflow-rust/src/v1_qim_road.rs", "crates/metroflow-rust/src/v1_qim_engine.rs",
          "crates/metroflow-rust/src/bin/metroflow-qim-run.rs", "tools/research/qim_reference.py"]:
    if os.path.exists(os.path.join(WT, p)):
        artifacts.append({"path": p, "sha256": sha(p), "bytes": os.path.getsize(os.path.join(WT, p))})
manifest = {
    "schema": "metroflow_qim_evidence_manifest_v1",
    "audit": "MetroFlow independent structural audit and QIM redesign, 2026-12-01",
    "branch": "research/qim-structural-audit-20261201",
    "base_commit": git("rev-parse", "81922513"),
    "commits": git("log", "--format=%H %s", "81922513..HEAD").splitlines(),
    "status_vocabulary": STATUS,
    "identities": {
        "original": "native-whole-v1 (V03 exact interval-FIFO); unchanged, not counted",
        "qim": "qim-engine-v0+qim-road-v1+spatial-queue-finite-response (primary); qim-road-v0 results kept as evidence",
        "controls": "qim-engine-v0+qim-road-v1+v03-bulk (control only)",
    },
    "claims": CLAIMS,
    "artifacts": artifacts,
    "external_evidence_not_in_git": {
        "raw_dir": "/home/cosmosapjw/metroflow_qim_raw_20261201 (traces, receipts, state files; checksums in RAW_ALL_SHA256SUMS of the backup)",
        "backup_dir": "/home/cosmosapjw/research_backups/metroflow_qim_audit_20261201",
        "original_checkpoints_read_only": [
            "/home/cosmosapjw/research_backups/metroflow_akm3_k14_product_contract_20261130/original-v4-25750.bin",
            "/home/cosmosapjw/research_backups/metroflow_akm4_e8_junction_20261201/original-v4-25760.bin",
        ],
    },
}
json.dump(manifest, open(OUT, "w"), indent=1, ensure_ascii=False)
print(len(CLAIMS), "claims;", len(artifacts), "artifacts")
