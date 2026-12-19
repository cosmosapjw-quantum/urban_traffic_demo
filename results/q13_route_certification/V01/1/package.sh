#!/bin/bash
# Invoke at the source tree to be shipped after a locked release build.
set -euo pipefail
bin=$(realpath "$1")
out=$(realpath "$2")
capture=$(realpath "$3")
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage"/{bin,example}
for name in metroflow metroflow-{qim-luti-step,morph-city,q08-validate-design,qim-run,q13-release-gate}; do
    install -m755 "$bin/$name" "$stage/bin/$name"
done
install -m644 artifacts/q13_route_certification/diamond9.json "$stage/example/"
install -m755 "$bin/lib_metroflow_rust.so" "$stage/_metroflow_rust.so"
git archive HEAD frontend/pyproject.toml frontend/src | tar xf - -C "$stage"
for part in spatial temporal; do
    file=$capture/product/frontend_combined/$part.json
    sha=$(jq -r --arg name "${part}_json_sha256" '.spatial_replay_and_python_frontend_audit.combined_dyadic_causal_dedicated[$name]' results/q13_route_certification/C09/1/combined.json)
    echo "$sha  $file" | sha256sum --quiet -c -
    install -m644 "$file" "$stage/example/"
done
test -z "$(find "$stage" -name '*.pyc' -o -name __pycache__)"
pack() {
    local kind=$1
    shift
    tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$stage" -cf - "$@" |
        zstd -q -T1 -8 -o "$out/metroflow-v1.5.2-x86_64-linux-$kind.tar.zst"
}
pack cli bin example/diamond9.json
pack python-frontend _metroflow_rust.so frontend example/spatial.json example/temporal.json
(cd "$stage"; find bin frontend example _metroflow_rust.so -type f -print0|sort -z|xargs -0 sha256sum) > "$out/installed.sha256"
