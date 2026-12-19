#!/bin/bash
# Compare the CPU-only build with the frozen Q12 output hashes.
set -euo pipefail
bin=$(realpath "$1")
cities=$(realpath "$2")
out=$(realpath "$3")
here=$(realpath "$(dirname "$0")")
(cd "$cities"; sha256sum --quiet -c "$here/cities.sha256")
mkdir "$out"
sha256sum "$bin" > "$out/exe"
for threads in 1 8; do
    mkdir "$out/$threads"
    while read -r city digest; do
        dst=$out/$threads/$city
        RAYON_NUM_THREADS=$threads "$bin" fabric-city "$cities/$city" "$dst" > "$dst.time"
        echo "$digest  $dst" | sha256sum --quiet -c -
        echo "$threads $city $digest"
    done < "$here/maps.tsv"
done
