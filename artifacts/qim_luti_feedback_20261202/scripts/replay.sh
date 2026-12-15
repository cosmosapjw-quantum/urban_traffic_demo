#!/usr/bin/env bash
# Replay one growth step and one transport day of a finished campaign into fresh directories and
# compare the outputs byte for byte with the recorded ones. Usage: replay.sh CAMPAIGN N
set -u
R=/home/cosmosapjw/metroflow_qim_luti_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_luti_20261202
C=$1; N=$2; M=$((N+1))
S=$R/luti/$C
B=$(awk 'NR==1{print $2}' $S/binary.sha256); L=$(awk 'NR==2{print $2}' $S/binary.sha256)
sha256sum -c $S/binary.sha256 > /dev/null || { echo "binary changed"; exit 1; }
MAT=$WT/scenarios/v1/release_matrix.json
O=$R/replay/$C.$N; rm -rf $O; mkdir -p $O/step $O/day
for f in $S/*; do
  b=$(basename $f)
  case $b in *_$M.*|*_$M|*_$((M+1)).*|*_$((M+2)).*|*_$((M+3)).*|*_$((M+4)).*|*_$((M+5)).*|done) continue ;; esac
  cp -a $f $O/step/
done
cd $WT
env -i PATH=/usr/bin:/bin LC_ALL=C prlimit --as=8589934592 -- $L step $WT $MAT $O/step $N $O/step/access_$N.json $O/step/day_$N.json > $O/step.stdout 2> $O/step.stderr
echo "step exit $?"
for f in state_$M.json snapshot_$M.json manifest_$M.dt5.json mm_$M.json summary_$M.json; do
  if cmp -s $S/$f $O/step/$f; then echo "SAME $f"; else echo "DIFF $f"; fi
done
QIM_BIN=$B QIM_EXTRA_ENV="METROFLOW_QIM_ACCESS_TIMES=25200,28800,43200,63000 METROFLOW_QIM_ACCESS_OUT=$O/day/access_$N.json" \
  $R/run_qim.sh $O/day day_$N $S/manifest_$N.dt5.json "kinematic-wave;admit=offer;mm=$S/mm_$N.json" 28800,43200,86400
echo "day exit $(cat $O/day/day_$N.exit)"
if cmp -s $S/access_$N.json $O/day/access_$N.json; then echo "SAME access_$N.json"; else echo "DIFF access_$N.json"; fi
python3 - $S/day_$N.json $O/day/day_$N.json <<'EOF'
import json, sys
a, b = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
da = [d['sha256'] for d in a['state_digests']]; db = [d['sha256'] for d in b['state_digests']]
print('digests', 'SAME' if da == db else 'DIFF', da[-1][:12], db[-1][:12])
skip = {'wall_s', 'timing', 'elapsed_s', 'cpu_s', 'run_wall_s', 'wall'}
ka = {k: v for k, v in a.items() if k not in skip}; kb = {k: v for k, v in b.items() if k not in skip}
diff = [k for k in ka if ka.get(k) != kb.get(k)]
print('report keys differing:', diff)
EOF
echo replay-done
