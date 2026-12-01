#!/usr/bin/env bash
# Stage the committed evidence of the multimodal round. Run reports and access outputs gzip'd;
# person-trip and vehicle-trip tables, inputs and states stay in the raw directory and the backup
# (their SHA-256 are listed here).
set -u
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
WT=/home/cosmosapjw/metroflow_qim_multimodal_20261202
A=$WT/artifacts/qim_multimodal_access_20261202
rm -rf $A
mkdir -p $A/inputs $A/runs $A/scripts $A/manifests $A/luti
cp $R/inputs_exp/*.summary.json $A/inputs/
(cd $R/inputs_exp && sha256sum *.mm.json > $A/inputs/INPUTS.sha256)
cp $R/manifests/*DERIVATION*.json $A/manifests/
(cd $R/manifests && sha256sum *.json > $A/manifests/MANIFESTS.sha256)
cp $R/v*_summary.json $R/valley_census.json $A/runs/ 2>/dev/null
for d in v1 v2 v3 v4 v5 v6 v7; do
  [ -d $R/$d ] || continue
  mkdir -p $A/runs/$d
  cp $R/$d/binary.sha256 $A/runs/$d/ 2>/dev/null
  for f in $R/$d/*.json; do gzip -9 -n -c $f > $A/runs/$d/$(basename $f).gz; done
  cp $R/$d/*.time $R/$d/*.exit $A/runs/$d/ 2>/dev/null
  (cd $R/$d && sha256sum *.csv *.state 2>/dev/null > $A/runs/$d/LARGE_FILES.sha256)
done
if [ -d $R/v4/superseded_corridorbug ]; then
  mkdir -p $A/runs/v4/superseded_corridorbug
  for f in $R/v4/superseded_corridorbug/*.json; do gzip -9 -n -c $f > $A/runs/v4/superseded_corridorbug/$(basename $f).gz; done
fi
cp $R/v5/source_wait_summary.json $A/runs/v5/ 2>/dev/null
cp $R/luti_valley_high/summary.json $R/luti_valley_high/growth_state.json $A/luti/
gzip -9 -n -c $R/luti_valley_high/next_city_snapshot.json > $A/luti/next_city_snapshot.json.gz
(cd $R/luti_valley_high && sha256sum * > $A/luti/LUTI_FILES.sha256)
cp $R/lane_v*.sh $R/run_qim.sh $A/scripts/
cp $R/scripts/*.py $R/scripts/*.sh $A/scripts/
cp $R/unit_*.log $A/ 2>/dev/null
(cd $R/bin && sha256sum * > $A/BINARIES.sha256)
(cd $A && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS)
du -sh $A
