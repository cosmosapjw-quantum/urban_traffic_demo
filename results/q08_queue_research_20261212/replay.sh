#!/usr/bin/env bash
# Linux, Rust, GNU time/timeout, tar, zstd, sha256sum. Start at the repository root.
set -euo pipefail
out=results/q08_queue_research_20261212
test -f "$out/replay-inputs.tar.zst"
dest=${1:?provide a fresh output directory}
mkdir "$dest"
dest=$(cd "$dest" && pwd)
old=$dest/old
mkdir "$old"
tar --zstd -xf "$out/replay-inputs.tar.zst" -C "$old"
(cd "$old";sha256sum -c "$OLDPWD/$out/replay-inputs.sha256")
cargo build --release --locked -j 4 -p metroflow-rust -p metroflow-control \
 --bin metroflow-frozen-prepare --bin metroflow-qim-mm-prepare \
 --bin metroflow-qim-access-audit --bin metroflow-qim-run \
 --bin metroflow-queue-run --bin metroflow-queue-report --bin metroflow-queue-figure
bins=$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd)
groups=(base gain300 causal anchors)
for g in "${groups[@]}"; do
  "$bins/metroflow-queue-run" "$bins" "$old" "$dest/$g-pair" "$g"
  for grid in coarse fine; do
    cp "$dest/$g-pair/$g/$grid/day.locks.json" "$dest/$g-$grid.json"
  done
done
"$bins/metroflow-queue-report" "$dest" "$old" "${groups[@]}" >"$dest/comparison.json"
"$bins/metroflow-queue-figure" "$dest"
"$bins/metroflow-queue-report" --trials "$bins" "$old" "$dest/trials"
echo "Results in $dest"
