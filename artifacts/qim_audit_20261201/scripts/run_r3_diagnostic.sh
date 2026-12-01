#!/usr/bin/env bash
# QIM audit R3 -- DIAGNOSTIC ONLY, NOT AN ACCEPTANCE RUN.
# Question: does the original fluid V03 road law (preserve_entry_intervals=false)
# reach spillback gridlock after 08:00 the way the integerized QIM-bulk run does?
# R2 could not answer this because it stopped at 28,990 s on the 6 GiB internal
# storage accounting guard. R3 relaxes ONLY the internal accounting (12 GiB) and
# keeps the real address-space limit (prlimit AS 8 GiB). Original caps, event
# budget, record budget and tolerances are unchanged.
set -u
/home/cosmosapjw/metroflow_qim_raw_20261201/run_replay.sh
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
BIN=$RAW/metroflow-native-run.c2diag
python3 -I - "$RAW/valley_weekday_s7.dt10.noint.json" "$RAW/valley_weekday_s7.dt10.noint.acct12g.json" <<'EOF'
import json,sys
d=json.load(open(sys.argv[1]))
assert d['static']['preserve_entry_intervals'] is False and d['byte_budget']==6442450944
d['byte_budget']=12884901888
json.dump(d,open(sys.argv[2],'w'))
EOF
sha256sum "$RAW/valley_weekday_s7.dt10.noint.acct12g.json" >> $RAW/manifests.sha256
ENVF="LC_ALL=C METROFLOW_BUDGET_TRACE=record METROFLOW_TRACE_SOURCE_ATTRIBUTION=off METROFLOW_NATIVE_EXACT_RESTART=1 METROFLOW_NATIVE_LINK_RESUME=1 METROFLOW_NATIVE_COMPACT_WIRE=1 METROFLOW_NATIVE_EVENT_WIRE=1 METROFLOW_EXPERIMENTAL_RECEIVING_LIFETIMES=1 METROFLOW_EXPERIMENTAL_EVENT_INDEX_INCOMING=1 METROFLOW_EXPERIMENTAL_ARC_PAIR_BUDGET=source_pair_only METROFLOW_NATIVE_STREAM_SINKS=1 METROFLOW_NATIVE_STREAM_SOURCE=1 METROFLOW_NATIVE_PACKED_REF=1 METROFLOW_NATIVE_PACKED_EVENTS=1 METROFLOW_NATIVE_MOMENT_DICT=1 METROFLOW_NATIVE_DICTIONARY_WIRE=1 METROFLOW_NATIVE_SEMANTIC_DIGEST=1 METROFLOW_NATIVE_PACKED_STAGE=1 METROFLOW_NATIVE_STAGE_DICTIONARY=1 METROFLOW_QIM_TICK_TRACE=1 METROFLOW_QIM_DIAG_ACCOUNTING_12G=1"
DUMPS="28800,29700,30600,31500,32400,34200,36000"
cd $RAW
/usr/bin/time -v timeout 5400 prlimit --as=8589934592 -- env -i PATH=$PATH HOME=$HOME $ENVF METROFLOW_QIM_CELL_DUMP_AT=$DUMPS \
    $BIN "$RAW/valley_weekday_s7.dt10.noint.acct12g.json" 36000 1 r3_diag.json r3_diag.bin > r3_diag.stdout 2> r3_diag.stderr
echo $? > r3_diag.exit
rm -f r3_diag.bin
