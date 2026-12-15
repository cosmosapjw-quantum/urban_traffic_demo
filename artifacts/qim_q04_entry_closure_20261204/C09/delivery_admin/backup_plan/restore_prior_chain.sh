#!/usr/bin/env bash
# PLAN SCRIPT. No execution occurred during planning.
# Restores prior Git content into a caller-named NEW bare repository.
# The old raw helper writes verification logs into its archive; do not run it on
# the protected canonical archive during this task. See PLAN.md for that route.
set -euo pipefail
new_destination=${1:?a new nonexistent source restore destination is required}
base=/home/cosmosapjw/research_backups/metroflow_q04_native_economy_20261204
[ ! -e "$new_destination" ]
[ ! -L "$new_destination" ]
python3 -B "$base/restore_source.py" CURRENT "$new_destination"
