#!/bin/bash
set -euo pipefail
B=$(realpath "$1")
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
src=$PWD/artifacts/qim_q04_entry_closure_20261204/C04
mkdir "$fixture/entry"
ln -s "$src/ENTRY_GATE.json" "$fixture/entry/ENTRY_GATE.json"
ln -s "$src/allocation_fixtures.json" "$fixture/allocation_fixtures.json"
export METROFLOW_NATIVE_BIN_DIR=$B METROFLOW_Q04_NATIVE_FIXTURE_ROOT=$fixture
# The current native release implements both historical command interfaces.
export METROFLOW_Q04_CONTROL_BIN=$B/metroflow METROFLOW_Q04_C03_LUTI_BIN=$B/metroflow-qim-luti METROFLOW_Q04_C04_LUTI_BIN=$B/metroflow-qim-luti
export PYTHONDONTWRITEBYTECODE=1
if [[ ${2:-} != installed ]]; then export PYTHONPATH="$PWD/frontend/src"; fi
python3 -m unittest discover -s frontend/tests -p 'test_*.py' -v
