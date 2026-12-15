#!/usr/bin/env bash
# QIM audit R4 -- step-size refinement of the ORIGINAL road law (intervals off, as R2), step 5 s
# instead of 10 s, 0 -> 27,600 s, same flags, same caps, prlimit AS 8 GiB. Question: is the original
# law's network trajectory converged in the step size (V1 T04 asks for a dt/2 reference within
# max(1 s, 2%))? Compare road mass with R2 at 25,500 ... 27,600 s.
set -u
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
BIN=$RAW/metroflow-native-run.c1
python3 -I - "$RAW/bench_c2/valley_weekday_s7.dt5.json" "$RAW/valley_weekday_s7.dt5.noint.json" <<'EOF'
import json,sys
d=json.load(open(sys.argv[1]))
assert d['static']['step_s']==5.0 and d['static']['preserve_entry_intervals'] is True
d['static']['preserve_entry_intervals']=False
json.dump(d,open(sys.argv[2],'w'))
EOF
sha256sum "$RAW/valley_weekday_s7.dt5.noint.json" >> $RAW/manifests.sha256
ENVF="LC_ALL=C METROFLOW_BUDGET_TRACE=record METROFLOW_TRACE_SOURCE_ATTRIBUTION=off METROFLOW_NATIVE_EXACT_RESTART=1 METROFLOW_NATIVE_LINK_RESUME=1 METROFLOW_NATIVE_COMPACT_WIRE=1 METROFLOW_NATIVE_EVENT_WIRE=1 METROFLOW_EXPERIMENTAL_RECEIVING_LIFETIMES=1 METROFLOW_EXPERIMENTAL_EVENT_INDEX_INCOMING=1 METROFLOW_EXPERIMENTAL_ARC_PAIR_BUDGET=source_pair_only METROFLOW_NATIVE_STREAM_SINKS=1 METROFLOW_NATIVE_STREAM_SOURCE=1 METROFLOW_NATIVE_PACKED_REF=1 METROFLOW_NATIVE_PACKED_EVENTS=1 METROFLOW_NATIVE_MOMENT_DICT=1 METROFLOW_NATIVE_DICTIONARY_WIRE=1 METROFLOW_NATIVE_SEMANTIC_DIGEST=1 METROFLOW_NATIVE_PACKED_STAGE=1 METROFLOW_NATIVE_STAGE_DICTIONARY=1 METROFLOW_QIM_TICK_TRACE=1"
cd $RAW
/usr/bin/time -v timeout 5400 prlimit --as=8589934592 -- env -i PATH=$PATH HOME=$HOME $ENVF METROFLOW_QIM_CELL_DUMP_AT=25500,25600,25700,27000,27600 \
    $BIN "$RAW/valley_weekday_s7.dt5.noint.json" 27600 1 r4_dt5.json r4_dt5.bin > r4_dt5.stdout 2> r4_dt5.stderr
echo $? > r4_dt5.exit
rm -f r4_dt5.bin
