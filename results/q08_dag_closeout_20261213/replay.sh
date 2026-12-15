#!/usr/bin/env bash
# Reproducible verification entrypoint for the 16-node MetroFlow Q08 DAG closeout bundle.
# Usage:
#   ./results/q08_dag_closeout_20261213/replay.sh --check
set -euo pipefail
mode="${1:---check}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

if [ "$mode" != "--check" ]; then
  echo "usage: $0 --check" >&2
  exit 2
fi

(cd results/q08_clock_20261213 && sha256sum -c SHA256SUMS)
(cd results/q08_perf_20261213 && sha256sum -c SHA256SUMS)
(cd results/q08_dag_closeout_20261213 && sha256sum -c SHA256SUMS)

RUSTFLAGS="-D warnings" cargo check --offline --locked -j3 --workspace
RUSTFLAGS="-D warnings" cargo check --offline --locked -j3 -p metroflow-rust --no-default-features --features python-extension

cargo test --offline --locked -j3 -p metroflow-rust --lib -- osm_window_port qim_luti
cargo test --offline --locked -j3 -p metroflow-rust --test q08_property_invariants
cargo test --offline --locked -j3 -p metroflow-control \
  --bin metroflow-archive-port --bin metroflow-route-grid --bin metroflow-service-arms \
  --bin metroflow-validate-proof-shape --bin metroflow-package-synth --bin metroflow-release-audit \
  --test q08_convergence_dag --test q08_event_record --test q08_event_baseline \
  --test q08_clock_separation --test q08_perf_crossover --test q08_archive_port \
  --test q08_route_service --test q08_validate_proof_shape --test q08_luti_fine \
  --test q08_package_synth_release

PYTEST_DISABLE_PLUGIN_AUTOLOAD=1 PYTHONPATH=frontend/src python3 -m pytest frontend/tests -q

cargo run --offline --locked -p metroflow-control --bin metroflow -- plan validate-repo --root . > /dev/null
cargo run --offline --locked -p metroflow-control --bin metroflow-q08-validate-design
python3 tools/research/q06_check_docs.py
echo "q08_dag_closeout_20261213 replay --check OK"
