#!/bin/bash
# Rebuild per-trip controls from the immutable production solver. No legacy
# solver is linked into the product. Use a unique temporary cargo example.
set -euo pipefail
C=crates/metroflow-control
src=7fc4e451556d13196a7656bb42f787ccfc0db650
out=$(realpath "$1")
mkdir -p "$out/legacy"
mkdir -p "$C/examples"
name=q13_legacy_control
example=$C/examples/$name.rs
test ! -e "$example"
for mod in q10_theory q10_tdsp; do
    if [[ -e $out/legacy/$mod.rs ]]; then git show "$src:$C/src/$mod.rs" | cmp - "$out/legacy/$mod.rs"; else git show "$src:$C/src/$mod.rs" > "$out/legacy/$mod.rs"; fi
done
trap 'rm -f "$example"' EXIT
{
    echo '#![allow(dead_code)]'
    echo 'pub use metroflow_control::{read_json, require, Result};'
    printf '#[path="%s/legacy/q10_theory.rs"] mod q10_theory;\n' "$out"
    printf '#[path="%s/legacy/q10_tdsp.rs"] mod q10_tdsp;\n' "$out"
    sed -e 's/^\/\/!/\/\//' -e 's/metroflow_control::q10_/crate::q10_/g' "$C/src/bin/metroflow-q13-rows.rs"
} > "$example"
git research cargo build --release --locked --offline -j2 -p metroflow-control --example "$name"
