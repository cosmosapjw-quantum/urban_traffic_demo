#!/usr/bin/env bash
# QIM audit: discriminating controls on the ORIGINAL native engine (commit C1 trace build).
#  R1 original exact law (preserve_entry_intervals=true), 0 -> 25800 s
#  R2 same law with preserve_entry_intervals=false (separate identity), 0 -> 86400 s
# Same environment flags as the AKM4 E8 frontier command; AS 8 GiB; one thread.
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
BIN=$RAW/metroflow-native-run.c1
M=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json
cp $WT/target/release/metroflow-native-run $BIN
sha256sum $BIN > $RAW/metroflow-native-run.c1.sha256
python3 - "$M" "$RAW/valley_weekday_s7.dt10.noint.json" <<'EOF'
import json,sys
d=json.load(open(sys.argv[1]))
assert d['static']['preserve_entry_intervals'] is True
d['static']['preserve_entry_intervals']=False
json.dump(d,open(sys.argv[2],'w'))
EOF
sha256sum "$M" "$RAW/valley_weekday_s7.dt10.noint.json" > $RAW/manifests.sha256
ENVF="LC_ALL=C METROFLOW_BUDGET_TRACE=record METROFLOW_TRACE_SOURCE_ATTRIBUTION=off METROFLOW_NATIVE_EXACT_RESTART=1 METROFLOW_NATIVE_LINK_RESUME=1 METROFLOW_NATIVE_COMPACT_WIRE=1 METROFLOW_NATIVE_EVENT_WIRE=1 METROFLOW_EXPERIMENTAL_RECEIVING_LIFETIMES=1 METROFLOW_EXPERIMENTAL_EVENT_INDEX_INCOMING=1 METROFLOW_EXPERIMENTAL_ARC_PAIR_BUDGET=source_pair_only METROFLOW_NATIVE_STREAM_SINKS=1 METROFLOW_NATIVE_STREAM_SOURCE=1 METROFLOW_NATIVE_PACKED_REF=1 METROFLOW_NATIVE_PACKED_EVENTS=1 METROFLOW_NATIVE_MOMENT_DICT=1 METROFLOW_NATIVE_DICTIONARY_WIRE=1 METROFLOW_NATIVE_SEMANTIC_DIGEST=1 METROFLOW_NATIVE_PACKED_STAGE=1 METROFLOW_NATIVE_STAGE_DICTIONARY=1 METROFLOW_QIM_TICK_TRACE=1"
DUMPS="25500,25600,25700,27000,28800,30600,32400,36000,43200,54000,64800,75600,86400"
cd $RAW
( /usr/bin/time -v timeout 3600 prlimit --as=8589934592 -- env -i PATH=$PATH HOME=$HOME $ENVF METROFLOW_QIM_CELL_DUMP_AT=$DUMPS \
    $BIN "$M" 25800 1 r1_exact.json r1_exact.bin > r1_exact.stdout 2> r1_exact.stderr; echo $? > r1_exact.exit; rm -f r1_exact.bin ) &
( /usr/bin/time -v timeout 14400 prlimit --as=8589934592 -- env -i PATH=$PATH HOME=$HOME $ENVF METROFLOW_QIM_CELL_DUMP_AT=$DUMPS \
    $BIN "$RAW/valley_weekday_s7.dt10.noint.json" 86400 1 r2_noint.json r2_noint.bin > r2_noint.stdout 2> r2_noint.stderr; echo $? > r2_noint.exit ) &
wait
