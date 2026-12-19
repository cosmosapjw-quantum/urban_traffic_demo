#!/bin/bash
# Isolate original Q12 sum, expansion and tests, excluding unused validation methods.
set -euo pipefail
sim=crates/metroflow-rust
mkdir -p "$sim/tests"
file=$sim/tests/q13_sum_probe.rs
test ! -e "$file"
trap 'rm -f "$file"' EXIT
git show 0dfbe197f8d1826ad68b3776ae9bbf64448adbc8:"$sim/src/v1_road.rs" |
    sed -n '2185,2208p;2226,2281p;10396,$p' > "$file"
sha256sum "$file"
git research cargo test --release --locked --offline -j1 -p metroflow-rust --test q13_sum_probe
