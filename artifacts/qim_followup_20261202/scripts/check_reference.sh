#!/usr/bin/env bash
# QIM follow-up: unit tests, reference exports for every rule/law, Python replay,
# and the legacy-rule regression against the v2 baseline export.
# Usage: check_reference.sh <label>
set -u
LABEL=${1:-g0}
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
OUT=$RAW/ref_$LABEL
mkdir -p $OUT
cd $WT
git rev-parse HEAD > $OUT/head
git diff --stat > $OUT/diffstat
( time nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim -- --test-threads=1 --nocapture ) > $OUT/unit.log 2>&1
echo $? > $OUT/unit.exit
for cfg in "v2 sq" "whole sq" "whole pq" "whole kw"; do
  set -- $cfg
  F=$OUT/cases_$1_$2.json
  QIM_REFERENCE_CASES=$F QIM_REFERENCE_ADMISSION=$1 QIM_REFERENCE_LAW=$2 nice -n 5 cargo test --release -j 8 --features native-cli -p metroflow-rust --lib qim_export_reference_cases -- --ignored --test-threads=1 > $OUT/export_$1_$2.log 2>&1
  echo $? > $OUT/export_$1_$2.exit
  python3 -I tools/research/qim_reference.py $F > $OUT/reference_$1_$2.log 2>&1
  echo $? > $OUT/reference_$1_$2.exit
done
python3 -I - $RAW/baseline_v2_reference_cases.json $OUT/cases_v2_sq.json > $OUT/legacy_regression.log 2>&1 <<'EOF'
import json, sys
a = json.load(open(sys.argv[1])); b = json.load(open(sys.argv[2]))
same = sum(1 for x, y in zip(a, b[:32]) if x["events"] == y["events"] and x["offers"] == y["offers"])
events = sum(len(x["events"]) for x in a)
print(json.dumps({"baseline_cases": len(a), "legacy_cases_compared": min(len(a), len(b)), "identical_cases": same, "baseline_events": events}))
sys.exit(0 if same == len(a) == 32 else 1)
EOF
echo $? > $OUT/legacy_regression.exit
echo done > $OUT/done
