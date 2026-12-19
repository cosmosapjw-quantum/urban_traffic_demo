#!/bin/bash
# Use a new directory and an isolated Python installation per trial.
set -euo pipefail
assets=$(realpath "$1")
dst=$(realpath -m "$2")
root=$(realpath "$3")
mode=${4:-candidate}
mkdir "$dst"
mkdir "$dst/home"
for a in cli python-frontend; do
    tar --zstd -xf "$assets/metroflow-v1.5.2-x86_64-linux-$a.tar.zst" -C "$dst"
done
cd "$dst"
sha256sum --quiet -c "$assets/installed.sha256"
test -z "$(find . -name '*.pyc' -o -name __pycache__)"
uv venv --offline --python /usr/bin/python3 "$dst/python"
uv pip install --offline --python "$dst/python/bin/python3" "$dst/frontend"
unset PYTHONPATH PYTHONHOME LD_LIBRARY_PATH METROFLOW_NATIVE_BIN_DIR
export HOME=$dst/home PATH=$dst/bin:/usr/bin:/bin
"$dst/python/bin/python3" -IB -c 'import metroflow_frontend,sys; assert metroflow_frontend.__file__.startswith(sys.prefix+"/")'
"$dst/python/bin/python3" -IB -c 'import sys;sys.path.insert(0,sys.argv[1]);import _metroflow_rust;assert _metroflow_rust.__file__==sys.argv[1]+"/_metroflow_rust.so"' "$dst"
metroflow --help > help.txt
metroflow capabilities > capabilities.json
metroflow plan validate --root "$root" > plan.json
jq -e '.version=="1.5.2"' plan.json
args=()
if [[ $mode == approved ]]; then args=(--require-approved); else test "$mode" = candidate; fi
metroflow-q13-release-gate --root "$root" "${args[@]}" > gate.json
bash "$root/results/q13_route_certification/C06/1/witness.sh" "$dst/bin/metroflow-qim-run" "$dst/example/diamond9.json" "$dst/diamond" > scenario.sha256
for s in on off; do
    cmp <(jq -c '[.state_digests[].sha256]' "$root/artifacts/q13_route_certification/raw/$s.json") <(jq -c '[.state_digests[].sha256]' "diamond/$s.json")
done
sha=$(sha256sum example/spatial.json|cut -d' ' -f1)
"$dst/python/bin/python3" -IB -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$sha" > view.html
html=$(jq -r '.spatial_replay_and_python_frontend_audit.combined_dyadic_causal_dedicated.html_sha256' "$root/results/q13_route_certification/C09/1/combined.json")
echo "$html  view.html" |sha256sum -c -
cat gate.json
