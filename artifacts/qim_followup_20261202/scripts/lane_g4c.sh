#!/usr/bin/env bash
# G4c: the through-link bottleneck rerun with the F4 diagnostics binary (watch rows with holes in
# transit). The transition is unchanged, so the state digests must equal the G4b runs.
set -u
RAW=/home/cosmosapjw/metroflow_qim_followup_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_followup_20261202
O=$RAW/g4c
mkdir -p $O
cp $WT/target/release/metroflow-qim-run $RAW/bin/metroflow-qim-run.f4
sha256sum $RAW/bin/metroflow-qim-run.f4 > $O/binary.sha256
run() {
  QIM_BIN=$RAW/bin/metroflow-qim-run.f4 QIM_EXTRA_ENV="METROFLOW_QIM_WATCH_UPSTREAM=44:10" \
    $RAW/run_qim.sh $O valley_thru10_dt$1_$2 $RAW/manifests/valley_weekday_s7.bottleneck_thru10.dt$1.json "$3" "21600,30000,36000,43200,86400"
}
( run 10 sq spatial-queue; run 10 kw kinematic-wave; run 10 pq point-queue ) &
( run 5 sq spatial-queue; run 5 kw kinematic-wave ) &
( run 2.5 sq spatial-queue; run 2.5 kw kinematic-wave ) &
wait
echo done > $O/lane.done
