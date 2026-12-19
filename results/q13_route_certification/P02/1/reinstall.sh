set -euo pipefail
dst=$1
source_tree=$2
mkdir "$dst"
export HOME="$dst/home" XDG_CACHE_HOME="$dst/home/.cache" PIP_NO_CACHE_DIR=1 UV_NO_CACHE=1
mkdir "$HOME"
unset PYTHONPATH PYTHONHOME LD_LIBRARY_PATH METROFLOW_NATIVE_BIN_DIR
cd "$dst"
for f in "$DOWN/assets"/*.tar.zst; do tar --zstd -xf "$f"; done
sha256sum --quiet -c "$DOWN/assets/installed.sha256"
test -z "$(find . -name '*.pyc' -o -name __pycache__)"
/usr/bin/python3 -m venv env
env/bin/python -IB -m pip install --no-cache-dir ./frontend > pip.log 2>&1
env/bin/python -IB -c 'import sys,metroflow_frontend; assert metroflow_frontend.__file__.startswith(sys.prefix+"/")'
env/bin/python -IB -c 'import sys;sys.path.insert(0,sys.argv[1]);import _metroflow_rust;assert _metroflow_rust.__file__==sys.argv[1]+"/_metroflow_rust.so"' "$dst"
export HOME="$dst/empty" PATH="$dst/bin:/usr/bin:/bin"
mkdir "$HOME"
export XDG_CACHE_HOME="$HOME/.cache"
metroflow --help > help.txt
metroflow capabilities > capabilities.json
metroflow plan validate --root "$source_tree" > plan.json
metroflow-q13-release-gate --root "$source_tree" --require-approved > gate.json
jq -e '.version=="1.5.2" and .release_accepted==true and .production_release_status=="APPROVED"' plan.json
cmp gate.json "$M/installed/gate.json"
bash "$source_tree/$Q/C06/1/witness.sh" "$dst/bin/metroflow-qim-run" "$dst/example/diamond9.json" "$dst/diamond" > scenario.sha256
for s in on off; do
 cmp "$M/installed/diamond/$s.csv" "diamond/$s.csv"
 cmp <(jq -c '[.state_digests[].sha256]' "$source_tree/$A/raw/$s.json") <(jq -c '[.state_digests[].sha256]' "diamond/$s.json")
done
env/bin/python -IB -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$(sha256sum example/spatial.json|cut -c1-64)" > view.html
cmp view.html "$M/installed/view.html"
sha256sum view.html gate.json plan.json diamond/*.csv
