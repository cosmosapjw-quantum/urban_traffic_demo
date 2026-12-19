set -euo pipefail
dir=crates/metroflow-control/examples
test ! -e "$dir/q13_matrix_driver.rs"
test ! -e "$dir/q13_matrix_recheck.rs"
trap 'rm -f "$dir/q13_matrix_driver.rs" "$dir/q13_matrix_recheck.rs"' EXIT
# Extend visibility in a temporary copy only.
sed 's/^fn quick_tdsp_regret/pub fn quick_tdsp_regret/' crates/metroflow-control/src/bin/metroflow-q10-city-traffic.rs > "$dir/q13_matrix_driver.rs"
cp "$(dirname "$0")/replay9.rs" "$dir/q13_matrix_recheck.rs"
export RAYON_NUM_THREADS=8
git research cargo run --offline --locked --release -p metroflow-control --example q13_matrix_recheck -- "$1/input" "$2"
