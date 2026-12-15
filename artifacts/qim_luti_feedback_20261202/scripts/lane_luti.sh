#!/usr/bin/env bash
# Multi-epoch LUTI campaign: init, then per epoch the transport day (own process) and the growth
# step (own process). Usage: lane_luti.sh NAME CONFIG_JSON EPOCHS [LAW]   (LAW: offer|birth)
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
B=${LUTI_RUN_BIN:-$R/bin/metroflow-qim-run.l7}
L=${LUTI_BIN:-$R/bin/metroflow-qim-luti.l7}
NAME=$1; CFG=$2; N=$3; LAW=${4:-offer}
D=$R/luti/$NAME
MAT=$WT/scenarios/v1/release_matrix.json
mkdir -p $D
cd $WT
sha256sum $B $L > $D/binary.sha256
if [ ! -f $D/state_0.json ]; then
  env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $D/init.time prlimit --as=8589934592 -- $L init $WT $MAT $CFG $D > $D/init.stdout 2> $D/init.stderr || { echo "init failed" > $D/failed; exit 1; }
fi
case $LAW in
offer) SPEC="kinematic-wave;admit=offer" ;;
offer_dyn) SPEC="kinematic-wave;admit=offer;routing=dynamic" ;;
birth) SPEC="kinematic-wave" ;;
*) echo "law offer|offer_dyn|birth" > $D/failed; exit 1 ;;
esac
for n in $(seq 0 $N); do
  if [ ! -f $D/day_$n.exit ] || [ "$(cat $D/day_$n.exit)" != 0 ]; then
    QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 METROFLOW_QIM_ACCESS_OUT=$D/access_$n.json" \
      $R/run_qim.sh $D day_$n $D/manifest_$n.dt5.json "$SPEC;mm=$D/mm_$n.json" 28800,43200,86400
    [ "$(cat $D/day_$n.exit)" = 0 ] || { echo "day $n failed" > $D/failed; exit 1; }
  fi
  [ $n = $N ] && break
  m=$((n+1))
  if [ ! -f $D/state_$m.json ]; then
    env -i PATH=/usr/bin:/bin LC_ALL=C /usr/bin/time -v -o $D/step_$m.time prlimit --as=8589934592 -- $L step $WT $MAT $D $n $D/access_$n.json $D/day_$n.json > $D/step_$m.stdout 2> $D/step_$m.stderr || { echo "step $m failed" > $D/failed; exit 1; }
  fi
done
echo done > $D/done
