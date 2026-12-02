#!/usr/bin/env bash
# Wait for lane y to finish, then run its analyses.
R=/home/cosmosapjw/metroflow_qim_multimodal_raw_20261202
cd $R
while [ ! -f y/lane_y_cities.done ] || [ ! -f y/lane_y_valley.done ]; do sleep 5; done
python3 scripts/y_compare.py > y_compare.log 2>&1
python3 scripts/y_tables.py > y_tables.md 2>&1
python3 scripts/y_access.py > y_access.log 2>&1
python3 scripts/y_x_digests.py > y_x_digests.log 2>&1
echo done > y_analysis.done
