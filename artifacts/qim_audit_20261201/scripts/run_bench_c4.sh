#!/usr/bin/env bash
# QIM audit benchmark for commit C4 (research identity qim-road-v2, NOT the original acceptance lane).
# Same manifests, same inputs, one thread, prlimit AS 8 GiB, LC_ALL=C, env -i.
#   SQ  : spatial-queue-finite-response, 3 cities x 3 repeats (rep-major order)
#   BULK: original V03 bulk link law on QIM atoms, 1 run per city (gridlock evidence)
#   DT5 : SQ with step_s = 5 (time-step refinement), 1 run per city
#   RST : fresh-process save at 30,000 s (network loaded) and resume to 86,400 s, per city
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
B=$RAW/bench_c4
mkdir -p $B
BIN=$B/metroflow-qim-run.c4
cp $WT/target/release/metroflow-qim-run $BIN
( cd $WT && git rev-parse HEAD ) > $B/head
sha256sum $BIN > $B/bin.sha256
MAN=$WT/artifacts/akm3_k11_original_preflight_20261130/manifests
CITIES="valley_weekday_s7 river_weekday_s17 coastal_weekend_s41"
for c in $CITIES; do
python3 -I - "$MAN/$c.dt10.json" "$B/$c.dt5.json" <<'EOF'
import json,sys
d=json.load(open(sys.argv[1]))
assert d['static']['step_s']==10.0
d['static']['step_s']=5.0
json.dump(d,open(sys.argv[2],'w'))
EOF
done
sha256sum $MAN/*.dt10.json $B/*.dt5.json > $B/manifests.sha256
run() {
  name=$1; shift
  cat /proc/loadavg > $B/$name.load
  /usr/bin/time -v -o $B/$name.time timeout 7200 prlimit --as=8589934592 -- \
    env -i PATH=$PATH HOME=$HOME LC_ALL=C "$@" > $B/$name.stdout 2> $B/$name.stderr
  echo $? > $B/$name.exit
}
for rep in 1 2 3; do
  for c in $CITIES; do
    run sq_${c}_r$rep $BIN $MAN/$c.dt10.json 86400 $B/sq_${c}_r$rep.json 25500,25600,25700,27000,28800,30000,43200,86400 spatial-queue
  done
done
for c in $CITIES; do
  run bulk_$c $BIN $MAN/$c.dt10.json 86400 $B/bulk_$c.json 25500,25600,25700,27000,28800,30000,43200,86400 v03-bulk
done
for c in $CITIES; do
  run sq5_$c $BIN $B/$c.dt5.json 86400 $B/sq5_$c.json 25500,25600,25700,27000,28800,30000,43200,86400 spatial-queue
done
for c in $CITIES; do
  run save_$c $BIN --save $MAN/$c.dt10.json 30000 spatial-queue $B/state_$c.bin $B/save_$c.json
  run resume_$c $BIN --resume $MAN/$c.dt10.json $B/state_$c.bin 86400 spatial-queue $B/resume_$c.json
done
echo done > $B/ALL_DONE
